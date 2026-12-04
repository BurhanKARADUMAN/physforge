pub mod deadtime;
pub mod detector;
pub mod digitizer;
pub mod frontend;
pub mod mca;
pub mod rng;

pub use deadtime::{
    analyze_dead_time_and_pileup, apply_dead_time, expected_measured_rate, live_time_fraction,
    match_events_to_triggers, reconstruct_true_rate_non_paralyzable,
    reconstruct_true_rate_paralyzable, DeadTimeAnalysis, DeadTimeModel, EventMatchingReport,
};
pub use detector::{
    bi_exponential_current, generate_coincident_pair_events, generate_poisson_events,
    sample_avalanche_charge_pe, DetectorParams, EventKind, PulseEvent, SipmEffects,
};
pub use digitizer::{
    analyze_coincidences, compute_cfd_waveform, compute_timing_resolution, estimate_histogram_fwhm,
    extract_cfd_triggers, extract_triggers, quantize_waveform, quantize_waveform_with_stats,
    AdcParams, CfdParams, CoincidenceReport, DiscriminatorParams, QuantizationStats,
    TimingResolution, TriggerEvent,
};
pub use frontend::{simulate_analog_channel, AnalogWaveform, TiaParams};
pub use mca::{compute_mca_spectrum, GaussianPeakFit, McaSpectrum, GAUSSIAN_FWHM_FACTOR};
pub use rng::Rng;

#[cfg(test)]
mod tests {
    use super::*;
    use phys_core::constants::E_CHARGE;
    use phys_core::Dimension;

    #[test]
    fn bi_exponential_pulse_conserves_total_charge_including_equal_tau() {
        let q_target = 1.602e-12;
        for (tau_r, tau_d) in [(2.0e-9, 10.0e-9), (5.0e-9, 5.0e-9), (5.0e-9, 5.000001e-9)] {
            let dt = 0.05e-9;
            let steps = 4000;
            let mut integral = 0.0;
            for i in 0..steps {
                let t = (i as f64 + 0.5) * dt;
                integral += bi_exponential_current(t, q_target, tau_r, tau_d) * dt;
            }
            let rel_err = (integral - q_target).abs() / q_target;
            assert!(
                rel_err < 1e-3,
                "Charge conservation error too large for ({:?}, {:?}): {}",
                tau_r,
                tau_d,
                rel_err
            );
        }
    }

    #[test]
    fn poisson_and_polya_gain_statistics_match_analytical_mean_and_variance() {
        let det = DetectorParams {
            gain: 1.0e6,
            mean_photoelectrons: 16.0,
            gain_spread_sigma: 0.35,
            tau_rise_s: 2.0e-9,
            tau_fall_s: 10.0e-9,
            transit_time_jitter_s: 0.0,
            dark_current_a: 0.0,
            sipm_effects: None,
        };
        let mut rng = Rng::new(777);
        let events = generate_poisson_events(&mut rng, 200_000.0, 0.1, &det); // ~20,000 events
        let q_1pe = det.gain * E_CHARGE.value();
        let pe_equiv: Vec<f64> = events.iter().map(|e| e.total_charge_c / q_1pe).collect();
        let n = pe_equiv.len() as f64;
        let mean = pe_equiv.iter().sum::<f64>() / n;
        let var = pe_equiv.iter().map(|&x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0);

        // Exact compound Poisson-Gamma moments: E[Q/q1] = mu, Var[Q/q1] = mu * (1 + sigma_g^2)
        let expected_mean = det.mean_photoelectrons;
        let expected_var = det.mean_photoelectrons * (1.0 + det.gain_spread_sigma.powi(2));
        assert!((mean - expected_mean).abs() / expected_mean < 0.03);
        assert!((var - expected_var).abs() / expected_var < 0.06);
    }

    #[test]
    fn sipm_finite_microcell_saturates_at_high_light_flux() {
        let mut rng_lo = Rng::new(101);
        let mut rng_hi = Rng::new(101);
        let sipm = SipmEffects {
            crosstalk_prob: 0.10,
            afterpulse_prob: 0.0,
            afterpulse_tau_s: 40.0e-9,
            pixel_recovery_tau_s: 20.0e-9,
            dark_count_rate_hz: 0.0,
            num_microcells: 100,
        };
        let det_lo = DetectorParams {
            gain: 5.0e5,
            mean_photoelectrons: 5.0,
            gain_spread_sigma: 0.0,
            tau_rise_s: 1.0e-9,
            tau_fall_s: 30.0e-9,
            transit_time_jitter_s: 0.0,
            dark_current_a: 0.0,
            sipm_effects: Some(sipm),
        };
        let mut det_hi = det_lo;
        det_hi.mean_photoelectrons = 500.0; // 5x microcell count -> strong saturation

        let q_1pe = det_lo.gain * E_CHARGE.value();
        let ev_lo = generate_poisson_events(&mut rng_lo, 50_000.0, 0.01, &det_lo);
        let ev_hi = generate_poisson_events(&mut rng_hi, 50_000.0, 0.01, &det_hi);

        let max_cells_hi = ev_hi
            .iter()
            .map(|e| e.total_charge_c / q_1pe)
            .fold(0.0_f64, f64::max);
        assert!(
            max_cells_hi <= (sipm.num_microcells as f64) + 1e-6,
            "Fired cells ({}) exceeded physical microcell count ({})",
            max_cells_hi,
            sipm.num_microcells
        );
        let mean_lo =
            ev_lo.iter().map(|e| e.total_charge_c / q_1pe).sum::<f64>() / ev_lo.len() as f64;
        let mean_hi =
            ev_hi.iter().map(|e| e.total_charge_c / q_1pe).sum::<f64>() / ev_hi.len() as f64;
        assert!(mean_hi > mean_lo * 5.0);
        assert!(mean_hi <= sipm.num_microcells as f64);
    }

    #[test]
    fn simulated_noise_rms_matches_discrete_enbw_across_seeds() {
        let det = DetectorParams::fast_pmt();
        let tia = TiaParams::high_speed_1k();
        assert_eq!(
            tia.total_noise_rms(det.dark_current_a).unwrap().dimension(),
            Dimension::VOLTAGE
        );

        for seed in [42u64, 1337, 2026] {
            let mut rng = Rng::new(seed);
            let wf = simulate_analog_channel(&[], &det, &tia, 1.0e9, 100.0e-6, &mut rng).unwrap();
            let slice = &wf.voltages_v[100..];
            let sim_rms = (slice.iter().map(|v| v * v).sum::<f64>() / (slice.len() as f64)).sqrt();

            let rel_diff = (sim_rms - wf.discrete_noise_rms_v).abs() / wf.discrete_noise_rms_v;
            assert!(
                rel_diff < 0.05,
                "Seed {}: sim RMS ({:e}) deviated from discrete ENBW analytical RMS ({:e}) by {:.2}%",
                seed,
                sim_rms,
                wf.discrete_noise_rms_v,
                rel_diff * 100.0
            );
        }
    }

    #[test]
    fn accidental_coincidence_rate_matches_2_tau_r1_r2() {
        let det = DetectorParams::fast_pmt();
        let mut rng = Rng::new(1337);
        let duration_s = 0.05;

        let ev1 = generate_poisson_events(&mut rng, 200_000.0, duration_s, &det);
        let ev2 = generate_poisson_events(&mut rng, 200_000.0, duration_s, &det);
        let t1: Vec<f64> = ev1.iter().map(|e| e.arrival_time_s).collect();
        let t2: Vec<f64> = ev2.iter().map(|e| e.arrival_time_s).collect();

        let report = analyze_coincidences(&t1, &t2, 50.0e-9, duration_s);
        let z_score = (report.coincidence_count as f64 - report.expected_accidental_count).abs()
            / report.expected_accidental_count.sqrt();

        assert!(z_score < 3.0);
    }

    #[test]
    fn event_matching_bounds_efficiency_at_100_percent_even_with_false_triggers() {
        let true_events = vec![
            PulseEvent {
                event_id: 1,
                parent_id: None,
                arrival_time_s: 100.0e-9,
                total_charge_c: 1e-12,
                primary_photoelectrons: 10,
                kind: EventKind::Primary,
            },
            PulseEvent {
                event_id: 2,
                parent_id: None,
                arrival_time_s: 500.0e-9,
                total_charge_c: 1e-12,
                primary_photoelectrons: 10,
                kind: EventKind::Primary,
            },
        ];
        // 2 matched + 3 noise false triggers -> raw ratio = 2.5, true efficiency must be 1.0
        let triggers = vec![
            TriggerEvent {
                timestamp_s: 101.0e-9,
                peak_v: 0.2,
            },
            TriggerEvent {
                timestamp_s: 250.0e-9,
                peak_v: 0.05,
            },
            TriggerEvent {
                timestamp_s: 350.0e-9,
                peak_v: 0.05,
            },
            TriggerEvent {
                timestamp_s: 501.5e-9,
                peak_v: 0.2,
            },
            TriggerEvent {
                timestamp_s: 700.0e-9,
                peak_v: 0.05,
            },
        ];
        let analysis =
            analyze_dead_time_and_pileup(&true_events, &triggers, 1.0e-6, 30.0e-9, 30.0e-9);
        assert!((analysis.observed_efficiency - 1.0).abs() < 1e-12);
        assert_eq!(analysis.event_matching.matched_signal_events, 2);
        assert_eq!(analysis.event_matching.false_noise_triggers, 3);
        assert!(analysis.raw_trigger_to_event_ratio > 2.0);
    }

    #[test]
    fn histogram_fwhm_distinguishes_gaussian_and_uniform_distributions() {
        let mut rng = Rng::new(55);
        let gauss: Vec<f64> = (0..5000).map(|_| rng.next_normal(0.0, 1.0e-9)).collect();
        let res_g = compute_timing_resolution(&gauss, 10.0e-9, 81).unwrap();
        let hist_fwhm_g = res_g.histogram_fwhm_s.unwrap();
        assert!((hist_fwhm_g - res_g.gaussian_equivalent_fwhm_s).abs() < 0.45e-9);

        // Uniform on [-3 ns, +3 ns]: true FWHM is 6.0 ns, whereas 2.35482 * std ≈ 4.08 ns
        let unif: Vec<f64> = (0..5000)
            .map(|_| (rng.next_f64() * 6.0 - 3.0) * 1.0e-9)
            .collect();
        let res_u = compute_timing_resolution(&unif, 10.0e-9, 81).unwrap();
        let hist_fwhm_u = res_u.histogram_fwhm_s.unwrap();
        assert!((hist_fwhm_u - 6.0e-9).abs() < 0.6e-9);
        assert!((res_u.gaussian_equivalent_fwhm_s - hist_fwhm_u).abs() > 1.2e-9);
    }

    #[test]
    fn cfd_eliminates_amplitude_time_walk_compared_to_leading_edge() {
        let det = DetectorParams {
            gain: 1.0e6,
            mean_photoelectrons: 10.0,
            gain_spread_sigma: 0.0,
            tau_rise_s: 2.0e-9,
            tau_fall_s: 10.0e-9,
            transit_time_jitter_s: 0.0,
            dark_current_a: 0.0,
            sipm_effects: None,
        };
        let tia = TiaParams {
            feedback_resistance_ohm: 1_000.0,
            bandwidth_hz: 300.0e6,
            temperature_k: 0.0,
            v_rail_max_v: 5.0,
        };

        let q_small = 10.0 * det.gain * E_CHARGE.value();
        let q_large = 50.0 * det.gain * E_CHARGE.value();
        let t1_true = 50.25e-9;
        let t2_true = 250.25e-9;

        let events = vec![
            PulseEvent {
                event_id: 1,
                parent_id: None,
                arrival_time_s: t1_true,
                total_charge_c: q_small,
                primary_photoelectrons: 10,
                kind: EventKind::Primary,
            },
            PulseEvent {
                event_id: 2,
                parent_id: None,
                arrival_time_s: t2_true,
                total_charge_c: q_large,
                primary_photoelectrons: 50,
                kind: EventKind::Primary,
            },
        ];

        let mut rng = Rng::new(7);
        let sample_rate_hz = 2.0e9;
        let wf = simulate_analog_channel(&events, &det, &tia, sample_rate_hz, 400.0e-9, &mut rng)
            .unwrap();

        let le_params = DiscriminatorParams {
            threshold_v: 0.05,
            rearm_threshold_v: 0.01,
            dead_time_s: 30.0e-9,
        };
        let cfd_params = CfdParams {
            fraction: 0.30,
            delay_s: 3.0e-9,
            arm_threshold_v: 0.04,
            rearm_threshold_v: 0.01,
            dead_time_s: 30.0e-9,
        };

        let le_trigs = extract_triggers(&wf.voltages_v, sample_rate_hz, &le_params);
        let cfd_trigs = extract_cfd_triggers(&wf.voltages_v, sample_rate_hz, &cfd_params);

        assert_eq!(le_trigs.len(), 2);
        assert_eq!(cfd_trigs.len(), 2);

        let le_walk =
            ((le_trigs[0].timestamp_s - t1_true) - (le_trigs[1].timestamp_s - t2_true)).abs();
        let cfd_walk =
            ((cfd_trigs[0].timestamp_s - t1_true) - (cfd_trigs[1].timestamp_s - t2_true)).abs();

        assert!(le_walk > 0.35e-9);
        assert!(cfd_walk < 5.0e-12);
    }

    #[test]
    fn sipm_crosstalk_matches_geometric_excess_charge_factor_in_low_flux() {
        let sipm = SipmEffects {
            crosstalk_prob: 0.25,
            afterpulse_prob: 0.0,
            afterpulse_tau_s: 40.0e-9,
            pixel_recovery_tau_s: 20.0e-9,
            dark_count_rate_hz: 0.0,
            num_microcells: 10_000,
        };
        let det = DetectorParams {
            gain: 5.0e5,
            mean_photoelectrons: 10.0,
            gain_spread_sigma: 0.0,
            tau_rise_s: 1.0e-9,
            tau_fall_s: 30.0e-9,
            transit_time_jitter_s: 0.0,
            dark_current_a: 0.0,
            sipm_effects: Some(sipm),
        };

        let mut rng = Rng::new(999);
        let events = generate_poisson_events(&mut rng, 100_000.0, 0.05, &det);
        let base_q = det.mean_photoelectrons * det.gain * E_CHARGE.value();
        let mean_q = events.iter().map(|e| e.total_charge_c).sum::<f64>() / (events.len() as f64);

        let empirical_ecf = mean_q / base_q;
        let theoretical_ecf = sipm.theoretical_excess_charge_factor();
        assert!((empirical_ecf - theoretical_ecf).abs() / theoretical_ecf < 0.05);
    }

    #[test]
    fn dead_time_models_invert_and_paralyzable_shows_rollover() {
        let tau = 1.0e-6;
        let n_true = 200_000.0;

        let m_np = expected_measured_rate(n_true, tau, DeadTimeModel::NonParalyzable);
        let n_rec_np = reconstruct_true_rate_non_paralyzable(m_np, tau).unwrap();
        assert!((n_rec_np - n_true).abs() < 1e-6);

        let m_p = expected_measured_rate(n_true, tau, DeadTimeModel::Paralyzable);
        let (n_low, n_high) = reconstruct_true_rate_paralyzable(m_p, tau).unwrap();
        assert!((n_low - n_true).abs() < 1e-4);
        assert!(n_high > 1.0 / tau);
        let m_check = expected_measured_rate(n_high, tau, DeadTimeModel::Paralyzable);
        assert!((m_check - m_p).abs() < 1e-4);

        let det = DetectorParams::fast_pmt();
        let mut rng = Rng::new(31415);
        let duration_s = 0.02;
        let high_rate = 2.0e6;
        let events = generate_poisson_events(&mut rng, high_rate, duration_s, &det);
        let ts: Vec<f64> = events.iter().map(|e| e.arrival_time_s).collect();

        let kept_np = apply_dead_time(&ts, tau, DeadTimeModel::NonParalyzable);
        let kept_p = apply_dead_time(&ts, tau, DeadTimeModel::Paralyzable);

        let sim_m_np = (kept_np.len() as f64) / duration_s;
        let sim_m_p = (kept_p.len() as f64) / duration_s;

        let th_m_np = expected_measured_rate(high_rate, tau, DeadTimeModel::NonParalyzable);
        let th_m_p = expected_measured_rate(high_rate, tau, DeadTimeModel::Paralyzable);

        assert!((sim_m_np - th_m_np).abs() / th_m_np < 0.03);
        assert!((sim_m_p - th_m_p).abs() / th_m_p < 0.05);
        assert!(sim_m_p < 0.5 * sim_m_np);
    }

    #[test]
    fn mca_gaussian_peak_fit_recovers_centroid_and_resolution() {
        let mut rng = Rng::new(2026);
        let true_mu_v = 0.120; // 120 mV
        let true_sigma_v = 0.010; // 10 mV -> R = 23.548 / 120 = 19.62%
        let peaks: Vec<f64> = (0..2500)
            .map(|_| rng.next_normal(true_mu_v, true_sigma_v).max(0.01))
            .collect();

        let spec = compute_mca_spectrum(&peaks, 48);
        assert_eq!(spec.total_counts, 2500);
        let fit = spec
            .fit
            .expect("MCA Gaussian fit must succeed on clear peak");
        assert!(
            (fit.mean_mv - 120.0).abs() < 1.5,
            "Expected centroid ~120 mV, got {}",
            fit.mean_mv
        );
        assert!(
            (fit.sigma_mv - 10.0).abs() < 1.2,
            "Expected sigma ~10 mV, got {}",
            fit.sigma_mv
        );
        let expected_res = GAUSSIAN_FWHM_FACTOR * 10.0 / 120.0 * 100.0;
        assert!(
            (fit.resolution_pct - expected_res).abs() < 2.5,
            "Expected resolution ~{:.2}%, got {:.2}%",
            expected_res,
            fit.resolution_pct
        );
        assert!(
            fit.r_squared > 0.90,
            "Expected R^2 > 0.90, got {}",
            fit.r_squared
        );
    }

    #[test]
    fn mca_handles_empty_or_sparse_triggers_safely() {
        let empty = compute_mca_spectrum(&[], 32);
        assert_eq!(empty.total_counts, 0);
        assert!(empty.fit.is_none());

        let sparse = compute_mca_spectrum(&[0.05, 0.06], 32);
        assert_eq!(sparse.total_counts, 2);
        assert!(sparse.fit.is_none());
    }
}
