pub mod phantom;
pub mod radon;
pub mod reconstruct;

pub use phantom::{build_phantom, high_z_cask, resolution_grid, shepp_logan};
pub use radon::{
    adjoint_radon_operator, forward_radon, forward_radon_operator, forward_radon_with_config,
    PhysicalAttenuationConfig, Sinogram, RAY_STEP_PIXELS,
};
pub use reconstruct::{
    evaluate_quality, evaluate_quality_with_range, reconstruct, ImageMetrics, ReconAlgorithm,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    #[test]
    fn fbp_reconstructs_shepp_logan_with_high_psnr_and_ssim() {
        let n = 64;
        let truth = shepp_logan(n);
        let sino = forward_radon(&truth, n, 90, 180.0, 0.0, 42);
        let recon = reconstruct(&sino, n, ReconAlgorithm::FbpSheppLogan, 10, 0.5);

        let m = evaluate_quality(&truth, &recon);
        assert!(m.psnr_db > 19.0, "FBP PSNR too low: {:.2} dB", m.psnr_db);
        assert!(m.ssim > 0.80, "FBP SSIM too low: {:.3}", m.ssim);
    }

    #[test]
    fn discrete_forward_and_adjoint_radon_satisfy_inner_product_identity() {
        // Verify <A x, y> == <x, A^T y> to floating-point precision
        let n = 24;
        let angles: Vec<f64> = (0..18).map(|a| PI * (a as f64) / 18.0).collect();
        let x: Vec<f64> = (0..(n * n))
            .map(|i| ((i as f64 * 0.37).sin() + 1.0) * 0.5)
            .collect();
        let y: Vec<f64> = (0..(angles.len() * n))
            .map(|i| ((i as f64 * 0.71).cos() + 1.0) * 0.5)
            .collect();

        let ax = forward_radon_operator(&x, n, &angles);
        let aty = adjoint_radon_operator(&y, n, &angles);

        let lhs: f64 = ax.iter().zip(y.iter()).map(|(a, b)| a * b).sum();
        let rhs: f64 = x.iter().zip(aty.iter()).map(|(a, b)| a * b).sum();
        let rel_err = (lhs - rhs).abs() / lhs.abs().max(1e-12);
        assert!(
            rel_err < 1e-11,
            "Adjoint test failed: <Ax,y>={}, <x,A^Ty>={}, rel_err={:e}",
            lhs,
            rhs,
            rel_err
        );
    }

    #[test]
    fn sart_outperforms_fbp_under_limited_angle_tomography() {
        let n = 48;
        let truth = high_z_cask(n);
        let sino = forward_radon(&truth, n, 24, 100.0, 0.0, 7);

        let recon_fbp = reconstruct(&sino, n, ReconAlgorithm::FbpRamLak, 15, 0.5);
        let recon_sart = reconstruct(&sino, n, ReconAlgorithm::Sart, 20, 0.6);

        let m_fbp = evaluate_quality(&truth, &recon_fbp);
        let m_sart = evaluate_quality(&truth, &recon_sart);

        assert!(
            m_sart.rmse < m_fbp.rmse,
            "Limited-angle SART ({:.4}) should have lower RMSE than FBP ({:.4})",
            m_sart.rmse,
            m_fbp.rmse
        );
    }

    #[test]
    fn lower_photon_flux_degrades_reconstruction_psnr_and_tracks_zero_bins() {
        let n = 48;
        let truth = shepp_logan(n);
        let sino_hi = forward_radon(&truth, n, 60, 180.0, 50_000.0, 11);
        let sino_lo = forward_radon(&truth, n, 60, 180.0, 120.0, 11);
        let sino_ultra_low = forward_radon(&truth, n, 30, 180.0, 3.0, 11);

        assert!(sino_ultra_low.zero_photon_bins > 0);
        let m_hi = evaluate_quality(
            &truth,
            &reconstruct(&sino_hi, n, ReconAlgorithm::FbpRamLak, 10, 0.5),
        );
        let m_lo = evaluate_quality(
            &truth,
            &reconstruct(&sino_lo, n, ReconAlgorithm::FbpRamLak, 10, 0.5),
        );
        assert!(m_hi.psnr_db > m_lo.psnr_db + 2.0);
    }

    #[test]
    fn identical_images_yield_zero_rmse_and_unit_ssim() {
        let img = resolution_grid(32);
        let m = evaluate_quality(&img, &img);
        assert_eq!(m.rmse, 0.0);
        assert!((m.ssim - 1.0).abs() < 1e-12);
        assert_eq!(m.dynamic_range, 1.0);
    }

    #[test]
    fn external_sinogram_import_and_resampling_reconstruct_accurately() {
        let n = 48;
        let truth = shepp_logan(n);
        let sino = forward_radon(&truth, n, 45, 180.0, 0.0, 1);

        // Exact bin match roundtrip
        let imported =
            Sinogram::from_external_resampled(&sino.data, sino.num_angles, sino.num_bins, n, 180.0)
                .expect("valid external sinogram must parse");
        let rec_orig = reconstruct(&sino, n, ReconAlgorithm::FbpRamLak, 10, 0.5);
        let rec_imp = reconstruct(&imported, n, ReconAlgorithm::FbpRamLak, 10, 0.5);
        let max_diff = rec_orig
            .iter()
            .zip(rec_imp.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f64, f64::max);
        assert!(
            max_diff < 1e-12,
            "Exact external sinogram must match bit-for-bit"
        );

        // Resampling from 48 bins -> 64 bins succeeds and produces finite output
        let resampled = Sinogram::from_external_resampled(
            &sino.data,
            sino.num_angles,
            sino.num_bins,
            64,
            180.0,
        )
        .expect("resampled sinogram must succeed");
        assert_eq!(resampled.num_bins, 64);
        let rec_64 = reconstruct(&resampled, 64, ReconAlgorithm::Sart, 6, 0.6);
        assert_eq!(rec_64.len(), 64 * 64);
        assert!(rec_64.iter().all(|v| v.is_finite()));

        // NaN and shape mismatches are explicitly rejected
        assert!(Sinogram::from_external_resampled(&[f64::NAN; 32], 4, 8, 32, 180.0).is_err());
        assert!(Sinogram::from_external_resampled(&[0.0; 10], 4, 8, 32, 180.0).is_err());
    }
}
