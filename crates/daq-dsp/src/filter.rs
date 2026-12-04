use std::f64::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterKind {
    None,
    LowPass,
    HighPass,
    BandPass,
    Notch,
}

impl FilterKind {
    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "lowpass" | "lp" => Self::LowPass,
            "highpass" | "hp" => Self::HighPass,
            "bandpass" | "bp" => Self::BandPass,
            "notch" => Self::Notch,
            _ => Self::None,
        }
    }
}

/// 2. derece kararlı Direct Form II Transposed Biquad IIR filtre.
#[derive(Debug, Clone, Copy)]
pub struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    pub fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn design(kind: FilterKind, sample_rate_hz: f64, cutoff_hz: f64, q: f64) -> Self {
        if kind == FilterKind::None || sample_rate_hz <= 0.0 {
            return Self::identity();
        }
        let fc = cutoff_hz.clamp(sample_rate_hz * 1e-4, sample_rate_hz * 0.48);
        let q_safe = q.clamp(0.1, 60.0);
        let w0 = TAU * fc / sample_rate_hz;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q_safe);

        let (b0, b1, b2, a0, a1, a2) = match kind {
            FilterKind::None => return Self::identity(),
            FilterKind::LowPass => (
                0.5 * (1.0 - cos_w0),
                1.0 - cos_w0,
                0.5 * (1.0 - cos_w0),
                1.0 + alpha,
                -2.0 * cos_w0,
                1.0 - alpha,
            ),
            FilterKind::HighPass => (
                0.5 * (1.0 + cos_w0),
                -(1.0 + cos_w0),
                0.5 * (1.0 + cos_w0),
                1.0 + alpha,
                -2.0 * cos_w0,
                1.0 - alpha,
            ),
            FilterKind::BandPass => (
                alpha,
                0.0,
                -alpha,
                1.0 + alpha,
                -2.0 * cos_w0,
                1.0 - alpha,
            ),
            FilterKind::Notch => (
                1.0,
                -2.0 * cos_w0,
                1.0,
                1.0 + alpha,
                -2.0 * cos_w0,
                1.0 - alpha,
            ),
        };

        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn process_sample(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }

    pub fn process_slice(&mut self, input: &[f64]) -> Vec<f64> {
        let mut out = Vec::with_capacity(input.len());
        for &x in input {
            out.push(self.process_sample(x));
        }
        out
    }
}

/// Filtre zincirini ardışık uygular (ör. 50 Hz Notch -> Alçak Geçiren).
pub fn apply_filter_chain(samples: &[f64], stages: &[Biquad]) -> Vec<f64> {
    let mut current = samples.to_vec();
    for stage in stages {
        let mut f = *stage;
        current = f.process_slice(&current);
    }
    current
}