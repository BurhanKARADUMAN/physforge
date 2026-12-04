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
    fn fft_recovers_exact_sine_frequency_and_amplitude_across_windows() {
        let fs = 2000.0;
        let n = 1024;
        let f_target = 125.0; // exact bin: 125 / (2000/1024) = 64
        let amp = 2.5;
        let dc_offset = 1.75;
        let sig: Vec<f64> = (0..n)
            .map(|i| dc_offset + amp * (TAU * f_target * (i as f64) / fs).sin())
            .collect();

        for win in [
            WindowType::Rectangular,
            WindowType::Hann,
            WindowType::Hamming,
            WindowType::Blackman,
        ] {
            let spec = compute_spectrum(&sig, fs, win);
            assert!((spec.peak_freq_hz - f_target).abs() < 1e-6);
            assert!(
                (spec.peak_mag - amp).abs() / amp < 0.02,
                "Window {:?} amplitude mismatch: got {}, expected {}",
                win,
                spec.peak_mag,
                amp
            );
            // DC bin should be near zero after mean subtraction
            assert!(spec.magnitudes[0] < 1e-10);
        }
    }

    #[test]
    fn fft_handles_non_power_of_two_and_nyquist_bin() {
        let fs = 1000.0;
        let n = 700; // truncates to last 512 samples
        let sig: Vec<f64> = (0..n)
            .map(|i| if i % 2 == 0 { 1.0 } else { -1.0 })
            .collect();
        let spec = compute_spectrum(&sig, fs, WindowType::Rectangular);
        assert_eq!(spec.freqs_hz.len(), 257);
        assert!((spec.freqs_hz[256] - 500.0).abs() < 1e-9);
        assert!((spec.magnitudes[256] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn biquad_filters_are_stable_and_match_analytical_frequency_response() {
        let fs = 2000.0;
        let lp = Biquad::design(
            FilterKind::LowPass,
            fs,
            200.0,
            std::f64::consts::FRAC_1_SQRT_2,
        );
        let hp = Biquad::design(
            FilterKind::HighPass,
            fs,
            200.0,
            std::f64::consts::FRAC_1_SQRT_2,
        );
        let notch = Biquad::design(FilterKind::Notch, fs, 50.0, 12.0);
        let near_nyquist = Biquad::design(
            FilterKind::LowPass,
            fs,
            990.0,
            std::f64::consts::FRAC_1_SQRT_2,
        );

        assert!(lp.is_stable());
        assert!(hp.is_stable());
        assert!(notch.is_stable());
        assert!(near_nyquist.is_stable());

        // Low-pass: ~1.0 at DC, ~0.707 at fc, strong attenuation at 800 Hz
        assert!((lp.frequency_response_mag(1.0, fs) - 1.0).abs() < 0.01);
        assert!(
            (lp.frequency_response_mag(200.0, fs) - std::f64::consts::FRAC_1_SQRT_2).abs() < 0.02
        );
        assert!(lp.frequency_response_mag(800.0, fs) < 0.06);

        // Notch: deep null at 50 Hz, unity gain at 300 Hz
        assert!(notch.frequency_response_mag(50.0, fs) < 1e-6);
        assert!((notch.frequency_response_mag(300.0, fs) - 1.0).abs() < 0.01);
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

        let spec = compute_spectrum(&filtered[1024..], fs, WindowType::Hann);
        let bin_50 = (50.0 * 1024.0 / fs).round() as usize;
        let bin_180 = (180.0 * 1024.0 / fs).round() as usize;

        assert!(spec.magnitudes[bin_50] < 0.05);
        assert!(spec.magnitudes[bin_180] > 0.90);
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
            ch2[idx + 3] = 1.8;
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
        let delay = 14usize;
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
