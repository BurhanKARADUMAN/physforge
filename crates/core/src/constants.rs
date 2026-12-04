use crate::dimension::Dimension;
use crate::quantity::Quantity;

pub const C: Quantity = Quantity::exact(299_792_458.0, Dimension::VELOCITY);
pub const H: Quantity = Quantity::exact(6.626_070_15e-34, Dimension::ACTION);
pub const HBAR: Quantity = Quantity::exact(1.054_571_817_646_156_5e-34, Dimension::ACTION);
pub const E_CHARGE: Quantity = Quantity::exact(1.602_176_634e-19, Dimension::CHARGE);
pub const K_B: Quantity = Quantity::exact(
    1.380_649e-23,
    Dimension::new(2, 1, -2, 0, -1, 0, 0),
);
pub const N_A: Quantity = Quantity::exact(
    6.022_140_76e23,
    Dimension::new(0, 0, 0, 0, 0, -1, 0),
);
pub const G: Quantity = Quantity::from_parts_unchecked(
    6.674_30e-11,
    1.5e-15,
    Dimension::new(3, -1, -2, 0, 0, 0, 0),
);
pub const EPSILON_0: Quantity = Quantity::from_parts_unchecked(
    8.854_187_818_8e-12,
    1.4e-21,
    Dimension::new(-3, -1, 4, 2, 0, 0, 0),
);
pub const MU_0: Quantity = Quantity::from_parts_unchecked(
    1.256_637_061_27e-6,
    2.0e-16,
    Dimension::new(1, 1, -2, -2, 0, 0, 0),
);
pub const M_E: Quantity = Quantity::from_parts_unchecked(
    9.109_383_713_9e-31,
    2.8e-40,
    Dimension::MASS,
);
pub const M_P: Quantity = Quantity::from_parts_unchecked(
    1.672_621_925_95e-27,
    5.2e-37,
    Dimension::MASS,
);