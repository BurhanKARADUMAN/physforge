use std::f64::consts::TAU;

/// Deterministik, sıfır bağımlılıklı SplitMix64 tabanlı PRNG (WASM uyumlu).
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

    /// (0, 1) açık aralığında düzgün dağılımlı rastgele sayı.
    pub fn next_f64(&mut self) -> f64 {
        let mantissa = (self.next_u64() >> 11) as f64;
        (mantissa + 0.5) / ((1u64 << 53) as f64)
    }

    /// Standart normal dağılım N(0, 1) - Box-Muller dönüşümü.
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

    /// Hızı rate_hz olan Poisson süreci için olaylar arası bekleme süresi (saniye).
    pub fn next_exponential(&mut self, rate_hz: f64) -> f64 {
        if rate_hz <= 0.0 {
            return f64::INFINITY;
        }
        -self.next_f64().ln() / rate_hz
    }
}