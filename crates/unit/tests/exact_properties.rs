use acebau_unit::{
    Decimal, Energy, EnergyUnit, InexactError, PeriodUnit, PricePerEnergy, PriceUnit, Time, TimePerPeriod, TimeUnit,
};
use proptest::{prelude::*, test_runner::FileFailurePersistence};

const WATT_HOURS_PER_KILOWATT_HOUR: i128 = 1_000;
const SECONDS_PER_YEAR_AT_ONE_HOUR_PER_MONTH: i128 = 3_600 * 12;

fn decimal_parts(factor: i128) -> impl Strategy<Value = (i128, u32)> {
    let limit = Decimal::MAX.mantissa() / factor;
    let mantissa = prop_oneof![Just(0), -limit..=limit];

    (mantissa, 0..=Decimal::MAX_SCALE)
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128,
        failure_persistence: Some(Box::new(FileFailurePersistence::WithSource("proptest-regressions"))),
        ..ProptestConfig::default()
    })]

    #[test]
    fn metric_conversion_round_trips(
        (mantissa, scale) in decimal_parts(WATT_HOURS_PER_KILOWATT_HOUR),
    ) {
        let value = Decimal::from_i128_with_scale(mantissa, scale);
        let energy = Energy::from_kilowatt_hours(value);
        let watt_hours = Decimal::from_i128_with_scale(mantissa * WATT_HOURS_PER_KILOWATT_HOUR, scale);

        let converted = energy.canonicalize()?;
        let restored = converted.convert_to(EnergyUnit::KilowattHour)?;

        prop_assert_eq!((converted.value(), converted.unit()), (watt_hours, EnergyUnit::WattHour));
        prop_assert_eq!((restored.value(), restored.unit()), (value, EnergyUnit::KilowattHour));
    }

    #[test]
    fn ratio_conversion_round_trips(
        (mantissa, scale) in decimal_parts(SECONDS_PER_YEAR_AT_ONE_HOUR_PER_MONTH),
    ) {
        let value = Decimal::from_i128_with_scale(mantissa, scale);
        let rate = TimePerPeriod::with_units(value, TimeUnit::Hour, PeriodUnit::Month);
        let seconds_per_year = Decimal::from_i128_with_scale(mantissa * SECONDS_PER_YEAR_AT_ONE_HOUR_PER_MONTH, scale);

        let converted = rate.canonicalize()?;
        let restored = converted.convert_to(TimeUnit::Hour, PeriodUnit::Month)?;

        prop_assert_eq!(
            (converted.value(), converted.numerator(), converted.denominator()),
            (seconds_per_year, TimeUnit::Second, PeriodUnit::Year),
        );
        prop_assert_eq!(
            (restored.value(), restored.numerator(), restored.denominator()),
            (value, TimeUnit::Hour, PeriodUnit::Month),
        );
    }

    #[test]
    fn nonterminating_conversions_return_inexact(
        coefficient in any::<i64>(),
        remainder in 1..=2i128,
        scale in 0..=Decimal::MAX_SCALE,
    ) {
        // Dividing by 3 leaves a repeating decimal when the mantissa is not a multiple of 3.
        let value = Decimal::from_i128_with_scale(i128::from(coefficient) * 3 + remainder, scale);
        let time = Time::from_seconds(value);
        let rate = TimePerPeriod::with_units(value, TimeUnit::Second, PeriodUnit::Year);

        prop_assert_eq!(time.convert_to(TimeUnit::Hour), Err(InexactError));
        prop_assert_eq!(rate.convert_to(TimeUnit::Hour, PeriodUnit::Month), Err(InexactError));
    }

    #[test]
    fn conversions_respect_decimal_scale_limit(
        mantissa in 1..=9i128,
        negative in any::<bool>(),
        scale in (Decimal::MAX_SCALE - 3)..=Decimal::MAX_SCALE,
    ) {
        let mantissa = if negative { -mantissa } else { mantissa };
        let value = Decimal::from_i128_with_scale(mantissa, scale);
        let expected = Decimal::try_from_i128_with_scale(mantissa, scale + 3).map_err(|_| InexactError);

        let energy = Energy::from_watt_hours(value).convert_to(EnergyUnit::KilowattHour);
        let rate = PricePerEnergy::from_euros_per_kilowatt_hour(value).convert_to(PriceUnit::Euro, EnergyUnit::WattHour);

        prop_assert_eq!(energy.map(|energy| energy.value()), expected);
        prop_assert_eq!(rate.map(|rate| rate.value()), expected);
    }

    #[test]
    fn conversions_respect_decimal_magnitude_limit(
        offset in -10i128..=10,
        negative in any::<bool>(),
    ) {
        let limit = Decimal::MAX.mantissa() / WATT_HOURS_PER_KILOWATT_HOUR;
        let magnitude = limit + offset;
        let mantissa = if negative { -magnitude } else { magnitude };
        let value = Decimal::from_i128_with_scale(mantissa, 0);

        let expected = Decimal::try_from_i128_with_scale(mantissa * WATT_HOURS_PER_KILOWATT_HOUR, 0)
            .map_err(|_| InexactError);

        let energy = Energy::from_kilowatt_hours(value).canonicalize();
        let rate = PricePerEnergy::with_units(value, PriceUnit::Euro, EnergyUnit::WattHour).canonicalize();

        prop_assert_eq!(energy.map(|energy| energy.value()), expected);
        prop_assert_eq!(rate.map(|rate| rate.value()), expected);
    }
}
