pub mod phantom;
pub mod radon;
pub mod reconstruct;

pub use phantom::{build_phantom, high_z_cask, resolution_grid, shepp_logan};
pub use radon::{forward_radon, Sinogram};
pub use reconstruct::{evaluate_quality, reconstruct, ImageMetrics, ReconAlgorithm};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fbp_reconstructs_shepp_logan_with_high_psnr_and_ssim() {
        let n = 64;
        let truth = shepp_logan(n);
        let sino = forward_radon(&truth, n, 90, 180.0, 0.0, 42);
        let recon = reconstruct(&sino, n, ReconAlgorithm::FbpSheppLogan, 10, 0.5);

        let m = evaluate_quality(&truth, &recon);
        assert!(m.psnr_db > 19.0, "FBP PSNR beklenenden düşük: {:.2} dB", m.psnr_db);
        assert!(m.ssim > 0.80, "FBP SSIM beklenenden düşük: {:.3}", m.ssim);
    }

    #[test]
    fn sart_outperforms_fbp_under_limited_angle_tomography() {
        let n = 48;
        let truth = high_z_cask(n);
        // Sadece 100° açısal tarama (eksik açı) ve az sayıda projeksiyon (24 açı)
        let sino = forward_radon(&truth, n, 24, 100.0, 0.0, 7);

        let recon_fbp = reconstruct(&sino, n, ReconAlgorithm::FbpRamLak, 15, 0.5);
        let recon_sart = reconstruct(&sino, n, ReconAlgorithm::Sart, 20, 0.6);

        let m_fbp = evaluate_quality(&truth, &recon_fbp);
        let m_sart = evaluate_quality(&truth, &recon_sart);

        assert!(
            m_sart.rmse < m_fbp.rmse,
            "Eksik açıda SART ({:.4}) FBP'den ({:.4}) daha düşük RMSE vermeliydi",
            m_sart.rmse,
            m_fbp.rmse
        );
    }

    #[test]
    fn lower_photon_flux_degrades_reconstruction_psnr() {
        let n = 48;
        let truth = shepp_logan(n);
        let sino_hi = forward_radon(&truth, n, 60, 180.0, 50_000.0, 11);
        let sino_lo = forward_radon(&truth, n, 60, 180.0, 120.0, 11);

        let m_hi = evaluate_quality(&truth, &reconstruct(&sino_hi, n, ReconAlgorithm::FbpRamLak, 10, 0.5));
        let m_lo = evaluate_quality(&truth, &reconstruct(&sino_lo, n, ReconAlgorithm::FbpRamLak, 10, 0.5));

        assert!(
            m_hi.psnr_db > m_lo.psnr_db + 2.0,
            "Düşük foton akısı PSNR'ı belirgin düşürmeliydi: hi={:.2}, lo={:.2}",
            m_hi.psnr_db,
            m_lo.psnr_db
        );
    }
}