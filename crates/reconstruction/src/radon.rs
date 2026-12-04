use std::f64::consts::{PI, TAU};

/// Shared ray-marching discretization step (pixels) used by BOTH forward Radon
/// projection and iterative SART reconstruction so `A_forward == A_SART`.
pub const RAY_STEP_PIXELS: f64 = 0.5;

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

    /// Poisson(lambda) sampler (exact Knuth for lambda < 30, normal approximation otherwise).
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
            (lambda + lambda.sqrt() * self.next_normal())
                .round()
                .max(0.0)
        }
    }
}

/// Bilinear interpolation of `img` at continuous pixel coordinates `(x, y)`.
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

/// Exact discrete transpose (adjoint) splat of a bilinear sample weight onto `img`.
#[inline]
pub fn splat_bilinear(img: &mut [f64], n: usize, x: f64, y: f64, value: f64) {
    if x < 0.0 || y < 0.0 || x >= (n - 1) as f64 || y >= (n - 1) as f64 {
        return;
    }
    let x0 = x.floor() as usize;
    let y0 = y.floor() as usize;
    let fx = x - (x0 as f64);
    let fy = y - (y0 as f64);

    let idx00 = y0 * n + x0;
    img[idx00] += (1.0 - fx) * (1.0 - fy) * value;
    img[idx00 + 1] += fx * (1.0 - fy) * value;
    img[idx00 + n] += (1.0 - fx) * fy * value;
    img[idx00 + n + 1] += fx * fy * value;
}

/// Physical attenuation calibration parameters for Beer-Lambert transmission:
/// `I = I_0 * exp(-∫ μ(x, y) ds)` where `ds = dl * pixel_size_cm`.
#[derive(Debug, Clone, Copy)]
pub struct PhysicalAttenuationConfig {
    /// Physical width of one pixel [cm].
    pub pixel_size_cm: f64,
    /// Linear attenuation scale [cm^-1] corresponding to normalized phantom value `1.0`.
    pub max_mu_per_cm: f64,
    /// True if using synthetic normalized scaling (`2.2 / n`) rather than physical material units.
    pub is_synthetic_normalized: bool,
}

impl PhysicalAttenuationConfig {
    /// Synthetic dimensionless normalized mode (backward-compatible default: optical depth ~2.2).
    pub fn synthetic_default(grid_size: usize) -> Self {
        Self {
            pixel_size_cm: 1.0,
            max_mu_per_cm: 2.2 / (grid_size.max(1) as f64),
            is_synthetic_normalized: true,
        }
    }

    /// Physical mode with explicit pixel size [cm] and reference linear attenuation [cm^-1].
    pub fn physical(pixel_size_cm: f64, max_mu_per_cm: f64) -> Self {
        Self {
            pixel_size_cm: pixel_size_cm.max(1e-6),
            max_mu_per_cm: max_mu_per_cm.max(1e-6),
            is_synthetic_normalized: false,
        }
    }

    pub fn optical_depth_per_pixel_unit(&self) -> f64 {
        self.pixel_size_cm * self.max_mu_per_cm
    }
}

#[derive(Debug, Clone)]
pub struct Sinogram {
    pub num_angles: usize,
    pub num_bins: usize,
    pub angles_rad: Vec<f64>,
    pub angular_span_rad: f64,
    /// Row-major `[angle_idx * num_bins + bin_idx]` line integrals.
    pub data: Vec<f64>,
    /// Number of detector bins that recorded zero photons and required Anscombe/Jeffreys floor regularization.
    pub zero_photon_bins: usize,
    /// Attenuation model metadata used during forward projection.
    pub attenuation_config: PhysicalAttenuationConfig,
}

/// Exact discrete forward Radon operator `y = A x` using `RAY_STEP_PIXELS`.
pub fn forward_radon_operator(img: &[f64], n: usize, angles_rad: &[f64]) -> Vec<f64> {
    let num_angles = angles_rad.len();
    let num_bins = n;
    let center = 0.5 * ((n - 1) as f64);
    let dl = RAY_STEP_PIXELS;
    let half_ray = 0.72 * (n as f64);
    let n_steps = ((2.0 * half_ray) / dl).ceil() as usize;

    let mut data = vec![0.0_f64; num_angles * num_bins];
    for (a, &theta) in angles_rad.iter().enumerate() {
        let cos_t = theta.cos();
        let sin_t = theta.sin();
        for b in 0..num_bins {
            let s = (b as f64) - center;
            let mut sum = 0.0;
            for step in 0..=n_steps {
                let t = -half_ray + (step as f64) * dl;
                let x = center + s * cos_t - t * sin_t;
                let y = center + s * sin_t + t * cos_t;
                sum += sample_bilinear(img, n, x, y);
            }
            data[a * num_bins + b] = sum * dl;
        }
    }
    data
}

/// Exact discrete adjoint (transpose) operator `x = A^T y` matching `forward_radon_operator`.
/// Satisfies `<A x, y> == <x, A^T y>` to floating-point precision.
pub fn adjoint_radon_operator(sinogram_data: &[f64], n: usize, angles_rad: &[f64]) -> Vec<f64> {
    let num_bins = n;
    let center = 0.5 * ((n - 1) as f64);
    let dl = RAY_STEP_PIXELS;
    let half_ray = 0.72 * (n as f64);
    let n_steps = ((2.0 * half_ray) / dl).ceil() as usize;

    let mut img = vec![0.0_f64; n * n];
    for (a, &theta) in angles_rad.iter().enumerate() {
        let cos_t = theta.cos();
        let sin_t = theta.sin();
        for b in 0..num_bins {
            let y_val = sinogram_data[a * num_bins + b];
            if y_val == 0.0 {
                continue;
            }
            let s = (b as f64) - center;
            let weighted = y_val * dl;
            for step in 0..=n_steps {
                let t = -half_ray + (step as f64) * dl;
                let x = center + s * cos_t - t * sin_t;
                let y = center + s * sin_t + t * cos_t;
                splat_bilinear(&mut img, n, x, y, weighted);
            }
        }
    }
    img
}

/// Forward Radon transform with optional Beer-Lambert Poisson photon counting noise.
///
/// When `photon_count > 0.0`, zero-count bins are regularized using a documented
/// Jeffreys-prior Bayesian floor `(N + 0.5) / (I_0 + 0.5)` and counted in `zero_photon_bins`
/// rather than silently clamping without auditability.
pub fn forward_radon_with_config(
    img: &[f64],
    n: usize,
    num_angles: usize,
    max_angle_deg: f64,
    photon_count: f64,
    seed: u64,
    atten_cfg: PhysicalAttenuationConfig,
) -> Sinogram {
    let num_angles = num_angles.clamp(4, 360);
    let span_rad = max_angle_deg.clamp(20.0, 180.0) * PI / 180.0;
    let num_bins = n;
    let angles_rad: Vec<f64> = (0..num_angles)
        .map(|a| span_rad * (a as f64) / (num_angles as f64))
        .collect();

    let mut data = forward_radon_operator(img, n, &angles_rad);
    let mut zero_photon_bins = 0usize;

    if photon_count > 0.0 {
        let mut rng = Rng::new(seed);
        let mu_scale = atten_cfg.optical_depth_per_pixel_unit();
        for val in &mut data {
            let atten = (*val * mu_scale).max(0.0);
            let expected_i = photon_count * (-atten).exp();
            let measured_i = rng.next_poisson(expected_i);
            let transmittance = if measured_i <= 0.0 {
                zero_photon_bins += 1;
                // Documented Jeffreys-prior floor for zero-count transmission bins:
                0.5 / (photon_count + 0.5)
            } else {
                measured_i / photon_count
            };
            let noisy_atten = -transmittance.ln();
            *val = (noisy_atten / mu_scale).max(0.0);
        }
    }

    Sinogram {
        num_angles,
        num_bins,
        angles_rad,
        angular_span_rad: span_rad,
        data,
        zero_photon_bins,
        attenuation_config: atten_cfg,
    }
}

/// Backward-compatible wrapper using synthetic normalized attenuation scaling.
pub fn forward_radon(
    img: &[f64],
    n: usize,
    num_angles: usize,
    max_angle_deg: f64,
    photon_count: f64,
    seed: u64,
) -> Sinogram {
    forward_radon_with_config(
        img,
        n,
        num_angles,
        max_angle_deg,
        photon_count,
        seed,
        PhysicalAttenuationConfig::synthetic_default(n),
    )
}

impl Sinogram {
    /// Constructs a validated `Sinogram` from an external row-major matrix
    /// (`num_angles` rows x `num_bins` detector columns), linearly resampling
    /// each projection row to `target_bins` so FBP/SART geometry stays exact.
    pub fn from_external_resampled(
        raw_data: &[f64],
        num_angles: usize,
        num_bins: usize,
        target_bins: usize,
        max_angle_deg: f64,
    ) -> Result<Self, String> {
        if !(4..=720).contains(&num_angles) {
            return Err(format!(
                "Geçersiz sinogram açı sayısı: {} (4..=720 olmalı)",
                num_angles
            ));
        }
        if !(8..=2048).contains(&num_bins) {
            return Err(format!(
                "Geçersiz sinogram dedektör sütun sayısı: {} (8..=2048 olmalı)",
                num_bins
            ));
        }
        if raw_data.len() != num_angles * num_bins {
            return Err(format!(
                "Sinogram boyutu uyuşmuyor: beklenen {} ({}x{}), gelen {}",
                num_angles * num_bins,
                num_angles,
                num_bins,
                raw_data.len()
            ));
        }
        if raw_data.iter().any(|v| !v.is_finite()) {
            return Err("Harici sinogram NaN veya sonsuz değer içeriyor".to_string());
        }

        let target_bins = target_bins.clamp(16, 256);
        let span_rad = max_angle_deg.clamp(20.0, 360.0) * PI / 180.0;
        let angles_rad: Vec<f64> = (0..num_angles)
            .map(|a| span_rad * (a as f64) / (num_angles as f64))
            .collect();

        let data = if num_bins == target_bins {
            raw_data.to_vec()
        } else {
            let mut resampled = vec![0.0_f64; num_angles * target_bins];
            let scale = ((num_bins - 1) as f64) / ((target_bins - 1) as f64);
            for a in 0..num_angles {
                let src_row = &raw_data[a * num_bins..(a + 1) * num_bins];
                let dst_row = &mut resampled[a * target_bins..(a + 1) * target_bins];
                for (b, slot) in dst_row.iter_mut().enumerate() {
                    let pos = (b as f64) * scale;
                    let i0 = (pos.floor() as usize).min(num_bins - 1);
                    let i1 = (i0 + 1).min(num_bins - 1);
                    let frac = pos - (i0 as f64);
                    *slot = src_row[i0] * (1.0 - frac) + src_row[i1] * frac;
                }
            }
            resampled
        };

        Ok(Self {
            num_angles,
            num_bins: target_bins,
            angles_rad,
            angular_span_rad: span_rad,
            data,
            zero_photon_bins: 0,
            attenuation_config: PhysicalAttenuationConfig {
                pixel_size_cm: 0.1,
                max_mu_per_cm: 0.2,
                is_synthetic_normalized: false,
            },
        })
    }
}
