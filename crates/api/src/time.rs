use std::{str::FromStr, time::Duration};

use acebau_unit::Time;
use derive_more::{Deref, Display};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A duration between `MIN` and `MAX` seconds inclusive, read as a time with its unit. The unit is kept and
/// whitespace is normalized when written; the value must be a whole number of nanoseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deref, Display)]
#[display("{time}")]
pub struct RangedDuration<const MIN: u64, const MAX: u64> {
    time: Time,
    #[deref]
    duration: Duration,
}

impl<const MIN: u64, const MAX: u64> FromStr for RangedDuration<MIN, MAX> {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let time = text.parse::<Time>().map_err(|error| error.to_string())?;

        if time < Time::from_seconds(MIN) {
            return Err(format!("the duration must be at least {MIN} s"));
        }

        if time > Time::from_seconds(MAX) {
            return Err(format!("the duration must be at most {MAX} s"));
        }

        Duration::try_from(time)
            .map(|duration| Self { time, duration })
            .map_err(|_| "the duration must be a whole number of nanoseconds".to_owned())
    }
}

impl<'de, const MIN: u64, const MAX: u64> Deserialize<'de> for RangedDuration<MIN, MAX> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

impl<const MIN: u64, const MAX: u64> Serialize for RangedDuration<MIN, MAX> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Timeout = RangedDuration<1, 3600>;

    #[test]
    fn ranged_durations_read_a_time_with_its_unit() {
        assert_eq!(*"1s".parse::<Timeout>().unwrap(), Duration::from_secs(1));
        assert_eq!(*"1 h".parse::<Timeout>().unwrap(), Duration::from_secs(3600));
        assert_eq!(*"1.25 s".parse::<Timeout>().unwrap(), Duration::from_millis(1250));
        assert_eq!(*"1500ms".parse::<Timeout>().unwrap(), Duration::from_millis(1500));
        assert!("soon".parse::<Timeout>().is_err());
        assert!("5".parse::<Timeout>().is_err());
        assert!("1.0000000001 s".parse::<Timeout>().is_err());
    }

    #[test]
    fn ranged_durations_reject_values_outside_their_inclusive_bounds() {
        assert!("999 ms".parse::<Timeout>().is_err());
        assert!("3600001 ms".parse::<Timeout>().is_err());
        assert!("-5 s".parse::<Timeout>().is_err());
    }

    #[test]
    fn ranged_durations_display_their_unit_with_normalized_whitespace() {
        for (text, display) in [
            ("5s", "5 s"),
            ("1.25 s", "1.25 s"),
            ("1500ms", "1500 ms"),
            ("1 h", "1 h"),
        ] {
            assert_eq!(text.parse::<Timeout>().unwrap().to_string(), display);
        }
    }
}
