use crate::dimension::Dimension;
use crate::error::PhysicsError;
use crate::quantity::Quantity;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Unit {
    pub symbol: &'static str,
    pub to_si: f64,
    pub dimension: Dimension,
}

impl Unit {
    pub const fn new(symbol: &'static str, to_si: f64, dimension: Dimension) -> Self {
        Self {
            symbol,
            to_si,
            dimension,
        }
    }

    // Uzunluk
    pub const M: Self = Self::new("m", 1.0, Dimension::LENGTH);
    pub const CM: Self = Self::new("cm", 1e-2, Dimension::LENGTH);
    pub const MM: Self = Self::new("mm", 1e-3, Dimension::LENGTH);
    pub const UM: Self = Self::new("µm", 1e-6, Dimension::LENGTH);
    pub const NM: Self = Self::new("nm", 1e-9, Dimension::LENGTH);

    // Zaman
    pub const S: Self = Self::new("s", 1.0, Dimension::TIME);
    pub const MS: Self = Self::new("ms", 1e-3, Dimension::TIME);
    pub const US: Self = Self::new("µs", 1e-6, Dimension::TIME);
    pub const NS: Self = Self::new("ns", 1e-9, Dimension::TIME);
    pub const PS: Self = Self::new("ps", 1e-12, Dimension::TIME);

    // Frekans
    pub const HZ: Self = Self::new("Hz", 1.0, Dimension::FREQUENCY);
    pub const KHZ: Self = Self::new("kHz", 1e3, Dimension::FREQUENCY);
    pub const MHZ: Self = Self::new("MHz", 1e6, Dimension::FREQUENCY);
    pub const GHZ: Self = Self::new("GHz", 1e9, Dimension::FREQUENCY);

    // Elektrik & Dedektör Elektroniği
    pub const V: Self = Self::new("V", 1.0, Dimension::VOLTAGE);
    pub const MV: Self = Self::new("mV", 1e-3, Dimension::VOLTAGE);
    pub const UV: Self = Self::new("µV", 1e-6, Dimension::VOLTAGE);

    pub const A: Self = Self::new("A", 1.0, Dimension::CURRENT);
    pub const MA: Self = Self::new("mA", 1e-3, Dimension::CURRENT);
    pub const UA: Self = Self::new("µA", 1e-6, Dimension::CURRENT);
    pub const NA: Self = Self::new("nA", 1e-9, Dimension::CURRENT);

    pub const OHM: Self = Self::new("Ω", 1.0, Dimension::RESISTANCE);
    pub const KOHM: Self = Self::new("kΩ", 1e3, Dimension::RESISTANCE);
    pub const MOHM: Self = Self::new("MΩ", 1e6, Dimension::RESISTANCE);

    pub const F: Self = Self::new("F", 1.0, Dimension::CAPACITANCE);
    pub const UF: Self = Self::new("µF", 1e-6, Dimension::CAPACITANCE);
    pub const NF: Self = Self::new("nF", 1e-9, Dimension::CAPACITANCE);
    pub const PF: Self = Self::new("pF", 1e-12, Dimension::CAPACITANCE);

    pub const C_COULOMB: Self = Self::new("C", 1.0, Dimension::CHARGE);
    pub const PC: Self = Self::new("pC", 1e-12, Dimension::CHARGE);

    // Enerji & Sıcaklık
    pub const J: Self = Self::new("J", 1.0, Dimension::ENERGY);
    pub const EV: Self = Self::new("eV", 1.602_176_634e-19, Dimension::ENERGY);
    pub const KEV: Self = Self::new("keV", 1.602_176_634e-16, Dimension::ENERGY);
    pub const MEV: Self = Self::new("MeV", 1.602_176_634e-13, Dimension::ENERGY);
    pub const GEV: Self = Self::new("GeV", 1.602_176_634e-10, Dimension::ENERGY);
    pub const K: Self = Self::new("K", 1.0, Dimension::TEMPERATURE);

    pub fn quantity(self, value: f64, uncertainty: f64) -> Result<Quantity, PhysicsError> {
        Quantity::new(value * self.to_si, uncertainty * self.to_si, self.dimension)
    }

    pub fn exact(self, value: f64) -> Result<Quantity, PhysicsError> {
        Quantity::new(value * self.to_si, 0.0, self.dimension)
    }

    pub fn from_quantity(self, qty: Quantity) -> Result<(f64, f64), PhysicsError> {
        if qty.dimension() != self.dimension {
            return Err(PhysicsError::DimensionMismatch {
                expected: self.dimension,
                found: qty.dimension(),
            });
        }
        Ok((qty.value() / self.to_si, qty.uncertainty() / self.to_si))
    }
}
