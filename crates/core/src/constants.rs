//! Fundamental physical constants with traceable CODATA 2022 / NIST references.
//!
//! Reference: E. Tiesinga, P. J. Mohr, D. B. Newell, and B. N. Taylor,
//! "CODATA Recommended Values of the Fundamental Physical Constants: 2022",
//! NIST Reference on Constants, Units, and Uncertainty (2024 release).

use crate::dimension::Dimension;
use crate::quantity::Quantity;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConstantMetadata {
    pub symbol: &'static str,
    pub name: &'static str,
    pub is_exact: bool,
    pub source: &'static str,
    pub reference_year: u16,
}

/// Speed of light in vacuum, exact by 2019 SI redefinition (CODATA 2022).
pub const C: Quantity = Quantity::exact(299_792_458.0, Dimension::VELOCITY);

/// Planck constant, exact by 2019 SI redefinition (CODATA 2022).
pub const H: Quantity = Quantity::exact(6.626_070_15e-34, Dimension::ACTION);

/// Reduced Planck constant `h / (2π)`, exact by definition (rounded to IEEE-754 f64, CODATA 2022).
pub const HBAR: Quantity = Quantity::exact(1.054_571_817_646_156_5e-34, Dimension::ACTION);

/// Elementary charge, exact by 2019 SI redefinition (CODATA 2022).
pub const E_CHARGE: Quantity = Quantity::exact(1.602_176_634e-19, Dimension::CHARGE);

/// Boltzmann constant, exact by 2019 SI redefinition (CODATA 2022).
pub const K_B: Quantity = Quantity::exact(
    1.380_649e-23,
    Dimension::new(2, 1, -2, 0, -1, 0, 0),
);

/// Avogadro constant, exact by 2019 SI redefinition (CODATA 2022).
pub const N_A: Quantity = Quantity::exact(
    6.022_140_76e23,
    Dimension::new(0, 0, 0, 0, 0, -1, 0),
);

/// Newtonian constant of gravitation (CODATA 2022, experimental, u_r = 2.2e-5).
pub const G: Quantity = Quantity::from_parts_unchecked(
    6.674_30e-11,
    1.5e-15,
    Dimension::new(3, -1, -2, 0, 0, 0, 0),
);

/// Vacuum electric permittivity (CODATA 2022, experimental via fine-structure constant, u_r = 1.6e-10).
pub const EPSILON_0: Quantity = Quantity::from_parts_unchecked(
    8.854_187_818_8e-12,
    1.4e-21,
    Dimension::new(-3, -1, 4, 2, 0, 0, 0),
);

/// Vacuum magnetic permeability (CODATA 2022, experimental via fine-structure constant, u_r = 1.6e-10).
pub const MU_0: Quantity = Quantity::from_parts_unchecked(
    1.256_637_061_27e-6,
    2.0e-16,
    Dimension::new(1, 1, -2, -2, 0, 0, 0),
);

/// Electron mass (CODATA 2022, experimental, u_r = 3.1e-10).
pub const M_E: Quantity = Quantity::from_parts_unchecked(
    9.109_383_713_9e-31,
    2.8e-40,
    Dimension::MASS,
);

/// Proton mass (CODATA 2022, experimental, u_r = 3.1e-10).
pub const M_P: Quantity = Quantity::from_parts_unchecked(
    1.672_621_925_95e-27,
    5.2e-37,
    Dimension::MASS,
);

/// Provenance and exactness metadata for every constant in `phys-core`.
pub const CONSTANT_REGISTRY: &[ConstantMetadata] = &[
    ConstantMetadata {
        symbol: "c",
        name: "Speed of light in vacuum",
        is_exact: true,
        source: "CODATA 2022 / SI 2019",
        reference_year: 2022,
    },
    ConstantMetadata {
        symbol: "h",
        name: "Planck constant",
        is_exact: true,
        source: "CODATA 2022 / SI 2019",
        reference_year: 2022,
    },
    ConstantMetadata {
        symbol: "hbar",
        name: "Reduced Planck constant (h / 2pi)",
        is_exact: true,
        source: "CODATA 2022 / SI 2019",
        reference_year: 2022,
    },
    ConstantMetadata {
        symbol: "e",
        name: "Elementary charge",
        is_exact: true,
        source: "CODATA 2022 / SI 2019",
        reference_year: 2022,
    },
    ConstantMetadata {
        symbol: "k_B",
        name: "Boltzmann constant",
        is_exact: true,
        source: "CODATA 2022 / SI 2019",
        reference_year: 2022,
    },
    ConstantMetadata {
        symbol: "N_A",
        name: "Avogadro constant",
        is_exact: true,
        source: "CODATA 2022 / SI 2019",
        reference_year: 2022,
    },
    ConstantMetadata {
        symbol: "G",
        name: "Newtonian constant of gravitation",
        is_exact: false,
        source: "CODATA 2022 / NIST",
        reference_year: 2022,
    },
    ConstantMetadata {
        symbol: "epsilon_0",
        name: "Vacuum electric permittivity",
        is_exact: false,
        source: "CODATA 2022 / NIST",
        reference_year: 2022,
    },
    ConstantMetadata {
        symbol: "mu_0",
        name: "Vacuum magnetic permeability",
        is_exact: false,
        source: "CODATA 2022 / NIST",
        reference_year: 2022,
    },
    ConstantMetadata {
        symbol: "m_e",
        name: "Electron mass",
        is_exact: false,
        source: "CODATA 2022 / NIST",
        reference_year: 2022,
    },
    ConstantMetadata {
        symbol: "m_p",
        name: "Proton mass",
        is_exact: false,
        source: "CODATA 2022 / NIST",
        reference_year: 2022,
    },
];
