/// Exact Gaussian FWHM-to-sigma conversion factor: `2 * sqrt(2 * ln(2))`.
pub const GAUSSIAN_FWHM_FACTOR: f64 = 2.354_820_045_030_949_3;

/// Fitted Gaussian photopeak / main pulse-height peak parameters.
#[derive(Debug, Clone)]
pub struct GaussianPeakFit {
    /// Fitted peak centroid `mu` [mV].
    pub mean_mv: f64,
    /// Fitted peak standard deviation `sigma` [mV].
    pub sigma_mv: f64,
    /// Standard error of the peak centroid `sigma / sqrt(N_peak)` [mV].
    pub mean_std_err_mv: f64,
    /// Fitted peak amplitude [counts / bin].
    pub amplitude: f64,
    /// Full width at half maximum `2.35482 * sigma` [mV].
    pub fwhm_mv: f64,
    /// Energy / pulse-height resolution `R = (FWHM / mu) * 100` [%].
    pub resolution_pct: f64,
    /// Coefficient of determination `R^2` over the fitted peak region.
    pub r_squared: f64,
    /// Number of events inside the fitted peak window.
    pub peak_region_counts: u32,
}

/// Multi-Channel Analyzer (MCA) pulse-height spectrum.
#[derive(Debug, Clone)]
pub struct McaSpectrum {
    pub bin_centers_mv: Vec<f64>,
    pub counts: Vec<u32>,
    /// Fitted Gaussian curve evaluated at `bin_centers_mv` (all zeros if no fit).
    pub fit_curve: Vec<f64>,
    pub bin_width_mv: f64,
    pub total_counts: usize,
    pub min_mv: f64,
    pub max_mv: f64,
    pub fit: Option<GaussianPeakFit>,
}

fn solve_3x3(mut a: [[f64; 3]; 3], mut b: [f64; 3]) -> Option<[f64; 3]> {
    for col in 0..3 {
        let mut pivot = col;
        let mut max_val = a[col][col].abs();
        for (r, row) in a.iter().enumerate().skip(col + 1) {
            if row[col].abs() > max_val {
                max_val = row[col].abs();
                pivot = r;
            }
        }
        if max_val < 1e-12 || !max_val.is_finite() {
            return None;
        }
        if pivot != col {
            a.swap(col, pivot);
            b.swap(col, pivot);
        }
        let diag = a[col][col];
        for r in (col + 1)..3 {
            let factor = a[r][col] / diag;
            a[r][col] = 0.0;
            for c in (col + 1)..3 {
                a[r][c] -= factor * a[col][c];
            }
            b[r] -= factor * b[col];
        }
    }
    let mut x = [0.0; 3];
    for i in (0..3).rev() {
        let mut sum = b[i];
        for c in (i + 1)..3 {
            sum -= a[i][c] * x[c];
        }
        let val = sum / a[i][i];
        if !val.is_finite() {
            return None;
        }
        x[i] = val;
    }
    Some(x)
}

/// Computes an MCA pulse-height histogram from peak voltages [V] and fits a
/// Gaussian model to the dominant peak via damped Gauss-Newton least squares.
pub fn compute_mca_spectrum(peak_voltages_v: &[f64], n_bins: usize) -> McaSpectrum {
    let n_bins = n_bins.clamp(12, 128);
    let vals_mv: Vec<f64> = peak_voltages_v
        .iter()
        .copied()
        .filter(|v| v.is_finite() && *v > 0.0)
        .map(|v| v * 1.0e3)
        .collect();

    if vals_mv.is_empty() {
        return McaSpectrum {
            bin_centers_mv: Vec::new(),
            counts: Vec::new(),
            fit_curve: Vec::new(),
            bin_width_mv: 0.0,
            total_counts: 0,
            min_mv: 0.0,
            max_mv: 0.0,
            fit: None,
        };
    }

    let raw_min = vals_mv.iter().copied().fold(f64::INFINITY, f64::min);
    let raw_max = vals_mv.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = (raw_max - raw_min).max(raw_max.abs() * 0.1).max(1.0);
    let lo = (raw_min - 0.06 * span).max(0.0);
    let hi = raw_max + 0.06 * span;
    let bw = (hi - lo) / (n_bins as f64);

    let mut counts = vec![0u32; n_bins];
    for &v in &vals_mv {
        let idx = (((v - lo) / bw).floor() as isize).clamp(0, (n_bins as isize) - 1) as usize;
        counts[idx] += 1;
    }
    let bin_centers_mv: Vec<f64> = (0..n_bins).map(|i| lo + ((i as f64) + 0.5) * bw).collect();

    let mut fit = None;
    let mut fit_curve = vec![0.0; n_bins];

    if vals_mv.len() >= 5 {
        let (mut peak_idx, mut peak_max) = (0usize, 0u32);
        for (i, &c) in counts.iter().enumerate() {
            if c >= peak_max {
                peak_max = c;
                peak_idx = i;
            }
        }

        if peak_max >= 2 {
            let thresh = ((peak_max as f64) * 0.20).floor().max(1.0) as u32;
            let mut lo_idx = peak_idx;
            while lo_idx > 0 && counts[lo_idx - 1] >= thresh {
                lo_idx -= 1;
            }
            let mut hi_idx = peak_idx;
            while hi_idx + 1 < n_bins && counts[hi_idx + 1] >= thresh {
                hi_idx += 1;
            }
            // Ensure at least a 5-bin fit window when possible
            lo_idx = lo_idx.min(peak_idx.saturating_sub(2));
            hi_idx = hi_idx.max((peak_idx + 2).min(n_bins - 1));

            let mut w_sum = 0.0;
            let mut wx = 0.0;
            let mut region_counts = 0u32;
            for i in lo_idx..=hi_idx {
                let c = counts[i] as f64;
                w_sum += c;
                wx += c * bin_centers_mv[i];
                region_counts += counts[i];
            }

            if w_sum > 0.0 {
                let mut mu = wx / w_sum;
                let mut var = 0.0;
                for i in lo_idx..=hi_idx {
                    let d = bin_centers_mv[i] - mu;
                    var += (counts[i] as f64) * d * d;
                }
                let mut sigma = (var / w_sum).sqrt().max(0.5 * bw);
                let mut amp = peak_max as f64;

                let eval_sse = |a_val: f64, m_val: f64, s_val: f64| -> f64 {
                    let inv_2s2 = 1.0 / (2.0 * s_val * s_val);
                    let mut sse = 0.0;
                    for i in lo_idx..=hi_idx {
                        let d = bin_centers_mv[i] - m_val;
                        let pred = a_val * (-d * d * inv_2s2).exp();
                        let r = (counts[i] as f64) - pred;
                        sse += r * r;
                    }
                    sse
                };

                let mut sse = eval_sse(amp, mu, sigma);
                let mut lambda = 1e-2_f64;

                // Damped Levenberg-Marquardt / Gauss-Newton refinement
                for _ in 0..25 {
                    let mut jtj = [[0.0; 3]; 3];
                    let mut jtr = [0.0; 3];
                    let s2 = sigma * sigma;
                    let s3 = s2 * sigma;

                    for i in lo_idx..=hi_idx {
                        let d = bin_centers_mv[i] - mu;
                        let e = (-0.5 * d * d / s2).exp();
                        let pred = amp * e;
                        let r = (counts[i] as f64) - pred;

                        let j = [e, pred * d / s2, pred * d * d / s3];
                        for r_i in 0..3 {
                            jtr[r_i] += j[r_i] * r;
                            for c_i in 0..3 {
                                jtj[r_i][c_i] += j[r_i] * j[c_i];
                            }
                        }
                    }

                    for (d_i, row) in jtj.iter_mut().enumerate() {
                        row[d_i] *= 1.0 + lambda;
                        row[d_i] += 1e-9;
                    }

                    if let Some(step) = solve_3x3(jtj, jtr) {
                        let cand_amp = (amp + step[0]).clamp(0.5, (peak_max as f64) * 2.5);
                        let cand_mu = (mu + step[1]).clamp(lo, hi);
                        let cand_sigma = (sigma + step[2]).clamp(0.25 * bw, span);
                        let cand_sse = eval_sse(cand_amp, cand_mu, cand_sigma);

                        if cand_sse < sse {
                            let rel_improv = (sse - cand_sse) / sse.max(1e-12);
                            amp = cand_amp;
                            mu = cand_mu;
                            sigma = cand_sigma;
                            sse = cand_sse;
                            lambda = (lambda * 0.5).max(1e-6);
                            if rel_improv < 1e-8 {
                                break;
                            }
                        } else {
                            lambda = (lambda * 4.0).min(1e4);
                        }
                    } else {
                        lambda = (lambda * 4.0).min(1e4);
                    }
                }

                let region_len = (hi_idx - lo_idx + 1) as f64;
                let y_mean = w_sum / region_len;
                let mut sst = 0.0;
                for &c in &counts[lo_idx..=hi_idx] {
                    let dy = (c as f64) - y_mean;
                    sst += dy * dy;
                }
                let r_squared = if sst > 1e-12 {
                    (1.0 - sse / sst).clamp(0.0, 1.0)
                } else {
                    1.0
                };

                let fwhm_mv = GAUSSIAN_FWHM_FACTOR * sigma;
                let resolution_pct = if mu > 1e-9 {
                    (fwhm_mv / mu) * 100.0
                } else {
                    0.0
                };
                let mean_std_err_mv = sigma / (region_counts as f64).max(1.0).sqrt();

                let inv_2s2 = 1.0 / (2.0 * sigma * sigma);
                for (i, &x) in bin_centers_mv.iter().enumerate() {
                    let d = x - mu;
                    fit_curve[i] = amp * (-d * d * inv_2s2).exp();
                }

                fit = Some(GaussianPeakFit {
                    mean_mv: mu,
                    sigma_mv: sigma,
                    mean_std_err_mv,
                    amplitude: amp,
                    fwhm_mv,
                    resolution_pct,
                    r_squared,
                    peak_region_counts: region_counts,
                });
            }
        }
    }

    McaSpectrum {
        bin_centers_mv,
        counts,
        fit_curve,
        bin_width_mv: bw,
        total_counts: vals_mv.len(),
        min_mv: lo,
        max_mv: hi,
        fit,
    }
}
