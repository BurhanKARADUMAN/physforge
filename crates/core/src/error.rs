use crate::dimension::Dimension;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum PhysicsError {
    DimensionMismatch {
        expected: Dimension,
        found: Dimension,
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
                write!(f, "Boyut uyuşmazlığı: beklenen [{}], gelen [{}]", expected, found)
            }
            Self::NonDimensionlessArgument { found, operation } => {
                write!(f, "'{}' işlemi boyutsuz argüman gerektirir, gelen: [{}]", operation, found)
            }
            Self::FractionalDimension { dimension, root } => {
                write!(f, "[{}] boyutunun {}. dereceden tam kökü alınamaz", dimension, root)
            }
            Self::NegativeUncertainty { value } => {
                write!(f, "Belirsizlik negatif olamaz: {}", value)
            }
            Self::NonFiniteValue { value } => {
                write!(f, "Sayısal değer sonlu (finite) olmalıdır: {}", value)
            }
            Self::DivisionByZero => write!(f, "Sıfıra bölme hatası"),
            Self::InvalidDomain { operation, value } => {
                write!(f, "'{}' işlemi için geçersiz tanım kümesi değeri: {}", operation, value)
            }
        }
    }
}

impl std::error::Error for PhysicsError {}