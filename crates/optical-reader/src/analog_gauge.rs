use crate::seven_seg::luma_at;
use std::f64::consts::PI;

#[derive(Debug, Clone, Copy)]
pub struct AnalogGaugeConfig {
    pub center_x: f64,
    pub center_y: f64,
    pub r_inner: f64,
    pub r_outer: f64,
    /// Start angle in degrees (standard screen coords: cos(θ), sin(θ); e.g. 135° bottom-left to 405° bottom-right).
    pub start_deg: f64,
    pub end_deg: f64,
    pub val_min: f64,
    pub val_max: f64,
    /// true: dark needle on light dial; false: bright needle on dark dial.
    pub dark_needle: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct GaugeTickPoint {
    pub angle_deg: f64,
    pub value: f64,
}

#[derive(Debug, Clone)]
pub struct AnalogGaugeResult {
    pub value: f64,
    pub angle_deg: f64,
    pub type_b_uncertainty: f64,
    /// Uncalibrated heuristic needle-contrast score in `[0, 1]` (not a calibrated probability).
    pub confidence: f64,
    /// True if nonlinear piecewise tick calibration was used instead of linear scaling.
    pub used_nonlinear_calibration: bool,
}

fn interpolate_ticks(angle_deg: f64, ticks: &[GaugeTickPoint]) -> Option<f64> {
    if ticks.len() < 2 {
        return None;
    }
    let mut sorted = ticks.to_vec();
    sorted.sort_by(|a, b| a.angle_deg.total_cmp(&b.angle_deg));
    if angle_deg <= sorted[0].angle_deg {
        return Some(sorted[0].value);
    }
    if angle_deg >= sorted[sorted.len() - 1].angle_deg {
        return Some(sorted[sorted.len() - 1].value);
    }
    for pair in sorted.windows(2) {
        let a0 = pair[0].angle_deg;
        let a1 = pair[1].angle_deg;
        if angle_deg >= a0 && angle_deg <= a1 && (a1 - a0).abs() > 1e-9 {
            let t = (angle_deg - a0) / (a1 - a0);
            return Some(pair[0].value + t * (pair[1].value - pair[0].value));
        }
    }
    Some(sorted[sorted.len() - 1].value)
}

/// Decodes an analog gauge needle using radial projection + parabolic sub-degree interpolation,
/// with optional user-provided nonlinear tick calibration `(angle_deg, value)` points.
pub fn decode_analog_gauge_calibrated(
    rgba: &[u8],
    width: usize,
    height: usize,
    cfg: &AnalogGaugeConfig,
    calibration_ticks: Option<&[GaugeTickPoint]>,
) -> AnalogGaugeResult {
    let span_deg = cfg.end_deg - cfg.start_deg;
    if width == 0
        || height == 0
        || span_deg.abs() < 1e-3
        || cfg.r_outer <= cfg.r_inner
        || !cfg.center_x.is_finite()
        || !cfg.center_y.is_finite()
    {
        return AnalogGaugeResult {
            value: cfg.val_min,
            angle_deg: cfg.start_deg,
            type_b_uncertainty: 0.0,
            confidence: 0.0,
            used_nonlinear_calibration: false,
        };
    }

    let step_deg = 0.5_f64;
    let n_steps = ((span_deg.abs() / step_deg).round() as usize).max(4);
    let dir = if span_deg >= 0.0 { 1.0 } else { -1.0 };

    let r_samples = ((cfg.r_outer - cfg.r_inner).max(6.0).round() as usize).min(120);
    let mut scores = Vec::with_capacity(n_steps + 1);

    for k in 0..=n_steps {
        let deg = cfg.start_deg + dir * (k as f64) * step_deg;
        let rad = deg * PI / 180.0;
        let cos_a = rad.cos();
        let sin_a = rad.sin();

        let mut acc = 0.0;
        let mut cnt = 0usize;
        for r_i in 0..r_samples {
            let r = cfg.r_inner
                + (cfg.r_outer - cfg.r_inner) * ((r_i as f64) / ((r_samples - 1).max(1) as f64));
            let px = (cfg.center_x + r * cos_a).round() as isize;
            let py = (cfg.center_y + r * sin_a).round() as isize;
            if px >= 0 && py >= 0 && (px as usize) < width && (py as usize) < height {
                let l = luma_at(rgba, width, height, px as usize, py as usize);
                acc += if cfg.dark_needle { 1.0 - l } else { l };
                cnt += 1;
            }
        }
        scores.push(if cnt > 0 { acc / (cnt as f64) } else { 0.0 });
    }

    let mut best_k = 0usize;
    let mut best_s = f64::NEG_INFINITY;
    let mut sum_s = 0.0;
    for (k, &s) in scores.iter().enumerate() {
        sum_s += s;
        if s > best_s {
            best_s = s;
            best_k = k;
        }
    }
    let mean_s = sum_s / (scores.len() as f64);

    let mut sub_offset = 0.0;
    if best_k > 0 && best_k + 1 < scores.len() {
        let y0 = scores[best_k - 1];
        let y1 = scores[best_k];
        let y2 = scores[best_k + 1];
        let denom = y0 - 2.0 * y1 + y2;
        if denom.abs() > 1e-9 {
            sub_offset = (0.5 * (y0 - y2) / denom).clamp(-0.5, 0.5);
        }
    }

    let angle_deg = cfg.start_deg + dir * ((best_k as f64) + sub_offset) * step_deg;
    let (value, used_nonlinear_calibration) =
        match calibration_ticks.and_then(|ticks| interpolate_ticks(angle_deg, ticks)) {
            Some(v) => (v, true),
            None => {
                let frac = ((angle_deg - cfg.start_deg) / span_deg).clamp(0.0, 1.0);
                (cfg.val_min + frac * (cfg.val_max - cfg.val_min), false)
            }
        };

    // Angular pixel quantization Type-B uncertainty assuming uniform error over Δθ = max(1/r_outer, step):
    let angular_res_deg = (1.0 / cfg.r_outer.max(10.0)) * (180.0 / PI);
    let value_step = ((cfg.val_max - cfg.val_min).abs() / span_deg.abs().max(1.0))
        * angular_res_deg.max(step_deg);
    let type_b_uncertainty = value_step / 12.0_f64.sqrt();

    let confidence = ((best_s - mean_s) / 0.25).clamp(0.0, 1.0);

    AnalogGaugeResult {
        value,
        angle_deg,
        type_b_uncertainty,
        confidence,
        used_nonlinear_calibration,
    }
}

/// Backward-compatible linear analog gauge decoder.
pub fn decode_analog_gauge(
    rgba: &[u8],
    width: usize,
    height: usize,
    cfg: &AnalogGaugeConfig,
) -> AnalogGaugeResult {
    decode_analog_gauge_calibrated(rgba, width, height, cfg, None)
}
