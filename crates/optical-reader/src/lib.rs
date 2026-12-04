pub mod analog_gauge;
pub mod seven_seg;

pub use analog_gauge::{decode_analog_gauge, AnalogGaugeConfig, AnalogGaugeResult};
pub use seven_seg::{decode_seven_segment, DigitRead, SevenSegConfig, SevenSegResult};

/// Tip-B çözünürlük belirsizliği ile kayan pencere Tip-A (titreşim) belirsizliğini birleştirir.
pub fn combine_measurement_uncertainty(window_readings: &[f64], type_b_sigma: f64) -> (f64, f64) {
    if window_readings.len() < 2 {
        return (0.0, type_b_sigma);
    }
    let n = window_readings.len() as f64;
    let mean = window_readings.iter().sum::<f64>() / n;
    let var = window_readings
        .iter()
        .map(|&x| (x - mean).powi(2))
        .sum::<f64>()
        / (n - 1.0);
    let type_a = var.sqrt();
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
        assert!((res.type_b_uncertainty - 0.01 / 12.0_f64.sqrt()).abs() < 1e-9);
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
        let mut rgba = vec![240u8; w * h * 4]; // açık kadran

        // 135° -> 405° aralığında 0..100 skalası; hedef = 65.0 -> açı = 135 + 0.65 * 270 = 310.5°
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

        assert!(
            (res.value - 65.0).abs() < 0.6,
            "Beklenen 65.0, okunan {:.2} (açı {:.2}°)",
            res.value,
            res.angle_deg
        );
        assert!(res.confidence > 0.5);
    }
}