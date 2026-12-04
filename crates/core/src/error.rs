use crate::dimension::Dimension;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum PhysicsError {
    DimensionMismatch {
        expected: Dimension,
        found: Dimension,
    },
    DimensionOverflow {
        operation: &'static str,
    },
    NonDimensionlessArgument {
        found: Dimension,
        operation: &'static str,
    },
    FractionalDimension {
        dimension: Dimension,
        root: u8,
    },
    NegativeUncertainty {
        value: f64,
    },
    NonFiniteValue {
        value: f64,
    },
    NumericalOverflow {
        operation: &'static str,
    },
    DivisionByZero,
    InvalidDomain {
        operation: &'static str,
        value: f64,
    },
}

impl fmt::Display for PhysicsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DimensionMismatch { expected, found } => {
                write!(
                    f,
                    "Dimension mismatch (Boyut uyuşmazlığı): expected [{}], found [{}]",
                    expected, found
                )
            }
            Self::DimensionOverflow { operation } => {
                write!(
                    f,
                    "SI dimension exponent overflow in '{}' (i8 range [-128, 127] exceeded)",
                    operation
                )
            }
            Self::NonDimensionlessArgument { found, operation } => {
                write!(
                    f,
                    "'{}' requires a dimensionless argument, found [{}]",
                    operation, found
                )
            }
            Self::FractionalDimension { dimension, root } => {
                write!(
                    f,
                    "Cannot take exact {}-th root of dimension [{}]",
                    root, dimension
                )
            }
            Self::NegativeUncertainty { value } => {
                write!(f, "Uncertainty cannot be negative: {}", value)
            }
            Self::NonFiniteValue { value } => {
                write!(f, "Numerical value must be finite: {}", value)
            }
            Self::NumericalOverflow { operation } => {
                write!(
                    f,
                    "Numerical overflow or non-finite result in '{}'",
                    operation
                )
            }
            Self::DivisionByZero => write!(f, "Division by zero"),
            Self::InvalidDomain { operation, value } => {
                write!(f, "Invalid domain value {} for '{}'", value, operation)
            }
        }
    }
}

impl std::error::Error for PhysicsError {}
