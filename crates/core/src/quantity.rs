use crate::dimension::Dimension;
use crate::error::PhysicsError;
use std::fmt;
use std::ops::Mul;

#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Quantity {
    value: f64,
    uncertainty: f64,
    dimension: Dimension,
}

impl Quantity {
    pub fn new(value: f64, uncertainty: f64, dimension: Dimension) -> Result<Self, PhysicsError> {
        if !value.is_finite() {
            return Err(PhysicsError::NonFiniteValue { value });
        }
        if !uncertainty.is_finite() {
            return Err(PhysicsError::NonFiniteValue { value: uncertainty });
        }
        if uncertainty < 0.0 {
            return Err(PhysicsError::NegativeUncertainty { value: uncertainty });
        }
        Ok(Self {
            value,
            uncertainty,
            dimension,
        })
    }

    pub const fn exact(value: f64, dimension: Dimension) -> Self {
        Self {
            value,
            uncertainty: 0.0,
            dimension,
        }
    }

    pub const fn from_parts_unchecked(value: f64, uncertainty: f64, dimension: Dimension) -> Self {
        Self {
            value,
            uncertainty,
            dimension,
        }
    }

    pub const fn value(&self) -> f64 {
        self.value
    }

    pub const fn uncertainty(&self) -> f64 {
        self.uncertainty
    }

    pub const fn dimension(&self) -> Dimension {
        self.dimension
    }

    pub fn relative_uncertainty(&self) -> Option<f64> {
        if self.value == 0.0 {
            None
        } else {
            Some(self.uncertainty / self.value.abs())
        }
    }

    pub fn is_compatible_with(
        &self,
        other: &Self,
        sigma_threshold: f64,
    ) -> Result<bool, PhysicsError> {
        if self.dimension != other.dimension {
            return Err(PhysicsError::DimensionMismatch {
                expected: self.dimension,
                found: other.dimension,
            });
        }
        let diff = (self.value - other.value).abs();
        let combined_sigma = self.uncertainty.hypot(other.uncertainty);
        Ok(diff <= sigma_threshold * combined_sigma)
    }

    pub fn try_add(self, rhs: Self) -> Result<Self, PhysicsError> {
        if self.dimension != rhs.dimension {
            return Err(PhysicsError::DimensionMismatch {
                expected: self.dimension,
                found: rhs.dimension,
            });
        }
        Ok(Self {
            value: self.value + rhs.value,
            uncertainty: self.uncertainty.hypot(rhs.uncertainty),
            dimension: self.dimension,
        })
    }

    pub fn try_sub(self, rhs: Self) -> Result<Self, PhysicsError> {
        if self.dimension != rhs.dimension {
            return Err(PhysicsError::DimensionMismatch {
                expected: self.dimension,
                found: rhs.dimension,
            });
        }
        Ok(Self {
            value: self.value - rhs.value,
            uncertainty: self.uncertainty.hypot(rhs.uncertainty),
            dimension: self.dimension,
        })
    }

    pub fn mul_qty(self, rhs: Self) -> Self {
        let value = self.value * rhs.value;
        let uncertainty = (rhs.value * self.uncertainty).hypot(self.value * rhs.uncertainty);
        Self {
            value,
            uncertainty,
            dimension: self.dimension * rhs.dimension,
        }
    }

    pub fn try_div(self, rhs: Self) -> Result<Self, PhysicsError> {
        if rhs.value == 0.0 {
            return Err(PhysicsError::DivisionByZero);
        }
        let value = self.value / rhs.value;
        let df_dx = 1.0 / rhs.value;
        let df_dy = -self.value / (rhs.value * rhs.value);
        let uncertainty = (df_dx * self.uncertainty).hypot(df_dy * rhs.uncertainty);
        Ok(Self {
            value,
            uncertainty,
            dimension: self.dimension / rhs.dimension,
        })
    }

    pub fn scale(self, factor: f64) -> Self {
        Self {
            value: self.value * factor,
            uncertainty: self.uncertainty * factor.abs(),
            dimension: self.dimension,
        }
    }

    pub fn try_powi(self, n: i8) -> Result<Self, PhysicsError> {
        if n < 0 && self.value == 0.0 {
            return Err(PhysicsError::DivisionByZero);
        }
        let value = self.value.powi(n as i32);
        let derivative = if n == 0 {
            0.0
        } else {
            (n as f64) * self.value.powi((n as i32) - 1)
        };
        Ok(Self {
            value,
            uncertainty: derivative.abs() * self.uncertainty,
            dimension: self.dimension.powi(n),
        })
    }

    pub fn try_sqrt(self) -> Result<Self, PhysicsError> {
        let dimension = self.dimension.sqrt()?;
        if self.value < 0.0 {
            return Err(PhysicsError::InvalidDomain {
                operation: "sqrt",
                value: self.value,
            });
        }
        let value = self.value.sqrt();
        let uncertainty = if value == 0.0 {
            if self.uncertainty == 0.0 {
                0.0
            } else {
                return Err(PhysicsError::InvalidDomain {
                    operation: "sqrt_uncertainty_at_zero",
                    value: 0.0,
                });
            }
        } else {
            self.uncertainty / (2.0 * value)
        };

        Ok(Self {
            value,
            uncertainty,
            dimension,
        })
    }

    pub fn try_ln(self) -> Result<Self, PhysicsError> {
        if !self.dimension.is_dimensionless() {
            return Err(PhysicsError::NonDimensionlessArgument {
                found: self.dimension,
                operation: "ln",
            });
        }
        if self.value <= 0.0 {
            return Err(PhysicsError::InvalidDomain {
                operation: "ln",
                value: self.value,
            });
        }
        Ok(Self {
            value: self.value.ln(),
            uncertainty: self.uncertainty / self.value,
            dimension: Dimension::DIMENSIONLESS,
        })
    }

    pub fn try_exp(self) -> Result<Self, PhysicsError> {
        if !self.dimension.is_dimensionless() {
            return Err(PhysicsError::NonDimensionlessArgument {
                found: self.dimension,
                operation: "exp",
            });
        }
        let value = self.value.exp();
        Ok(Self {
            value,
            uncertainty: value * self.uncertainty,
            dimension: Dimension::DIMENSIONLESS,
        })
    }
}

impl Mul for Quantity {
    type Output = Self;
    fn mul(self, rhs: Self) -> Self::Output {
        self.mul_qty(rhs)
    }
}

impl fmt::Display for Quantity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.uncertainty == 0.0 {
            write!(f, "{:e} [{}]", self.value, self.dimension)
        } else {
            write!(
                f,
                "({:e} ± {:e}) [{}]",
                self.value, self.uncertainty, self.dimension
            )
        }
    }
}