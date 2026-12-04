use crate::detector::{EventKind, PulseEvent};
use crate::digitizer::TriggerEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeadTimeModel {
    /// Non-extending: `m = n / (1 + n * τ)`
    NonParalyzable,
    /// Extending: `m = n * exp(-n * τ)`
    Paralyzable,
}

/// Expected measured count rate `m` [Hz] given true rate `true_rate_hz` and dead time `dead_time_s`.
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

/// Live-time fraction `m / n`.
pub fn live_time_fraction(true_rate_hz: f64, dead_time_s: f64, model: DeadTimeModel) -> f64 {
    if true_rate_hz <= 0.0 || dead_time_s <= 0.0 {
        return 1.0;
    }
    match model {
        DeadTimeModel::NonParalyzable => 1.0 / (1.0 + true_rate_hz * dead_time_s),
        DeadTimeModel::Paralyzable => (-true_rate_hz * dead_time_s).exp(),
    }
}

/// Non-paralyzable dead-time inversion: `n = m / (1 - m * τ)`.
pub fn reconstruct_true_rate_non_paralyzable(
    measured_rate_hz: f64,
    dead_time_s: f64,
) -> Option<f64> {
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

/// Paralyzable dead-time inversion returning `(low_rate_branch, paralyzed_high_rate_branch)`.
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
    let y_max = (-1.0_f64).exp();
    if y > y_max + 1e-14 {
        return None;
    }
    if (y - y_max).abs() <= 1e-14 {
        let n_peak = 1.0 / dead_time_s;
        return Some((n_peak, n_peak));
    }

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

/// Applies an ideal dead-time model directly to sorted arrival timestamps.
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

/// Event-level causal matching report between injected physical events and extracted triggers.
///
/// A trigger at `t_trig` matches an unmatched injected event at `t_ev` if
/// `-lead_tolerance_s <= (t_trig - t_ev) <= match_window_s`. Matching is strictly 1-to-1
/// (greedy closest causal match), guaranteeing `0.0 <= detection_efficiency <= 1.0`.
#[derive(Debug, Clone)]
pub struct EventMatchingReport {
    pub injected_signal_events: usize,
    pub injected_background_events: usize,
    pub matched_signal_events: usize,
    pub missed_signal_events: usize,
    pub dark_count_triggers: usize,
    pub afterpulse_triggers: usize,
    pub false_noise_triggers: usize,
    /// True signal detection efficiency (`matched_signal_events / injected_signal_events`, always in `[0, 1]`).
    pub detection_efficiency: f64,
    /// Fraction of injected signal events lost (`1.0 - detection_efficiency`).
    pub event_loss_fraction: f64,
    /// False (noise-only unmatched) trigger rate [Hz].
    pub false_trigger_rate_hz: f64,
    pub match_window_s: f64,
}

pub fn match_events_to_triggers(
    true_events: &[PulseEvent],
    triggers: &[TriggerEvent],
    duration_s: f64,
    match_window_s: f64,
) -> EventMatchingReport {
    let win = match_window_s.max(1.0e-9);
    let lead_tol = (0.15 * win).min(1.0e-9);

    let injected_signal_events = true_events
        .iter()
        .filter(|e| e.kind == EventKind::Primary)
        .count();
    let injected_background_events = true_events.len() - injected_signal_events;

    let mut used_event = vec![false; true_events.len()];
    let mut matched_signal_events = 0usize;
    let mut dark_count_triggers = 0usize;
    let mut afterpulse_triggers = 0usize;
    let mut false_noise_triggers = 0usize;

    for trig in triggers {
        // Prefer matching a primary signal event within the causal window; otherwise background.
        let mut best_primary: Option<(usize, f64)> = None;
        let mut best_bg: Option<(usize, f64)> = None;

        for (idx, ev) in true_events.iter().enumerate() {
            if used_event[idx] {
                continue;
            }
            let dt = trig.timestamp_s - ev.arrival_time_s;
            if dt < -lead_tol {
                break; // true_events is sorted by arrival_time_s
            }
            if dt <= win {
                let dist = dt.abs();
                if ev.kind == EventKind::Primary {
                    if best_primary.map_or(true, |(_, d)| dist < d) {
                        best_primary = Some((idx, dist));
                    }
                } else if best_bg.map_or(true, |(_, d)| dist < d) {
                    best_bg = Some((idx, dist));
                }
            }
        }

        if let Some((idx, _)) = best_primary {
            used_event[idx] = true;
            matched_signal_events += 1;
        } else if let Some((idx, _)) = best_bg {
            used_event[idx] = true;
            match true_events[idx].kind {
                EventKind::DarkCount => dark_count_triggers += 1,
                EventKind::Afterpulse => afterpulse_triggers += 1,
                EventKind::Primary => unreachable!(),
            }
        } else {
            false_noise_triggers += 1;
        }
    }

    let missed_signal_events = injected_signal_events.saturating_sub(matched_signal_events);
    let detection_efficiency = if injected_signal_events > 0 {
        (matched_signal_events as f64) / (injected_signal_events as f64)
    } else {
        1.0
    };
    let event_loss_fraction = 1.0 - detection_efficiency;
    let false_trigger_rate_hz = if duration_s > 0.0 {
        (false_noise_triggers as f64) / duration_s
    } else {
        0.0
    };

    EventMatchingReport {
        injected_signal_events,
        injected_background_events,
        matched_signal_events,
        missed_signal_events,
        dark_count_triggers,
        afterpulse_triggers,
        false_noise_triggers,
        detection_efficiency,
        event_loss_fraction,
        false_trigger_rate_hz,
        match_window_s: win,
    }
}

#[derive(Debug, Clone)]
pub struct DeadTimeAnalysis {
    pub true_count: usize,
    pub measured_count: usize,
    pub true_rate_hz: f64,
    pub measured_rate_hz: f64,
    /// True matched signal detection efficiency (strictly bounded in `[0, 1]`).
    pub observed_efficiency: f64,
    /// Raw ratio `measured_count / true_count` (may exceed 1.0 if false/background triggers occur).
    pub raw_trigger_to_event_ratio: f64,
    /// Fraction of events arriving within `pileup_window_s` of the previous event (0..1).
    pub pileup_fraction: f64,
    pub predicted_non_paralyzable_rate_hz: f64,
    pub predicted_paralyzable_rate_hz: f64,
    pub non_paralyzable_corrected_rate_hz: Option<f64>,
    pub event_matching: EventMatchingReport,
}

/// Compares injected physical events against extracted triggers with event-level matching.
pub fn analyze_dead_time_and_pileup(
    true_events: &[PulseEvent],
    triggers: &[TriggerEvent],
    duration_s: f64,
    effective_dead_time_s: f64,
    pileup_window_s: f64,
) -> DeadTimeAnalysis {
    let match_window_s = pileup_window_s.clamp(10.0e-9, 100.0e-9);
    let event_matching = match_events_to_triggers(true_events, triggers, duration_s, match_window_s);

    let true_count = true_events.len();
    let measured_count = triggers.len();
    let true_rate_hz = if duration_s > 0.0 {
        (true_count as f64) / duration_s
    } else {
        0.0
    };
    let measured_rate_hz = if duration_s > 0.0 {
        (measured_count as f64) / duration_s
    } else {
        0.0
    };
    let raw_trigger_to_event_ratio = if true_count > 0 {
        (measured_count as f64) / (true_count as f64)
    } else {
        0.0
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
        observed_efficiency: event_matching.detection_efficiency,
        raw_trigger_to_event_ratio,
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
        event_matching,
    }
}
