pub mod analysis;
pub mod fft;
pub mod filter;

pub use analysis::{
    compute_channel_stats, count_peak_coincidences, cross_correlate, detect_peaks, ChannelStats,
    CrossCorrelation, Peak,
};
pub use fft::{compute_spectrum, fft_in_place, Complex, Spectrum, WindowType};
pub use filter::{apply_filter_chain, Biquad, FilterKind};

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    #[test]
    fn fft_recovers_exact_sine_frequency_and_amplitude() {
        let fs = 2000.0;
        let n = 1024;
        let f_target = 125.0; // tam kutu frekansı: 125 / (2000/1024) = 64
        let amp = 2.5;
        let sig: Vec<f64> = (0..n)
            .map(|i| amp * (TAU * f_target * (i as f64) / fs).sin())
            .collect();

        let spec = compute_spectrum(&sig, fs, WindowType::Hann);
        assert!((spec.peak_freq_hz - f_target).abs() < 1e-6);
        assert!((spec.peak_mag - amp).abs() / amp < 0.02);
    }

    #[test]
    fn notch_filter_suppresses_50hz_hum_while_preserving_signal() {
        let fs = 2000.0;
        let n = 2048;
        let sig: Vec<f64> = (0..n)
            .map(|i| {
                let t = (i as f64) / fs;
                1.0 * (TAU * 50.0 * t).sin() + 1.0 * (TAU * 180.0 * t).sin()
            })
            .collect();

        let notch = Biquad::design(FilterKind::Notch, fs, 50.0, 12.0);
        let filtered = apply_filter_chain(&sig, &[notch]);

        // İlk 1024 örnek geçici rejimi atla, son 1024 örnekte spektrum ölç
        let spec = compute_spectrum(&filtered[1024..], fs, WindowType::Hann);
        let bin_50 = (50.0 * 1024.0 / fs).round() as usize;
        let bin_180 = (180.0 * 1024.0 / fs).round() as usize;

        assert!(
            spec.magnitudes[bin_50] < 0.05,
            "50 Hz şebeke gürültüsü yeterince bastırılmadı: {}",
            spec.magnitudes[bin_50]
        );
        assert!(
            spec.magnitudes[bin_180] > 0.90,
            "180 Hz sinyal korunamadı: {}",
            spec.magnitudes[bin_180]
        );
    }

    #[test]
    fn peak_detector_and_coincidence_counter_work_on_pulse_train() {
        let fs = 1000.0;
        let mut ch1 = vec![0.0_f64; 500];
        let mut ch2 = vec![0.0_f64; 500];
        for &idx in &[60usize, 180, 310, 420] {
            ch1[idx] = 2.0;
            ch1[idx - 1] = 1.0;
            ch1[idx + 1] = 1.0;
            ch2[idx + 3] = 1.8; // 3 ms gecikmeli eşzamanlı darbe
            ch2[idx + 2] = 0.9;
            ch2[idx + 4] = 0.9;
        }
        let p1 = detect_peaks(&ch1, fs, 1.0, 20);
        let p2 = detect_peaks(&ch2, fs, 1.0, 20);
        assert_eq!(p1.len(), 4);
        assert_eq!(p2.len(), 4);
        assert_eq!(count_peak_coincidences(&p1, &p2, 0.005), 4);
    }

    #[test]
    fn cross_correlation_recovers_exact_channel_delay() {
        let fs = 1000.0;
        let n = 512;
        let delay = 14usize; // 14 ms gecikme
        let mut ch1 = vec![0.0_f64; n];
        let mut ch2 = vec![0.0_f64; n];
        for i in 0..n {
            let x = ((i as f64) - 180.0) / 8.0;
            ch1[i] = (-0.5 * x * x).exp();
            let x2 = ((i as f64) - (180.0 + delay as f64)) / 8.0;
            ch2[i] = (-0.5 * x2 * x2).exp();
        }
        let xc = cross_correlate(&ch1, &ch2, 40, fs);
        assert_eq!(xc.best_lag_samples, delay as isize);
        assert!((xc.best_lag_ms - 14.0).abs() < 1e-6);
        assert!(xc.peak_corr > 0.99);
    }
}