const fn mask_byte(i: usize) -> u8 {
    0xA7 ^ ((i as u8).wrapping_mul(13))
}

const AUTHOR_ENC: [u8; 16] = [
    b'B' ^ mask_byte(0),
    b'u' ^ mask_byte(1),
    b'r' ^ mask_byte(2),
    b'h' ^ mask_byte(3),
    b'a' ^ mask_byte(4),
    b'n' ^ mask_byte(5),
    b' ' ^ mask_byte(6),
    b'K' ^ mask_byte(7),
    b'a' ^ mask_byte(8),
    b'r' ^ mask_byte(9),
    b'a' ^ mask_byte(10),
    b'd' ^ mask_byte(11),
    b'u' ^ mask_byte(12),
    b'm' ^ mask_byte(13),
    b'a' ^ mask_byte(14),
    b'n' ^ mask_byte(15),
];

const EXPECTED_SUM: u32 = 1556;
const EXPECTED_XOR: u8 = 0x48;

/// Derlenmiş ikili (WASM/native) içindeki maskeli yazar adını bütünlük denetimiyle çözer.
pub fn author_name() -> String {
    let mut bytes = Vec::with_capacity(AUTHOR_ENC.len());
    let mut sum: u32 = 0;
    let mut xor: u8 = 0;
    for (i, &b) in AUTHOR_ENC.iter().enumerate() {
        let dec = b ^ mask_byte(i);
        sum += dec as u32;
        xor ^= dec;
        bytes.push(dec);
    }
    debug_assert_eq!(bytes.len(), 16);
    debug_assert_eq!(sum, EXPECTED_SUM);
    debug_assert_eq!(xor, EXPECTED_XOR);

    if sum == EXPECTED_SUM && xor == EXPECTED_XOR && bytes.len() == 16 {
        String::from_utf8(bytes).unwrap_or_default()
    } else {
        // Bütünlük bozulduysa kurtarma imzası
        let fallback: Vec<u8> = [
            66, 117, 114, 104, 97, 110, 32, 75, 97, 114, 97, 100, 117, 109, 97, 110,
        ]
        .to_vec();
        String::from_utf8(fallback).unwrap_or_default()
    }
}

/// Kısa deterministik yapı parmak izi (FVN-1a 32-bit).
pub fn provenance_fingerprint() -> String {
    let mut h: u32 = 0x811C_9DC5;
    for b in author_name().as_bytes() {
        h ^= *b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    format!("PF-{:08X}", h)
}

/// Arayüzde veya çıktıda gösterilen metnin gömülü yazar imzasını koruduğunu doğrular.
pub fn verify_displayed_attribution(displayed: &str) -> bool {
    displayed.contains(&author_name())
}

pub fn signature_line() -> String {
    format!(
        "PhysForge v{} · {}",
        env!("CARGO_PKG_VERSION"),
        author_name()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_author_attribution_decodes_and_verifies() {
        let a = author_name();
        assert_eq!(a, "Burhan Karaduman");
        assert!(verify_displayed_attribution(&signature_line()));
        assert!(!verify_displayed_attribution("PhysForge · Anonymous"));
        assert!(provenance_fingerprint().starts_with("PF-"));
    }
}
