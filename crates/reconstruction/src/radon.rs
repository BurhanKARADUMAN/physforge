use std::f64::consts::{PI, TAU};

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

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn next_f64(&mut self) -> f64 {
        let m = (self.next_u64() >> 11) as f64;
        (m + 0.5) / ((1u64 << 53) as f64)
    }

    pub fn next_normal(&mut self) -> f64 {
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

    /// Ortalama λ için Poisson örneği (küçük λ: Knuth, büyük λ: Gauss yaklaşımı).
    pub fn next_poisson(&mut self, lambda: f64) -> f64 {
        if lambda <= 0.0 {
            return 0.0;
        }
        if lambda < 30.0 {
            let l = (-lambda).exp();
            let mut k = 0u32;
            let mut p = 1.0_f64;
            loop {
                k += 1;
                p *= self.next_f64();
                if p <= l {
                    return (k - 1) as f64;
                }
            }
        } else {
            (lambda + lambda.sqrt() * self.next_normal()).round().max(0.0)
        }
    }
}

/// Bilineer interpolasyonla (x, y) piksel koordinatından görüntü değeri okur.
#[inline]
pub fn sample_bilinear(img: &[f64], n: usize, x: f64, y: f64) -> f64 {
    if x < 0.0 || y < 0.0 || x >= (n - 1) as f64 || y >= (n - 1) as f64 {
        return 0.0;
    }
    let x0 = x.floor() as usize;
    let y0 = y.floor() as usize;
    let fx = x - (x0 as f64);
    let fy = y - (y0 as f64);

    let i00 = img[y0 * n + x0];
    let i10 = img[y0 * n + x0 + 1];
    let i01 = img[(y0 + 1) * n + x0];
    let i11 = img[(y0 + 1) * n + x0 + 1];

    (1.0 - fy) * ((1.0 - fx) * i00 + fx * i10) + fy * ((1.0 - fx) * i01 + fx * i11)
}

#[derive(Debug, Clone)]
pub struct Sinogram {
    pub num_angles: usize,
    pub num_bins: usize,
    pub angles_rad: Vec<f64>,
    pub angular_span_rad: f64,
    /// Satır-öncelikli [angle_idx * num_bins + bin_idx]
    pub data: Vec<f64>,
}

/// İleri Radon dönüşümü: paralel ışın geometrisinde çizgi integralleri p(θ, s) = ∫ μ dl.
/// `photon_count > 0` ise Beer-Lambert + Poisson dedektör gürültüsü uygulanır.
pub fn forward_radon(
    img: &[f64],
    n: usize,
    num_angles: usize,
    max_angle_deg: f64,
    photon_count: f64,
    seed: u64,
) -> Sinogram {
    let num_angles = num_angles.clamp(4, 360);
    let span_rad = max_angle_deg.clamp(20.0, 180.0) * PI / 180.0;
    let num_bins = n;
    let center = 0.5 * ((n - 1) as f64);
    let dl = 0.5_f64; // Yarım piksel ışın adımı
    let half_ray = 0.72 * (n as f64);
    let n_steps = ((2.0 * half_ray) / dl).ceil() as usize;

    let mut angles_rad = Vec::with_capacity(num_angles);
    let mut data = vec![0.0_f64; num_angles * num_bins];

    for a in 0..num_angles {
        let theta = span_rad * (a as f64) / (num_angles as f64);
        angles_rad.push(theta);
        let cos_t = theta.cos();
        let sin_t = theta.sin();

        for b in 0..num_bins {
            let s = (b as f64) - center;
            let mut sum = 0.0;
            for step in 0..=n_steps {
                let t = -half_ray + (step as f64) * dl;
                // Paralel ışın: x = s*cos(θ) - t*sin(θ), y = s*sin(θ) + t*cos(θ)
                let x = center + s * cos_t - t * sin_t;
                let y = center + s * sin_t + t * cos_t;
                sum += sample_bilinear(img, n, x, y);
            }
            data[a * num_bins + b] = sum * dl;
        }
    }

    // Gerçekçi dedektör gürültüsü: Beer-Lambert iletim + Poisson foton sayımı
    if photon_count > 0.0 {
        let mut rng = Rng::new(seed);
        // Tipik optik derinlik (max ~2.5) için ölçekleme faktörü
        let mu_scale = 2.2 / (n as f64);
        for val in &mut data {
            let atten = (*val * mu_scale).max(0.0);
            let expected_i = photon_count * (-atten).exp();
            let measured_i = rng.next_poisson(expected_i).max(0.5);
            let noisy_atten = -(measured_i / photon_count).ln();
            *val = (noisy_atten / mu_scale).max(0.0);
        }
    }

    Sinogram {
        num_angles,
        num_bins,
        angles_rad,
        angular_span_rad: span_rad,
        data,
    }
}