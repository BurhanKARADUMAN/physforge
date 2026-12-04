use crate::error::PhysicsError;
use std::fmt;
use std::ops::{Div, Mul};

const SI_SYMBOLS: [&str; 7] = ["m", "kg", "s", "A", "K", "mol", "cd"];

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

    pub const fn mul_dim(self, rhs: Self) -> Self {
        Self {
            exponents: [
                self.exponents[0] + rhs.exponents[0],
                self.exponents[1] + rhs.exponents[1],
                self.exponents[2] + rhs.exponents[2],
                self.exponents[3] + rhs.exponents[3],
                self.exponents[4] + rhs.exponents[4],
                self.exponents[5] + rhs.exponents[5],
                self.exponents[6] + rhs.exponents[6],
            ],
        }
    }

    pub const fn div_dim(self, rhs: Self) -> Self {
        Self {
            exponents: [
                self.exponents[0] - rhs.exponents[0],
                self.exponents[1] - rhs.exponents[1],
                self.exponents[2] - rhs.exponents[2],
                self.exponents[3] - rhs.exponents[3],
                self.exponents[4] - rhs.exponents[4],
                self.exponents[5] - rhs.exponents[5],
                self.exponents[6] - rhs.exponents[6],
            ],
        }
    }

    pub const fn powi(self, power: i8) -> Self {
        Self {
            exponents: [
                self.exponents[0] * power,
                self.exponents[1] * power,
                self.exponents[2] * power,
                self.exponents[3] * power,
                self.exponents[4] * power,
                self.exponents[5] * power,
                self.exponents[6] * power,
            ],
        }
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