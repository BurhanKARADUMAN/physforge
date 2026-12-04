pub mod analog_gauge;
pub mod seven_seg;

pub use analog_gauge::{decode_analog_gauge, AnalogGaugeConfig, AnalogGaugeResult};
pub use seven_seg::{decode_seven_segment, DigitRead, SevenSegConfig, SevenSegResult};

/// Tip-B çözünürlük belirsizliği ile sürüklenmeden bağımsız birinci-fark Tip-A (titreşim) belirsizliğini birleştirir.
/// σ_A = std(x_i - x_{i-1}) / √2 -> lineer sinyal kaymasını gürültü sanmaz.
pub fn combine_measurement_uncertainty(window_readings: &[f64], type_b_sigma: f64) -> (f64, f64) {
    if window_readings.len() < 2 {
        return (0.0, type_b_sigma);
    }
    if window_readings.len() == 2 {
        let type_a = (window_readings[1] - window_readings[0]).abs() / std::f64::consts::SQRT_2;
        return (type_a, type_a.hypot(type_b_sigma));
    }

    let diffs: Vec<f64> = window_readings.windows(2).map(|w| w[1] - w[0]).collect();
    let m = diffs.len() as f64;
    let mean_d = diffs.iter().sum::<f64>() / m;
    let var_d = diffs.iter().map(|&d| (d - mean_d).powi(2)).sum::<f64>() / (m - 1.0);
    let type_a = (var_d / 2.0).sqrt();
    (type_a, type_a.hypot(type_b_sigma))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    fn fill_rect(rgba: &mut [u8], w: usize, x0: usize, y0: usize, x1: usize, y1: usize, rgb: [u8; 3]) {
        for y in y0..y1 {
            for x in x0..x1 {
                let idx = (y * w + x) * 4;
                rgba[idx] = rgb[0];
                rgba[idx + 1] = rgb[1];
                rgba[idx + 2] = rgb[2];
                rgba[idx + 3] = 255;
            }
        }
    }

    fn draw_synthetic_seven_seg(digits: &[char], w: usize, h: usize) -> Vec<u8> {
        let mut rgba = vec![0u8; w * h * 4];
        fill_rect(&mut rgba, w, 0, 0, w, h, [15, 20, 28]);

        let seg_map = |c: char| -> [bool; 7] {
            match c {
                '0' => [true, true, true, true, true, true, false],
                '1' => [false, true, true, false, false, false, false],
                '2' => [true, true, false, true, true, false, true],
                '3' => [true, true, true, true, false, false, true],
                '4' => [false, true, true, false, false, true, true],
                '5' => [true, false, true, true, false, true, true],
                '6' => [true, false, true, true, true, true, true],
                '7' => [true, true, true, false, false, false, false],
                '8' => [true, true, true, true, true, true, true],
                '9' => [true, true, true, true, false, true, true],
                '-' => [false, false, false, false, false, false, true],
                _ => [false; 7],
            }
        };

        let boxes: [(f64, f64, f64, f64); 7] = [
            (0.22, 0.06, 0.78, 0.18),
            (0.76, 0.16, 0.92, 0.46),
            (0.76, 0.54, 0.92, 0.84),
            (0.22, 0.82, 0.78, 0.94),
            (0.08, 0.54, 0.24, 0.84),
            (0.08, 0.16, 0.24, 0.46),
            (0.22, 0.44, 0.78, 0.56),
        ];

        let cw = (w as f64) / (digits.len() as f64);
        for (i, &ch) in digits.iter().enumerate() {
            let active = seg_map(ch);
            let x_off = (i as f64) * cw;
            for (s, &on) in active.iter().enumerate() {
                if on {
                    let (fx0, fy0, fx1, fy1) = boxes[s];
                    fill_rect(
                        &mut rgba,
                        w,
                        (x_off + fx0 * cw) as usize,
                        (fy0 * (h as f64)) as usize,
                        (x_off + fx1 * cw) as usize,
                        (fy1 * (h as f64)) as usize,
                        [60, 240, 180],
                    );
                }
            }
        }
        rgba
    }

    #[test]
    fn decodes_synthetic_four_digit_seven_segment_display() {
        let w = 240;
        let h = 100;
        let img = draw_synthetic_seven_seg(&['1', '2', '3', '4'], w, h);

        let cfg = SevenSegConfig {
            roi_x: 0,
            roi_y: 0,
            roi_w: w,
            roi_h: h,
            num_digits: 4,
            decimal_places: 2,
            bright_on_dark: true,
            allow_negative: true,
        };

        let res = decode_seven_segment(&img, w, h, &cfg);
        assert_eq!(res.text, "12.34");
        assert!((res.value.unwrap() - 12.34).abs() < 1e-9);
        assert!(res.confidence > 0.85);
    }

    #[test]
    fn decodes_negative_reading_on_seven_segment_display() {
        let w = 240;
        let h = 100;
        let img = draw_synthetic_seven_seg(&['-', '5', '0', '8'], w, h);

        let cfg = SevenSegConfig {
            roi_x: 0,
            roi_y: 0,
            roi_w: w,
            roi_h: h,
            num_digits: 4,
            decimal_places: 1,
            bright_on_dark: true,
            allow_negative: true,
        };

        let res = decode_seven_segment(&img, w, h, &cfg);
        assert!((res.value.unwrap() - (-50.8)).abs() < 1e-9);
    }

    #[test]
    fn decodes_synthetic_analog_needle_angle_within_half_unit() {
        let w = 220;
        let h = 220;
        let cx = 110.0;
        let cy = 110.0;
        let mut rgba = vec![240u8; w * h * 4];

        let target_deg = 310.5_f64;
        let rad = target_deg * PI / 180.0;
        for r in 10..85 {
            let px = (cx + (r as f64) * rad.cos()).round() as isize;
            let py = (cy + (r as f64) * rad.sin()).round() as isize;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let x = (px + dx) as usize;
                    let y = (py + dy) as usize;
                    let idx = (y * w + x) * 4;
                    rgba[idx] = 20;
                    rgba[idx + 1] = 20;
                    rgba[idx + 2] = 20;
                }
            }
        }

        let res = decode_analog_gauge(
            &rgba,
            w,
            h,
            &AnalogGaugeConfig {
                center_x: cx,
                center_y: cy,
                r_inner: 16.0,
                r_outer: 80.0,
                start_deg: 135.0,
                end_deg: 405.0,
                val_min: 0.0,
                val_max: 100.0,
                dark_needle: true,
            },
        );
        assert!((res.value - 65.0).abs() < 0.6);
    }

    #[test]
    fn drift_invariant_uncertainty_ignores_linear_trend() {
        // Sürüklenen (gürültüsüz) okuma dizisi: 10.0, 10.2, 10.4, ... -> Tip-A ≈ 0 olmalı
        let ramp: Vec<f64> = (0..15).map(|i| 10.0 + 0.2 * (i as f64)).collect();
        let (type_a, total) = combine_measurement_uncertainty(&ramp, 0.002887);
        assert!(type_a < 1e-12, "Lineer sürüklenme Tip-A gürültü üretmemeliydi: {}", type_a);
        assert!((total - 0.002887).abs() < 1e-12);
    }
}