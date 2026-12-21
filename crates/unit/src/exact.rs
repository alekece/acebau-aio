use std::{
    cmp::Ordering,
    marker::PhantomData,
    ops::{Add, Sub},
};

use num_rational::BigRational;
use num_traits::Zero;

use crate::{
    Decimal, Energy, Metric, Power, Price, Ratio, Scalar, Time, TimeUnit, Unit,
    rational::{InexactError, ToDecimal, ToRational},
};

/// A quantity of type `Q`, a [`Metric`] or a [`Ratio`], in the middle of a calculation.
///
/// It holds its exact value with unbounded precision, so a chain of operations never rounds, overflows nor panics.
/// Only `carried` turns it back into a quantity, carrying a value that a decimal cannot hold exactly to ten decimal
/// places.
#[derive(Debug, Clone)]
pub struct Exact<Q> {
    /// The value in the smallest unit of each dimension.
    value: BigRational,
    quantity: PhantomData<Q>,
}

impl<Q> Exact<Q> {
    fn from_rational(value: BigRational) -> Self {
        Self {
            value,
            quantity: PhantomData,
        }
    }

    /// The quantity `factor` times.
    pub fn scaled(self, factor: Decimal) -> Self {
        Self::from_rational(self.value * factor.to_rational())
    }

    /// The quantity divided by `divisor`. Fails when `divisor` is zero.
    pub fn checked_divided_by(self, divisor: Decimal) -> Result<Self, InexactError> {
        self.divided(divisor.to_rational()).map(Self::from_rational)
    }

    /// The quotient of `self` by `divisor`, failing only when `divisor` is zero.
    fn divided(self, divisor: BigRational) -> Result<BigRational, InexactError> {
        if divisor.is_zero() {
            return Err(InexactError);
        }

        Ok(self.value / divisor)
    }
}

impl Exact<Price> {
    /// The smallest whole number of cents covering this amount, or an error if it cannot fit in a decimal.
    pub fn ceil_to_cent(self) -> Result<Price, InexactError> {
        let hundred = Decimal::ONE_HUNDRED.to_rational();

        ((self.value * &hundred).ceil() / hundred)
            .to_decimal()
            .map(Price::from_euros)
    }
}

impl<U: Unit> Exact<Metric<U>> {
    /// The rate of `self` per `denominator`. Fails when `denominator` is zero.
    pub fn checked_per<D: Unit>(self, denominator: Exact<Metric<D>>) -> Result<Exact<Ratio<U, D>>, InexactError> {
        self.divided(denominator.value).map(Exact::from_rational)
    }

    /// The share `self` is of `whole`. Fails when `whole` is zero.
    pub fn checked_fraction_of(self, whole: Self) -> Result<Exact<Scalar>, InexactError> {
        self.divided(whole.value).map(Exact::from_rational)
    }

    /// The quantity in the dimension's smallest unit, carried to ten decimal places when a decimal cannot hold it
    /// exactly. Fails only when it is too large for a decimal.
    pub fn carried(self) -> Result<Metric<U>, InexactError> {
        self.value
            .carry()
            .to_decimal()
            .map(|value| Metric::with_unit(value, U::default()))
    }
}

impl<N: Unit, D: Unit> Exact<Ratio<N, D>> {
    /// The quantity of the numerator's dimension over `metric`, such as the price of some energy.
    pub fn times(self, metric: Exact<Metric<D>>) -> Exact<Metric<N>> {
        Exact::from_rational(self.value * metric.value)
    }

    /// The rate of `self` per `other`, both over the same dimension. Fails when `other` is zero.
    pub fn checked_per<E: Unit>(self, other: Exact<Ratio<E, D>>) -> Result<Exact<Ratio<N, E>>, InexactError> {
        self.divided(other.value).map(Exact::from_rational)
    }

    /// The rate in the units ratios are stored in, carried to ten decimal places when a decimal cannot hold it
    /// exactly. Fails only when it is too large for a decimal.
    pub fn carried(self) -> Result<Ratio<N, D>, InexactError> {
        (self.value * D::largest().factor().to_rational())
            .carry()
            .to_decimal()
            .map(|value| Ratio::with_units(value, N::default(), D::largest()))
    }
}

impl Exact<Power> {
    /// The energy drawn at this power during `time`.
    pub fn during(self, time: Exact<Time>) -> Exact<Energy> {
        // W × s, the smallest units of power and time, makes 1/3600 Wh, the smallest unit of energy.
        Exact::from_rational(self.value * time.value / TimeUnit::Hour.factor().to_rational())
    }
}

impl<U: Unit> From<Metric<U>> for Exact<Metric<U>> {
    fn from(metric: Metric<U>) -> Self {
        Self::from_rational(metric.exact())
    }
}

impl<N: Unit, D: Unit> From<Ratio<N, D>> for Exact<Ratio<N, D>> {
    fn from(ratio: Ratio<N, D>) -> Self {
        Self::from_rational(ratio.exact())
    }
}

impl<Q> Add for Exact<Q> {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self::from_rational(self.value + other.value)
    }
}

impl<Q> Sub for Exact<Q> {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self::from_rational(self.value - other.value)
    }
}

impl<Q> PartialEq for Exact<Q> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl<Q> Eq for Exact<Q> {}

impl<Q> PartialOrd for Exact<Q> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<Q> Ord for Exact<Q> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.value.cmp(&other.value)
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal::dec;

    use super::*;
    use crate::{
        Period, PeriodUnit, Price, PricePerEnergy, PricePerPeriod, PricePerTime, PriceUnit, TimePerPeriod, TimeUnit,
    };

    #[test]
    fn rounding_up_to_a_cent_keeps_fractions_beyond_decimal_precision() {
        let extra = Exact::from(Price::from_euros(1))
            .checked_divided_by(dec!(300000000000))
            .unwrap();

        let amount = Exact::from(Price::from_euros(dec!(1.23)));

        assert_eq!(
            (amount.clone() + extra.clone()).ceil_to_cent(),
            Ok(Price::from_euros(dec!(1.24)))
        );
        assert_eq!((amount - extra).ceil_to_cent(), Ok(Price::from_euros(dec!(1.23))));
    }

    #[test]
    fn a_quantity_divided_by_a_number_stays_exact() {
        let price = Exact::from(Price::from_euros(1));

        assert_eq!(
            price
                .clone()
                .checked_divided_by(dec!(3))
                .unwrap()
                .scaled(dec!(3))
                .carried()
                .unwrap(),
            Price::from_euros(1)
        );
        assert_eq!(
            price.clone().checked_divided_by(dec!(0.8)).unwrap().carried().unwrap(),
            Price::from_euros(dec!(1.25))
        );
        assert!(price.checked_divided_by(Decimal::ZERO).is_err());
    }

    #[test]
    fn calculations_stay_exact_until_carried_to_ten_decimal_places() {
        let third = Exact::from(Price::from_euros(10))
            .checked_per(Exact::from(Time::from_hours(3)))
            .unwrap();

        assert_eq!(
            third.clone().carried().unwrap(),
            PricePerTime::from_euros_per_hour(dec!(3.3333333333))
        );
        assert_eq!(
            (third.clone() + third.clone() + third.clone()).carried().unwrap(),
            PricePerTime::from_euros_per_hour(10),
            "no intermediate rounding"
        );
        assert_eq!(
            (Exact::from(PricePerTime::from_euros_per_hour(10)) - third.clone() - third)
                .carried()
                .unwrap(),
            PricePerTime::from_euros_per_hour(dec!(3.3333333333))
        );
        assert_eq!(
            Exact::from(Price::from_euros(2))
                .checked_per(Exact::from(Time::from_hours(3)))
                .unwrap()
                .carried()
                .unwrap(),
            PricePerTime::from_euros_per_hour(dec!(0.6666666667))
        );
    }

    #[test]
    fn calculations_combine_dimensions_through_their_smallest_units() {
        let monthly = PricePerPeriod::with_units(450, PriceUnit::Euro, PeriodUnit::Month);
        let hours = Exact::from(TimePerPeriod::with_units(730, TimeUnit::Hour, PeriodUnit::Month));

        assert_eq!(
            Exact::from(monthly).checked_per(hours).unwrap().carried().unwrap(),
            PricePerTime::from_euros_per_hour(dec!(0.6164383562))
        );
        assert_eq!(
            Exact::from(PricePerEnergy::from_euros_per_kilowatt_hour(dec!(0.21)))
                .times(Exact::from(Energy::from_kilowatt_hours(2)))
                .carried()
                .unwrap(),
            Price::from_euros(dec!(0.42))
        );
        assert_eq!(
            Exact::from(Power::from_watts(110))
                .during(Exact::from(Time::from_hours(2)))
                .carried()
                .unwrap(),
            Energy::from_kilowatt_hours(dec!(0.22))
        );
        assert_eq!(
            Exact::from(Period::from_months(3))
                .checked_fraction_of(Exact::from(Period::from_years(1)))
                .unwrap()
                .carried()
                .unwrap(),
            Scalar::from_number(dec!(0.25))
        );
    }

    #[test]
    fn calculations_fail_on_a_zero_divisor_or_a_result_too_large_for_a_decimal() {
        assert_eq!(
            Exact::from(Price::from_euros(1))
                .checked_per(Exact::from(Time::default()))
                .err(),
            Some(InexactError)
        );
        assert_eq!(
            Exact::from(Price::from_euros(Decimal::MAX)).scaled(dec!(2)).carried(),
            Err(InexactError)
        );
        assert!(Exact::from(Time::from_hours(1)) < Exact::from(Time::from_hours(dec!(1.0000000000000000000000000001))));
    }
}
