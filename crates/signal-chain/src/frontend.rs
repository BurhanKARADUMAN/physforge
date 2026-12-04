use crate::detector::{bi_exponential_current, DetectorParams, PulseEvent};
use crate::rng::Rng;
use phys_core::constants::{E_CHARGE, K_B};
use phys_core::{Dimension, PhysicsError, Quantity};
use std::f64::consts::{PI, TAU};

/// Analog Ön-Uç (Transimpedans Yükselteç + 1. Derece Alçak Geçiren Şekillendirici).
#[derive(Debug, Clone, Copy)]
pub struct TiaParams {
    /// Geri besleme direnci R_f (Ohm) -> V_out = R_f * I_in
    pub feedback_resistance_ohm: f64,
    /// -3 dB analog bant genişliği (Hz)
    pub bandwidth_hz: f64,
    /// Devre sıcaklığı (Kelvin)
    pub temperature_k: f64,
    /// Yükselteç çıkış saturasyon (clipping) sınırı (Volt)
    pub v_rail_max_v: f64,
}

impl TiaParams {
    pub fn high_speed_1k() -> Self {
        Self {
            feedback_resistance_ohm: 1_000.0,
            bandwidth_hz: 150.0e6,
            temperature_k: 300.0,
            v_rail_max_v: 3.3,
        }
    }

    /// 1. derece alçak geçiren filtre için eşdeğer gürültü bant genişliği: ENBW = (π/2) * f_c
    pub fn enbw_hz(&self) -> f64 {
        0.5 * PI * self.bandwidth_hz
    }

    /// Johnson-Nyquist termal gürültü RMS gerilimi (phys-core boyut denetimli).
    pub fn thermal_noise_rms(&self) -> Result<Quantity, PhysicsError> {
        let t = Quantity::exact(self.temperature_k, Dimension::TEMPERATURE);
        let r = Quantity::exact(self.feedback_resistance_ohm, Dimension::RESISTANCE);
        let enbw = Quantity::exact(self.enbw_hz(), Dimension::FREQUENCY);
        let v_sq = (K_B * t * r * enbw).scale(4.0);
        v_sq.try_sqrt()
    }

    /// Karanlık akım kaynaklı shot noise RMS gerilimi: V_shot = R_f * sqrt(2 * e * I_dark * ENBW).
    pub fn shot_noise_rms(&self, dark_current_a: f64) -> Result<Quantity, PhysicsError> {
        let i_dark = Quantity::exact(dark_current_a.max(0.0), Dimension::CURRENT);
        let enbw = Quantity::exact(self.enbw_hz(), Dimension::FREQUENCY);
        let r = Quantity::exact(self.feedback_resistance_ohm, Dimension::RESISTANCE);
        let i_rms = (E_CHARGE * i_dark * enbw).scale(2.0).try_sqrt()?;
        Ok(r * i_rms)
    }

    /// Toplam (termal + shot) çıkış gürültü RMS gerilimi.
    pub fn total_noise_rms(&self, dark_current_a: f64) -> Result<Quantity, PhysicsError> {
        let v_th = self.thermal_noise_rms()?;
        let v_sh = self.shot_noise_rms(dark_current_a)?;
        let total = v_th.value().hypot(v_sh.value());
        Quantity::new(total, 0.0, Dimension::VOLTAGE)
    }
}

#[derive(Debug, Clone)]
pub struct AnalogWaveform {
    pub sample_rate_hz: f64,
    pub voltages_v: Vec<f64>,
    pub analytical_noise_rms_v: f64,
}

/// Dedektör olaylarını zaman ızgarasında analog gerilim dalga formuna çevirir.
pub fn simulate_analog_channel(
    events: &[PulseEvent],
    detector: &DetectorParams,
    tia: &TiaParams,
    sample_rate_hz: f64,
    duration_s: f64,
    rng: &mut Rng,
) -> Result<AnalogWaveform, PhysicsError> {
    let dt = 1.0 / sample_rate_hz;
    let n_samples = (duration_s * sample_rate_hz).ceil() as usize;
    let mut raw_voltage = vec![0.0_f64; n_samples];

    // 1. Olayların üst üste binmiş (pile-up dahil) akım darbelerini zaman ızgarasına işle
    let pulse_window_s = 12.0 * detector.tau_fall_s.max(detector.tau_rise_s);
    for ev in events {
        let i_start = (ev.arrival_time_s * sample_rate_hz).floor().max(0.0) as usize;
        let i_end = (((ev.arrival_time_s + pulse_window_s) * sample_rate_hz).ceil() as usize)
            .min(n_samples);

        for (idx, slot) in raw_voltage[i_start..i_end].iter_mut().enumerate() {
            let t = ((i_start + idx) as f64) * dt;
            let current = bi_exponential_current(
                t - ev.arrival_time_s,
                ev.total_charge_c,
                detector.tau_rise_s,
                detector.tau_fall_s,
            );
            *slot += current * tia.feedback_resistance_ohm;
        }
    }

    // 2. 1. derece alçak geçiren TIA filtresi + bant-sınırlı gürültü enjeksiyonu
    let tau_lp = 1.0 / (TAU * tia.bandwidth_hz);
    let alpha = dt / (tau_lp + dt);
    let target_noise_rms = tia.total_noise_rms(detector.dark_current_a)?.value();

    // Beyaz gürültü 1-kutuplu IIR'dan geçince varyansı α / (2 - α) katına iner;
    // çıkış RMS'i tam analitik Johnson-Nyquist + shot değerine oturması için ölçekliyoruz.
    let pre_filter_noise_sigma = target_noise_rms * ((2.0 - alpha) / alpha).sqrt();

    let mut filtered = vec![0.0_f64; n_samples];
    let mut y = 0.0_f64;
    for i in 0..n_samples {
        let noisy_in = raw_voltage[i] + rng.next_normal(0.0, pre_filter_noise_sigma);
        y += alpha * (noisy_in - y);
        filtered[i] = y.clamp(-tia.v_rail_max_v, tia.v_rail_max_v);
    }

    Ok(AnalogWaveform {
        sample_rate_hz,
        voltages_v: filtered,
        analytical_noise_rms_v: target_noise_rms,
    })
}