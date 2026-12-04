use phys_core::Dimension;

/// Birim stringini (SI çarpanı, SI Boyutu) çiftine çözümler.
pub fn parse_unit(symbol: &str) -> Result<(f64, Dimension), String> {
    match symbol.trim() {
        "" | "1" | "rad" | "counts" | "a.u." => Ok((1.0, Dimension::DIMENSIONLESS)),
        // Uzunluk
        "m" => Ok((1.0, Dimension::LENGTH)),
        "cm" => Ok((1e-2, Dimension::LENGTH)),
        "mm" => Ok((1e-3, Dimension::LENGTH)),
        "um" | "µm" => Ok((1e-6, Dimension::LENGTH)),
        "nm" => Ok((1e-9, Dimension::LENGTH)),
        // Kütle
        "kg" => Ok((1.0, Dimension::MASS)),
        "g" => Ok((1e-3, Dimension::MASS)),
        "mg" => Ok((1e-6, Dimension::MASS)),
        // Zaman
        "s" => Ok((1.0, Dimension::TIME)),
        "ms" => Ok((1e-3, Dimension::TIME)),
        "us" | "µs" => Ok((1e-6, Dimension::TIME)),
        "ns" => Ok((1e-9, Dimension::TIME)),
        "ps" => Ok((1e-12, Dimension::TIME)),
        // Frekans
        "Hz" => Ok((1.0, Dimension::FREQUENCY)),
        "kHz" => Ok((1e3, Dimension::FREQUENCY)),
        "MHz" => Ok((1e6, Dimension::FREQUENCY)),
        "GHz" => Ok((1e9, Dimension::FREQUENCY)),
        // Elektrik
        "V" => Ok((1.0, Dimension::VOLTAGE)),
        "mV" => Ok((1e-3, Dimension::VOLTAGE)),
        "uV" | "µV" => Ok((1e-6, Dimension::VOLTAGE)),
        "A" => Ok((1.0, Dimension::CURRENT)),
        "mA" => Ok((1e-3, Dimension::CURRENT)),
        "uA" | "µA" => Ok((1e-6, Dimension::CURRENT)),
        "nA" => Ok((1e-9, Dimension::CURRENT)),
        "Ohm" | "Ω" => Ok((1.0, Dimension::RESISTANCE)),
        "kOhm" | "kΩ" => Ok((1e3, Dimension::RESISTANCE)),
        "MOhm" | "MΩ" => Ok((1e6, Dimension::RESISTANCE)),
        "F" => Ok((1.0, Dimension::CAPACITANCE)),
        "uF" | "µF" => Ok((1e-6, Dimension::CAPACITANCE)),
        "nF" => Ok((1e-9, Dimension::CAPACITANCE)),
        "pF" => Ok((1e-12, Dimension::CAPACITANCE)),
        "C" => Ok((1.0, Dimension::CHARGE)),
        "pC" => Ok((1e-12, Dimension::CHARGE)),
        // Sıcaklık, Enerji, Kuvvet, Basınç
        "K" => Ok((1.0, Dimension::TEMPERATURE)),
        "J" => Ok((1.0, Dimension::ENERGY)),
        "eV" => Ok((1.602_176_634e-19, Dimension::ENERGY)),
        "keV" => Ok((1.602_176_634e-16, Dimension::ENERGY)),
        "MeV" => Ok((1.602_176_634e-13, Dimension::ENERGY)),
        "N" => Ok((1.0, Dimension::FORCE)),
        "Pa" => Ok((1.0, Dimension::PRESSURE)),
        "T" => Ok((1.0, Dimension::MAGNETIC_FLUX_DENSITY)),
        other => Err(format!("Bilinmeyen birim: '{}'", other)),
    }
}
