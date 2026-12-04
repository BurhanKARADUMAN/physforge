use phys_daq_dsp::{
    apply_filter_chain, compute_channel_stats, compute_spectrum, count_peak_coincidences,
    cross_correlate, detect_peaks, Biquad, FilterKind, WindowType,
};
use phys_latex_linter::{lint_document, LineStatus};
use phys_optical_reader::{
    combine_measurement_uncertainty, decode_analog_gauge_calibrated, decode_seven_segment,
    AnalogGaugeConfig, GaugeTickPoint, SevenSegConfig,
};
use phys_reconstruction::{
    build_phantom, evaluate_quality, forward_radon, forward_radon_operator, reconstruct,
    ReconAlgorithm, Sinogram,
};
use phys_signal_chain::{
    analyze_coincidences, analyze_dead_time_and_pileup, compute_cfd_waveform, compute_mca_spectrum,
    compute_timing_resolution, expected_measured_rate, extract_cfd_triggers, extract_triggers,
    generate_coincident_pair_events, quantize_waveform, simulate_analog_channel, AdcParams,
    CfdParams, DeadTimeModel, DetectorParams, DiscriminatorParams, Rng, SipmEffects, TiaParams,
};
use phys_uncertainty_graph::{parse_formula_script, DistributionKind, UncertaintyGraph};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

fn default_sipm_microcells() -> usize {
    3_600
}

fn default_distribution() -> String {
    "normal".to_string()
}

// ============================================================================
// MODÜL 5: DEDEKTÖR & SİNYAL ZİNCİRİ LABI
// ============================================================================

#[derive(Debug, Clone, Deserialize)]
pub struct SignalChainConfig {
    pub detector_preset: String,
    pub true_pair_rate_khz: f64,
    pub bg_rate_khz: f64,
    pub flight_offset_ns: f64,
    pub gain_spread_sigma: f64,
    pub feedback_r_ohm: f64,
    pub bandwidth_mhz: f64,
    pub adc_bits: u8,
    pub use_cfd: bool,
    pub threshold_mv: f64,
    pub cfd_fraction: f64,
    pub cfd_delay_ns: f64,
    pub dead_time_ns: f64,
    pub coincidence_window_ns: f64,
    pub sipm_crosstalk: f64,
    pub sipm_afterpulse: f64,
    #[serde(default = "default_sipm_microcells")]
    pub sipm_num_microcells: usize,
    pub duration_us: f64,
    pub focus_index: usize,
    pub seed: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScopeWindow {
    pub t_start_ns: f64,
    pub dt_ns: f64,
    pub ch1_mv: Vec<f64>,
    pub ch2_mv: Vec<f64>,
    pub ch1_cfd_mv: Vec<f64>,
    pub ch1_triggers_ns: Vec<f64>,
    pub ch2_triggers_ns: Vec<f64>,
    pub focus_used: usize,
    pub total_focus_targets: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct HistogramData {
    pub bin_centers_ns: Vec<f64>,
    pub counts: Vec<u32>,
    pub expected_accidental_per_bin: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeadTimeCurve {
    pub true_rate_mhz: Vec<f64>,
    pub non_paralyzable_mhz: Vec<f64>,
    pub paralyzable_mhz: Vec<f64>,
    pub operating_true_mhz: f64,
    pub operating_measured_mhz: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct SignalChainMetrics {
    pub analytical_noise_rms_uv: f64,
    pub discrete_noise_rms_uv: f64,
    pub adc_lsb_mv: f64,
    pub ch1_true_events: usize,
    pub ch1_triggers: usize,
    pub ch2_triggers: usize,
    pub coincidences: usize,
    pub expected_accidentals: f64,
    pub mean_dt_ns: Option<f64>,
    pub std_dt_ns: Option<f64>,
    /// Histogram-derived FWHM [ns] (falls back to Gaussian-equivalent if sparse).
    pub fwhm_dt_ns: Option<f64>,
    /// Explicitly labeled Gaussian-equivalent FWHM (`2.35482 * std_dt_ns`).
    pub gaussian_equiv_fwhm_dt_ns: Option<f64>,
    pub pileup_fraction_pct: f64,
    /// True matched signal detection efficiency [%] (strictly bounded in `[0, 100]`).
    pub efficiency_pct: f64,
    pub matched_signal_events: usize,
    pub missed_signal_events: usize,
    pub false_noise_triggers: usize,
    pub corrected_rate_khz: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct McaSpectrumDto {
    pub bin_centers_mv: Vec<f64>,
    pub counts: Vec<u32>,
    pub fit_curve: Vec<f64>,
    pub total_counts: usize,
    pub peak_mean_mv: Option<f64>,
    pub peak_sigma_mv: Option<f64>,
    pub peak_mean_err_mv: Option<f64>,
    pub peak_fwhm_mv: Option<f64>,
    pub resolution_pct: Option<f64>,
    pub fit_r2: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SignalChainOutput {
    pub scope: ScopeWindow,
    pub histogram: HistogramData,
    pub deadtime_curve: DeadTimeCurve,
    pub mca: McaSpectrumDto,
    pub metrics: SignalChainMetrics,
}

pub fn run_signal_chain_internal(cfg: &SignalChainConfig) -> Result<SignalChainOutput, String> {
    let mut det = if cfg.detector_preset == "sipm" {
        let mut d = DetectorParams::standard_sipm();
        d.sipm_effects = Some(SipmEffects {
            crosstalk_prob: cfg.sipm_crosstalk.clamp(0.0, 0.85),
            afterpulse_prob: cfg.sipm_afterpulse.clamp(0.0, 0.85),
            afterpulse_tau_s: 40.0e-9,
            pixel_recovery_tau_s: 20.0e-9,
            dark_count_rate_hz: 50_000.0,
            num_microcells: cfg.sipm_num_microcells.clamp(64, 100_000),
        });
        d
    } else {
        DetectorParams::fast_pmt()
    };
    det.gain_spread_sigma = cfg.gain_spread_sigma.clamp(0.0, 0.8);

    let tia = TiaParams {
        feedback_resistance_ohm: cfg.feedback_r_ohm.clamp(50.0, 50_000.0),
        bandwidth_hz: cfg.bandwidth_mhz.clamp(5.0, 1000.0) * 1.0e6,
        temperature_k: 300.0,
        v_rail_max_v: 3.3,
    };

    let adc = AdcParams {
        bits: cfg.adc_bits.clamp(6, 16),
        v_min: -0.2,
        v_max: 3.3,
    };

    let sample_rate_hz = 1.0e9;
    let duration_s = cfg.duration_us.clamp(20.0, 2000.0) * 1.0e-6;
    let dead_time_s = cfg.dead_time_ns.clamp(5.0, 500.0) * 1.0e-9;
    let threshold_v = cfg.threshold_mv.clamp(1.0, 2000.0) * 1.0e-3;
    let window_s = cfg.coincidence_window_ns.clamp(2.0, 100.0) * 1.0e-9;

    let mut rng = Rng::new(cfg.seed);

    let (ev1, ev2) = generate_coincident_pair_events(
        &mut rng,
        cfg.true_pair_rate_khz.max(0.0) * 1.0e3,
        cfg.bg_rate_khz.max(0.0) * 1.0e3,
        cfg.bg_rate_khz.max(0.0) * 1.0e3,
        cfg.flight_offset_ns * 1.0e-9,
        duration_s,
        &det,
        &det,
    );

    let wf1 = simulate_analog_channel(&ev1, &det, &tia, sample_rate_hz, duration_s, &mut rng)
        .map_err(|e| e.to_string())?;
    let wf2 = simulate_analog_channel(&ev2, &det, &tia, sample_rate_hz, duration_s, &mut rng)
        .map_err(|e| e.to_string())?;

    let (_, q1) = quantize_waveform(&wf1.voltages_v, &adc);
    let (_, q2) = quantize_waveform(&wf2.voltages_v, &adc);

    let (trig1, trig2) = if cfg.use_cfd {
        let cfd_params = CfdParams {
            fraction: cfg.cfd_fraction.clamp(0.1, 0.8),
            delay_s: cfg.cfd_delay_ns.clamp(0.5, 30.0) * 1.0e-9,
            arm_threshold_v: threshold_v,
            rearm_threshold_v: (threshold_v * 0.25).max(0.002),
            dead_time_s,
        };
        (
            extract_cfd_triggers(&q1, sample_rate_hz, &cfd_params),
            extract_cfd_triggers(&q2, sample_rate_hz, &cfd_params),
        )
    } else {
        let le_params = DiscriminatorParams {
            threshold_v,
            rearm_threshold_v: (threshold_v * 0.25).max(0.002),
            dead_time_s,
        };
        (
            extract_triggers(&q1, sample_rate_hz, &le_params),
            extract_triggers(&q2, sample_rate_hz, &le_params),
        )
    };

    let t1: Vec<f64> = trig1.iter().map(|e| e.timestamp_s).collect();
    let t2: Vec<f64> = trig2.iter().map(|e| e.timestamp_s).collect();

    let report = analyze_coincidences(&t1, &t2, window_s, duration_s);
    let pileup_window_s = 3.0 * det.tau_fall_s;
    let dt_analysis =
        analyze_dead_time_and_pileup(&ev1, &trig1, duration_s, dead_time_s, pileup_window_s);

    let n_bins = 41usize;
    let fwhm_bins =
        (((report.delta_t_s.len() as f64).sqrt() * 4.0).round() as usize).clamp(41, 201);
    let timing = compute_timing_resolution(&report.delta_t_s, window_s, fwhm_bins);
    let (mean_dt_ns, std_dt_ns, fwhm_dt_ns, gaussian_equiv_fwhm_dt_ns) = match timing {
        Some(tr) => (
            Some(tr.mean_s * 1.0e9),
            Some(tr.std_dev_s * 1.0e9),
            Some(tr.histogram_fwhm_s.unwrap_or(tr.gaussian_equivalent_fwhm_s) * 1.0e9),
            Some(tr.gaussian_equivalent_fwhm_s * 1.0e9),
        ),
        None => (None, None, None, None),
    };

    let win_ns = cfg.coincidence_window_ns.clamp(2.0, 100.0);
    let bin_width = (2.0 * win_ns) / (n_bins as f64);
    let mut counts = vec![0u32; n_bins];
    for &dt_s in &report.delta_t_s {
        let dt_ns = dt_s * 1.0e9;
        if dt_ns >= -win_ns && dt_ns <= win_ns {
            let idx = (((dt_ns + win_ns) / bin_width).floor() as usize).min(n_bins - 1);
            counts[idx] += 1;
        }
    }
    let bin_centers_ns: Vec<f64> = (0..n_bins)
        .map(|i| -win_ns + ((i as f64) + 0.5) * bin_width)
        .collect();

    let mut focus_times: Vec<f64> = Vec::new();
    let mut j_scan = 0usize;
    for &ta in &t1 {
        while j_scan < t2.len() && t2[j_scan] < ta - window_s {
            j_scan += 1;
        }
        if j_scan < t2.len() && t2[j_scan] <= ta + window_s {
            focus_times.push(ta);
        }
    }
    if focus_times.is_empty() {
        focus_times = t1.clone();
    }

    let total_focus_targets = focus_times.len();
    let focus_used = if total_focus_targets > 0 {
        cfg.focus_index % total_focus_targets
    } else {
        0
    };
    let center_s = focus_times.get(focus_used).copied().unwrap_or(0.0);

    let scope_samples = 300usize;
    let center_idx = (center_s * sample_rate_hz).round() as usize;
    let start_idx = center_idx
        .saturating_sub(80)
        .min(q1.len().saturating_sub(scope_samples));
    let end_idx = (start_idx + scope_samples).min(q1.len());

    let delay_pad =
        ((cfg.cfd_delay_ns.clamp(0.5, 30.0) * 1.0e-9 * sample_rate_hz).ceil() as usize) + 4;
    let cfd_start = start_idx.saturating_sub(delay_pad);
    let cfd_full = compute_cfd_waveform(
        &q1[cfd_start..end_idx],
        sample_rate_hz,
        cfg.cfd_fraction.clamp(0.1, 0.8),
        cfg.cfd_delay_ns.clamp(0.5, 30.0) * 1.0e-9,
    );
    let cfd_offset = start_idx - cfd_start;

    let t_start_ns = (start_idx as f64) * 1.0e9 / sample_rate_hz;
    let t_end_ns = (end_idx as f64) * 1.0e9 / sample_rate_hz;

    let ch1_triggers_ns: Vec<f64> = t1
        .iter()
        .map(|&t| t * 1.0e9)
        .filter(|&t| t >= t_start_ns && t <= t_end_ns)
        .collect();
    let ch2_triggers_ns: Vec<f64> = t2
        .iter()
        .map(|&t| t * 1.0e9)
        .filter(|&t| t >= t_start_ns && t <= t_end_ns)
        .collect();

    let curve_pts = 48usize;
    let max_rate_hz = (4.0 / dead_time_s).max(dt_analysis.true_rate_hz * 1.3);
    let mut true_rate_mhz = Vec::with_capacity(curve_pts);
    let mut non_paralyzable_mhz = Vec::with_capacity(curve_pts);
    let mut paralyzable_mhz = Vec::with_capacity(curve_pts);
    for i in 0..curve_pts {
        let r = max_rate_hz * (i as f64) / ((curve_pts - 1) as f64);
        true_rate_mhz.push(r * 1.0e-6);
        non_paralyzable_mhz
            .push(expected_measured_rate(r, dead_time_s, DeadTimeModel::NonParalyzable) * 1.0e-6);
        paralyzable_mhz
            .push(expected_measured_rate(r, dead_time_s, DeadTimeModel::Paralyzable) * 1.0e-6);
    }

    let ch1_peaks_v: Vec<f64> = trig1.iter().map(|t| t.peak_v).collect();
    let mca_spec = compute_mca_spectrum(&ch1_peaks_v, 44);
    let mca_dto = McaSpectrumDto {
        bin_centers_mv: mca_spec.bin_centers_mv,
        counts: mca_spec.counts,
        fit_curve: mca_spec.fit_curve,
        total_counts: mca_spec.total_counts,
        peak_mean_mv: mca_spec.fit.as_ref().map(|f| f.mean_mv),
        peak_sigma_mv: mca_spec.fit.as_ref().map(|f| f.sigma_mv),
        peak_mean_err_mv: mca_spec.fit.as_ref().map(|f| f.mean_std_err_mv),
        peak_fwhm_mv: mca_spec.fit.as_ref().map(|f| f.fwhm_mv),
        resolution_pct: mca_spec.fit.as_ref().map(|f| f.resolution_pct),
        fit_r2: mca_spec.fit.as_ref().map(|f| f.r_squared),
    };

    Ok(SignalChainOutput {
        scope: ScopeWindow {
            t_start_ns,
            dt_ns: 1.0e9 / sample_rate_hz,
            ch1_mv: q1[start_idx..end_idx].iter().map(|&v| v * 1.0e3).collect(),
            ch2_mv: q2[start_idx..end_idx].iter().map(|&v| v * 1.0e3).collect(),
            ch1_cfd_mv: cfd_full[cfd_offset..].iter().map(|&v| v * 1.0e3).collect(),
            ch1_triggers_ns,
            ch2_triggers_ns,
            focus_used,
            total_focus_targets,
        },
        histogram: HistogramData {
            bin_centers_ns,
            counts,
            expected_accidental_per_bin: report.expected_accidental_count / (n_bins as f64),
        },
        deadtime_curve: DeadTimeCurve {
            true_rate_mhz,
            non_paralyzable_mhz,
            paralyzable_mhz,
            operating_true_mhz: dt_analysis.true_rate_hz * 1.0e-6,
            operating_measured_mhz: dt_analysis.measured_rate_hz * 1.0e-6,
        },
        mca: mca_dto,
        metrics: SignalChainMetrics {
            analytical_noise_rms_uv: wf1.analytical_noise_rms_v * 1.0e6,
            discrete_noise_rms_uv: wf1.discrete_noise_rms_v * 1.0e6,
            adc_lsb_mv: adc.lsb_volts() * 1.0e3,
            ch1_true_events: dt_analysis.true_count,
            ch1_triggers: trig1.len(),
            ch2_triggers: trig2.len(),
            coincidences: report.coincidence_count,
            expected_accidentals: report.expected_accidental_count,
            mean_dt_ns,
            std_dt_ns,
            fwhm_dt_ns,
            gaussian_equiv_fwhm_dt_ns,
            pileup_fraction_pct: dt_analysis.pileup_fraction * 100.0,
            efficiency_pct: dt_analysis.observed_efficiency * 100.0,
            matched_signal_events: dt_analysis.event_matching.matched_signal_events,
            missed_signal_events: dt_analysis.event_matching.missed_signal_events,
            false_noise_triggers: dt_analysis.event_matching.false_noise_triggers,
            corrected_rate_khz: dt_analysis
                .non_paralyzable_corrected_rate_hz
                .map(|r| r * 1.0e-3),
        },
    })
}

#[wasm_bindgen]
pub fn run_signal_chain_sim(config_js: JsValue) -> Result<JsValue, JsValue> {
    let cfg: SignalChainConfig = serde_wasm_bindgen::from_value(config_js)
        .map_err(|e| JsValue::from_str(&format!("Config parse hatası: {e}")))?;
    let out = run_signal_chain_internal(&cfg).map_err(|e| JsValue::from_str(&e))?;
    serde_wasm_bindgen::to_value(&out)
        .map_err(|e| JsValue::from_str(&format!("Output serialize hatası: {e}")))
}

// ============================================================================
// MODÜL 6: HATA BÜTÇESİ & DENEY SOY AĞACI MOTORU
// ============================================================================

#[derive(Debug, Clone, Deserialize)]
pub struct InputDto {
    pub name: String,
    pub value: f64,
    pub uncertainty: f64,
    pub unit: String,
    #[serde(default = "default_distribution")]
    pub distribution: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CorrelationDto {
    pub var_a: String,
    pub var_b: String,
    pub rho: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UncertaintyConfig {
    pub inputs: Vec<InputDto>,
    pub correlations: Vec<CorrelationDto>,
    pub script: String,
    pub mc_samples: usize,
    pub seed: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DirectBudgetDto {
    pub name: String,
    pub value_si: f64,
    pub uncertainty_si: f64,
    pub sensitivity: f64,
    pub sigma_component: f64,
    pub share_pct: f64,
    pub halving_reduction_pct: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct CovarianceBudgetDto {
    pub var_a: String,
    pub var_b: String,
    pub rho: f64,
    pub share_pct: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct StepDto {
    pub name: String,
    pub expression: String,
    pub value_si: f64,
    pub uncertainty_si: f64,
    pub dimension: String,
    pub depends_on: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MonteCarloDto {
    pub samples: usize,
    pub valid_samples: usize,
    pub mean: f64,
    pub std_dev: f64,
    pub p025: f64,
    pub p16: f64,
    pub median: f64,
    pub p84: f64,
    pub p975: f64,
    pub skewness: f64,
    pub hist_centers: Vec<f64>,
    pub hist_density: Vec<f64>,
    pub convergence_warning: Option<String>,
    pub uses_gaussian_copula: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct UncertaintyOutput {
    pub target_name: String,
    pub value_si: f64,
    pub analytic_sigma_si: f64,
    pub uncorrelated_sigma_si: f64,
    pub dimension: String,
    pub direct_budget: Vec<DirectBudgetDto>,
    pub covariance_budget: Vec<CovarianceBudgetDto>,
    pub steps: Vec<StepDto>,
    pub monte_carlo: MonteCarloDto,
    pub nonlinearity_ratio_pct: f64,
    pub latex_table: String,
}

pub fn run_uncertainty_internal(cfg: &UncertaintyConfig) -> Result<UncertaintyOutput, String> {
    let mut graph = UncertaintyGraph::new();
    for inp in &cfg.inputs {
        let dist = DistributionKind::from_str_lossy(&inp.distribution);
        graph.add_input_with_distribution(
            &inp.name,
            inp.value,
            inp.uncertainty,
            &inp.unit,
            dist,
        )?;
    }
    for c in &cfg.correlations {
        graph.add_correlation(&c.var_a, &c.var_b, c.rho)?;
    }
    parse_formula_script(&mut graph, &cfg.script)?;

    let eval = graph.evaluate(None, cfg.mc_samples, cfg.seed)?;

    Ok(UncertaintyOutput {
        target_name: eval.target_name,
        value_si: eval.value_si,
        analytic_sigma_si: eval.analytic_sigma_si,
        uncorrelated_sigma_si: eval.uncorrelated_sigma_si,
        dimension: eval.dimension.to_string(),
        direct_budget: eval
            .direct_budget
            .into_iter()
            .map(|d| DirectBudgetDto {
                name: d.name,
                value_si: d.value_si,
                uncertainty_si: d.uncertainty_si,
                sensitivity: d.sensitivity,
                sigma_component: d.sigma_component,
                share_pct: d.share_pct,
                halving_reduction_pct: d.halving_reduction_pct,
            })
            .collect(),
        covariance_budget: eval
            .covariance_budget
            .into_iter()
            .map(|c| CovarianceBudgetDto {
                var_a: c.var_a,
                var_b: c.var_b,
                rho: c.rho,
                share_pct: c.share_pct,
            })
            .collect(),
        steps: eval
            .steps
            .into_iter()
            .map(|s| StepDto {
                name: s.name,
                expression: s.expression,
                value_si: s.value_si,
                uncertainty_si: s.uncertainty_si,
                dimension: s.dimension.to_string(),
                depends_on: s.depends_on,
            })
            .collect(),
        monte_carlo: MonteCarloDto {
            samples: eval.monte_carlo.samples,
            valid_samples: eval.monte_carlo.valid_samples,
            mean: eval.monte_carlo.mean,
            std_dev: eval.monte_carlo.std_dev,
            p025: eval.monte_carlo.p025,
            p16: eval.monte_carlo.p16,
            median: eval.monte_carlo.median,
            p84: eval.monte_carlo.p84,
            p975: eval.monte_carlo.p975,
            skewness: eval.monte_carlo.skewness,
            hist_centers: eval.monte_carlo.hist_centers,
            hist_density: eval.monte_carlo.hist_density,
            convergence_warning: eval.monte_carlo.convergence_warning,
            uses_gaussian_copula: eval.monte_carlo.uses_gaussian_copula,
        },
        nonlinearity_ratio_pct: eval.nonlinearity_ratio_pct,
        latex_table: eval.latex_table,
    })
}

#[wasm_bindgen]
pub fn run_uncertainty_graph(config_js: JsValue) -> Result<JsValue, JsValue> {
    let cfg: UncertaintyConfig = serde_wasm_bindgen::from_value(config_js)
        .map_err(|e| JsValue::from_str(&format!("Config parse hatası: {e}")))?;
    let out = run_uncertainty_internal(&cfg).map_err(|e| JsValue::from_str(&e))?;
    serde_wasm_bindgen::to_value(&out)
        .map_err(|e| JsValue::from_str(&format!("Output serialize hatası: {e}")))
}

// ============================================================================
// MODÜL 3: CANLI WEBSERIAL DAQ & DSP TEZGÂHI
// ============================================================================

#[derive(Debug, Clone, Deserialize)]
pub struct DaqFrameInput {
    pub ch1: Vec<f64>,
    pub ch2: Vec<f64>,
    pub sample_rate_hz: f64,
    pub notch_enabled: bool,
    pub notch_freq_hz: f64,
    pub notch_q: f64,
    pub filter_kind: String,
    pub filter_cutoff_hz: f64,
    pub filter_q: f64,
    pub window_type: String,
    pub peak_threshold: f64,
    pub peak_min_distance_ms: f64,
    pub coinc_window_ms: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChannelStatsDto {
    pub mean: f64,
    pub rms_ac: f64,
    pub vpp: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct DaqFrameOutput {
    pub ch1_filtered: Vec<f64>,
    pub ch2_filtered: Vec<f64>,
    pub spectrum_freqs_hz: Vec<f64>,
    pub spectrum_ch1_db: Vec<f64>,
    pub spectrum_ch2_db: Vec<f64>,
    pub ch1_peak_freq_hz: f64,
    pub ch1_peak_mag: f64,
    pub ch1_stats: ChannelStatsDto,
    pub ch2_stats: ChannelStatsDto,
    pub ch1_peak_indices: Vec<usize>,
    pub ch2_peak_indices: Vec<usize>,
    pub coincidence_count: usize,
    pub xcorr_lags_ms: Vec<f64>,
    pub xcorr_values: Vec<f64>,
    pub best_lag_ms: f64,
    pub peak_corr: f64,
}

pub fn process_daq_internal(inp: &DaqFrameInput) -> Result<DaqFrameOutput, String> {
    if inp.ch1.len() < 16 || inp.ch2.len() < 16 {
        return Err("DAQ tamponu en az 16 örnek içermelidir".to_string());
    }
    let fs = inp.sample_rate_hz.max(10.0);

    let mut stages = Vec::new();
    if inp.notch_enabled {
        stages.push(Biquad::design(
            FilterKind::Notch,
            fs,
            inp.notch_freq_hz,
            inp.notch_q,
        ));
    }
    let main_kind = FilterKind::from_str_lossy(&inp.filter_kind);
    if main_kind != FilterKind::None {
        stages.push(Biquad::design(
            main_kind,
            fs,
            inp.filter_cutoff_hz,
            inp.filter_q,
        ));
    }

    let ch1_filtered = apply_filter_chain(&inp.ch1, &stages);
    let ch2_filtered = apply_filter_chain(&inp.ch2, &stages);

    let win = WindowType::from_str_lossy(&inp.window_type);
    let spec1 = compute_spectrum(&ch1_filtered, fs, win);
    let spec2 = compute_spectrum(&ch2_filtered, fs, win);

    let st1 = compute_channel_stats(&ch1_filtered);
    let st2 = compute_channel_stats(&ch2_filtered);

    let min_dist_samples = ((inp.peak_min_distance_ms.max(0.1) * 1e-3) * fs).round() as usize;
    let peaks1 = detect_peaks(
        &ch1_filtered,
        fs,
        inp.peak_threshold,
        min_dist_samples.max(1),
    );
    let peaks2 = detect_peaks(
        &ch2_filtered,
        fs,
        inp.peak_threshold,
        min_dist_samples.max(1),
    );
    let coincidence_count =
        count_peak_coincidences(&peaks1, &peaks2, inp.coinc_window_ms.max(0.1) * 1e-3);

    let max_lag = (ch1_filtered.len() / 8).clamp(8, 80);
    let xc = cross_correlate(&ch1_filtered, &ch2_filtered, max_lag, fs);

    Ok(DaqFrameOutput {
        ch1_filtered,
        ch2_filtered,
        spectrum_freqs_hz: spec1.freqs_hz,
        spectrum_ch1_db: spec1.db,
        spectrum_ch2_db: spec2.db,
        ch1_peak_freq_hz: spec1.peak_freq_hz,
        ch1_peak_mag: spec1.peak_mag,
        ch1_stats: ChannelStatsDto {
            mean: st1.mean,
            rms_ac: st1.rms_ac,
            vpp: st1.vpp,
        },
        ch2_stats: ChannelStatsDto {
            mean: st2.mean,
            rms_ac: st2.rms_ac,
            vpp: st2.vpp,
        },
        ch1_peak_indices: peaks1.into_iter().map(|p| p.index).collect(),
        ch2_peak_indices: peaks2.into_iter().map(|p| p.index).collect(),
        coincidence_count,
        xcorr_lags_ms: xc.lags_ms,
        xcorr_values: xc.values,
        best_lag_ms: xc.best_lag_ms,
        peak_corr: xc.peak_corr,
    })
}

#[wasm_bindgen]
pub fn process_daq_frame(input_js: JsValue) -> Result<JsValue, JsValue> {
    let inp: DaqFrameInput = serde_wasm_bindgen::from_value(input_js)
        .map_err(|e| JsValue::from_str(&format!("DAQ parse hatası: {e}")))?;
    let out = process_daq_internal(&inp).map_err(|e| JsValue::from_str(&e))?;
    serde_wasm_bindgen::to_value(&out)
        .map_err(|e| JsValue::from_str(&format!("DAQ serialize hatası: {e}")))
}

// ============================================================================
// MODÜL 1: OPTİK CİHAZ OKUYUCU
// ============================================================================

#[derive(Debug, Clone, Deserialize)]
pub struct GaugeTickDto {
    pub angle_deg: f64,
    pub value: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OpticalConfigDto {
    pub mode: String,
    pub roi_x: usize,
    pub roi_y: usize,
    pub roi_w: usize,
    pub roi_h: usize,
    pub num_digits: usize,
    pub decimal_places: u32,
    pub bright_on_dark: bool,
    pub allow_negative: bool,
    pub center_x: f64,
    pub center_y: f64,
    pub r_inner: f64,
    pub r_outer: f64,
    pub start_deg: f64,
    pub end_deg: f64,
    pub val_min: f64,
    pub val_max: f64,
    pub dark_needle: bool,
    pub recent_readings: Vec<f64>,
    #[serde(default)]
    pub calibration_ticks: Vec<GaugeTickDto>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OpticalOutputDto {
    pub value: Option<f64>,
    pub text: String,
    pub angle_deg: Option<f64>,
    pub type_a_sigma: f64,
    pub type_b_sigma: f64,
    pub total_sigma: f64,
    pub confidence: f64,
    pub digit_chars: Vec<String>,
}

#[wasm_bindgen]
pub fn read_optical_frame(
    rgba: &[u8],
    width: u32,
    height: u32,
    cfg_js: JsValue,
) -> Result<JsValue, JsValue> {
    let cfg: OpticalConfigDto = serde_wasm_bindgen::from_value(cfg_js)
        .map_err(|e| JsValue::from_str(&format!("Optical parse hatası: {e}")))?;
    let w = width as usize;
    let h = height as usize;

    let out = if cfg.mode == "analog" {
        let ticks: Vec<GaugeTickPoint> = cfg
            .calibration_ticks
            .iter()
            .map(|t| GaugeTickPoint {
                angle_deg: t.angle_deg,
                value: t.value,
            })
            .collect();
        let tick_opt = if ticks.len() >= 2 {
            Some(ticks.as_slice())
        } else {
            None
        };
        let res = decode_analog_gauge_calibrated(
            rgba,
            w,
            h,
            &AnalogGaugeConfig {
                center_x: cfg.center_x,
                center_y: cfg.center_y,
                r_inner: cfg.r_inner,
                r_outer: cfg.r_outer,
                start_deg: cfg.start_deg,
                end_deg: cfg.end_deg,
                val_min: cfg.val_min,
                val_max: cfg.val_max,
                dark_needle: cfg.dark_needle,
            },
            tick_opt,
        );
        let mut hist = cfg.recent_readings.clone();
        hist.push(res.value);
        let (type_a, total) = combine_measurement_uncertainty(&hist, res.type_b_uncertainty);
        OpticalOutputDto {
            value: Some(res.value),
            text: format!("{:.2}", res.value),
            angle_deg: Some(res.angle_deg),
            type_a_sigma: type_a,
            type_b_sigma: res.type_b_uncertainty,
            total_sigma: total,
            confidence: res.confidence,
            digit_chars: Vec::new(),
        }
    } else {
        let res = decode_seven_segment(
            rgba,
            w,
            h,
            &SevenSegConfig {
                roi_x: cfg.roi_x,
                roi_y: cfg.roi_y,
                roi_w: cfg.roi_w,
                roi_h: cfg.roi_h,
                num_digits: cfg.num_digits,
                decimal_places: cfg.decimal_places,
                bright_on_dark: cfg.bright_on_dark,
                allow_negative: cfg.allow_negative,
            },
        );
        let mut hist = cfg.recent_readings.clone();
        if let Some(v) = res.value {
            hist.push(v);
        }
        let (type_a, total) = combine_measurement_uncertainty(&hist, res.type_b_uncertainty);
        OpticalOutputDto {
            value: res.value,
            text: res.text,
            angle_deg: None,
            type_a_sigma: type_a,
            type_b_sigma: res.type_b_uncertainty,
            total_sigma: total,
            confidence: res.confidence,
            digit_chars: res
                .digits
                .into_iter()
                .map(|d| d.character.to_string())
                .collect(),
        }
    };

    serde_wasm_bindgen::to_value(&out)
        .map_err(|e| JsValue::from_str(&format!("Optical serialize hatası: {e}")))
}

// ============================================================================
// MODÜL 4: TERS PROBLEM & TOMOGRAFİ REKONSTRÜKSİYON LABI
// ============================================================================

#[derive(Debug, Clone, Deserialize)]
pub struct ReconConfigDto {
    pub grid_size: usize,
    pub preset: String,
    pub custom_phantom: Option<Vec<f64>>,
    #[serde(default)]
    pub custom_sinogram: Option<Vec<f64>>,
    #[serde(default)]
    pub custom_sinogram_angles: Option<usize>,
    #[serde(default)]
    pub custom_sinogram_bins: Option<usize>,
    pub num_angles: usize,
    pub max_angle_deg: f64,
    pub photon_count: f64,
    pub algorithm: String,
    pub sart_iterations: usize,
    pub sart_relaxation: f64,
    pub slice_row: usize,
    pub seed: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReconOutputDto {
    pub grid_size: usize,
    pub num_angles: usize,
    pub num_bins: usize,
    pub phantom: Vec<f64>,
    pub sinogram: Vec<f64>,
    pub recon: Vec<f64>,
    pub rmse: f64,
    pub psnr_db: f64,
    pub ssim: f64,
    pub zero_photon_bins: usize,
    pub used_external_sinogram: bool,
    pub sinogram_residual_rmse: f64,
    pub slice_truth: Vec<f64>,
    pub slice_recon: Vec<f64>,
}

pub fn run_reconstruction_internal(cfg: &ReconConfigDto) -> Result<ReconOutputDto, String> {
    let n = cfg.grid_size.clamp(32, 96);
    let (phantom, sino, used_external_sinogram) = match (
        &cfg.custom_sinogram,
        cfg.custom_sinogram_angles,
        cfg.custom_sinogram_bins,
    ) {
        (Some(raw), Some(na), Some(nb)) => {
            let s = Sinogram::from_external_resampled(raw, na, nb, n, cfg.max_angle_deg)?;
            (vec![0.0_f64; n * n], s, true)
        }
        _ => {
            let p = match &cfg.custom_phantom {
                Some(v) if v.len() == n * n => v.clone(),
                _ => build_phantom(&cfg.preset, n),
            };
            let s = forward_radon(
                &p,
                n,
                cfg.num_angles,
                cfg.max_angle_deg,
                cfg.photon_count,
                cfg.seed,
            );
            (p, s, false)
        }
    };

    let algo = ReconAlgorithm::from_str_lossy(&cfg.algorithm);
    let recon = reconstruct(&sino, n, algo, cfg.sart_iterations, cfg.sart_relaxation);
    let (rmse, psnr_db, ssim) = if used_external_sinogram {
        (0.0, 0.0, 0.0)
    } else {
        let m = evaluate_quality(&phantom, &recon);
        (m.rmse, m.psnr_db, m.ssim)
    };

    let pred_sino = forward_radon_operator(&recon, n, &sino.angles_rad);
    let sinogram_residual_rmse = if !sino.data.is_empty() {
        let mse: f64 = pred_sino
            .iter()
            .zip(sino.data.iter())
            .map(|(a, b)| (a - b).powi(2))
            .sum::<f64>()
            / (sino.data.len() as f64);
        mse.sqrt()
    } else {
        0.0
    };

    let row = cfg.slice_row.min(n - 1);
    let slice_truth = phantom[row * n..(row + 1) * n].to_vec();
    let slice_recon = recon[row * n..(row + 1) * n].to_vec();

    Ok(ReconOutputDto {
        grid_size: n,
        num_angles: sino.num_angles,
        num_bins: sino.num_bins,
        phantom,
        sinogram: sino.data,
        recon,
        rmse,
        psnr_db,
        ssim,
        zero_photon_bins: sino.zero_photon_bins,
        used_external_sinogram,
        sinogram_residual_rmse,
        slice_truth,
        slice_recon,
    })
}

#[wasm_bindgen]
pub fn run_reconstruction(cfg_js: JsValue) -> Result<JsValue, JsValue> {
    let cfg: ReconConfigDto = serde_wasm_bindgen::from_value(cfg_js)
        .map_err(|e| JsValue::from_str(&format!("Recon parse hatası: {e}")))?;
    let out = run_reconstruction_internal(&cfg).map_err(|e| JsValue::from_str(&e))?;
    serde_wasm_bindgen::to_value(&out)
        .map_err(|e| JsValue::from_str(&format!("Recon serialize hatası: {e}")))
}

// ============================================================================
// MODÜL 2: FİZİK LATEX LINTER (BOYUTSAL & CEBİR DENETLEYİCİSİ)
// ============================================================================

#[derive(Debug, Clone, Deserialize)]
pub struct CustomDimDto {
    pub symbol: String,
    pub unit: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LatexLintInput {
    pub source: String,
    pub custom_dims: Vec<CustomDimDto>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LatexDiagDto {
    pub line_number: usize,
    pub raw_line: String,
    pub status: String,
    pub lhs_dim: Option<String>,
    pub rhs_dim: Option<String>,
    pub algebra_check: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct LatexLintOutput {
    pub diagnostics: Vec<LatexDiagDto>,
    pub ok_count: usize,
    pub warning_count: usize,
    pub error_count: usize,
}

pub fn lint_latex_internal(inp: &LatexLintInput) -> LatexLintOutput {
    let extras: Vec<(String, String)> = inp
        .custom_dims
        .iter()
        .map(|d| (d.symbol.clone(), d.unit.clone()))
        .collect();
    let rep = lint_document(&inp.source, &extras);
    LatexLintOutput {
        diagnostics: rep
            .diagnostics
            .into_iter()
            .map(|d| LatexDiagDto {
                line_number: d.line_number,
                raw_line: d.raw_line,
                status: match d.status {
                    LineStatus::Ok => "ok".into(),
                    LineStatus::Warning => "warning".into(),
                    LineStatus::Error => "error".into(),
                },
                lhs_dim: d.lhs_dim,
                rhs_dim: d.rhs_dim,
                algebra_check: d.algebra_check,
                message: d.message,
            })
            .collect(),
        ok_count: rep.ok_count,
        warning_count: rep.warning_count,
        error_count: rep.error_count,
    }
}

#[wasm_bindgen]
pub fn lint_latex_document(input_js: JsValue) -> Result<JsValue, JsValue> {
    let inp: LatexLintInput = serde_wasm_bindgen::from_value(input_js)
        .map_err(|e| JsValue::from_str(&format!("LaTeX lint parse hatası: {e}")))?;
    let out = lint_latex_internal(&inp);
    serde_wasm_bindgen::to_value(&out)
        .map_err(|e| JsValue::from_str(&format!("LaTeX lint serialize hatası: {e}")))
}

// ============================================================================
// GÖMÜLÜ YAZAR İMZASI & BÜTÜNLÜK KÖPRÜSÜ
// ============================================================================

#[derive(Debug, Clone, Serialize)]
pub struct ProvenanceDto {
    pub project: String,
    pub version: String,
    pub author: String,
    pub license: String,
    pub fingerprint: String,
    pub signature: String,
}

#[wasm_bindgen]
pub fn get_provenance() -> Result<JsValue, JsValue> {
    let dto = ProvenanceDto {
        project: "PhysForge".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        author: phys_core::attribution::author_name(),
        license: "Apache-2.0".into(),
        fingerprint: phys_core::attribution::provenance_fingerprint(),
        signature: phys_core::attribution::signature_line(),
    };
    serde_wasm_bindgen::to_value(&dto)
        .map_err(|e| JsValue::from_str(&format!("Provenance error: {e}")))
}

#[wasm_bindgen]
pub fn verify_attribution(displayed: &str) -> bool {
    phys_core::attribution::verify_displayed_attribution(displayed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wasm_bridge_simulation_produces_valid_scope_and_bounded_efficiency() {
        let cfg = SignalChainConfig {
            detector_preset: "pmt".to_string(),
            true_pair_rate_khz: 200.0,
            bg_rate_khz: 30.0,
            flight_offset_ns: 4.5,
            gain_spread_sigma: 0.30,
            feedback_r_ohm: 1000.0,
            bandwidth_mhz: 150.0,
            adc_bits: 12,
            use_cfd: true,
            threshold_mv: 40.0,
            cfd_fraction: 0.30,
            cfd_delay_ns: 3.0,
            dead_time_ns: 30.0,
            coincidence_window_ns: 20.0,
            sipm_crosstalk: 0.08,
            sipm_afterpulse: 0.02,
            sipm_num_microcells: 3600,
            duration_us: 150.0,
            focus_index: 0,
            seed: 2026,
        };
        let out = run_signal_chain_internal(&cfg).unwrap();
        assert_eq!(out.scope.ch1_mv.len(), 300);
        assert!(out.metrics.coincidences > 5);
        assert!(out.metrics.efficiency_pct >= 0.0 && out.metrics.efficiency_pct <= 100.0);
    }

    #[test]
    fn wasm_bridge_uncertainty_graph_runs_beer_lambert_and_rejects_bad_psd() {
        let cfg = UncertaintyConfig {
            inputs: vec![
                InputDto {
                    name: "I".into(),
                    value: 420.0,
                    uncertainty: 18.0,
                    unit: "counts".into(),
                    distribution: "normal".into(),
                },
                InputDto {
                    name: "I0".into(),
                    value: 1000.0,
                    uncertainty: 35.0,
                    unit: "counts".into(),
                    distribution: "normal".into(),
                },
                InputDto {
                    name: "d".into(),
                    value: 2.5,
                    uncertainty: 0.05,
                    unit: "cm".into(),
                    distribution: "uniform".into(),
                },
            ],
            correlations: vec![CorrelationDto {
                var_a: "I".into(),
                var_b: "I0".into(),
                rho: 0.85,
            }],
            script: "T = I / I0\nmu = -ln(T) / d".into(),
            mc_samples: 5000,
            seed: 42,
        };
        let out = run_uncertainty_internal(&cfg).unwrap();
        assert_eq!(out.dimension, "m^-1");
        assert!(out.monte_carlo.uses_gaussian_copula);
    }

    #[test]
    fn wasm_bridge_daq_processes_fft_and_notch() {
        let fs = 1000.0;
        let ch1: Vec<f64> = (0..512)
            .map(|i| {
                let t = (i as f64) / fs;
                (std::f64::consts::TAU * 125.0 * t).sin()
                    + 0.8 * (std::f64::consts::TAU * 50.0 * t).sin()
            })
            .collect();
        let out = process_daq_internal(&DaqFrameInput {
            ch1: ch1.clone(),
            ch2: ch1,
            sample_rate_hz: fs,
            notch_enabled: true,
            notch_freq_hz: 50.0,
            notch_q: 10.0,
            filter_kind: "none".into(),
            filter_cutoff_hz: 200.0,
            filter_q: 0.707,
            window_type: "hann".into(),
            peak_threshold: 0.6,
            peak_min_distance_ms: 4.0,
            coinc_window_ms: 2.0,
        })
        .unwrap();
        assert!((out.ch1_peak_freq_hz - 125.0).abs() < 4.0);
    }

    #[test]
    fn wasm_bridge_reconstruction_runs_fbp_and_returns_metrics() {
        let out = run_reconstruction_internal(&ReconConfigDto {
            grid_size: 48,
            preset: "shepp-logan".into(),
            custom_phantom: None,
            custom_sinogram: None,
            custom_sinogram_angles: None,
            custom_sinogram_bins: None,
            num_angles: 60,
            max_angle_deg: 180.0,
            photon_count: 10_000.0,
            algorithm: "fbp_shepp".into(),
            sart_iterations: 12,
            sart_relaxation: 0.5,
            slice_row: 24,
            seed: 42,
        })
        .unwrap();
        assert!(out.ssim > 0.75);
    }

    #[test]
    fn wasm_bridge_latex_linter_catches_dimension_and_algebra_bugs() {
        let out = lint_latex_internal(&LatexLintInput {
            source: "E = \\frac{1}{2} m v^2 + m g x\n= m (v^2 + 2 g x)\n\nE = m c".into(),
            custom_dims: vec![],
        });
        assert_eq!(out.ok_count, 1);
        assert_eq!(out.error_count, 2);
    }

    #[test]
    fn wasm_bridge_external_sinogram_reconstructs_and_reports_residual() {
        let truth = build_phantom("shepp-logan", 48);
        let sino = forward_radon(&truth, 48, 36, 180.0, 0.0, 7);
        let cfg = ReconConfigDto {
            grid_size: 48,
            preset: "shepp-logan".into(),
            custom_phantom: None,
            custom_sinogram: Some(sino.data),
            custom_sinogram_angles: Some(sino.num_angles),
            custom_sinogram_bins: Some(sino.num_bins),
            num_angles: 36,
            max_angle_deg: 180.0,
            photon_count: 0.0,
            algorithm: "sart".into(),
            sart_iterations: 8,
            sart_relaxation: 0.6,
            slice_row: 24,
            seed: 7,
        };
        let out = run_reconstruction_internal(&cfg).unwrap();
        assert!(out.used_external_sinogram);
        assert!(out.sinogram_residual_rmse.is_finite() && out.sinogram_residual_rmse < 2.0);
        assert_eq!(out.recon.len(), 48 * 48);
    }
}
