/// Ideal uniform mid-tread N-bit ADC model with hard rail clipping.
///
/// Non-idealities such as INL/DNL, missing codes, and aperture jitter are not
/// modelled in this struct and are documented in `LIMITATIONS.md`.
#[derive(Debug, Clone, Copy)]
pub struct AdcParams {
    pub bits: u8,
    pub v_min: f64,
    pub v_max: f64,
}

impl AdcParams {
    /// STM32-style 12-bit unipolar 0 – 3.3 V ADC.
    pub fn stm32_12bit() -> Self {
        Self {
            bits: 12,
            v_min: 0.0,
            v_max: 3.3,
        }
    }

    pub fn lsb_volts(&self) -> f64 {
        let levels = ((1u64 << self.bits) - 1) as f64;
        (self.v_max - self.v_min) / levels
    }

    /// Theoretical ideal quantization noise RMS: `LSB / sqrt(12)`.
    pub fn quantization_noise_rms_v(&self) -> f64 {
        self.lsb_volts() / 12.0_f64.sqrt()
    }

    pub fn quantize_sample(&self, v: f64) -> (u32, f64) {
        let max_code = (1u64 << self.bits) - 1;
        let clamped = v.clamp(self.v_min, self.v_max);
        let norm = (clamped - self.v_min) / (self.v_max - self.v_min);
        let code = (norm * max_code as f64).round() as u64;
        let quantized_v = self.v_min + (code as f64) * self.lsb_volts();
        (code as u32, quantized_v)
    }
}

#[derive(Debug, Clone)]
pub struct QuantizationStats {
    pub clipped_low_count: usize,
    pub clipped_high_count: usize,
    pub lsb_volts: f64,
    pub quantization_noise_rms_v: f64,
}

pub fn quantize_waveform(voltages_v: &[f64], adc: &AdcParams) -> (Vec<u32>, Vec<f64>) {
    let (codes, q_volts, _) = quantize_waveform_with_stats(voltages_v, adc);
    (codes, q_volts)
}

pub fn quantize_waveform_with_stats(
    voltages_v: &[f64],
    adc: &AdcParams,
) -> (Vec<u32>, Vec<f64>, QuantizationStats) {
    let mut codes = Vec::with_capacity(voltages_v.len());
    let mut q_volts = Vec::with_capacity(voltages_v.len());
    let mut clipped_low = 0usize;
    let mut clipped_high = 0usize;
    for &v in voltages_v {
        if v < adc.v_min {
            clipped_low += 1;
        } else if v > adc.v_max {
            clipped_high += 1;
        }
        let (c, qv) = adc.quantize_sample(v);
        codes.push(c);
        q_volts.push(qv);
    }
    let stats = QuantizationStats {
        clipped_low_count: clipped_low,
        clipped_high_count: clipped_high,
        lsb_volts: adc.lsb_volts(),
        quantization_noise_rms_v: adc.quantization_noise_rms_v(),
    };
    (codes, q_volts, stats)
}

#[derive(Debug, Clone, Copy)]
pub struct DiscriminatorParams {
    /// Trigger threshold (Volts).
    pub threshold_v: f64,
    /// Hysteresis re-arm threshold (Volts).
    pub rearm_threshold_v: f64,
    /// Minimum non-paralyzable dead time after trigger (seconds).
    pub dead_time_s: f64,
}

/// Digital Constant Fraction Discriminator (CFD) parameters.
/// Bipolar signal: `S(t) = V(t - delay_s) - fraction * V(t)`.
///
/// Note: CFD eliminates amplitude time-walk only for pulses with identical normalized
/// shapes in the linear (non-clipped) regime; noise, pulse-shape variations, finite
/// bandwidth, and sampling discretization still contribute residual timing jitter/walk.
#[derive(Debug, Clone, Copy)]
pub struct CfdParams {
    pub fraction: f64,
    pub delay_s: f64,
    pub arm_threshold_v: f64,
    pub rearm_threshold_v: f64,
    pub dead_time_s: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct TriggerEvent {
    pub timestamp_s: f64,
    pub peak_v: f64,
}

/// Leading-edge discriminator with sub-sample linear interpolation.
pub fn extract_triggers(
    voltages_v: &[f64],
    sample_rate_hz: f64,
    params: &DiscriminatorParams,
) -> Vec<TriggerEvent> {
    if voltages_v.len() < 2 || sample_rate_hz <= 0.0 {
        return Vec::new();
    }
    let dt = 1.0 / sample_rate_hz;
    let mut triggers: Vec<TriggerEvent> = Vec::new();
    let mut armed = true;
    let mut dead_until_s = -1.0_f64;

    for i in 1..voltages_v.len() {
        let v_prev = voltages_v[i - 1];
        let v_curr = voltages_v[i];
        let t_curr = (i as f64) * dt;

        if !armed && v_curr <= params.rearm_threshold_v {
            armed = true;
        }

        if armed
            && t_curr >= dead_until_s
            && v_prev < params.threshold_v
            && v_curr >= params.threshold_v
        {
            let frac = (params.threshold_v - v_prev) / (v_curr - v_prev);
            let t_cross = ((i - 1) as f64 + frac) * dt;

            let peak_end =
                (i + (params.dead_time_s * sample_rate_hz).ceil() as usize).min(voltages_v.len());
            let mut peak = v_curr;
            for &vs in &voltages_v[i..peak_end] {
                if vs > peak {
                    peak = vs;
                }
            }

            triggers.push(TriggerEvent {
                timestamp_s: t_cross,
                peak_v: peak,
            });
            armed = false;
            dead_until_s = t_cross + params.dead_time_s;
        }
    }

    triggers
}

/// Computes the fractional-delay bipolar CFD waveform `S(t) = V(t - delay_s) - fraction * V(t)`.
pub fn compute_cfd_waveform(
    voltages_v: &[f64],
    sample_rate_hz: f64,
    fraction: f64,
    delay_s: f64,
) -> Vec<f64> {
    let n = voltages_v.len();
    let delay_samples = (delay_s * sample_rate_hz).max(0.0);
    let mut cfd = Vec::with_capacity(n);

    for i in 0..n {
        let delayed_pos = (i as f64) - delay_samples;
        let v_delayed = if delayed_pos < 0.0 {
            0.0
        } else {
            let idx0 = delayed_pos.floor() as usize;
            let frac = delayed_pos - (idx0 as f64);
            if idx0 + 1 < n {
                voltages_v[idx0] * (1.0 - frac) + voltages_v[idx0 + 1] * frac
            } else {
                voltages_v[idx0]
            }
        };
        cfd.push(v_delayed - fraction * voltages_v[i]);
    }

    cfd
}

/// Digital Constant Fraction Discriminator (CFD) zero-crossing trigger extractor.
pub fn extract_cfd_triggers(
    voltages_v: &[f64],
    sample_rate_hz: f64,
    params: &CfdParams,
) -> Vec<TriggerEvent> {
    if voltages_v.len() < 2 || sample_rate_hz <= 0.0 {
        return Vec::new();
    }

    let dt = 1.0 / sample_rate_hz;
    let cfd = compute_cfd_waveform(voltages_v, sample_rate_hz, params.fraction, params.delay_s);
    let delay_samples = (params.delay_s * sample_rate_hz).ceil() as usize;
    let dead_samples = (params.dead_time_s * sample_rate_hz).ceil() as usize;

    let mut triggers = Vec::new();
    let mut ready_to_arm = true;
    let mut armed_for_zc = false;
    let mut dead_until_s = -1.0_f64;

    for i in 1..voltages_v.len() {
        let v_curr = voltages_v[i];
        let t_curr = (i as f64) * dt;

        if !ready_to_arm && !armed_for_zc && v_curr <= params.rearm_threshold_v {
            ready_to_arm = true;
        }

        if ready_to_arm && t_curr >= dead_until_s && v_curr >= params.arm_threshold_v {
            armed_for_zc = true;
            ready_to_arm = false;
        }

        if armed_for_zc && cfd[i - 1] < 0.0 && cfd[i] >= 0.0 {
            let denom = cfd[i] - cfd[i - 1];
            let frac = if denom > 0.0 {
                -cfd[i - 1] / denom
            } else {
                0.0
            };
            let t_cross = ((i - 1) as f64 + frac) * dt;

            let p_start = i.saturating_sub(delay_samples + 2);
            let p_end = (i + dead_samples.max(delay_samples + 4)).min(voltages_v.len());
            let mut peak = v_curr;
            for &vs in &voltages_v[p_start..p_end] {
                if vs > peak {
                    peak = vs;
                }
            }

            triggers.push(TriggerEvent {
                timestamp_s: t_cross,
                peak_v: peak,
            });
            armed_for_zc = false;
            dead_until_s = t_cross + params.dead_time_s;
        } else if armed_for_zc && v_curr <= params.rearm_threshold_v {
            armed_for_zc = false;
            ready_to_arm = true;
        }
    }

    triggers
}

#[derive(Debug, Clone)]
pub struct CoincidenceReport {
    pub ch1_count: usize,
    pub ch2_count: usize,
    pub coincidence_count: usize,
    pub multiple_match_count: usize,
    pub expected_accidental_count: f64,
    pub delta_t_s: Vec<f64>,
}

/// Counts coincidences `|t2 - t1| <= window_s` between sorted channel timestamps
/// and reports both total pairs and multi-match events.
/// Theoretical accidental expectation for uncorrelated Poisson streams: `N_acc = 2 * τ_w * R1 * R2 * T`.
pub fn analyze_coincidences(
    ch1_timestamps_s: &[f64],
    ch2_timestamps_s: &[f64],
    window_s: f64,
    duration_s: f64,
) -> CoincidenceReport {
    let mut j_start = 0usize;
    let mut delta_t_s = Vec::new();
    let mut multiple_match_count = 0usize;

    for &t1 in ch1_timestamps_s {
        while j_start < ch2_timestamps_s.len() && ch2_timestamps_s[j_start] < t1 - window_s {
            j_start += 1;
        }
        let mut j = j_start;
        let mut matches_for_t1 = 0usize;
        while j < ch2_timestamps_s.len() && ch2_timestamps_s[j] <= t1 + window_s {
            delta_t_s.push(ch2_timestamps_s[j] - t1);
            matches_for_t1 += 1;
            j += 1;
        }
        if matches_for_t1 > 1 {
            multiple_match_count += 1;
        }
    }

    let expected_accidental_count = if duration_s > 0.0 {
        let r1 = (ch1_timestamps_s.len() as f64) / duration_s;
        let r2 = (ch2_timestamps_s.len() as f64) / duration_s;
        2.0 * window_s * r1 * r2 * duration_s
    } else {
        0.0
    };

    CoincidenceReport {
        ch1_count: ch1_timestamps_s.len(),
        ch2_count: ch2_timestamps_s.len(),
        coincidence_count: delta_t_s.len(),
        multiple_match_count,
        expected_accidental_count,
        delta_t_s,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TimingResolution {
    pub mean_s: f64,
    pub std_dev_s: f64,
    /// Gaussian-equivalent FWHM (`2.35482 * std_dev_s`), valid only for Gaussian peaks.
    pub gaussian_equivalent_fwhm_s: f64,
    /// Direct histogram-based FWHM estimated via linear interpolation of half-maximum crossings.
    pub histogram_fwhm_s: Option<f64>,
}

/// Computes timing summary statistics including both direct histogram FWHM and
/// explicitly labeled Gaussian-equivalent FWHM.
pub fn compute_timing_resolution(
    delta_t_s: &[f64],
    window_s: f64,
    n_bins: usize,
) -> Option<TimingResolution> {
    if delta_t_s.is_empty() {
        return None;
    }
    let n = delta_t_s.len() as f64;
    let mean_s = delta_t_s.iter().sum::<f64>() / n;
    let var_s = if delta_t_s.len() > 1 {
        delta_t_s.iter().map(|&x| (x - mean_s).powi(2)).sum::<f64>() / (n - 1.0)
    } else {
        0.0
    };
    let std_dev_s = var_s.sqrt();
    let gaussian_equivalent_fwhm_s = 2.354_820_045 * std_dev_s;

    let histogram_fwhm_s = estimate_histogram_fwhm(delta_t_s, window_s, n_bins);

    Some(TimingResolution {
        mean_s,
        std_dev_s,
        gaussian_equivalent_fwhm_s,
        histogram_fwhm_s,
    })
}

/// Estimates FWHM directly from a binned histogram over `[-window_s, +window_s]`
/// using linear interpolation between bins straddling half the peak height.
pub fn estimate_histogram_fwhm(samples_s: &[f64], window_s: f64, n_bins: usize) -> Option<f64> {
    if samples_s.len() < 5 || window_s <= 0.0 || n_bins < 5 {
        return None;
    }
    let bin_width = (2.0 * window_s) / (n_bins as f64);
    let mut counts = vec![0.0_f64; n_bins];
    for &x in samples_s {
        if x >= -window_s && x <= window_s {
            let idx = (((x + window_s) / bin_width).floor() as usize).min(n_bins - 1);
            counts[idx] += 1.0;
        }
    }

    let (peak_idx, &peak_val) = counts
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))?;
    if peak_val < 2.0 {
        return None;
    }
    let half_max = 0.5 * peak_val;
    let bin_center = |i: usize| -window_s + ((i as f64) + 0.5) * bin_width;

    // Scan left from peak for half-maximum crossing
    let mut left_x = bin_center(0);
    let mut found_left = false;
    for i in (1..=peak_idx).rev() {
        if counts[i - 1] <= half_max && counts[i] >= half_max {
            let denom = counts[i] - counts[i - 1];
            let frac = if denom > 0.0 {
                (half_max - counts[i - 1]) / denom
            } else {
                0.5
            };
            left_x = bin_center(i - 1) + frac * bin_width;
            found_left = true;
            break;
        }
    }

    // Scan right from peak for half-maximum crossing
    let mut right_x = bin_center(n_bins - 1);
    let mut found_right = false;
    for i in peak_idx..(n_bins - 1) {
        if counts[i] >= half_max && counts[i + 1] <= half_max {
            let denom = counts[i] - counts[i + 1];
            let frac = if denom > 0.0 {
                (counts[i] - half_max) / denom
            } else {
                0.5
            };
            right_x = bin_center(i) + frac * bin_width;
            found_right = true;
            break;
        }
    }

    if found_left && found_right && right_x > left_x {
        Some(right_x - left_x)
    } else {
        // Fallback when peak occupies a single narrow bin
        Some(bin_width)
    }
}
