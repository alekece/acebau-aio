use crate::{Decimal, Exact, InexactError, Metric, Unit};

/// An amount of money, stored in euros.
pub type Price = Metric<PriceUnit>;

/// A unit of money.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PriceUnit {
    #[default]
    Euro,
}

impl Unit for PriceUnit {
    const NAME: &'static str = "Price";
    const UNITS: &'static [Self] = &[Self::Euro];

    fn factor(self) -> Decimal {
        Decimal::ONE
    }

    fn symbol(self) -> Option<&'static str> {
        Some("€")
    }
}

impl Price {
    pub fn from_euros(value: impl Into<Decimal>) -> Self {
        Self::with_unit(value, PriceUnit::Euro)
    }

    /// The price excluding VAT at a fractional rate (0.2 for 20%). A repeating amount is carried to ten
    /// decimal places. Fails if the divisor is zero or the amount exceeds decimal range.
    pub fn to_ht(self, rate: Decimal) -> Result<Self, InexactError> {
        let factor = Decimal::ONE.checked_add(rate).ok_or(InexactError)?;

        Exact::from(self).checked_divided_by(factor)?.carried()
    }

    /// The price including VAT at a fractional rate (0.2 for 20%). Returns a whole-cent price when it
    /// converts back to this same HT amount. Fails if the amount exceeds decimal range.
    pub fn to_ttc(self, rate: Decimal) -> Result<Self, InexactError> {
        let factor = Decimal::ONE.checked_add(rate).ok_or(InexactError)?;
        let gross = Exact::from(self).scaled(factor).carried()?;
        let cents = Self::from_euros(gross.value().round_dp(2).normalize());

        if cents != gross && cents.to_ht(rate) == Ok(self) {
            return Ok(cents);
        }

        Ok(gross)
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal::dec;

    use super::*;

    #[test]
    fn vat_preserves_cent_prices_and_precise_net_amounts() {
        let rate = dec!(0.2);
        let gross = Price::from_euros(dec!(19.99));
        let net = gross.to_ht(rate).unwrap();

        assert_eq!(net.value(), dec!(16.6583333333));
        assert_eq!(net.to_ttc(rate), Ok(gross));
        assert_eq!(
            Price::from_euros(dec!(16.6583333334)).to_ttc(rate).unwrap().value(),
            dec!(19.99000000008)
        );
        assert_eq!(gross.to_ht(dec!(0)), Ok(gross));
        assert_eq!(gross.to_ht(dec!(1)).unwrap().value(), dec!(9.995));
        assert_eq!(Price::from_euros(Decimal::MAX).to_ttc(rate), Err(InexactError));
    }
}
