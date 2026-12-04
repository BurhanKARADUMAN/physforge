use std::f64::consts::TAU;

/// Deterministic, zero-dependency SplitMix64 PRNG (WASM-safe).
#[derive(Debug, Clone)]
pub struct Rng {
    state: u64,
    spare_normal: Option<f64>,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self {
            state: seed.wrapping_add(0x9E37_79B9_7F4A_7C15),
            spare_normal: None,
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform random number in the open interval (0, 1).
    pub fn next_f64(&mut self) -> f64 {
        let mantissa = (self.next_u64() >> 11) as f64;
        (mantissa + 0.5) / ((1u64 << 53) as f64)
    }

    /// Standard normal N(0, 1) via Box-Muller transform.
    pub fn next_standard_normal(&mut self) -> f64 {
        if let Some(spare) = self.spare_normal.take() {
            return spare;
        }
        let u1 = self.next_f64();
        let u2 = self.next_f64();
        let r = (-2.0 * u1.ln()).sqrt();
        let theta = TAU * u2;
        self.spare_normal = Some(r * theta.sin());
        r * theta.cos()
    }

    pub fn next_normal(&mut self, mean: f64, std_dev: f64) -> f64 {
        mean + std_dev * self.next_standard_normal()
    }

    /// Exponential inter-arrival time (seconds) for a Poisson process with rate `rate_hz`.
    pub fn next_exponential(&mut self, rate_hz: f64) -> f64 {
        if rate_hz <= 0.0 {
            return f64::INFINITY;
        }
        -self.next_f64().ln() / rate_hz
    }

    /// Poisson(lambda) integer count sampler.
    /// Exact Knuth algorithm for lambda < 30; continuity-corrected normal for larger lambda.
    pub fn next_poisson(&mut self, lambda: f64) -> u64 {
        if lambda <= 0.0 || !lambda.is_finite() {
            return 0;
        }
        if lambda < 30.0 {
            let threshold = (-lambda).exp();
            let mut k: u64 = 0;
            let mut p = 1.0_f64;
            loop {
                k += 1;
                p *= self.next_f64();
                if p <= threshold {
                    return k - 1;
                }
            }
        } else {
            (lambda + lambda.sqrt() * self.next_standard_normal())
                .round()
                .max(0.0) as u64
        }
    }

    /// Gamma(shape, scale) sampler using Marsaglia & Tsang (2000).
    /// Mean = shape * scale, Variance = shape * scale^2.
    pub fn next_gamma(&mut self, shape: f64, scale: f64) -> f64 {
        if shape <= 0.0 || scale <= 0.0 || !shape.is_finite() || !scale.is_finite() {
            return 0.0;
        }
        if shape < 1.0 {
            let u = self.next_f64();
            return self.next_gamma(shape + 1.0, scale) * u.powf(1.0 / shape);
        }
        let d = shape - 1.0 / 3.0;
        let c = 1.0 / (9.0 * d).sqrt();
        loop {
            let x = self.next_standard_normal();
            let v_root = 1.0 + c * x;
            if v_root <= 0.0 {
                continue;
            }
            let v = v_root * v_root * v_root;
            let u = self.next_f64();
            let x2 = x * x;
            if u < 1.0 - 0.0331 * x2 * x2 {
                return d * v * scale;
            }
            if u.ln() < 0.5 * x2 + d * (1.0 - v + v.ln()) {
                return d * v * scale;
            }
        }
    }
}
