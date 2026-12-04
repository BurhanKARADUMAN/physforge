#[derive(Debug, Clone, Copy)]
pub struct ChannelStats {
    pub mean: f64,
    pub rms_ac: f64,
    pub min: f64,
    pub max: f64,
    pub vpp: f64,
}

pub fn compute_channel_stats(samples: &[f64]) -> ChannelStats {
    if samples.is_empty() {
        return ChannelStats {
            mean: 0.0,
            rms_ac: 0.0,
            min: 0.0,
            max: 0.0,
            vpp: 0.0,
        };
    }
    let n = samples.len() as f64;
    let mut sum = 0.0;
    let mut min_v = f64::INFINITY;
    let mut max_v = f64::NEG_INFINITY;
    for &x in samples {
        sum += x;
        if x < min_v {
            min_v = x;
        }
        if x > max_v {
            max_v = x;
        }
    }
    let mean = sum / n;
    let var = samples.iter().map(|&x| (x - mean).powi(2)).sum::<f64>() / n;
    ChannelStats {
        mean,
        rms_ac: var.sqrt(),
        min: min_v,
        max: max_v,
        vpp: max_v - min_v,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Peak {
    pub index: usize,
    pub time_s: f64,
    pub amplitude: f64,
}

/// Yerel maksimum + minimum genlik + minimum mesafe baskılamalı tepe yakalayıcı.
pub fn detect_peaks(
    samples: &[f64],
    sample_rate_hz: f64,
    min_height: f64,
    min_distance_samples: usize,
) -> Vec<Peak> {
    if samples.len() < 3 || sample_rate_hz <= 0.0 {
        return Vec::new();
    }

    let mut candidates = Vec::new();
    for i in 1..(samples.len() - 1) {
        let y = samples[i];
        if y >= min_height && y > samples[i - 1] && y >= samples[i + 1] {
            candidates.push(Peak {
                index: i,
                time_s: (i as f64) / sample_rate_hz,
                amplitude: y,
            });
        }
    }

    if min_distance_samples <= 1 || candidates.len() <= 1 {
        return candidates;
    }

    // En yüksek tepeleri koruyarak minimum mesafe içinde kalan ikincilleri baskıla
    let mut by_amp = candidates.clone();
    by_amp.sort_by(|a, b| b.amplitude.total_cmp(&a.amplitude));

    let mut kept: Vec<Peak> = Vec::new();
    for cand in by_amp {
        let too_close = kept
            .iter()
            .any(|k| k.index.abs_diff(cand.index) < min_distance_samples);
        if !too_close {
            kept.push(cand);
        }
    }
    kept.sort_by_key(|p| p.index);
    kept
}

/// İki kanal tepe zamanları arasında |t2 - t1| <= window_s eşzamanlılık sayısını döner.
pub fn count_peak_coincidences(ch1_peaks: &[Peak], ch2_peaks: &[Peak], window_s: f64) -> usize {
    let mut j_start = 0usize;
    let mut count = 0usize;
    for p1 in ch1_peaks {
        while j_start < ch2_peaks.len() && ch2_peaks[j_start].time_s < p1.time_s - window_s {
            j_start += 1;
        }
        let mut j = j_start;
        while j < ch2_peaks.len() && ch2_peaks[j].time_s <= p1.time_s + window_s {
            count += 1;
            j += 1;
        }
    }
    count
}

#[derive(Debug, Clone)]
pub struct CrossCorrelation {
    pub lags_ms: Vec<f64>,
    pub values: Vec<f64>,
    pub best_lag_samples: isize,
    pub best_lag_ms: f64,
    pub peak_corr: f64,
}

/// İki kanal arasında normalize çapraz korelasyon R_12(lag) = corr(ch1[i], ch2[i + lag]).
/// Pozitif best_lag_ms, Kanal 2'nin Kanal 1'den o kadar ms geride (gecikmeli) olduğunu gösterir.
pub fn cross_correlate(
    ch1: &[f64],
    ch2: &[f64],
    max_lag_samples: usize,
    sample_rate_hz: f64,
) -> CrossCorrelation {
    let n = ch1.len().min(ch2.len());
    if n < 8 || sample_rate_hz <= 0.0 {
        return CrossCorrelation {
            lags_ms: Vec::new(),
            values: Vec::new(),
            best_lag_samples: 0,
            best_lag_ms: 0.0,
            peak_corr: 0.0,
        };
    }

    let max_lag = max_lag_samples.min(n / 4).max(1) as isize;
    let m1 = ch1[..n].iter().sum::<f64>() / (n as f64);
    let m2 = ch2[..n].iter().sum::<f64>() / (n as f64);
    let c1: Vec<f64> = ch1[..n].iter().map(|&x| x - m1).collect();
    let c2: Vec<f64> = ch2[..n].iter().map(|&x| x - m2).collect();

    let norm1 = c1.iter().map(|&x| x * x).sum::<f64>().sqrt();
    let norm2 = c2.iter().map(|&x| x * x).sum::<f64>().sqrt();
    let denom = (norm1 * norm2).max(1e-18);

    let mut lags_ms = Vec::with_capacity((2 * max_lag + 1) as usize);
    let mut values = Vec::with_capacity((2 * max_lag + 1) as usize);
    let mut best_lag_samples = 0isize;
    let mut peak_corr = -2.0_f64;

    for lag in -max_lag..=max_lag {
        let mut dot = 0.0;
        let i_start = (-lag).max(0) as usize;
        let i_end = ((n as isize) - lag.max(0)) as usize;
        for (i, &v1) in c1.iter().enumerate().take(i_end).skip(i_start) {
            let j = ((i as isize) + lag) as usize;
            dot += v1 * c2[j];
        }
        let r = (dot / denom).clamp(-1.0, 1.0);
        let lag_ms = (lag as f64) * 1000.0 / sample_rate_hz;
        lags_ms.push(lag_ms);
        values.push(r);

        if r > peak_corr {
            peak_corr = r;
            best_lag_samples = lag;
        }
    }

    CrossCorrelation {
        lags_ms,
        values,
        best_lag_samples,
        best_lag_ms: (best_lag_samples as f64) * 1000.0 / sample_rate_hz,
        peak_corr,
    }
}
