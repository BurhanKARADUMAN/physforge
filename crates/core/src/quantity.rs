use crate::dimension::Dimension;
use crate::error::PhysicsError;
use std::fmt;
use std::ops::Mul;

/// A physical quantity in SI units with an associated standard uncertainty (1-sigma)
/// and SI `Dimension`.
///
/// # Uncertainty Propagation Conventions
/// - Binary operations (`try_add`, `try_sub`, `try_mul`, `mul_qty`, `try_div`) assume
///   **statistically independent** operands ($\rho = 0$).
/// - When operands share a systematic error or correlation coefficient $\rho \in [-1, 1]$,
///   use the explicit correlated methods (`try_add_correlated`, `try_sub_correlated`,
///   `try_mul_correlated`, `try_div_correlated`) or `phys-uncertainty-graph`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Quantity {
    value: f64,
    uncertainty: f64,
    dimension: Dimension,
}

fn check_rho(rho: f64, operation: &'static str) -> Result<(), PhysicsError> {
    if !rho.is_finite() || !(-1.0..=1.0).contains(&rho) {
        return Err(PhysicsError::InvalidDomain {
            operation,
            value: rho,
        });
    }
    Ok(())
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

    /// Checked constructor for an exact (zero-uncertainty) runtime quantity.
    pub fn try_exact(value: f64, dimension: Dimension) -> Result<Self, PhysicsError> {
        Self::new(value, 0.0, dimension)
    }

    /// Compile-time constructor for exact physical constants.
    ///
    /// Runtime callers should prefer `Quantity::try_exact` to reject non-finite values.
    pub const fn exact(value: f64, dimension: Dimension) -> Self {
        Self {
            value,
            uncertainty: 0.0,
            dimension,
        }
    }

    /// Compile-time constructor for physical constants with known experimental uncertainty.
    ///
    /// Runtime callers should prefer `Quantity::new` to validate finiteness and non-negativity.
    pub const fn from_parts_unchecked(value: f64, uncertainty: f64, dimension: Dimension) -> Self {
        Self {
            value,
            uncertainty,
            dimension,
        }
    }

    /// Verifies that value and uncertainty are finite and uncertainty is non-negative.
    pub fn validate(&self) -> Result<(), PhysicsError> {
        if !self.value.is_finite() {
            return Err(PhysicsError::NonFiniteValue { value: self.value });
        }
        if !self.uncertainty.is_finite() {
            return Err(PhysicsError::NonFiniteValue {
                value: self.uncertainty,
            });
        }
        if self.uncertainty < 0.0 {
            return Err(PhysicsError::NegativeUncertainty {
                value: self.uncertainty,
            });
        }
        Ok(())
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
        if self.value == 0.0 || !self.value.is_finite() || !self.uncertainty.is_finite() {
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
        self.validate()?;
        other.validate()?;
        if !sigma_threshold.is_finite() || sigma_threshold < 0.0 {
            return Err(PhysicsError::InvalidDomain {
                operation: "is_compatible_with",
                value: sigma_threshold,
            });
        }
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

    /// Adds two **independent** quantities ($\rho = 0$).
    pub fn try_add(self, rhs: Self) -> Result<Self, PhysicsError> {
        self.try_add_correlated(rhs, 0.0)
    }

    /// Adds two quantities with explicit linear correlation coefficient $\rho \in [-1, 1]$.
    pub fn try_add_correlated(self, rhs: Self, rho: f64) -> Result<Self, PhysicsError> {
        self.validate()?;
        rhs.validate()?;
        check_rho(rho, "try_add_correlated")?;
        if self.dimension != rhs.dimension {
            return Err(PhysicsError::DimensionMismatch {
                expected: self.dimension,
                found: rhs.dimension,
            });
        }
        let value = self.value + rhs.value;
        let var = self.uncertainty * self.uncertainty
            + rhs.uncertainty * rhs.uncertainty
            + 2.0 * rho * self.uncertainty * rhs.uncertainty;
        let uncertainty = var.max(0.0).sqrt();
        if !value.is_finite() || !uncertainty.is_finite() {
            return Err(PhysicsError::NumericalOverflow { operation: "add" });
        }
        Ok(Self {
            value,
            uncertainty,
            dimension: self.dimension,
        })
    }

    /// Subtracts two **independent** quantities ($\rho = 0$).
    pub fn try_sub(self, rhs: Self) -> Result<Self, PhysicsError> {
        self.try_sub_correlated(rhs, 0.0)
    }

    /// Subtracts two quantities with explicit linear correlation coefficient $\rho \in [-1, 1]$.
    pub fn try_sub_correlated(self, rhs: Self, rho: f64) -> Result<Self, PhysicsError> {
        self.validate()?;
        rhs.validate()?;
        check_rho(rho, "try_sub_correlated")?;
        if self.dimension != rhs.dimension {
            return Err(PhysicsError::DimensionMismatch {
                expected: self.dimension,
                found: rhs.dimension,
            });
        }
        let value = self.value - rhs.value;
        let var = self.uncertainty * self.uncertainty
            + rhs.uncertainty * rhs.uncertainty
            - 2.0 * rho * self.uncertainty * rhs.uncertainty;
        let uncertainty = var.max(0.0).sqrt();
        if !value.is_finite() || !uncertainty.is_finite() {
            return Err(PhysicsError::NumericalOverflow { operation: "sub" });
        }
        Ok(Self {
            value,
            uncertainty,
            dimension: self.dimension,
        })
    }

    /// Multiplies two **independent** quantities ($\rho = 0$) with checked overflow detection.
    pub fn try_mul(self, rhs: Self) -> Result<Self, PhysicsError> {
        self.try_mul_correlated(rhs, 0.0)
    }

    /// Multiplies two quantities with explicit correlation coefficient $\rho \in [-1, 1]$.
    pub fn try_mul_correlated(self, rhs: Self, rho: f64) -> Result<Self, PhysicsError> {
        self.validate()?;
        rhs.validate()?;
        check_rho(rho, "try_mul_correlated")?;
        let dimension = self.dimension.try_mul_dim(rhs.dimension)?;
        let value = self.value * rhs.value;
        let t1 = rhs.value * self.uncertainty;
        let t2 = self.value * rhs.uncertainty;
        let uncertainty = if rho == 0.0 {
            t1.hypot(t2)
        } else {
            (t1 * t1 + t2 * t2 + 2.0 * rho * t1 * t2).max(0.0).sqrt()
        };
        if !value.is_finite() || !uncertainty.is_finite() {
            return Err(PhysicsError::NumericalOverflow { operation: "mul" });
        }
        Ok(Self {
            value,
            uncertainty,
            dimension,
        })
    }

    /// Infallible convenience multiplication for **independent** quantities.
    pub fn mul_qty(self, rhs: Self) -> Self {
        let value = self.value * rhs.value;
        let uncertainty = (rhs.value * self.uncertainty).hypot(self.value * rhs.uncertainty);
        Self {
            value,
            uncertainty,
            dimension: self.dimension * rhs.dimension,
        }
    }

    /// Divides two **independent** quantities ($\rho = 0$).
    pub fn try_div(self, rhs: Self) -> Result<Self, PhysicsError> {
        self.try_div_correlated(rhs, 0.0)
    }

    /// Divides two quantities with explicit correlation coefficient $\rho \in [-1, 1]$.
    pub fn try_div_correlated(self, rhs: Self, rho: f64) -> Result<Self, PhysicsError> {
        self.validate()?;
        rhs.validate()?;
        check_rho(rho, "try_div_correlated")?;
        if rhs.value == 0.0 {
            return Err(PhysicsError::DivisionByZero);
        }
        let dimension = self.dimension.try_div_dim(rhs.dimension)?;
        let value = self.value / rhs.value;
        let t1 = self.uncertainty / rhs.value;
        let t2 = -self.value * rhs.uncertainty / (rhs.value * rhs.value);
        let uncertainty = if rho == 0.0 {
            t1.hypot(t2)
        } else {
            (t1 * t1 + t2 * t2 + 2.0 * rho * t1 * t2).max(0.0).sqrt()
        };
        if !value.is_finite() || !uncertainty.is_finite() {
            return Err(PhysicsError::NumericalOverflow { operation: "div" });
        }
        Ok(Self {
            value,
            uncertainty,
            dimension,
        })
    }

    /// Checked scaling by an exact dimensionless factor.
    pub fn try_scale(self, factor: f64) -> Result<Self, PhysicsError> {
        self.validate()?;
        if !factor.is_finite() {
            return Err(PhysicsError::NonFiniteValue { value: factor });
        }
        let value = self.value * factor;
        let uncertainty = self.uncertainty * factor.abs();
        if !value.is_finite() || !uncertainty.is_finite() {
            return Err(PhysicsError::NumericalOverflow { operation: "scale" });
        }
        Ok(Self {
            value,
            uncertainty,
            dimension: self.dimension,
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
        self.validate()?;
        if n < 0 && self.value == 0.0 {
            return Err(PhysicsError::DivisionByZero);
        }
        let dimension = self.dimension.try_powi(n)?;
        let value = self.value.powi(n as i32);
        let derivative = if n == 0 {
            0.0
        } else {
            (n as f64) * self.value.powi((n as i32) - 1)
        };
        let uncertainty = derivative.abs() * self.uncertainty;
        if !value.is_finite() || !uncertainty.is_finite() {
            return Err(PhysicsError::NumericalOverflow { operation: "powi" });
        }
        Ok(Self {
            value,
            uncertainty,
            dimension,
        })
    }

    pub fn try_sqrt(self) -> Result<Self, PhysicsError> {
        self.validate()?;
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
        self.validate()?;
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
        let value = self.value.ln();
        let uncertainty = self.uncertainty / self.value;
        if !value.is_finite() || !uncertainty.is_finite() {
            return Err(PhysicsError::NumericalOverflow { operation: "ln" });
        }
        Ok(Self {
            value,
            uncertainty,
            dimension: Dimension::DIMENSIONLESS,
        })
    }

    pub fn try_exp(self) -> Result<Self, PhysicsError> {
        self.validate()?;
        if !self.dimension.is_dimensionless() {
            return Err(PhysicsError::NonDimensionlessArgument {
                found: self.dimension,
                operation: "exp",
            });
        }
        let value = self.value.exp();
        let uncertainty = value * self.uncertainty;
        if !value.is_finite() || !uncertainty.is_finite() {
            return Err(PhysicsError::NumericalOverflow { operation: "exp" });
        }
        Ok(Self {
            value,
            uncertainty,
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
