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
    use crate::constants::{C, EPSILON_0, K_B, MU_0};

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
}