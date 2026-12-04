use crate::seven_seg::luma_at;
use std::f64::consts::PI;

#[derive(Debug, Clone, Copy)]
pub struct AnalogGaugeConfig {
    pub center_x: f64,
    pub center_y: f64,
    pub r_inner: f64,
    pub r_outer: f64,
    /// Başlangıç açısı (derece, matematiksel standart: 0° = sağ, saat yönü tersine +;
    /// ekran koordinatında y aşağı olduğu için cos(θ), sin(θ) kullanılır; ör. 135° = sol-alt, 405° = sağ-alt).
    pub start_deg: f64,
    pub end_deg: f64,
    pub val_min: f64,
    pub val_max: f64,
    /// true: açık kadranda koyu ibre; false: koyu kadranda parlak ibre
    pub dark_needle: bool,
}

#[derive(Debug, Clone)]
pub struct AnalogGaugeResult {
    pub value: f64,
    pub angle_deg: f64,
    pub type_b_uncertainty: f64,
    pub confidence: f64,
}

/// Merkezden dışarı radyal tarama + parabolik alt-derece interpolasyonu ile analog ibreyi okur.
pub fn decode_analog_gauge(
    rgba: &[u8],
    width: usize,
    height: usize,
    cfg: &AnalogGaugeConfig,
) -> AnalogGaugeResult {
    let span_deg = cfg.end_deg - cfg.start_deg;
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

    // En yüksek skora sahip açıyı bul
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

    // Parabolik alt-derece interpolasyon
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
    let frac = ((angle_deg - cfg.start_deg) / span_deg).clamp(0.0, 1.0);
    let value = cfg.val_min + frac * (cfg.val_max - cfg.val_min);

    // Açısal piksel çözünürlüğünden Tip-B belirsizlik: Δθ ≈ 1 / r_outer rad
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
    }
}