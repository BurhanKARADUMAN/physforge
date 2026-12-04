/// RGBA tamponundan (x, y) koordinatındaki gri ton parlaklığını [0.0, 1.0] aralığında döner.
pub fn luma_at(rgba: &[u8], width: usize, height: usize, x: usize, y: usize) -> f64 {
    if x >= width || y >= height {
        return 0.0;
    }
    let idx = (y * width + x) * 4;
    if idx + 2 >= rgba.len() {
        return 0.0;
    }
    let r = rgba[idx] as f64;
    let g = rgba[idx + 1] as f64;
    let b = rgba[idx + 2] as f64;
    (0.299 * r + 0.587 * g + 0.114 * b) / 255.0
}

#[derive(Debug, Clone, Copy)]
pub struct SevenSegConfig {
    /// ROI dikdörtgeni (piksel)
    pub roi_x: usize,
    pub roi_y: usize,
    pub roi_w: usize,
    pub roi_h: usize,
    /// Ekrandaki basamak kutusu sayısı (ör. 4)
    pub num_digits: usize,
    /// Sağdan kaç basamak ondalık (ör. 2 -> XX.XX)
    pub decimal_places: u32,
    /// true: koyu arka planda parlak LED/VFD; false: açık arka planda koyu LCD
    pub bright_on_dark: bool,
    /// İlk basamakta eksi işareti olabilir mi?
    pub allow_negative: bool,
}

#[derive(Debug, Clone)]
pub struct DigitRead {
    pub character: char,
    pub confidence: f64,
    pub segment_scores: [f64; 7],
    pub mask: u8,
}

#[derive(Debug, Clone)]
pub struct SevenSegResult {
    pub value: Option<f64>,
    pub text: String,
    pub resolution_step: f64,
    pub type_b_uncertainty: f64,
    pub confidence: f64,
    pub digits: Vec<DigitRead>,
}

/// Standart 7-segment şablonları: bit sırası [a, b, c, d, e, f, g] (bit 0 = a .. bit 6 = g)
///   --a--
///  f|   |b
///   --g--
///  e|   |c
///   --d--
const TEMPLATES: [(char, [f64; 7]); 12] = [
    ('0', [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0]),
    ('1', [0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0]),
    ('2', [1.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0]),
    ('3', [1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 1.0]),
    ('4', [0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 1.0]),
    ('5', [1.0, 0.0, 1.0, 1.0, 0.0, 1.0, 1.0]),
    ('6', [1.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0]),
    ('7', [1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0]),
    ('8', [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0]),
    ('9', [1.0, 1.0, 1.0, 1.0, 0.0, 1.0, 1.0]),
    ('-', [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0]),
    (' ', [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
];

/// Bir basamak kutusu içindeki 7 segmentin göreli örnekleme bölgeleri: (x0, y0, x1, y1)
const SEG_BOXES: [(f64, f64, f64, f64); 7] = [
    (0.26, 0.05, 0.74, 0.19), // a (üst)
    (0.75, 0.17, 0.92, 0.45), // b (sağ-üst)
    (0.75, 0.55, 0.92, 0.83), // c (sağ-alt)
    (0.26, 0.81, 0.74, 0.95), // d (alt)
    (0.08, 0.55, 0.25, 0.83), // e (sol-alt)
    (0.08, 0.17, 0.25, 0.45), // f (sol-üst)
    (0.26, 0.43, 0.74, 0.57), // g (orta)
];

#[allow(clippy::too_many_arguments)]
fn box_mean_intensity(
    rgba: &[u8],
    width: usize,
    height: usize,
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
    bright_on_dark: bool,
) -> f64 {
    let x_end = x1.max(x0 + 1).min(width);
    let y_end = y1.max(y0 + 1).min(height);
    let mut sum = 0.0;
    let mut count = 0usize;
    for y in y0..y_end {
        for x in x0..x_end {
            let l = luma_at(rgba, width, height, x, y);
            sum += if bright_on_dark { l } else { 1.0 - l };
            count += 1;
        }
    }
    if count == 0 {
        0.0
    } else {
        sum / (count as f64)
    }
}

/// Verilen RGBA karesinden ROI içindeki 7-segment dijital ekranı çözümler.
pub fn decode_seven_segment(
    rgba: &[u8],
    width: usize,
    height: usize,
    cfg: &SevenSegConfig,
) -> SevenSegResult {
    let n_digits = cfg.num_digits.clamp(1, 8);
    let resolution_step = 10.0_f64.powi(-(cfg.decimal_places as i32));
    let type_b_uncertainty = resolution_step / 12.0_f64.sqrt();

    if width == 0 || height == 0 || cfg.roi_w < n_digits * 6 || cfg.roi_h < 12 {
        return SevenSegResult {
            value: None,
            text: String::new(),
            resolution_step,
            type_b_uncertainty,
            confidence: 0.0,
            digits: Vec::new(),
        };
    }

    let rx0 = cfg.roi_x.min(width.saturating_sub(1));
    let ry0 = cfg.roi_y.min(height.saturating_sub(1));
    let rx1 = (cfg.roi_x + cfg.roi_w).min(width);
    let ry1 = (cfg.roi_y + cfg.roi_h).min(height);
    let rw = rx1.saturating_sub(rx0);
    let rh = ry1.saturating_sub(ry0);

    // 1. ROI genel parlaklık dinamik aralığını bul (5. ve 95. yüzdelik yaklaşımı için 64 kutulu histogram)
    let mut hist = [0u32; 64];
    let mut total_px = 0u32;
    for y in (ry0..ry1).step_by(2) {
        for x in (rx0..rx1).step_by(2) {
            let l = luma_at(rgba, width, height, x, y);
            let intensity = if cfg.bright_on_dark { l } else { 1.0 - l };
            let b = ((intensity * 63.0).round() as usize).min(63);
            hist[b] += 1;
            total_px += 1;
        }
    }

    let percentile = |q: f64| -> f64 {
        let target = (total_px as f64 * q) as u32;
        let mut acc = 0u32;
        for (i, &c) in hist.iter().enumerate() {
            acc += c;
            if acc >= target {
                return (i as f64) / 63.0;
            }
        }
        1.0
    };

    let bg_level = percentile(0.15);
    let fg_level = percentile(0.97);
    let contrast = (fg_level - bg_level).max(0.08);

    // 2. Her basamak kutusunu çözümle
    let cell_w = (rw as f64) / (n_digits as f64);
    let mut digits = Vec::with_capacity(n_digits);

    for d_idx in 0..n_digits {
        let cx0 = rx0 as f64 + (d_idx as f64) * cell_w;
        let mut scores = [0.0_f64; 7];
        let mut mask = 0u8;

        for (s_idx, &(fx0, fy0, fx1, fy1)) in SEG_BOXES.iter().enumerate() {
            let sx0 = (cx0 + fx0 * cell_w).round() as usize;
            let sx1 = (cx0 + fx1 * cell_w).round() as usize;
            let sy0 = (ry0 as f64 + fy0 * (rh as f64)).round() as usize;
            let sy1 = (ry0 as f64 + fy1 * (rh as f64)).round() as usize;

            let raw =
                box_mean_intensity(rgba, width, height, sx0, sy0, sx1, sy1, cfg.bright_on_dark);
            let norm = ((raw - bg_level) / contrast).clamp(0.0, 1.0);
            scores[s_idx] = norm;
            if norm > 0.45 {
                mask |= 1 << s_idx;
            }
        }

        // En yakın 7-segment şablonunu bul (L2 mesafe)
        let mut best_char = ' ';
        let mut best_dist = f64::INFINITY;
        let mut second_dist = f64::INFINITY;

        for &(ch, tmpl) in &TEMPLATES {
            if ch == '-' && (!cfg.allow_negative || d_idx > 0) {
                continue;
            }
            // Son basamak boşluk olmasın
            if ch == ' ' && d_idx == n_digits - 1 {
                continue;
            }
            let dist_sq: f64 = scores
                .iter()
                .zip(tmpl.iter())
                .map(|(&s, &t)| (s - t) * (s - t))
                .sum();
            let dist = dist_sq.sqrt();
            if dist < best_dist {
                second_dist = best_dist;
                best_dist = dist;
                best_char = ch;
            } else if dist < second_dist {
                second_dist = dist;
            }
        }

        // Güven skoru: şablon yakınlığı + ikinci en iyi adaydan ayrışma marjı
        let fit_score = (1.0 - best_dist / 1.5).clamp(0.0, 1.0);
        let margin_score = ((second_dist - best_dist) / 0.7).clamp(0.0, 1.0);
        let contrast_factor = ((fg_level - bg_level) / 0.25).clamp(0.0, 1.0);
        let confidence = (0.55 * fit_score + 0.45 * margin_score) * contrast_factor;

        digits.push(DigitRead {
            character: best_char,
            confidence,
            segment_scores: scores,
            mask,
        });
    }

    // 3. Karakter dizisini sayıya dönüştür
    let mut sign = 1.0_f64;
    let mut raw_int: i64 = 0;
    let mut has_digit = false;
    let mut text = String::new();

    for (idx, d) in digits.iter().enumerate() {
        if cfg.decimal_places > 0 && idx == n_digits.saturating_sub(cfg.decimal_places as usize) {
            if text.is_empty() || text == "-" {
                text.push('0');
            }
            text.push('.');
        }
        match d.character {
            '-' => {
                sign = -1.0;
                text.push('-');
            }
            '0'..='9' => {
                has_digit = true;
                raw_int = raw_int * 10 + ((d.character as u8 - b'0') as i64);
                text.push(d.character);
            }
            _ => {}
        }
    }

    let value = if has_digit {
        Some(sign * (raw_int as f64) * resolution_step)
    } else {
        None
    };

    let mean_conf = digits.iter().map(|d| d.confidence).sum::<f64>() / (digits.len() as f64);

    SevenSegResult {
        value,
        text,
        resolution_step,
        type_b_uncertainty,
        confidence: mean_conf,
        digits,
    }
}
