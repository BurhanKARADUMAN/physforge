use crate::rng::Rng;
use phys_core::constants::E_CHARGE;

/// SiPM'e özgü korelasyonlu ikincil gürültü parametreleri.
#[derive(Debug, Clone, Copy)]
pub struct SipmEffects {
    /// Optik crosstalk olasılığı (0.0 <= p < 0.95). Geometrik kaskad -> ECF = 1 / (1 - p).
    pub crosstalk_prob: f64,
    /// Ateşlenen her mikrohücre başına afterpulse olasılığı (0.0 <= p < 0.95).
    pub afterpulse_prob: f64,
    /// Afterpulse tuzak salım zaman sabiti τ_ap (saniye).
    pub afterpulse_tau_s: f64,
    /// Mikrohücre şarj toparlanma zaman sabiti τ_rec (saniye).
    pub pixel_recovery_tau_s: f64,
    /// Termal tek-hücre karanlık sayım hızı - DCR (Hz).
    pub dark_count_rate_hz: f64,
}

impl SipmEffects {
    /// Tipik 3x3 mm SiPM (oda sıcaklığında ~%8 crosstalk, ~%2 afterpulse, 50 kHz DCR).
    pub fn typical_sipm() -> Self {
        Self {
            crosstalk_prob: 0.08,
            afterpulse_prob: 0.02,
            afterpulse_tau_s: 40.0e-9,
            pixel_recovery_tau_s: 20.0e-9,
            dark_count_rate_hz: 50_000.0,
        }
    }

    /// Optik crosstalk kaynaklı teorik fazla yük çarpanı (Excess Charge Factor).
    pub fn theoretical_excess_charge_factor(&self) -> f64 {
        let p = self.crosstalk_prob.clamp(0.0, 0.95);
        1.0 / (1.0 - p)
    }
}

/// Dedektör (PMT / SiPM) fiziksel parametreleri.
#[derive(Debug, Clone, Copy)]
pub struct DetectorParams {
    /// İç kazanç (ör. PMT: 1e6, SiPM: 5e5)
    pub gain: f64,
    /// Ortalama birincil fotoelektron sayısı / olay
    pub mean_photoelectrons: f64,
    /// Fotoelektron dağılımı bağıl genişliği (enerji çözünürlüğü yaklaşımı)
    pub gain_spread_sigma: f64,
    /// Darbe yükselme zaman sabiti τ_r (saniye)
    pub tau_rise_s: f64,
    /// Darbe sönümleme zaman sabiti τ_d (saniye)
    pub tau_fall_s: f64,
    /// Dedektör transit zaman sapması (TTS, 1-sigma saniye)
    pub transit_time_jitter_s: f64,
    /// Sürekli karanlık akım (Amper) - shot noise kaynağı
    pub dark_current_a: f64,
    /// SiPM crosstalk / afterpulsing / DCR modeli (PMT için None)
    pub sipm_effects: Option<SipmEffects>,
}

impl DetectorParams {
    /// Hızlı sintilatör + PMT (ör. plastik sintilatör, ~2 ns rise / 10 ns fall).
    pub fn fast_pmt() -> Self {
        Self {
            gain: 1.0e6,
            mean_photoelectrons: 25.0,
            gain_spread_sigma: 0.15,
            tau_rise_s: 2.0e-9,
            tau_fall_s: 10.0e-9,
            transit_time_jitter_s: 0.3e-9,
            dark_current_a: 20.0e-9,
            sipm_effects: None,
        }
    }

    /// Tipik SiPM (ör. 3x3 mm sensör, ~1 ns rise / 35 ns fall + crosstalk/afterpulse).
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
    pub arrival_time_s: f64,
    pub total_charge_c: f64,
    pub kind: EventKind,
}

/// İntegrali tam olarak `total_charge_c` değerine eşit çift-üstel akım darbesi I(t) [Amper].
pub fn bi_exponential_current(
    t_since_event: f64,
    total_charge_c: f64,
    tau_r: f64,
    tau_d: f64,
) -> f64 {
    if t_since_event < 0.0 || tau_r <= 0.0 || tau_d <= 0.0 {
        return 0.0;
    }
    let diff = tau_d - tau_r;
    if diff.abs() < 1e-15 {
        let tau = 0.5 * (tau_r + tau_d);
        return (total_charge_c / (tau * tau)) * t_since_event * (-t_since_event / tau).exp();
    }
    (total_charge_c / diff) * ((-t_since_event / tau_d).exp() - (-t_since_event / tau_r).exp())
}

/// Birincil veya karanlık olay için SiPM crosstalk kaskadını ve gecikmeli afterpulse'ları ekler.
fn push_event_with_physics(
    out: &mut Vec<PulseEvent>,
    rng: &mut Rng,
    arrival_time_s: f64,
    duration_s: f64,
    primary_pe: f64,
    kind: EventKind,
    detector: &DetectorParams,
) {
    if arrival_time_s < 0.0 || arrival_time_s >= duration_s {
        return;
    }
    let q_1pe = detector.gain * E_CHARGE.value();

    match detector.sipm_effects {
        None => {
            out.push(PulseEvent {
                arrival_time_s,
                total_charge_c: primary_pe * q_1pe,
                kind,
            });
        }
        Some(sipm) => {
            let n_primary_cells = primary_pe.round().max(1.0) as usize;
            let p_xt = sipm.crosstalk_prob.clamp(0.0, 0.95);
            let p_ap = sipm.afterpulse_prob.clamp(0.0, 0.95);
            let mut total_fired_cells = 0usize;

            for _ in 0..n_primary_cells {
                let mut cascade = 1usize;
                while p_xt > 0.0 && rng.next_f64() < p_xt && cascade < 64 {
                    cascade += 1;
                }
                total_fired_cells += cascade;
            }

            out.push(PulseEvent {
                arrival_time_s,
                total_charge_c: (total_fired_cells as f64) * q_1pe,
                kind,
            });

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
                            out.push(PulseEvent {
                                arrival_time_s: t_ap,
                                total_charge_c: recovery * q_1pe,
                                kind: EventKind::Afterpulse,
                            });
                        }
                    }
                }
            }
        }
    }
}

/// Poisson hızıyla tek kanal olay listesi üretir (SiPM aktifse DCR, crosstalk ve afterpulse dahil).
pub fn generate_poisson_events(
    rng: &mut Rng,
    rate_hz: f64,
    duration_s: f64,
    detector: &DetectorParams,
) -> Vec<PulseEvent> {
    let mut events = Vec::new();

    if rate_hz > 0.0 {
        let mut t = rng.next_exponential(rate_hz);
        while t < duration_s {
            let jitter = rng.next_normal(0.0, detector.transit_time_jitter_s);
            let arrival = (t + jitter).max(0.0);
            let pe_factor = rng.next_normal(1.0, detector.gain_spread_sigma).max(0.1);
            let pe = detector.mean_photoelectrons * pe_factor;
            push_event_with_physics(
                &mut events,
                rng,
                arrival,
                duration_s,
                pe,
                EventKind::Primary,
                detector,
            );
            t += rng.next_exponential(rate_hz);
        }
    }

    if let Some(sipm) = detector.sipm_effects {
        if sipm.dark_count_rate_hz > 0.0 {
            let mut t_dc = rng.next_exponential(sipm.dark_count_rate_hz);
            while t_dc < duration_s {
                push_event_with_physics(
                    &mut events,
                    rng,
                    t_dc,
                    duration_s,
                    1.0,
                    EventKind::DarkCount,
                    detector,
                );
                t_dc += rng.next_exponential(sipm.dark_count_rate_hz);
            }
        }
    }

    events.sort_by(|a, b| a.arrival_time_s.total_cmp(&b.arrival_time_s));
    events
}

/// İki kanalda hem bağımsız arka plan (singles) hem de gerçek korelasyonlu eşzamanlı çiftler üretir.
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
    let mut ch1 = generate_poisson_events(rng, bg_rate_ch1_hz, duration_s, det1);
    let mut ch2 = generate_poisson_events(rng, bg_rate_ch2_hz, duration_s, det2);

    if true_pair_rate_hz > 0.0 {
        let mut t = rng.next_exponential(true_pair_rate_hz);
        while t < duration_s {
            let t1 = (t + rng.next_normal(0.0, det1.transit_time_jitter_s)).max(0.0);
            let t2 =
                (t + flight_time_offset_s + rng.next_normal(0.0, det2.transit_time_jitter_s))
                    .max(0.0);

            let pe1 = det1.mean_photoelectrons
                * rng.next_normal(1.0, det1.gain_spread_sigma).max(0.1);
            let pe2 = det2.mean_photoelectrons
                * rng.next_normal(1.0, det2.gain_spread_sigma).max(0.1);

            push_event_with_physics(&mut ch1, rng, t1, duration_s, pe1, EventKind::Primary, det1);
            push_event_with_physics(&mut ch2, rng, t2, duration_s, pe2, EventKind::Primary, det2);

            t += rng.next_exponential(true_pair_rate_hz);
        }
    }

    ch1.sort_by(|a, b| a.arrival_time_s.total_cmp(&b.arrival_time_s));
    ch2.sort_by(|a, b| a.arrival_time_s.total_cmp(&b.arrival_time_s));
    (ch1, ch2)
}