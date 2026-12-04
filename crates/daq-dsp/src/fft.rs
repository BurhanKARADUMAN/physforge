use std::f64::consts::TAU;

#[derive(Debug, Clone, Copy)]
pub struct Complex {
    pub re: f64,
    pub im: f64,
}

impl Complex {
    pub const ZERO: Self = Self { re: 0.0, im: 0.0 };

    pub fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    pub fn norm(self) -> f64 {
        self.re.hypot(self.im)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowType {
    Rectangular,
    Hann,
    Hamming,
    Blackman,
}

impl WindowType {
    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "rect" | "rectangular" => Self::Rectangular,
            "hamming" => Self::Hamming,
            "blackman" => Self::Blackman,
            _ => Self::Hann,
        }
    }

    pub fn weight(self, idx: usize, n: usize) -> f64 {
        if n <= 1 {
            return 1.0;
        }
        let x = (idx as f64) / ((n - 1) as f64);
        match self {
            Self::Rectangular => 1.0,
            Self::Hann => 0.5 * (1.0 - (TAU * x).cos()),
            Self::Hamming => 0.54 - 0.46 * (TAU * x).cos(),
            Self::Blackman => 0.42 - 0.5 * (TAU * x).cos() + 0.08 * (2.0 * TAU * x).cos(),
        }
    }
}

/// Yerinde (in-place) Cooley-Tukey Radix-2 FFT. `buf.len()` 2'nin kuvveti olmalıdır.
pub fn fft_in_place(buf: &mut [Complex]) {
    let n = buf.len();
    debug_assert!(n.is_power_of_two());
    if n <= 1 {
        return;
    }

    // Bit-tersleme permütasyonu
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            buf.swap(i, j);
        }
    }

    // Kelebek aşamaları
    let mut len = 2usize;
    while len <= n {
        let half = len / 2;
        let angle = -TAU / (len as f64);
        let w_len = Complex::new(angle.cos(), angle.sin());

        for start in (0..n).step_by(len) {
            let mut w = Complex::new(1.0, 0.0);
            for k in 0..half {
                let u = buf[start + k];
                let t = buf[start + k + half];
                let v = Complex::new(t.re * w.re - t.im * w.im, t.re * w.im + t.im * w.re);

                buf[start + k] = Complex::new(u.re + v.re, u.im + v.im);
                buf[start + k + half] = Complex::new(u.re - v.re, u.im - v.im);

                let next_re = w.re * w_len.re - w.im * w_len.im;
                let next_im = w.re * w_len.im + w.im * w_len.re;
                w = Complex::new(next_re, next_im);
            }
        }
        len <<= 1;
    }
}

#[derive(Debug, Clone)]
pub struct Spectrum {
    pub freqs_hz: Vec<f64>,
    pub magnitudes: Vec<f64>,
    pub db: Vec<f64>,
    pub peak_freq_hz: f64,
    pub peak_mag: f64,
}

/// Tek yanlı (single-sided) genlik ve dB spektrumu hesaplar (koherent pencere kazancı düzeltmeli).
pub fn compute_spectrum(samples: &[f64], sample_rate_hz: f64, window: WindowType) -> Spectrum {
    if samples.len() < 4 || sample_rate_hz <= 0.0 {
        return Spectrum {
            freqs_hz: Vec::new(),
            magnitudes: Vec::new(),
            db: Vec::new(),
            peak_freq_hz: 0.0,
            peak_mag: 0.0,
        };
    }

    // En yakın büyük veya eşit 2'nin kuvvetini (veya mevcut uzunluğun altındaki en büyük 2^k) seç
    let n_pow2 = (samples.len()).next_power_of_two();
    let n = if n_pow2 == samples.len() {
        n_pow2
    } else {
        n_pow2 >> 1
    }
    .max(4);
    let slice = &samples[samples.len() - n..];

    // DC bileşeninin spektrum sızmasını azaltmak için ortalamayı çıkar
    let mean = slice.iter().sum::<f64>() / (n as f64);

    let mut buf = Vec::with_capacity(n);
    let mut cg_sum = 0.0;
    for (i, &s) in slice.iter().enumerate() {
        let w = window.weight(i, n);
        cg_sum += w;
        buf.push(Complex::new((s - mean) * w, 0.0));
    }
    let coherent_gain = (cg_sum / (n as f64)).max(1e-12);

    fft_in_place(&mut buf);

    let bins = n / 2 + 1;
    let df = sample_rate_hz / (n as f64);
    let mut freqs_hz = Vec::with_capacity(bins);
    let mut magnitudes = Vec::with_capacity(bins);
    let mut db = Vec::with_capacity(bins);

    let mut peak_freq_hz = 0.0;
    let mut peak_mag = 0.0;

    for (k, c) in buf.iter().take(bins).enumerate() {
        let scale = if k == 0 || k == bins - 1 {
            1.0 / ((n as f64) * coherent_gain)
        } else {
            2.0 / ((n as f64) * coherent_gain)
        };
        let mag = c.norm() * scale;
        let f = (k as f64) * df;
        let mag_db = 20.0 * mag.max(1e-9).log10();

        if k > 0 && mag > peak_mag {
            peak_mag = mag;
            peak_freq_hz = f;
        }
        freqs_hz.push(f);
        magnitudes.push(mag);
        db.push(mag_db);
    }

    Spectrum {
        freqs_hz,
        magnitudes,
        db,
        peak_freq_hz,
        peak_mag,
    }
}