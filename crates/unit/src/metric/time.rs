use std::time::Duration;

use num_traits::ToPrimitive;

use crate::{Decimal, InexactError, Metric, Unit};

/// An amount of working time, stored in hours.
pub type Time = Metric<TimeUnit>;

/// A unit of working time, such as the hours a person spends on a piece. The second and the millisecond are only
/// read, for durations such as a timeout: time is stored in hours.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum TimeUnit {
    Millisecond,
    Second,
    #[default]
    Hour,
}

impl Unit for TimeUnit {
    const NAME: &'static str = "Time";
    const UNITS: &'static [Self] = &[Self::Millisecond, Self::Second, Self::Hour];

    fn factor(self) -> Decimal {
        Decimal::from(match self {
            Self::Millisecond => 1,
            Self::Second => 1_000,
            Self::Hour => 3_600_000,
        })
    }

    fn symbol(self) -> Option<&'static str> {
        Some(match self {
            Self::Millisecond => "ms",
            Self::Second => "s",
            Self::Hour => "h",
        })
    }

    fn largest() -> Self {
        Self::Hour
    }
}

impl Time {
    pub fn from_hours(value: impl Into<Decimal>) -> Self {
        Self::with_unit(value, TimeUnit::Hour)
    }

    pub fn from_seconds(value: impl Into<Decimal>) -> Self {
        Self::with_unit(value, TimeUnit::Second)
    }
}

/// The same time as a [`Duration`], unless it is negative, too long for one or not a whole number of nanoseconds.
impl TryFrom<Time> for Duration {
    type Error = InexactError;

    fn try_from(time: Time) -> Result<Self, Self::Error> {
        let seconds = time.convert_to(TimeUnit::Second)?.value();
        let seconds = if seconds.is_zero() { Decimal::ZERO } else { seconds };
        let whole_seconds = seconds.trunc();

        let nanoseconds = seconds
            .checked_sub(whole_seconds)
            .and_then(|remainder| remainder.checked_mul(Decimal::from(1_000_000_000)))
            .ok_or(InexactError)?;

        if !nanoseconds.fract().is_zero() {
            return Err(InexactError);
        }

        let whole_seconds = whole_seconds.to_u64().ok_or(InexactError)?;
        let nanoseconds = nanoseconds.to_u32().ok_or(InexactError)?;

        Ok(Self::new(whole_seconds, nanoseconds))
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal::dec;

    use super::*;

    #[test]
    fn times_convert_to_durations_only_when_exact() {
        assert_eq!(Duration::try_from(Time::from_seconds(1)), Ok(Duration::from_secs(1)));
        assert_eq!(
            Duration::try_from(Time::from_seconds(dec!(1.25))),
            Ok(Duration::from_millis(1250))
        );
        assert_eq!(Duration::try_from(Time::from_hours(2)), Ok(Duration::from_secs(7200)));
        assert_eq!(
            Duration::try_from(Time::with_unit(dec!(0.000001), TimeUnit::Millisecond)),
            Ok(Duration::from_nanos(1))
        );
        assert_eq!(
            Duration::try_from(Time::with_unit(dec!(0.0000001), TimeUnit::Millisecond)),
            Err(InexactError)
        );
        assert_eq!(
            Duration::try_from(Time::from_hours(6_000_000)),
            Ok(Duration::from_secs(21_600_000_000))
        );
        assert_eq!(Duration::try_from(Time::from_seconds(-1)), Err(InexactError));
        assert_eq!(
            Duration::try_from(Time::from_seconds(-Decimal::ZERO)),
            Ok(Duration::ZERO)
        );
        assert_eq!(Duration::try_from(Time::new(Decimal::MAX)), Err(InexactError));
    }
}
