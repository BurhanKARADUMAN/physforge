use crate::detector::{bi_exponential_current, DetectorParams, PulseEvent};
use crate::rng::Rng;
use phys_core::constants::{E_CHARGE, K_B};
use phys_core::{Dimension, PhysicsError, Quantity};
use std::f64::consts::{PI, TAU};

/// Simplified first-order Transimpedance Amplifier (TIA) analog frontend model.
///
/// # Physical Model & Noise Convention
/// - Single-sided output voltage noise PSD:
///   `S_v(f) = 4 * k_B * T * R_f + 2 * e * I_dark * R_f^2` [V^2 / Hz]
/// - Continuous-time 1-pole low-pass equivalent noise bandwidth:
///   `ENBW_cont = (π / 2) * f_c`
/// - Discrete-time 1-pole IIR `y[n] = (1 - α) y[n-1] + α x[n]` with `α = dt / (τ + dt)`:
///   For white input noise sampled at `f_s` with Nyquist bandwidth `f_s / 2` and variance
///   `σ_in^2 = S_v * (f_s / 2)`, the exact discrete-time output variance is:
///   `σ_out^2 = σ_in^2 * α / (2 - α) = S_v * ENBW_disc`, where
///   `ENBW_disc = (f_s / 2) * α / (2 - α)`.
/// - Note: This is a clearly identified first-order RC/TIA approximation, not a full
///   SPICE op-amp macromodel (higher-order feedback capacitance peaking and 1/f flicker
///   noise are not modelled).
#[derive(Debug, Clone, Copy)]
pub struct TiaParams {
    /// Feedback resistance R_f (Ohms) -> V_out = R_f * I_in.
    pub feedback_resistance_ohm: f64,
    /// -3 dB analog low-pass bandwidth f_c (Hz).
    pub bandwidth_hz: f64,
    /// Circuit temperature (Kelvin).
    pub temperature_k: f64,
    /// Symmetric output saturation rail (Volts).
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

    /// Continuous-time 1-pole Equivalent Noise Bandwidth: `ENBW = (π / 2) * f_c`.
    pub fn enbw_hz(&self) -> f64 {
        0.5 * PI * self.bandwidth_hz
    }

    /// Exact discrete-time ENBW of the implemented 1-pole IIR filter at `sample_rate_hz`.
    pub fn discrete_enbw_hz(&self, sample_rate_hz: f64) -> f64 {
        if sample_rate_hz <= 0.0 || self.bandwidth_hz <= 0.0 {
            return 0.0;
        }
        let dt = 1.0 / sample_rate_hz;
        let tau_lp = 1.0 / (TAU * self.bandwidth_hz);
        let alpha = dt / (tau_lp + dt);
        0.5 * sample_rate_hz * (alpha / (2.0 - alpha))
    }

    /// Single-sided output voltage noise PSD `S_v` [V^2 / Hz] (Johnson-Nyquist + dark shot noise).
    pub fn output_noise_psd_v2_per_hz(&self, dark_current_a: f64) -> f64 {
        let thermal =
            4.0 * K_B.value() * self.temperature_k.max(0.0) * self.feedback_resistance_ohm.max(0.0);
        let shot = 2.0
            * E_CHARGE.value()
            * dark_current_a.max(0.0)
            * self.feedback_resistance_ohm.max(0.0).powi(2);
        thermal + shot
    }

    /// Johnson-Nyquist thermal noise RMS voltage (dimension-checked via `phys-core`).
    pub fn thermal_noise_rms(&self) -> Result<Quantity, PhysicsError> {
        let t = Quantity::try_exact(self.temperature_k, Dimension::TEMPERATURE)?;
        let r = Quantity::try_exact(self.feedback_resistance_ohm, Dimension::RESISTANCE)?;
        let enbw = Quantity::try_exact(self.enbw_hz(), Dimension::FREQUENCY)?;
        let v_sq = (K_B * t * r * enbw).try_scale(4.0)?;
        v_sq.try_sqrt()
    }

    /// Dark-current shot noise RMS voltage: `V_shot = R_f * sqrt(2 * e * I_dark * ENBW)`.
    pub fn shot_noise_rms(&self, dark_current_a: f64) -> Result<Quantity, PhysicsError> {
        let i_dark = Quantity::try_exact(dark_current_a.max(0.0), Dimension::CURRENT)?;
        let enbw = Quantity::try_exact(self.enbw_hz(), Dimension::FREQUENCY)?;
        let r = Quantity::try_exact(self.feedback_resistance_ohm, Dimension::RESISTANCE)?;
        let i_rms = (E_CHARGE * i_dark * enbw).try_scale(2.0)?.try_sqrt()?;
        r.try_mul(i_rms)
    }

    /// Total continuous-time (thermal + shot) output noise RMS voltage.
    pub fn total_noise_rms(&self, dark_current_a: f64) -> Result<Quantity, PhysicsError> {
        let v_th = self.thermal_noise_rms()?;
        let v_sh = self.shot_noise_rms(dark_current_a)?;
        let total = v_th.value().hypot(v_sh.value());
        Quantity::new(total, 0.0, Dimension::VOLTAGE)
    }

    /// Analytical discrete-time output noise RMS voltage matching the implemented IIR filter.
    pub fn discrete_total_noise_rms_v(&self, dark_current_a: f64, sample_rate_hz: f64) -> f64 {
        let psd = self.output_noise_psd_v2_per_hz(dark_current_a);
        (psd * self.discrete_enbw_hz(sample_rate_hz))
            .max(0.0)
            .sqrt()
    }
}

#[derive(Debug, Clone)]
pub struct AnalogWaveform {
    pub sample_rate_hz: f64,
    pub voltages_v: Vec<f64>,
    /// Continuous-time analytical RMS noise (`sqrt(S_v * ENBW_cont)`).
    pub analytical_noise_rms_v: f64,
    /// Exact discrete-time analytical RMS noise (`sqrt(S_v * ENBW_disc)`).
    pub discrete_noise_rms_v: f64,
}

/// Converts detector pulse events into a band-limited, noisy analog voltage waveform.
pub fn simulate_analog_channel(
    events: &[PulseEvent],
    detector: &DetectorParams,
    tia: &TiaParams,
    sample_rate_hz: f64,
    duration_s: f64,
    rng: &mut Rng,
) -> Result<AnalogWaveform, PhysicsError> {
    if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
        return Err(PhysicsError::InvalidDomain {
            operation: "simulate_analog_channel:sample_rate_hz",
            value: sample_rate_hz,
        });
    }
    if !duration_s.is_finite() || duration_s <= 0.0 {
        return Err(PhysicsError::InvalidDomain {
            operation: "simulate_analog_channel:duration_s",
            value: duration_s,
        });
    }

    let dt = 1.0 / sample_rate_hz;
    let n_samples = (duration_s * sample_rate_hz).ceil() as usize;
    let mut raw_voltage = vec![0.0_f64; n_samples];

    // 1. Superpose detector current pulses (including pile-up) onto the time grid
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

    // 2. First-order low-pass TIA filter with noise derived directly from PSD S_v * (f_s / 2)
    let tau_lp = 1.0 / (TAU * tia.bandwidth_hz);
    let alpha = dt / (tau_lp + dt);
    let analytical_noise_rms_v = tia.total_noise_rms(detector.dark_current_a)?.value();
    let discrete_noise_rms_v =
        tia.discrete_total_noise_rms_v(detector.dark_current_a, sample_rate_hz);

    // White noise sample std dev over Nyquist bandwidth [0, f_s / 2]: sqrt(S_v * f_s / 2)
    let psd = tia.output_noise_psd_v2_per_hz(detector.dark_current_a);
    let white_input_sigma_v = (psd * 0.5 * sample_rate_hz).max(0.0).sqrt();

    let mut filtered = vec![0.0_f64; n_samples];
    let mut y = 0.0_f64;
    for i in 0..n_samples {
        let noisy_in = raw_voltage[i] + rng.next_normal(0.0, white_input_sigma_v);
        y += alpha * (noisy_in - y);
        filtered[i] = y.clamp(-tia.v_rail_max_v, tia.v_rail_max_v);
    }

    Ok(AnalogWaveform {
        sample_rate_hz,
        voltages_v: filtered,
        analytical_noise_rms_v,
        discrete_noise_rms_v,
    })
}
