use std::f64::consts::PI;

#[allow(clippy::too_many_arguments)]
fn add_ellipse(
    img: &mut [f64],
    n: usize,
    cx: f64,
    cy: f64,
    a: f64,
    b: f64,
    angle_deg: f64,
    val: f64,
) {
    let rad = angle_deg * PI / 180.0;
    let cos_a = rad.cos();
    let sin_a = rad.sin();
    let inv_a2 = 1.0 / (a * a);
    let inv_b2 = 1.0 / (b * b);

    for row in 0..n {
        let y = 1.0 - 2.0 * ((row as f64) + 0.5) / (n as f64);
        for col in 0..n {
            let x = -1.0 + 2.0 * ((col as f64) + 0.5) / (n as f64);
            let dx = x - cx;
            let dy = y - cy;
            let xr = dx * cos_a + dy * sin_a;
            let yr = -dx * sin_a + dy * cos_a;
            if xr * xr * inv_a2 + yr * yr * inv_b2 <= 1.0 {
                img[row * n + col] += val;
            }
        }
    }
}

/// Standart modifiye Shepp-Logan BT fantomu (normalize [0, 1]).
pub fn shepp_logan(n: usize) -> Vec<f64> {
    let mut img = vec![0.0_f64; n * n];
    // (val, a, b, cx, cy, angle_deg)
    let ellipses = [
        (1.00, 0.69, 0.92, 0.0, 0.0, 0.0),
        (-0.80, 0.6624, 0.874, 0.0, -0.0184, 0.0),
        (-0.20, 0.11, 0.31, 0.22, 0.0, -18.0),
        (-0.20, 0.16, 0.41, -0.22, 0.0, 18.0),
        (0.10, 0.21, 0.25, 0.0, 0.35, 0.0),
        (0.10, 0.046, 0.046, 0.0, 0.1, 0.0),
        (0.10, 0.046, 0.046, 0.0, -0.1, 0.0),
        (0.10, 0.046, 0.023, -0.08, -0.605, 0.0),
        (0.10, 0.023, 0.023, 0.0, -0.606, 0.0),
        (0.10, 0.023, 0.046, 0.06, -0.605, 0.0),
    ];

    for (val, a, b, cx, cy, ang) in ellipses {
        add_ellipse(&mut img, n, cx, cy, a, b, ang, val);
    }
    for v in &mut img {
        *v = v.clamp(0.0, 1.0);
    }
    img
}

/// Yüksek-Z zırhlı kasa + iç boşluk + yoğun hedef çekirdek (endüstriyel / müon tomografi testi).
pub fn high_z_cask(n: usize) -> Vec<f64> {
    let mut img = vec![0.0_f64; n * n];
    for row in 0..n {
        let y = 1.0 - 2.0 * ((row as f64) + 0.5) / (n as f64);
        for col in 0..n {
            let x = -1.0 + 2.0 * ((col as f64) + 0.5) / (n as f64);
            let ax = x.abs();
            let ay = y.abs();
            // Dış çelik/kurşun duvar
            if ax <= 0.72 && ay <= 0.62 {
                let val = if ax >= 0.56 || ay >= 0.48 {
                    0.45 // dış zırh duvarı
                } else {
                    0.08 // iç dolgu
                };
                img[row * n + col] = val;
            }
            // İçte yoğun yüksek-Z silindirik blok
            let r_core = (x + 0.18).hypot(y - 0.05);
            if r_core <= 0.17 {
                img[row * n + col] = 1.0;
            }
            // Sağda küçük hava/boşluk kusuru
            let r_void = (x - 0.28).hypot(y + 0.10);
            if r_void <= 0.12 {
                img[row * n + col] = 0.0;
            }
            // İkinci orta yoğunluklu çubuk
            let r_rod = (x - 0.10).hypot(y + 0.28);
            if r_rod <= 0.08 {
                img[row * n + col] = 0.75;
            }
        }
    }
    img
}

/// Çözünürlük ve eksik-açı artefakt testi için ızgara & nokta fantomu.
pub fn resolution_grid(n: usize) -> Vec<f64> {
    let mut img = vec![0.0_f64; n * n];
    add_ellipse(&mut img, n, 0.0, 0.0, 0.78, 0.78, 0.0, 0.15);

    // Farklı boyutlarda yüksek kontrastlı noktalar
    let dots = [
        (-0.40, 0.35, 0.12, 0.85),
        (-0.10, 0.35, 0.08, 0.85),
        (0.16, 0.35, 0.055, 0.85),
        (0.38, 0.35, 0.038, 0.85),
    ];
    for (cx, cy, r, v) in dots {
        add_ellipse(&mut img, n, cx, cy, r, r, 0.0, v);
    }

    // Yatay ve dikey çözünürlük çubukları
    for row in 0..n {
        let y = 1.0 - 2.0 * ((row as f64) + 0.5) / (n as f64);
        for col in 0..n {
            let x = -1.0 + 2.0 * ((col as f64) + 0.5) / (n as f64);
            // Sol alt: dikey çubuklar
            if (-0.52..=-0.08).contains(&x) && (-0.45..=-0.08).contains(&y) {
                let stripe = ((x + 0.52) / 0.065).floor() as i32;
                if stripe % 2 == 0 {
                    img[row * n + col] = 0.92;
                }
            }
            // Sağ alt: yatay çubuklar
            if (0.08..=0.52).contains(&x) && (-0.45..=-0.08).contains(&y) {
                let stripe = ((y + 0.45) / 0.065).floor() as i32;
                if stripe % 2 == 0 {
                    img[row * n + col] = 0.92;
                }
            }
        }
    }

    for v in &mut img {
        *v = v.clamp(0.0, 1.0);
    }
    img
}

pub fn build_phantom(preset: &str, n: usize) -> Vec<f64> {
    match preset {
        "cask" => high_z_cask(n),
        "grid" => resolution_grid(n),
        _ => shepp_logan(n),
    }
}
