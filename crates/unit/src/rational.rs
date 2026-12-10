use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{ToPrimitive, Zero};
use thiserror::Error;

use crate::Decimal;

/// Why a quantity could not be computed: its exact value does not fit a [`Decimal`], having too many digits or
/// being too large, or it divides by zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("the quantity cannot be represented exactly")]
pub struct InexactError;

/// Exact arithmetic on decimals, through rationals of unbounded precision.
pub(crate) trait ToRational {
    /// The same number, exactly.
    fn to_rational(self) -> BigRational;
}

impl ToRational for Decimal {
    fn to_rational(self) -> BigRational {
        BigRational::new(BigInt::from(self.mantissa()), BigInt::from(10).pow(self.scale()))
    }
}

/// The way back from exact arithmetic to a decimal.
pub(crate) trait ToDecimal {
    /// The same number as a decimal, or an error when a decimal cannot hold it exactly.
    fn to_decimal(&self) -> Result<Decimal, InexactError>;

    /// The same number, turned into a decimal rounded to ten decimal places when a decimal cannot hold it exactly.
    fn carry(self) -> Carried<Self>
    where
        Self: Sized,
    {
        Carried(self)
    }
}

impl ToDecimal for BigRational {
    fn to_decimal(&self) -> Result<Decimal, InexactError> {
        let mut scale = 0;
        let mut power = BigInt::from(1);

        while !(&power % self.denom()).is_zero() {
            if scale == Decimal::MAX_SCALE {
                return Err(InexactError);
            }

            power *= 10;
            scale += 1;
        }

        let mantissa = (self.numer() * (power / self.denom())).to_i128().ok_or(InexactError)?;

        Decimal::try_from_i128_with_scale(mantissa, scale).map_err(|_| InexactError)
    }
}

/// A number turned into a decimal rounded half away from zero to ten decimal places, when a decimal cannot hold it
/// exactly.
pub(crate) struct Carried<T>(T);

impl Carried<BigRational> {
    /// How many decimal places a number that a decimal cannot hold exactly is rounded to.
    const PLACES: u32 = 10;
}

impl ToDecimal for Carried<BigRational> {
    fn to_decimal(&self) -> Result<Decimal, InexactError> {
        let Self(value) = self;

        value.to_decimal().or_else(|_| {
            let scale = BigRational::from_integer(BigInt::from(10).pow(Self::PLACES));

            ((value * &scale).round() / scale).to_decimal()
        })
    }
}
