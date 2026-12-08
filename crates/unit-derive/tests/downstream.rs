//! The derive used by a crate other than `acebau-unit`.

use acebau_unit::{Metric, Unit};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Unit)]
enum MassUnit {
    #[default]
    #[unit(symbol = "g", factor = 1)]
    Gram,
    #[unit(symbol = "kg", factor = 1000)]
    Kilogram,
}

#[test]
fn a_unit_derived_outside_acebau_unit_gets_its_constructors() {
    let mass = Metric::<MassUnit>::from_kilograms(2);

    assert_eq!(mass, Metric::from_grams(2000));
    assert_eq!(mass.unit().to_string(), "kg");
    assert_eq!(MassUnit::largest(), MassUnit::Kilogram);
}
