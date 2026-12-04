use crate::detector::PulseEvent;
use crate::digitizer::TriggerEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeadTimeModel {
    /// Paralize edilemeyen (non-extending): m = n / (1 + n * τ)
    NonParalyzable,
    /// Paralize edilebilir (extending): m = n * exp(-n * τ)
    Paralyzable,
}

/// Gerçek olay hızı `true_rate_hz` ve ölü zaman `dead_time_s` için beklenen ölçülen hız m [Hz].
pub fn expected_measured_rate(true_rate_hz: f64, dead_time_s: f64, model: DeadTimeModel) -> f64 {
    if true_rate_hz <= 0.0 {
        return 0.0;
    }
    if dead_time_s <= 0.0 {
        return true_rate_hz;
    }
    match model {
        DeadTimeModel::NonParalyzable => true_rate_hz / (1.0 + true_rate_hz * dead_time_s),
        DeadTimeModel::Paralyzable => true_rate_hz * (-true_rate_hz * dead_time_s).exp(),
    }
}

/// Sistemin canlı zaman oranı (live-time fraction = m / n).
pub fn live_time_fraction(true_rate_hz: f64, dead_time_s: f64, model: DeadTimeModel) -> f64 {
    if true_rate_hz <= 0.0 || dead_time_s <= 0.0 {
        return 1.0;
    }
    match model {
        DeadTimeModel::NonParalyzable => 1.0 / (1.0 + true_rate_hz * dead_time_s),
        DeadTimeModel::Paralyzable => (-true_rate_hz * dead_time_s).exp(),
    }
}

/// Paralize edilemeyen modelde ölçülen hızdan gerçek hızı geri kurtarır: n = m / (1 - m * τ).
/// m * τ >= 1 fiziksel olarak imkansız olduğundan None döner.
pub fn reconstruct_true_rate_non_paralyzable(measured_rate_hz: f64, dead_time_s: f64) -> Option<f64> {
    if measured_rate_hz < 0.0 || dead_time_s < 0.0 {
        return None;
    }
    if dead_time_s == 0.0 {
        return Some(measured_rate_hz);
    }
    let denom = 1.0 - measured_rate_hz * dead_time_s;
    if denom <= 0.0 {
        return None;
    }
    Some(measured_rate_hz / denom)
}

/// Paralize edilebilir modelde m = n * exp(-n * τ) denkleminin İKİ çözümünü döner:
/// `(dusuk_hiz_dali, paralize_yuksek_hiz_dali)`.
/// Maksimum ölçülebilir hız m_max = 1 / (e * τ) aşıldıysa None döner.
pub fn reconstruct_true_rate_paralyzable(
    measured_rate_hz: f64,
    dead_time_s: f64,
) -> Option<(f64, f64)> {
    if measured_rate_hz < 0.0 || dead_time_s <= 0.0 {
        return None;
    }
    if measured_rate_hz == 0.0 {
        return Some((0.0, f64::INFINITY));
    }

    let y = measured_rate_hz * dead_time_s;
    let y_max = (-1.0_f64).exp(); // 1 / e ≈ 0.36787944
    if y > y_max + 1e-14 {
        return None;
    }
    if (y - y_max).abs() <= 1e-14 {
        let n_peak = 1.0 / dead_time_s;
        return Some((n_peak, n_peak));
    }

    // 1. Düşük hız dalı: x ∈ (0, 1), g(x) = x * e^(-x) artan
    let mut lo = 0.0_f64;
    let mut hi = 1.0_f64;
    for _ in 0..64 {
        let mid = 0.5 * (lo + hi);
        if mid * (-mid).exp() < y {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let x_low = 0.5 * (lo + hi);

    // 2. Yüksek hız (paralize) dalı: x ∈ (1, ∞), g(x) = x * e^(-x) azalan
    let mut lo_hi = 1.0_f64;
    let mut hi_hi = 2.0_f64;
    while hi_hi * (-hi_hi).exp() > y {
        hi_hi *= 2.0;
    }
    for _ in 0..64 {
        let mid = 0.5 * (lo_hi + hi_hi);
        if mid * (-mid).exp() > y {
            lo_hi = mid;
        } else {
            hi_hi = mid;
        }
    }
    let x_high = 0.5 * (lo_hi + hi_hi);

    Some((x_low / dead_time_s, x_high / dead_time_s))
}

/// Sıralı olay zaman damgalarına doğrudan ideal ölü zaman modeli uygular.
pub fn apply_dead_time(
    timestamps_s: &[f64],
    dead_time_s: f64,
    model: DeadTimeModel,
) -> Vec<f64> {
    if dead_time_s <= 0.0 {
        return timestamps_s.to_vec();
    }
    let mut kept = Vec::with_capacity(timestamps_s.len());
    let mut dead_until = f64::NEG_INFINITY;

    for &t in timestamps_s {
        match model {
            DeadTimeModel::NonParalyzable => {
                if t >= dead_until {
                    kept.push(t);
                    dead_until = t + dead_time_s;
                }
            }
            DeadTimeModel::Paralyzable => {
                if t >= dead_until {
                    kept.push(t);
                }
                if t + dead_time_s > dead_until {
                    dead_until = t + dead_time_s;
                }
            }
        }
    }

    kept
}

#[derive(Debug, Clone)]
pub struct DeadTimeAnalysis {
    pub true_count: usize,
    pub measured_count: usize,
    pub true_rate_hz: f64,
    pub measured_rate_hz: f64,
    pub observed_efficiency: f64,
    /// Bir önceki olaydan `pileup_window_s` içinde gelen olayların oranı (0..1)
    pub pileup_fraction: f64,
    pub predicted_non_paralyzable_rate_hz: f64,
    pub predicted_paralyzable_rate_hz: f64,
    pub non_paralyzable_corrected_rate_hz: Option<f64>,
}

/// Enjekte edilen fiziksel olaylar ile ölçülen tetiklemeleri kıyaslayarak kayıp ve pile-up raporu üretir.
pub fn analyze_dead_time_and_pileup(
    true_events: &[PulseEvent],
    triggers: &[TriggerEvent],
    duration_s: f64,
    effective_dead_time_s: f64,
    pileup_window_s: f64,
) -> DeadTimeAnalysis {
    let true_count = true_events.len();
    let measured_count = triggers.len();
    let true_rate_hz = (true_count as f64) / duration_s;
    let measured_rate_hz = (measured_count as f64) / duration_s;
    let observed_efficiency = if true_count > 0 {
        (measured_count as f64) / (true_count as f64)
    } else {
        1.0
    };

    let mut pileup_events = 0usize;
    for pair in true_events.windows(2) {
        if pair[1].arrival_time_s - pair[0].arrival_time_s <= pileup_window_s {
            pileup_events += 1;
        }
    }
    let pileup_fraction = if true_count > 1 {
        (pileup_events as f64) / (true_count as f64)
    } else {
        0.0
    };

    DeadTimeAnalysis {
        true_count,
        measured_count,
        true_rate_hz,
        measured_rate_hz,
        observed_efficiency,
        pileup_fraction,
        predicted_non_paralyzable_rate_hz: expected_measured_rate(
            true_rate_hz,
            effective_dead_time_s,
            DeadTimeModel::NonParalyzable,
        ),
        predicted_paralyzable_rate_hz: expected_measured_rate(
            true_rate_hz,
            effective_dead_time_s,
            DeadTimeModel::Paralyzable,
        ),
        non_paralyzable_corrected_rate_hz: reconstruct_true_rate_non_paralyzable(
            measured_rate_hz,
            effective_dead_time_s,
        ),
    }
}