use crate::error::PhysicsError;
use std::fmt;
use std::ops::{Div, Mul};

const SI_SYMBOLS: [&str; 7] = ["m", "kg", "s", "A", "K", "mol", "cd"];

/// Seven SI base dimension exponents `[L, M, T, I, Θ, N, J]` stored as `i8`.
///
/// Checked arithmetic (`try_mul_dim`, `try_div_dim`, `try_powi`) detects `i8`
/// overflow and returns `PhysicsError::DimensionOverflow` rather than wrapping
/// silently.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Dimension {
    pub exponents: [i8; 7],
}

impl Dimension {
    pub const DIMENSIONLESS: Self = Self::new(0, 0, 0, 0, 0, 0, 0);

    pub const LENGTH: Self = Self::new(1, 0, 0, 0, 0, 0, 0);
    pub const MASS: Self = Self::new(0, 1, 0, 0, 0, 0, 0);
    pub const TIME: Self = Self::new(0, 0, 1, 0, 0, 0, 0);
    pub const CURRENT: Self = Self::new(0, 0, 0, 1, 0, 0, 0);
    pub const TEMPERATURE: Self = Self::new(0, 0, 0, 0, 1, 0, 0);
    pub const AMOUNT: Self = Self::new(0, 0, 0, 0, 0, 1, 0);
    pub const LUMINOUS_INTENSITY: Self = Self::new(0, 0, 0, 0, 0, 0, 1);

    pub const AREA: Self = Self::new(2, 0, 0, 0, 0, 0, 0);
    pub const VOLUME: Self = Self::new(3, 0, 0, 0, 0, 0, 0);
    pub const FREQUENCY: Self = Self::new(0, 0, -1, 0, 0, 0, 0);
    pub const VELOCITY: Self = Self::new(1, 0, -1, 0, 0, 0, 0);
    pub const ACCELERATION: Self = Self::new(1, 0, -2, 0, 0, 0, 0);
    pub const MOMENTUM: Self = Self::new(1, 1, -1, 0, 0, 0, 0);
    pub const FORCE: Self = Self::new(1, 1, -2, 0, 0, 0, 0);
    pub const ENERGY: Self = Self::new(2, 1, -2, 0, 0, 0, 0);
    pub const ACTION: Self = Self::new(2, 1, -1, 0, 0, 0, 0);
    pub const POWER: Self = Self::new(2, 1, -3, 0, 0, 0, 0);
    pub const PRESSURE: Self = Self::new(-1, 1, -2, 0, 0, 0, 0);

    pub const CHARGE: Self = Self::new(0, 0, 1, 1, 0, 0, 0);
    pub const VOLTAGE: Self = Self::new(2, 1, -3, -1, 0, 0, 0);
    pub const RESISTANCE: Self = Self::new(2, 1, -3, -2, 0, 0, 0);
    pub const CAPACITANCE: Self = Self::new(-2, -1, 4, 2, 0, 0, 0);
    pub const INDUCTANCE: Self = Self::new(2, 1, -2, -2, 0, 0, 0);
    pub const MAGNETIC_FLUX_DENSITY: Self = Self::new(0, 1, -2, -1, 0, 0, 0);

    pub const fn new(l: i8, m: i8, t: i8, i: i8, theta: i8, n: i8, j: i8) -> Self {
        Self {
            exponents: [l, m, t, i, theta, n, j],
        }
    }

    pub const fn is_dimensionless(&self) -> bool {
        let e = self.exponents;
        e[0] == 0 && e[1] == 0 && e[2] == 0 && e[3] == 0 && e[4] == 0 && e[5] == 0 && e[6] == 0
    }

    /// Checked dimensional multiplication (adds exponents, rejects `i8` overflow).
    pub fn try_mul_dim(self, rhs: Self) -> Result<Self, PhysicsError> {
        let mut out = [0i8; 7];
        for idx in 0..7 {
            out[idx] = self.exponents[idx].checked_add(rhs.exponents[idx]).ok_or(
                PhysicsError::DimensionOverflow {
                    operation: "mul_dim",
                },
            )?;
        }
        Ok(Self { exponents: out })
    }

    /// Checked dimensional division (subtracts exponents, rejects `i8` overflow).
    pub fn try_div_dim(self, rhs: Self) -> Result<Self, PhysicsError> {
        let mut out = [0i8; 7];
        for idx in 0..7 {
            out[idx] = self.exponents[idx].checked_sub(rhs.exponents[idx]).ok_or(
                PhysicsError::DimensionOverflow {
                    operation: "div_dim",
                },
            )?;
        }
        Ok(Self { exponents: out })
    }

    /// Checked integer power of a dimension (multiplies exponents, rejects `i8` overflow).
    pub fn try_powi(self, power: i8) -> Result<Self, PhysicsError> {
        let mut out = [0i8; 7];
        for idx in 0..7 {
            out[idx] = self.exponents[idx]
                .checked_mul(power)
                .ok_or(PhysicsError::DimensionOverflow { operation: "powi" })?;
        }
        Ok(Self { exponents: out })
    }

    /// Panicking const-safe dimensional multiplication (never silently wraps in release mode).
    pub const fn mul_dim(self, rhs: Self) -> Self {
        let mut out = [0i8; 7];
        let mut i = 0;
        while i < 7 {
            match self.exponents[i].checked_add(rhs.exponents[i]) {
                Some(v) => out[i] = v,
                None => panic!("SI dimension exponent overflow in mul_dim"),
            }
            i += 1;
        }
        Self { exponents: out }
    }

    /// Panicking const-safe dimensional division (never silently wraps in release mode).
    pub const fn div_dim(self, rhs: Self) -> Self {
        let mut out = [0i8; 7];
        let mut i = 0;
        while i < 7 {
            match self.exponents[i].checked_sub(rhs.exponents[i]) {
                Some(v) => out[i] = v,
                None => panic!("SI dimension exponent overflow in div_dim"),
            }
            i += 1;
        }
        Self { exponents: out }
    }

    /// Panicking const-safe integer power (never silently wraps in release mode).
    pub const fn powi(self, power: i8) -> Self {
        let mut out = [0i8; 7];
        let mut i = 0;
        while i < 7 {
            match self.exponents[i].checked_mul(power) {
                Some(v) => out[i] = v,
                None => panic!("SI dimension exponent overflow in powi"),
            }
            i += 1;
        }
        Self { exponents: out }
    }

    pub fn sqrt(self) -> Result<Self, PhysicsError> {
        let mut out = [0i8; 7];
        for (idx, &exp) in self.exponents.iter().enumerate() {
            if exp % 2 != 0 {
                return Err(PhysicsError::FractionalDimension {
                    dimension: self,
                    root: 2,
                });
            }
            out[idx] = exp / 2;
        }
        Ok(Self { exponents: out })
    }
}

impl Mul for Dimension {
    type Output = Self;
    fn mul(self, rhs: Self) -> Self::Output {
        self.mul_dim(rhs)
    }
}

impl Div for Dimension {
    type Output = Self;
    fn div(self, rhs: Self) -> Self::Output {
        self.div_dim(rhs)
    }
}

impl fmt::Display for Dimension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_dimensionless() {
            return write!(f, "1");
        }
        let mut first = true;
        for (idx, &exp) in self.exponents.iter().enumerate() {
            if exp == 0 {
                continue;
            }
            if !first {
                write!(f, "·")?;
            }
            first = false;
            if exp == 1 {
                write!(f, "{}", SI_SYMBOLS[idx])?;
            } else {
                write!(f, "{}^{}", SI_SYMBOLS[idx], exp)?;
            }
        }
        Ok(())
    }
}
