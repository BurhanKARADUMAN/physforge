use phys_signal_chain::{
    analyze_coincidences, analyze_dead_time_and_pileup, compute_cfd_waveform,
    expected_measured_rate, extract_cfd_triggers, extract_triggers,
    generate_coincident_pair_events, quantize_waveform, simulate_analog_channel, AdcParams,
    CfdParams, DeadTimeModel, DetectorParams, DiscriminatorParams, Rng, SipmEffects, TiaParams,
};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

#[derive(Debug, Clone, Deserialize)]
pub struct SignalChainConfig {
    pub detector_preset: String, // "pmt" | "sipm"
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
    pub adc_lsb_mv: f64,
    pub ch1_true_events: usize,
    pub ch1_triggers: usize,
    pub ch2_triggers: usize,
    pub coincidences: usize,
    pub expected_accidentals: f64,
    pub mean_dt_ns: Option<f64>,
    pub std_dt_ns: Option<f64>,
    pub fwhm_dt_ns: Option<f64>,
    pub pileup_fraction_pct: f64,
    pub efficiency_pct: f64,
    pub corrected_rate_khz: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SignalChainOutput {
    pub scope: ScopeWindow,
    pub histogram: HistogramData,
    pub deadtime_curve: DeadTimeCurve,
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

    let sample_rate_hz = 1.0e9; // 1 GS/s (1 ns/örnek)
    let duration_s = cfg.duration_us.clamp(20.0, 500.0) * 1.0e-6;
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

    // Eşzamanlılık zaman istatistikleri (mean, sigma, FWHM)
    let (mean_dt_ns, std_dt_ns, fwhm_dt_ns) = if !report.delta_t_s.is_empty() {
        let n = report.delta_t_s.len() as f64;
        let mean_s = report.delta_t_s.iter().sum::<f64>() / n;
        let var_s = report
            .delta_t_s
            .iter()
            .map(|&x| (x - mean_s).powi(2))
            .sum::<f64>()
            / n;
        let std_ns = var_s.sqrt() * 1.0e9;
        (Some(mean_s * 1.0e9), Some(std_ns), Some(2.35482 * std_ns))
    } else {
        (None, None, None)
    };

    // Histogram (41 kutu, -window_ns .. +window_ns)
    let n_bins = 41usize;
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

    // Osiloskop odak penceresi: eşzamanlı olayların merkezine odaklan (250 ns pencere)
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

    let scope_samples = 300usize; // 300 ns pencere @ 1 GS/s
    let center_idx = (center_s * sample_rate_hz).round() as usize;
    let start_idx = center_idx.saturating_sub(80).min(q1.len().saturating_sub(scope_samples));
    let end_idx = (start_idx + scope_samples).min(q1.len());

    let delay_pad = ((cfg.cfd_delay_ns.clamp(0.5, 30.0) * 1.0e-9 * sample_rate_hz).ceil() as usize) + 4;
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

    // Knoll ölü zaman eğrisi (0 .. 4 / dead_time_s)
    let curve_pts = 48usize;
    let max_rate_hz = (4.0 / dead_time_s).max(dt_analysis.true_rate_hz * 1.3);
    let mut true_rate_mhz = Vec::with_capacity(curve_pts);
    let mut non_paralyzable_mhz = Vec::with_capacity(curve_pts);
    let mut paralyzable_mhz = Vec::with_capacity(curve_pts);
    for i in 0..curve_pts {
        let r = max_rate_hz * (i as f64) / ((curve_pts - 1) as f64);
        true_rate_mhz.push(r * 1.0e-6);
        non_paralyzable_mhz.push(
            expected_measured_rate(r, dead_time_s, DeadTimeModel::NonParalyzable) * 1.0e-6,
        );
        paralyzable_mhz
            .push(expected_measured_rate(r, dead_time_s, DeadTimeModel::Paralyzable) * 1.0e-6);
    }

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
        metrics: SignalChainMetrics {
            analytical_noise_rms_uv: wf1.analytical_noise_rms_v * 1.0e6,
            adc_lsb_mv: adc.lsb_volts() * 1.0e3,
            ch1_true_events: dt_analysis.true_count,
            ch1_triggers: trig1.len(),
            ch2_triggers: trig2.len(),
            coincidences: report.coincidence_count,
            expected_accidentals: report.expected_accidental_count,
            mean_dt_ns,
            std_dt_ns,
            fwhm_dt_ns,
            pileup_fraction_pct: dt_analysis.pileup_fraction * 100.0,
            efficiency_pct: dt_analysis.observed_efficiency * 100.0,
            corrected_rate_khz: dt_analysis.non_paralyzable_corrected_rate_hz.map(|r| r * 1.0e-3),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wasm_bridge_simulation_produces_valid_scope_and_histogram() {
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
            duration_us: 150.0,
            focus_index: 0,
            seed: 2026,
        };

        let out = run_signal_chain_internal(&cfg).unwrap();
        assert_eq!(out.scope.ch1_mv.len(), 300);
        assert_eq!(out.scope.ch1_cfd_mv.len(), 300);
        assert_eq!(out.histogram.counts.len(), 41);
        assert!(out.metrics.coincidences > 5);
        assert!(out.metrics.analytical_noise_rms_uv > 10.0);
    }
}