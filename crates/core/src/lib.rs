pub mod attribution;
pub mod constants;
pub mod dimension;
pub mod error;
pub mod quantity;
pub mod units;

pub use dimension::Dimension;
pub use error::PhysicsError;
pub use quantity::Quantity;
pub use units::Unit;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::{
        C, CONSTANT_REGISTRY, EPSILON_0, E_CHARGE, G, H, HBAR, K_B, MU_0, M_E, M_P, N_A,
    };

    #[test]
    fn dimension_mismatch_is_caught_on_addition() {
        let length = Quantity::new(2.0, 0.05, Dimension::LENGTH).unwrap();
        let time = Quantity::new(1.5, 0.02, Dimension::TIME).unwrap();

        let err = length.try_add(time).unwrap_err();
        assert_eq!(
            err,
            PhysicsError::DimensionMismatch {
                expected: Dimension::LENGTH,
                found: Dimension::TIME,
            }
        );
    }

    #[test]
    fn rc_time_constant_and_uncertainty() {
        let r = Unit::KOHM.quantity(10.0, 0.1).unwrap();
        let c = Unit::PF.quantity(100.0, 5.0).unwrap();

        let tau = r * c;
        let (tau_us, sigma_us) = Unit::US.from_quantity(tau).unwrap();
        assert!((tau_us - 1.0).abs() < 1e-12);
        assert!((sigma_us - 0.050990195).abs() < 1e-6);
    }

    #[test]
    fn speed_of_light_from_em_constants() {
        let prod = EPSILON_0 * MU_0;
        let denom = prod.try_sqrt().unwrap();
        let one = Quantity::exact(1.0, Dimension::DIMENSIONLESS);
        let c_derived = one.try_div(denom).unwrap();

        assert_eq!(c_derived.dimension(), Dimension::VELOCITY);
        assert!(c_derived.is_compatible_with(&C, 2.0).unwrap());
    }

    #[test]
    fn johnson_nyquist_thermal_noise_voltage_dimension() {
        let temp = Unit::K.quantity(300.0, 0.5).unwrap();
        let res = Unit::OHM.quantity(50.0, 0.5).unwrap();
        let bw = Unit::MHZ.exact(100.0).unwrap();

        let v_sq = (K_B * temp * res * bw).scale(4.0);
        let v_rms = v_sq.try_sqrt().unwrap();

        let (uv, _) = Unit::UV.from_quantity(v_rms).unwrap();
        assert!((uv - 9.10).abs() < 0.05);
    }

    #[test]
    fn electron_volt_conversion_roundtrip() {
        let gamma_511 = Unit::KEV.quantity(511.0, 0.5).unwrap();
        let (mev, mev_err) = Unit::MEV.from_quantity(gamma_511).unwrap();
        assert!((mev - 0.511).abs() < 1e-12);
        assert!((mev_err - 0.0005).abs() < 1e-12);
    }

    #[test]
    fn zero_value_multiplication_does_not_produce_nan() {
        let x = Quantity::new(0.0, 0.1, Dimension::LENGTH).unwrap();
        let y = Quantity::new(5.0, 0.2, Dimension::FORCE).unwrap();
        let work = x * y;

        assert_eq!(work.dimension(), Dimension::ENERGY);
        assert_eq!(work.value(), 0.0);
        assert!((work.uncertainty() - 0.5).abs() < 1e-12);
    }

    #[test]
    fn fractional_root_of_odd_dimension_fails() {
        let len = Quantity::new(4.0, 0.1, Dimension::LENGTH).unwrap();
        assert!(matches!(
            len.try_sqrt(),
            Err(PhysicsError::FractionalDimension { root: 2, .. })
        ));
    }

    #[test]
    fn dimension_overflow_is_detected_explicitly() {
        let big = Dimension::new(100, 0, 0, 0, 0, 0, 0);
        assert_eq!(
            big.try_mul_dim(big),
            Err(PhysicsError::DimensionOverflow {
                operation: "mul_dim"
            })
        );
        let neg_big = Dimension::new(-100, 0, 0, 0, 0, 0, 0);
        assert_eq!(
            big.try_div_dim(neg_big),
            Err(PhysicsError::DimensionOverflow {
                operation: "div_dim"
            })
        );
        assert_eq!(
            Dimension::CAPACITANCE.try_powi(40),
            Err(PhysicsError::DimensionOverflow { operation: "powi" })
        );
    }

    #[test]
    fn common_derived_dimensions_satisfy_si_identities() {
        assert_eq!(Dimension::MASS * Dimension::ACCELERATION, Dimension::FORCE);
        assert_eq!(Dimension::FORCE * Dimension::LENGTH, Dimension::ENERGY);
        assert_eq!(Dimension::ENERGY / Dimension::TIME, Dimension::POWER);
        assert_eq!(Dimension::FORCE / Dimension::AREA, Dimension::PRESSURE);
        assert_eq!(Dimension::CURRENT * Dimension::TIME, Dimension::CHARGE);
        assert_eq!(Dimension::ENERGY / Dimension::CHARGE, Dimension::VOLTAGE);
        assert_eq!(
            Dimension::VOLTAGE / Dimension::CURRENT,
            Dimension::RESISTANCE
        );
        assert_eq!(
            Dimension::CHARGE / Dimension::VOLTAGE,
            Dimension::CAPACITANCE
        );
        assert_eq!(
            Dimension::VOLTAGE * Dimension::TIME / Dimension::CURRENT,
            Dimension::INDUCTANCE
        );
        assert_eq!(
            Dimension::FORCE / (Dimension::CURRENT * Dimension::LENGTH),
            Dimension::MAGNETIC_FLUX_DENSITY
        );
        assert_eq!(
            Dimension::DIMENSIONLESS / Dimension::TIME,
            Dimension::FREQUENCY
        );
    }

    #[test]
    fn quantity_rejects_nan_inf_negative_uncertainty_and_overflow() {
        assert!(matches!(
            Quantity::new(f64::NAN, 0.1, Dimension::LENGTH),
            Err(PhysicsError::NonFiniteValue { .. })
        ));
        assert!(matches!(
            Quantity::new(f64::INFINITY, 0.1, Dimension::LENGTH),
            Err(PhysicsError::NonFiniteValue { .. })
        ));
        assert!(matches!(
            Quantity::new(1.0, -0.1, Dimension::LENGTH),
            Err(PhysicsError::NegativeUncertainty { .. })
        ));
        assert!(matches!(
            Quantity::try_exact(f64::NAN, Dimension::TIME),
            Err(PhysicsError::NonFiniteValue { .. })
        ));

        let huge = Quantity::try_exact(1e300, Dimension::DIMENSIONLESS).unwrap();
        assert!(matches!(
            huge.try_exp(),
            Err(PhysicsError::NumericalOverflow { operation: "exp" })
        ));
        assert!(matches!(
            huge.try_mul(huge),
            Err(PhysicsError::NumericalOverflow { operation: "mul" })
        ));

        let zero = Quantity::try_exact(0.0, Dimension::TIME).unwrap();
        let dist = Quantity::try_exact(10.0, Dimension::LENGTH).unwrap();
        assert_eq!(dist.try_div(zero), Err(PhysicsError::DivisionByZero));
    }

    #[test]
    fn correlated_arithmetic_distinguishes_cancellation_and_reinforcement() {
        let a = Quantity::new(10.0, 1.0, Dimension::LENGTH).unwrap();
        let b = Quantity::new(10.0, 1.0, Dimension::LENGTH).unwrap();

        let sub_indep = a.try_sub(b).unwrap();
        let sub_pos = a.try_sub_correlated(b, 1.0).unwrap();
        let add_pos = a.try_add_correlated(b, 1.0).unwrap();

        assert!((sub_indep.uncertainty() - std::f64::consts::SQRT_2).abs() < 1e-12);
        assert!(sub_pos.uncertainty() < 1e-12);
        assert!((add_pos.uncertainty() - 2.0).abs() < 1e-12);

        let ratio_corr = a.try_div_correlated(b, 1.0).unwrap();
        assert!(ratio_corr.uncertainty() < 1e-12);
        assert!(a.try_add_correlated(b, 1.5).is_err());
    }

    #[test]
    fn codata_2022_constants_are_consistent_and_documented() {
        assert_eq!(CONSTANT_REGISTRY.len(), 11);
        for q in [C, H, HBAR, E_CHARGE, K_B, N_A, G, EPSILON_0, MU_0, M_E, M_P] {
            assert!(q.validate().is_ok());
        }
        assert!((HBAR.value() - H.value() / std::f64::consts::TAU).abs() < 1e-49);
        assert_eq!(G.dimension(), Dimension::new(3, -1, -2, 0, 0, 0, 0));
    }
}
