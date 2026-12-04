use crate::radon::{sample_bilinear, Sinogram, RAY_STEP_PIXELS};
use std::f64::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReconAlgorithm {
    BackProjection,
    FbpRamLak,
    FbpSheppLogan,
    Sart,
}

impl ReconAlgorithm {
    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "bp" | "backprojection" => Self::BackProjection,
            "fbp_ramlak" | "ramlak" => Self::FbpRamLak,
            "sart" | "iterative" => Self::Sart,
            _ => Self::FbpSheppLogan,
        }
    }
}

/// Discrete 1D Ram-Lak or Shepp-Logan ramp filter applied row-wise to the sinogram.
fn filter_sinogram(sino: &Sinogram, shepp_logan_window: bool) -> Vec<f64> {
    let nb = sino.num_bins;
    let mut filtered = vec![0.0_f64; sino.num_angles * nb];

    let mut kernel = vec![0.0_f64; 2 * nb - 1];
    let center = nb - 1;
    for (k_idx, slot) in kernel.iter_mut().enumerate() {
        let k = (k_idx as isize) - (center as isize);
        let kf = k as f64;
        *slot = if shepp_logan_window {
            -2.0 / (PI * PI * (4.0 * kf * kf - 1.0))
        } else if k == 0 {
            0.25
        } else if k % 2 != 0 {
            -1.0 / (PI * PI * kf * kf)
        } else {
            0.0
        };
    }

    for a in 0..sino.num_angles {
        let row = &sino.data[a * nb..(a + 1) * nb];
        let out_row = &mut filtered[a * nb..(a + 1) * nb];
        for (i, out_val) in out_row.iter_mut().enumerate() {
            let mut sum = 0.0;
            for (j, &r_val) in row.iter().enumerate() {
                let k_idx = (i as isize - j as isize + center as isize) as usize;
                sum += r_val * kernel[k_idx];
            }
            *out_val = sum;
        }
    }

    filtered
}

/// Backprojects a sinogram (filtered or unfiltered) onto an `n x n` grid.
pub fn backproject(
    sino: &Sinogram,
    proj_data: &[f64],
    n: usize,
    normalize_unfiltered: bool,
) -> Vec<f64> {
    let nb = sino.num_bins;
    let center = 0.5 * ((n - 1) as f64);
    let d_theta = sino.angular_span_rad / (sino.num_angles as f64);
    let mut img = vec![0.0_f64; n * n];

    for a in 0..sino.num_angles {
        let theta = sino.angles_rad[a];
        let cos_t = theta.cos();
        let sin_t = theta.sin();
        let row = &proj_data[a * nb..(a + 1) * nb];

        for row_y in 0..n {
            let y = (row_y as f64) - center;
            for col_x in 0..n {
                let x = (col_x as f64) - center;
                let s = x * cos_t + y * sin_t + center;
                if s >= 0.0 && s < (nb - 1) as f64 {
                    let s0 = s.floor() as usize;
                    let frac = s - (s0 as f64);
                    let val = row[s0] * (1.0 - frac) + row[s0 + 1] * frac;
                    img[row_y * n + col_x] += val * d_theta;
                }
            }
        }
    }

    if normalize_unfiltered {
        let max_v = img.iter().copied().fold(0.0_f64, f64::max);
        if max_v > 1e-12 {
            for v in &mut img {
                *v /= max_v;
            }
        }
    } else {
        for v in &mut img {
            *v = v.max(0.0);
        }
    }

    img
}

/// Iterative SART (Simultaneous Algebraic Reconstruction Technique) with non-negativity
/// constraint (`μ >= 0`) and golden-ratio angular ordering.
///
/// Uses the exact same `RAY_STEP_PIXELS` discretization as `forward_radon_operator`
/// so forward and iterative operators are geometrically consistent.
pub fn reconstruct_sart(sino: &Sinogram, n: usize, iterations: usize, relaxation: f64) -> Vec<f64> {
    let nb = sino.num_bins;
    let center = 0.5 * ((n - 1) as f64);
    let dl = RAY_STEP_PIXELS;
    let half_ray = 0.72 * (n as f64);
    let n_steps = ((2.0 * half_ray) / dl).ceil() as usize;
    let lambda = relaxation.clamp(0.05, 1.5);
    let iters = iterations.clamp(1, 60);

    let mut img = vec![0.0_f64; n * n];

    let mut order: Vec<usize> = (0..sino.num_angles).collect();
    order.sort_by(|&a, &b| {
        let ka = ((a as f64) * 0.618_033_988_75).fract();
        let kb = ((b as f64) * 0.618_033_988_75).fract();
        ka.total_cmp(&kb)
    });

    let mut update_num = vec![0.0_f64; n * n];
    let mut update_den = vec![0.0_f64; n * n];

    for _ in 0..iters {
        for &a in &order {
            let theta = sino.angles_rad[a];
            let cos_t = theta.cos();
            let sin_t = theta.sin();
            update_num.fill(0.0);
            update_den.fill(0.0);

            for b in 0..nb {
                let s = (b as f64) - center;
                let measured = sino.data[a * nb + b];

                let mut pred = 0.0;
                let mut ray_weight_sum = 0.0;

                for step in 0..=n_steps {
                    let t = -half_ray + (step as f64) * dl;
                    let x = center + s * cos_t - t * sin_t;
                    let y = center + s * sin_t + t * cos_t;
                    if x >= 0.0 && y >= 0.0 && x < (n - 1) as f64 && y < (n - 1) as f64 {
                        pred += sample_bilinear(&img, n, x, y) * dl;
                        ray_weight_sum += dl;
                    }
                }

                if ray_weight_sum < 1e-6 {
                    continue;
                }
                let residual_per_len = (measured - pred) / ray_weight_sum;

                for step in 0..=n_steps {
                    let t = -half_ray + (step as f64) * dl;
                    let x = center + s * cos_t - t * sin_t;
                    let y = center + s * sin_t + t * cos_t;
                    if x >= 0.0 && y >= 0.0 && x < (n - 1) as f64 && y < (n - 1) as f64 {
                        let x0 = x.floor() as usize;
                        let y0 = y.floor() as usize;
                        let fx = x - (x0 as f64);
                        let fy = y - (y0 as f64);

                        let w00 = (1.0 - fx) * (1.0 - fy) * dl;
                        let w10 = fx * (1.0 - fy) * dl;
                        let w01 = (1.0 - fx) * fy * dl;
                        let w11 = fx * fy * dl;

                        let idx00 = y0 * n + x0;
                        let idx10 = idx00 + 1;
                        let idx01 = idx00 + n;
                        let idx11 = idx01 + 1;

                        update_num[idx00] += w00 * residual_per_len;
                        update_den[idx00] += w00;

                        update_num[idx10] += w10 * residual_per_len;
                        update_den[idx10] += w10;

                        update_num[idx01] += w01 * residual_per_len;
                        update_den[idx01] += w01;

                        update_num[idx11] += w11 * residual_per_len;
                        update_den[idx11] += w11;
                    }
                }
            }

            for idx in 0..(n * n) {
                if update_den[idx] > 1e-6 {
                    img[idx] = (img[idx] + lambda * (update_num[idx] / update_den[idx])).max(0.0);
                }
            }
        }
    }

    img
}

pub fn reconstruct(
    sino: &Sinogram,
    n: usize,
    algo: ReconAlgorithm,
    sart_iterations: usize,
    sart_relaxation: f64,
) -> Vec<f64> {
    match algo {
        ReconAlgorithm::BackProjection => backproject(sino, &sino.data, n, true),
        ReconAlgorithm::FbpRamLak => {
            let filt = filter_sinogram(sino, false);
            backproject(sino, &filt, n, false)
        }
        ReconAlgorithm::FbpSheppLogan => {
            let filt = filter_sinogram(sino, true);
            backproject(sino, &filt, n, false)
        }
        ReconAlgorithm::Sart => reconstruct_sart(sino, n, sart_iterations, sart_relaxation),
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ImageMetrics {
    pub rmse: f64,
    /// PSNR [dB] computed with explicit dynamic range `dynamic_range`.
    pub psnr_db: f64,
    /// Global SSIM (single full-image statistics, distinct from windowed local SSIM).
    pub ssim: f64,
    /// Dynamic range `L` used in PSNR (`10 * log10(L^2 / MSE)`) and SSIM constants `C1, C2`.
    pub dynamic_range: f64,
}

/// Computes RMSE, PSNR (dB), and global SSIM with explicit dynamic range `L`.
pub fn evaluate_quality_with_range(
    truth: &[f64],
    recon: &[f64],
    dynamic_range: f64,
) -> ImageMetrics {
    let len = truth.len().min(recon.len()).max(1);
    let n = len as f64;
    let l = dynamic_range.max(1e-12);

    let mut mse = 0.0;
    let mut mu_x = 0.0;
    let mut mu_y = 0.0;
    for i in 0..len {
        let d = truth[i] - recon[i];
        mse += d * d;
        mu_x += truth[i];
        mu_y += recon[i];
    }
    mse /= n;
    mu_x /= n;
    mu_y /= n;

    let mut var_x = 0.0;
    let mut var_y = 0.0;
    let mut cov_xy = 0.0;
    for i in 0..len {
        let dx = truth[i] - mu_x;
        let dy = recon[i] - mu_y;
        var_x += dx * dx;
        var_y += dy * dy;
        cov_xy += dx * dy;
    }
    var_x /= n;
    var_y /= n;
    cov_xy /= n;

    let rmse = mse.sqrt();
    let psnr_db = if mse > 1e-12 {
        10.0 * ((l * l) / mse).log10()
    } else {
        100.0
    };

    let c1 = (0.01 * l).powi(2);
    let c2 = (0.03 * l).powi(2);
    let ssim = ((2.0 * mu_x * mu_y + c1) * (2.0 * cov_xy + c2))
        / ((mu_x * mu_x + mu_y * mu_y + c1) * (var_x + var_y + c2));

    ImageMetrics {
        rmse,
        psnr_db,
        ssim: ssim.clamp(-1.0, 1.0),
        dynamic_range: l,
    }
}

/// Evaluates quality metrics assuming normalized `[0, 1]` dynamic range (`L = 1.0`).
pub fn evaluate_quality(truth: &[f64], recon: &[f64]) -> ImageMetrics {
    evaluate_quality_with_range(truth, recon, 1.0)
}
