use phys_core::Dimension;
use std::collections::HashMap;

/// "m/s^2", "kg*m^2/s^2", "N/m", "J/K", "1" gibi birim ifadelerini `Dimension`'a çevirir.
pub fn parse_dim_spec(spec: &str) -> Result<Dimension, String> {
    let trimmed = spec.trim();
    if trimmed.is_empty() || trimmed == "1" || trimmed == "dimensionless" {
        return Ok(Dimension::DIMENSIONLESS);
    }

    let atom_dim = |sym: &str| -> Result<Dimension, String> {
        match sym {
            "1" | "rad" => Ok(Dimension::DIMENSIONLESS),
            "m" | "cm" | "mm" | "nm" | "L" => Ok(Dimension::LENGTH),
            "kg" | "g" | "M" => Ok(Dimension::MASS),
            "s" | "ms" | "us" | "ns" => Ok(Dimension::TIME),
            "A" | "mA" => Ok(Dimension::CURRENT),
            "K" => Ok(Dimension::TEMPERATURE),
            "mol" => Ok(Dimension::AMOUNT),
            "cd" => Ok(Dimension::LUMINOUS_INTENSITY),
            "Hz" | "kHz" | "MHz" => Ok(Dimension::FREQUENCY),
            "N" => Ok(Dimension::FORCE),
            "J" | "eV" | "keV" | "MeV" => Ok(Dimension::ENERGY),
            "W" => Ok(Dimension::POWER),
            "Pa" => Ok(Dimension::PRESSURE),
            "C" => Ok(Dimension::CHARGE),
            "V" | "mV" => Ok(Dimension::VOLTAGE),
            "Ohm" | "Ω" => Ok(Dimension::RESISTANCE),
            "F" | "pF" | "nF" | "uF" => Ok(Dimension::CAPACITANCE),
            "H" => Ok(Dimension::INDUCTANCE),
            "T" => Ok(Dimension::MAGNETIC_FLUX_DENSITY),
            other => Err(format!("Bilinmeyen boyut birimi: '{}'", other)),
        }
    };

    let mut total = Dimension::DIMENSIONLESS;
    let mut divide_mode = false;
    let mut token = String::new();

    let apply_token = |tok: &str, div: bool, acc: &mut Dimension| -> Result<(), String> {
        let t = tok.trim();
        if t.is_empty() {
            return Ok(());
        }
        let (base, pow) = if let Some((b, p)) = t.split_once('^') {
            let p_clean = p.trim().trim_matches(|c| c == '{' || c == '}');
            let exp: i8 = p_clean
                .parse()
                .map_err(|_| format!("Geçersiz boyut üssü: '{}'", p_clean))?;
            (b.trim(), exp)
        } else {
            (t, 1i8)
        };
        let d = atom_dim(base)?.powi(pow);
        *acc = if div { *acc / d } else { *acc * d };
        Ok(())
    };

    for ch in trimmed.chars() {
        match ch {
            '*' | '·' | ' ' => {
                apply_token(&token, divide_mode, &mut total)?;
                token.clear();
            }
            '/' => {
                apply_token(&token, divide_mode, &mut total)?;
                token.clear();
                divide_mode = true;
            }
            _ => token.push(ch),
        }
    }
    apply_token(&token, divide_mode, &mut total)?;
    Ok(total)
}

#[derive(Debug, Clone)]
pub struct SymbolTable {
    builtins: HashMap<String, Dimension>,
    custom: HashMap<String, Dimension>,
}

impl Default for SymbolTable {
    fn default() -> Self {
        Self::new()
    }
}

impl SymbolTable {
    pub fn new() -> Self {
        let mut b = HashMap::new();
        // Boyutsuz sabitler ve açılar
        for s in [
            "pi", "\\pi", "n", "N", "Z", "\\theta", "\\phi", "\\alpha", "\\beta", "\\gamma",
            "\\eta",
        ] {
            b.insert(s.to_string(), Dimension::DIMENSIONLESS);
        }

        // Temel fizik sabitleri
        b.insert("c".into(), Dimension::VELOCITY);
        b.insert("h".into(), Dimension::ACTION);
        b.insert("\\hbar".into(), Dimension::ACTION);
        b.insert("hbar".into(), Dimension::ACTION);
        b.insert("k_B".into(), Dimension::new(2, 1, -2, 0, -1, 0, 0));
        b.insert("G".into(), Dimension::new(3, -1, -2, 0, 0, 0, 0));
        b.insert("\\epsilon_0".into(), Dimension::new(-3, -1, 4, 2, 0, 0, 0));
        b.insert("eps_0".into(), Dimension::new(-3, -1, 4, 2, 0, 0, 0));
        b.insert("\\mu_0".into(), Dimension::new(1, 1, -2, -2, 0, 0, 0));
        b.insert("mu_0".into(), Dimension::new(1, 1, -2, -2, 0, 0, 0));
        b.insert("e".into(), Dimension::CHARGE);
        b.insert("m_e".into(), Dimension::MASS);
        b.insert("m_p".into(), Dimension::MASS);

        // Mekanik
        for s in ["m", "M"] {
            b.insert(s.into(), Dimension::MASS);
        }
        for s in [
            "x", "y", "z", "r", "d", "l", "L", "s", "\\lambda", "h_0", "A_0",
        ] {
            b.insert(s.into(), Dimension::LENGTH);
        }
        b.insert("A".into(), Dimension::AREA);
        b.insert("Vol".into(), Dimension::VOLUME);
        for s in ["t", "\\tau"] {
            b.insert(s.into(), Dimension::TIME);
        }
        b.insert("T".into(), Dimension::TIME); // Termodinamik için @dim T: K ile geçersiz kılınabilir
        for s in ["f", "\\nu", "\\omega"] {
            b.insert(s.into(), Dimension::FREQUENCY);
        }
        for s in ["v", "u"] {
            b.insert(s.into(), Dimension::VELOCITY);
        }
        for s in ["a", "g"] {
            b.insert(s.into(), Dimension::ACCELERATION);
        }
        b.insert("p".into(), Dimension::MOMENTUM);
        b.insert("F".into(), Dimension::FORCE);
        for s in ["E", "K", "U", "W"] {
            b.insert(s.into(), Dimension::ENERGY);
        }
        b.insert("P".into(), Dimension::POWER);
        b.insert("k".into(), Dimension::new(-1, 0, 0, 0, 0, 0, 0)); // Dalga sayısı [m^-1]
        b.insert("\\rho".into(), Dimension::new(-3, 1, 0, 0, 0, 0, 0)); // Kütle yoğunluğu [kg/m^3]

        // Elektromanyetizma & Devre
        for s in ["q", "Q"] {
            b.insert(s.into(), Dimension::CHARGE);
        }
        b.insert("I".into(), Dimension::CURRENT);
        b.insert("V".into(), Dimension::VOLTAGE);
        b.insert("R".into(), Dimension::RESISTANCE);
        b.insert("C".into(), Dimension::CAPACITANCE);
        b.insert("B".into(), Dimension::MAGNETIC_FLUX_DENSITY);

        Self {
            builtins: b,
            custom: HashMap::new(),
        }
    }

    pub fn set_custom(&mut self, symbol: &str, dim: Dimension) {
        self.custom.insert(symbol.trim().to_string(), dim);
    }

    pub fn lookup(&self, symbol: &str) -> Option<Dimension> {
        if let Some(&d) = self.custom.get(symbol) {
            return Some(d);
        }
        if let Some(&d) = self.builtins.get(symbol) {
            return Some(d);
        }
        // Alt indis kalıtımı: m_1 -> m, v_0 -> v, R_f -> R, E_k -> E
        if let Some((base, _)) = symbol.split_once('_') {
            if let Some(&d) = self.custom.get(base) {
                return Some(d);
            }
            if let Some(&d) = self.builtins.get(base) {
                return Some(d);
            }
        }
        None
    }
}
