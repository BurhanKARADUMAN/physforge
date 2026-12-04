use std::f64::consts::TAU;

/// Deterministic SplitMix64 + Box-Muller + Gamma/Poisson PRNG (zero external deps, WASM-safe).
#[derive(Debug, Clone)]
pub struct Rng {
    state: u64,
    spare: Option<f64>,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self {
            state: seed.wrapping_add(0x9E37_79B9_7F4A_7C15),
            spare: None,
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

    pub fn next_standard_normal(&mut self) -> f64 {
        if let Some(s) = self.spare.take() {
            return s;
        }
        let u1 = self.next_f64();
        let u2 = self.next_f64();
        let r = (-2.0 * u1.ln()).sqrt();
        let theta = TAU * u2;
        self.spare = Some(r * theta.sin());
        r * theta.cos()
    }
}

/// Standard normal CDF Φ(x) via Abramowitz & Stegun 7.1.26 erf approximation (max error < 1.5e-7).
pub fn standard_normal_cdf(x: f64) -> f64 {
    let z = x / std::f64::consts::SQRT_2;
    let sign = if z < 0.0 { -1.0 } else { 1.0 };
    let az = z.abs();
    let t = 1.0 / (1.0 + 0.327_591_1 * az);
    let poly = t
        * (0.254_829_592
            + t * (-0.284_496_736
                + t * (1.421_413_741 + t * (-1.453_152_027 + t * 1.061_405_429))));
    let erf_val = sign * (1.0 - poly * (-az * az).exp());
    (0.5 * (1.0 + erf_val)).clamp(1e-15, 1.0 - 1e-15)
}

/// Exact inverse Poisson CDF for quantile u ∈ (0, 1) when lambda <= 60;
/// Wilson-Hilferty / normal continuity approximation for larger lambda.
pub fn poisson_inverse_cdf(lambda: f64, u: f64, z_normal: f64) -> f64 {
    if lambda <= 0.0 {
        return 0.0;
    }
    if lambda > 60.0 {
        return (lambda + lambda.sqrt() * z_normal).round().max(0.0);
    }
    let u_clamped = u.clamp(1e-15, 1.0 - 1e-15);
    let mut p = (-lambda).exp();
    let mut cdf = p;
    let mut k: u64 = 0;
    let max_k = (lambda + 12.0 * lambda.sqrt() + 20.0) as u64;
    while cdf < u_clamped && k < max_k {
        k += 1;
        p *= lambda / (k as f64);
        cdf += p;
    }
    k as f64
}
