use crate::rng::Rng;
use phys_core::constants::E_CHARGE;

/// SiPM correlated secondary noise and finite-microcell saturation parameters.
///
/// # Model Approximations
/// - Microcell occupancy is tracked as a continuous recovered-cell fraction
///   `available_fraction ∈ [0, 1]` that depletes upon each event and recovers
///   exponentially with `pixel_recovery_tau_s` between events.
/// - Finite-cell saturation for `n_pe` incident photoelectrons uses the
///   expectation `N_avail * (1 - (1 - 1/N_cells)^n_pe)` bounded strictly by `N_avail`.
/// - Optical crosstalk branching probability is scaled by the instantaneous
///   unfired-cell fraction `remaining / N_cells`, preventing unphysical cascades
///   that exceed `num_microcells`.
#[derive(Debug, Clone, Copy)]
pub struct SipmEffects {
    /// Prompt optical crosstalk probability per fired cell (0.0 <= p < 0.95).
    pub crosstalk_prob: f64,
    /// Afterpulse probability per fired microcell (0.0 <= p < 0.95).
    pub afterpulse_prob: f64,
    /// Afterpulse trap release time constant τ_ap (seconds).
    pub afterpulse_tau_s: f64,
    /// Microcell recharge recovery time constant τ_rec (seconds).
    pub pixel_recovery_tau_s: f64,
    /// Thermal single-cell dark count rate - DCR (Hz).
    pub dark_count_rate_hz: f64,
    /// Total number of microcells (SPADs) in the SiPM array (e.g., 3600 for 3x3 mm, 50 µm pitch).
    pub num_microcells: usize,
}

impl SipmEffects {
    /// Typical 3x3 mm, 50 µm-pitch SiPM (~3600 microcells, 8% crosstalk, 2% afterpulse, 50 kHz DCR).
    pub fn typical_sipm() -> Self {
        Self {
            crosstalk_prob: 0.08,
            afterpulse_prob: 0.02,
            afterpulse_tau_s: 40.0e-9,
            pixel_recovery_tau_s: 20.0e-9,
            dark_count_rate_hz: 50_000.0,
            num_microcells: 3_600,
        }
    }

    /// Low-flux theoretical Excess Charge Factor (ECF) in the infinite-cell limit: `1 / (1 - p_xt)`.
    pub fn theoretical_excess_charge_factor(&self) -> f64 {
        let p = self.crosstalk_prob.clamp(0.0, 0.95);
        1.0 / (1.0 - p)
    }

    /// Expected fired microcells for `n_pe` simultaneous photoelectrons before crosstalk,
    /// accounting for finite-microcell saturation: `N_cells * (1 - exp(-n_pe / N_cells))`.
    pub fn expected_saturated_cells(&self, n_pe: f64) -> f64 {
        let n_cells = (self.num_microcells.max(1)) as f64;
        n_cells * (1.0 - (-n_pe.max(0.0) / n_cells).exp())
    }
}

/// Detector (PMT / SiPM) physical parameters.
#[derive(Debug, Clone, Copy)]
pub struct DetectorParams {
    /// Internal multiplication gain (e.g., PMT: 1e6, SiPM: 5e5).
    pub gain: f64,
    /// Mean primary photoelectrons per incident event (`μ_pe` for Poisson counting).
    pub mean_photoelectrons: f64,
    /// Single-photoelectron avalanche gain relative std dev (`σ_g / μ_g`) for Polya/Gamma gain model.
    pub gain_spread_sigma: f64,
    /// Current pulse rise time constant τ_r (seconds).
    pub tau_rise_s: f64,
    /// Current pulse decay time constant τ_d (seconds).
    pub tau_fall_s: f64,
    /// Transit time spread (TTS, 1-sigma seconds).
    pub transit_time_jitter_s: f64,
    /// Continuous dark current (Amperes) — shot noise source.
    pub dark_current_a: f64,
    /// SiPM correlated noise & saturation model (`None` for PMT).
    pub sipm_effects: Option<SipmEffects>,
}

impl DetectorParams {
    pub fn fast_pmt() -> Self {
        Self {
            gain: 1.0e6,
            mean_photoelectrons: 25.0,
            gain_spread_sigma: 0.30,
            tau_rise_s: 2.0e-9,
            tau_fall_s: 10.0e-9,
            transit_time_jitter_s: 0.3e-9,
            dark_current_a: 20.0e-9,
            sipm_effects: None,
        }
    }

    pub fn standard_sipm() -> Self {
        Self {
            gain: 5.0e5,
            mean_photoelectrons: 40.0,
            gain_spread_sigma: 0.08,
            tau_rise_s: 1.0e-9,
            tau_fall_s: 35.0e-9,
            transit_time_jitter_s: 0.15e-9,
            dark_current_a: 500.0e-9,
            sipm_effects: Some(SipmEffects::typical_sipm()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    Primary,
    DarkCount,
    Afterpulse,
}

#[derive(Debug, Clone, Copy)]
pub struct PulseEvent {
    pub event_id: u64,
    pub parent_id: Option<u64>,
    pub arrival_time_s: f64,
    pub total_charge_c: f64,
    pub primary_photoelectrons: u64,
    pub kind: EventKind,
}

/// Double-exponential current pulse I(t) [Amperes] normalized so that `∫_0^∞ I(t) dt = Q`.
///
/// Uses the exact critical-damping Gamma limit `(Q / τ^2) * t * exp(-t / τ)` whenever
/// `|τ_d - τ_r| / max(τ_r, τ_d) < 1e-6` to avoid catastrophic cancellation.
pub fn bi_exponential_current(
    t_since_event: f64,
    total_charge_c: f64,
    tau_r: f64,
    tau_d: f64,
) -> f64 {
    if t_since_event < 0.0 || tau_r <= 0.0 || tau_d <= 0.0 || !total_charge_c.is_finite() {
        return 0.0;
    }
    let tau_max = tau_r.max(tau_d);
    let diff = tau_d - tau_r;
    if (diff / tau_max).abs() < 1e-6 {
        let tau = 0.5 * (tau_r + tau_d);
        return (total_charge_c / (tau * tau)) * t_since_event * (-t_since_event / tau).exp();
    }
    (total_charge_c / diff) * ((-t_since_event / tau_d).exp() - (-t_since_event / tau_r).exp())
}

/// Samples avalanche-multiplied total charge (in units of mean 1-p.e. charge) for `n_pe`
/// photoelectrons using a Gamma/Polya single-p.e. gain distribution with mean 1 and relative
/// spread `gain_spread_sigma`.
///
/// For `n_pe` independent photoelectrons each with `G_i ~ Gamma(1/σ_g^2, σ_g^2)`,
/// their sum follows `Gamma(n_pe / σ_g^2, σ_g^2)`, preserving exact mean `n_pe` and
/// variance `n_pe * σ_g^2` (Excess Noise Factor `F = 1 + σ_g^2`).
pub fn sample_avalanche_charge_pe(rng: &mut Rng, n_pe: u64, gain_spread_sigma: f64) -> f64 {
    if n_pe == 0 {
        return 0.0;
    }
    let sigma_g = gain_spread_sigma.max(0.0);
    if sigma_g <= 1e-12 {
        return n_pe as f64;
    }
    let var_g = sigma_g * sigma_g;
    let shape = (n_pe as f64) / var_g;
    rng.next_gamma(shape, var_g)
}

#[derive(Debug, Clone, Copy)]
struct SipmState {
    available_cells: f64,
    last_time_s: f64,
}

impl SipmState {
    fn new(num_microcells: usize) -> Self {
        Self {
            available_cells: (num_microcells.max(1)) as f64,
            last_time_s: 0.0,
        }
    }

    fn recover_to(&mut self, t_s: f64, num_microcells: usize, tau_rec_s: f64) {
        let n_total = (num_microcells.max(1)) as f64;
        if t_s > self.last_time_s {
            let dt = t_s - self.last_time_s;
            if tau_rec_s > 0.0 {
                let frac_depleted = (n_total - self.available_cells).max(0.0);
                self.available_cells =
                    (n_total - frac_depleted * (-dt / tau_rec_s).exp()).clamp(0.0, n_total);
            } else {
                self.available_cells = n_total;
            }
            self.last_time_s = t_s;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn push_event_with_physics(
    out: &mut Vec<PulseEvent>,
    rng: &mut Rng,
    next_id: &mut u64,
    arrival_time_s: f64,
    duration_s: f64,
    n_primary_pe: u64,
    kind: EventKind,
    detector: &DetectorParams,
    sipm_state: &mut Option<SipmState>,
) {
    if arrival_time_s < 0.0 || arrival_time_s >= duration_s || n_primary_pe == 0 {
        return;
    }
    let q_1pe = detector.gain * E_CHARGE.value();
    let event_id = *next_id;
    *next_id += 1;

    match detector.sipm_effects {
        None => {
            let eff_pe = sample_avalanche_charge_pe(rng, n_primary_pe, detector.gain_spread_sigma);
            out.push(PulseEvent {
                event_id,
                parent_id: None,
                arrival_time_s,
                total_charge_c: eff_pe * q_1pe,
                primary_photoelectrons: n_primary_pe,
                kind,
            });
        }
        Some(sipm) => {
            let n_total = sipm.num_microcells.max(1);
            let state = sipm_state.get_or_insert_with(|| SipmState::new(n_total));
            state.recover_to(arrival_time_s, n_total, sipm.pixel_recovery_tau_s);

            let avail_int = state.available_cells.floor().max(0.0) as usize;
            if avail_int == 0 {
                return;
            }

            // Finite-microcell occupancy saturation: distinct available cells hit by n_primary_pe
            let n_total_f = n_total as f64;
            let p_miss_one = (1.0 - 1.0 / n_total_f).max(0.0);
            let p_hit = 1.0 - p_miss_one.powf(n_primary_pe as f64);
            let expected_hits = (avail_int as f64) * p_hit;
            let primary_cells = if n_primary_pe == 1 {
                if rng.next_f64() < (avail_int as f64 / n_total_f) {
                    1usize
                } else {
                    0usize
                }
            } else {
                (expected_hits.round() as usize).clamp(1, avail_int)
            };

            if primary_cells == 0 {
                return;
            }

            // Bounded optical crosstalk branching (cannot exceed remaining available microcells)
            let p_xt = sipm.crosstalk_prob.clamp(0.0, 0.95);
            let mut total_fired_cells = primary_cells;
            let mut frontier = primary_cells;
            let mut depth = 0usize;
            while p_xt > 0.0 && frontier > 0 && total_fired_cells < avail_int && depth < 32 {
                let remaining = avail_int - total_fired_cells;
                let p_eff = p_xt * (remaining as f64 / n_total_f);
                let mut next_frontier = 0usize;
                for _ in 0..frontier {
                    if total_fired_cells + next_frontier >= avail_int {
                        break;
                    }
                    if rng.next_f64() < p_eff {
                        next_frontier += 1;
                    }
                }
                total_fired_cells += next_frontier;
                frontier = next_frontier;
                depth += 1;
            }

            state.available_cells = (state.available_cells - (total_fired_cells as f64)).max(0.0);

            let charge_pe = sample_avalanche_charge_pe(
                rng,
                total_fired_cells as u64,
                detector.gain_spread_sigma,
            );
            out.push(PulseEvent {
                event_id,
                parent_id: None,
                arrival_time_s,
                total_charge_c: charge_pe * q_1pe,
                primary_photoelectrons: n_primary_pe,
                kind,
            });

            // Delayed afterpulses with partial microcell recharge
            let p_ap = sipm.afterpulse_prob.clamp(0.0, 0.95);
            if p_ap > 0.0 && sipm.afterpulse_tau_s > 0.0 {
                let ap_rate = 1.0 / sipm.afterpulse_tau_s;
                for _ in 0..total_fired_cells {
                    if rng.next_f64() < p_ap {
                        let dt_ap = rng.next_exponential(ap_rate);
                        let t_ap = arrival_time_s + dt_ap;
                        if t_ap < duration_s {
                            let recovery = if sipm.pixel_recovery_tau_s > 0.0 {
                                1.0 - (-dt_ap / sipm.pixel_recovery_tau_s).exp()
                            } else {
                                1.0
                            };
                            let ap_id = *next_id;
                            *next_id += 1;
                            let ap_gain =
                                sample_avalanche_charge_pe(rng, 1, detector.gain_spread_sigma);
                            out.push(PulseEvent {
                                event_id: ap_id,
                                parent_id: Some(event_id),
                                arrival_time_s: t_ap,
                                total_charge_c: recovery * ap_gain * q_1pe,
                                primary_photoelectrons: 0,
                                kind: EventKind::Afterpulse,
                            });
                        }
                    }
                }
            }
        }
    }
}

/// Generates a single-channel Poisson event list with physically separated Poisson
/// photoelectron counting, Polya/Gamma avalanche gain spread, and finite-microcell SiPM physics.
pub fn generate_poisson_events(
    rng: &mut Rng,
    rate_hz: f64,
    duration_s: f64,
    detector: &DetectorParams,
) -> Vec<PulseEvent> {
    let mut raw_triggers: Vec<(f64, u64, EventKind)> = Vec::new();

    if rate_hz > 0.0 {
        let mut t = rng.next_exponential(rate_hz);
        while t < duration_s {
            let jitter = rng.next_normal(0.0, detector.transit_time_jitter_s);
            let arrival = (t + jitter).max(0.0);
            let n_pe = rng.next_poisson(detector.mean_photoelectrons);
            if n_pe > 0 {
                raw_triggers.push((arrival, n_pe, EventKind::Primary));
            }
            t += rng.next_exponential(rate_hz);
        }
    }

    if let Some(sipm) = detector.sipm_effects {
        if sipm.dark_count_rate_hz > 0.0 {
            let mut t_dc = rng.next_exponential(sipm.dark_count_rate_hz);
            while t_dc < duration_s {
                raw_triggers.push((t_dc, 1, EventKind::DarkCount));
                t_dc += rng.next_exponential(sipm.dark_count_rate_hz);
            }
        }
    }

    // Process chronologically so SiPM microcell recovery state evolves causally.
    raw_triggers.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut events = Vec::with_capacity(raw_triggers.len());
    let mut next_id: u64 = 1;
    let mut sipm_state = detector
        .sipm_effects
        .map(|s| SipmState::new(s.num_microcells));

    for (arrival, n_pe, kind) in raw_triggers {
        push_event_with_physics(
            &mut events,
            rng,
            &mut next_id,
            arrival,
            duration_s,
            n_pe,
            kind,
            detector,
            &mut sipm_state,
        );
    }

    events.sort_by(|a, b| a.arrival_time_s.total_cmp(&b.arrival_time_s));
    events
}

/// Generates independent background singles plus correlated true coincidence pairs on two channels.
#[allow(clippy::too_many_arguments)]
pub fn generate_coincident_pair_events(
    rng: &mut Rng,
    true_pair_rate_hz: f64,
    bg_rate_ch1_hz: f64,
    bg_rate_ch2_hz: f64,
    flight_time_offset_s: f64,
    duration_s: f64,
    det1: &DetectorParams,
    det2: &DetectorParams,
) -> (Vec<PulseEvent>, Vec<PulseEvent>) {
    let mut raw1: Vec<(f64, u64, EventKind)> = Vec::new();
    let mut raw2: Vec<(f64, u64, EventKind)> = Vec::new();

    // Independent background singles
    if bg_rate_ch1_hz > 0.0 {
        let mut t = rng.next_exponential(bg_rate_ch1_hz);
        while t < duration_s {
            let arrival = (t + rng.next_normal(0.0, det1.transit_time_jitter_s)).max(0.0);
            let n_pe = rng.next_poisson(det1.mean_photoelectrons);
            if n_pe > 0 {
                raw1.push((arrival, n_pe, EventKind::Primary));
            }
            t += rng.next_exponential(bg_rate_ch1_hz);
        }
    }
    if bg_rate_ch2_hz > 0.0 {
        let mut t = rng.next_exponential(bg_rate_ch2_hz);
        while t < duration_s {
            let arrival = (t + rng.next_normal(0.0, det2.transit_time_jitter_s)).max(0.0);
            let n_pe = rng.next_poisson(det2.mean_photoelectrons);
            if n_pe > 0 {
                raw2.push((arrival, n_pe, EventKind::Primary));
            }
            t += rng.next_exponential(bg_rate_ch2_hz);
        }
    }

    // SiPM thermal dark counts
    if let Some(sipm) = det1.sipm_effects {
        if sipm.dark_count_rate_hz > 0.0 {
            let mut t_dc = rng.next_exponential(sipm.dark_count_rate_hz);
            while t_dc < duration_s {
                raw1.push((t_dc, 1, EventKind::DarkCount));
                t_dc += rng.next_exponential(sipm.dark_count_rate_hz);
            }
        }
    }
    if let Some(sipm) = det2.sipm_effects {
        if sipm.dark_count_rate_hz > 0.0 {
            let mut t_dc = rng.next_exponential(sipm.dark_count_rate_hz);
            while t_dc < duration_s {
                raw2.push((t_dc, 1, EventKind::DarkCount));
                t_dc += rng.next_exponential(sipm.dark_count_rate_hz);
            }
        }
    }

    // Correlated true pairs
    if true_pair_rate_hz > 0.0 {
        let mut t = rng.next_exponential(true_pair_rate_hz);
        while t < duration_s {
            let t1 = (t + rng.next_normal(0.0, det1.transit_time_jitter_s)).max(0.0);
            let t2 = (t + flight_time_offset_s + rng.next_normal(0.0, det2.transit_time_jitter_s))
                .max(0.0);
            let n_pe1 = rng.next_poisson(det1.mean_photoelectrons);
            let n_pe2 = rng.next_poisson(det2.mean_photoelectrons);
            if n_pe1 > 0 {
                raw1.push((t1, n_pe1, EventKind::Primary));
            }
            if n_pe2 > 0 {
                raw2.push((t2, n_pe2, EventKind::Primary));
            }
            t += rng.next_exponential(true_pair_rate_hz);
        }
    }

    raw1.sort_by(|a, b| a.0.total_cmp(&b.0));
    raw2.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut ch1 = Vec::with_capacity(raw1.len());
    let mut ch2 = Vec::with_capacity(raw2.len());
    let mut next_id1: u64 = 1;
    let mut next_id2: u64 = 1;
    let mut state1 = det1.sipm_effects.map(|s| SipmState::new(s.num_microcells));
    let mut state2 = det2.sipm_effects.map(|s| SipmState::new(s.num_microcells));

    for (t, n_pe, kind) in raw1 {
        push_event_with_physics(
            &mut ch1,
            rng,
            &mut next_id1,
            t,
            duration_s,
            n_pe,
            kind,
            det1,
            &mut state1,
        );
    }
    for (t, n_pe, kind) in raw2 {
        push_event_with_physics(
            &mut ch2,
            rng,
            &mut next_id2,
            t,
            duration_s,
            n_pe,
            kind,
            det2,
            &mut state2,
        );
    }

    ch1.sort_by(|a, b| a.arrival_time_s.total_cmp(&b.arrival_time_s));
    ch2.sort_by(|a, b| a.arrival_time_s.total_cmp(&b.arrival_time_s));
    (ch1, ch2)
}
