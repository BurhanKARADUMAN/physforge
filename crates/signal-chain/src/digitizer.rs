#[derive(Debug, Clone, Copy)]
pub struct AdcParams {
    pub bits: u8,
    pub v_min: f64,
    pub v_max: f64,
}

impl AdcParams {
    /// STM32 tarzı 12-bit, 0 - 3.3V ADC.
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

    pub fn quantize_sample(&self, v: f64) -> (u32, f64) {
        let max_code = (1u64 << self.bits) - 1;
        let clamped = v.clamp(self.v_min, self.v_max);
        let norm = (clamped - self.v_min) / (self.v_max - self.v_min);
        let code = (norm * max_code as f64).round() as u64;
        let quantized_v = self.v_min + (code as f64) * self.lsb_volts();
        (code as u32, quantized_v)
    }
}

pub fn quantize_waveform(voltages_v: &[f64], adc: &AdcParams) -> (Vec<u32>, Vec<f64>) {
    let mut codes = Vec::with_capacity(voltages_v.len());
    let mut q_volts = Vec::with_capacity(voltages_v.len());
    for &v in voltages_v {
        let (c, qv) = adc.quantize_sample(v);
        codes.push(c);
        q_volts.push(qv);
    }
    (codes, q_volts)
}

#[derive(Debug, Clone, Copy)]
pub struct DiscriminatorParams {
    /// Tetikleme eşiği (Volt)
    pub threshold_v: f64,
    /// Yeniden tetiklenme için düşmesi gereken alt eşik / histerezis (Volt)
    pub rearm_threshold_v: f64,
    /// Tetikleme sonrası minimum ölü zaman (saniye)
    pub dead_time_s: f64,
}

/// Sabit Kesir Diskriminatörü (Constant Fraction Discriminator - CFD) parametreleri.
/// Bipolar sinyal: S(t) = V(t - delay_s) - fraction * V(t)
#[derive(Debug, Clone, Copy)]
pub struct CfdParams {
    /// Zayıflatma kesri f ∈ (0, 1) (tipik 0.2 - 0.5)
    pub fraction: f64,
    /// Gecikme süresi t_d (saniye; tipik olarak darbenin 10%-90% yükselme süresine yakın)
    pub delay_s: f64,
    /// Gürültü tetiklemelerini engellemek için arming eşiği (Volt)
    pub arm_threshold_v: f64,
    /// Histerezis yeniden kurulma eşiği (Volt)
    pub rearm_threshold_v: f64,
    /// Tetikleme sonrası minimum ölü zaman (saniye)
    pub dead_time_s: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct TriggerEvent {
    pub timestamp_s: f64,
    pub peak_v: f64,
}

/// Yükselen kenar (leading-edge) diskriminatör + alt-örnek doğrusal interpolasyonlu zaman damgası.
pub fn extract_triggers(
    voltages_v: &[f64],
    sample_rate_hz: f64,
    params: &DiscriminatorParams,
) -> Vec<TriggerEvent> {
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

            let peak_end = (i + (params.dead_time_s * sample_rate_hz).ceil() as usize)
                .min(voltages_v.len());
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

/// Kesirli örnek (fractional-sample) interpolasyonla bipolar CFD dalga formu üretir:
/// S(t) = V(t - delay_s) - fraction * V(t)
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

/// Dijital Constant Fraction Discriminator (CFD):
/// Genlik değişiminden bağımsız (time-walk'sız) sıfır-geçiş zaman damgası çıkarır.
pub fn extract_cfd_triggers(
    voltages_v: &[f64],
    sample_rate_hz: f64,
    params: &CfdParams,
) -> Vec<TriggerEvent> {
    if voltages_v.len() < 2 {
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
            let frac = if denom > 0.0 { -cfd[i - 1] / denom } else { 0.0 };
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
    pub expected_accidental_count: f64,
    pub delta_t_s: Vec<f64>,
}

/// İki kanalın sıralı zaman damgaları arasında |t2 - t1| <= window_s eşzamanlılıklarını sayar.
/// Teorik tesadüfi eşzamanlılık beklentisi: N_acc = 2 * τ_w * R1 * R2 * T
pub fn analyze_coincidences(
    ch1_timestamps_s: &[f64],
    ch2_timestamps_s: &[f64],
    window_s: f64,
    duration_s: f64,
) -> CoincidenceReport {
    let mut j_start = 0usize;
    let mut delta_t_s = Vec::new();

    for &t1 in ch1_timestamps_s {
        while j_start < ch2_timestamps_s.len() && ch2_timestamps_s[j_start] < t1 - window_s {
            j_start += 1;
        }
        let mut j = j_start;
        while j < ch2_timestamps_s.len() && ch2_timestamps_s[j] <= t1 + window_s {
            delta_t_s.push(ch2_timestamps_s[j] - t1);
            j += 1;
        }
    }

    let r1 = (ch1_timestamps_s.len() as f64) / duration_s;
    let r2 = (ch2_timestamps_s.len() as f64) / duration_s;
    let expected_accidental_count = 2.0 * window_s * r1 * r2 * duration_s;

    CoincidenceReport {
        ch1_count: ch1_timestamps_s.len(),
        ch2_count: ch2_timestamps_s.len(),
        coincidence_count: delta_t_s.len(),
        expected_accidental_count,
        delta_t_s,
    }
}