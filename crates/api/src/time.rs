use std::{str::FromStr, time::Duration};

use derive_more::Deref;
use jiff::SignedDuration;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A non-negative duration parsed from a friendly string such as `5s` or `1m 30s`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deref)]
pub struct HumanDuration(Duration);

impl FromStr for HumanDuration {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let duration: SignedDuration = text.parse().map_err(|error: jiff::Error| error.to_string())?;

        Duration::try_from(duration)
            .map(Self)
            .map_err(|_| "the duration is negative".to_owned())
    }
}

impl<'de> Deserialize<'de> for HumanDuration {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

impl Serialize for HumanDuration {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let duration = SignedDuration::try_from(self.0).map_err(serde::ser::Error::custom)?;

        serializer.collect_str(&format_args!("{duration:#}"))
    }
}

/// A human duration constrained to `MIN..=MAX` whole seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deref)]
pub struct RangedHumanDuration<const MIN: u64, const MAX: u64>(HumanDuration);

impl<const MIN: u64, const MAX: u64> FromStr for RangedHumanDuration<MIN, MAX> {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let duration: HumanDuration = text.parse()?;

        if *duration < Duration::from_secs(MIN) {
            return Err(format!("the duration must be at least {MIN}s"));
        }

        if *duration > Duration::from_secs(MAX) {
            return Err(format!("the duration must be at most {MAX}s"));
        }

        Ok(Self(duration))
    }
}

impl<'de, const MIN: u64, const MAX: u64> Deserialize<'de> for RangedHumanDuration<MIN, MAX> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

impl<const MIN: u64, const MAX: u64> Serialize for RangedHumanDuration<MIN, MAX> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn human_durations_parse_friendly_and_iso_formats() {
        assert_eq!(*"5s".parse::<HumanDuration>().unwrap(), Duration::from_secs(5));
        assert_eq!(*"1m 30s".parse::<HumanDuration>().unwrap(), Duration::from_secs(90));
        assert_eq!(*"PT5S".parse::<HumanDuration>().unwrap(), Duration::from_secs(5));
        assert!(" -5s".trim().parse::<HumanDuration>().is_err());
        assert!("soon".parse::<HumanDuration>().is_err());
    }

    #[test]
    fn ranged_human_durations_reject_values_outside_their_inclusive_bounds() {
        type Timeout = RangedHumanDuration<1, 3600>;

        assert_eq!(**"1s".parse::<Timeout>().unwrap(), Duration::from_secs(1));
        assert_eq!(**"1h".parse::<Timeout>().unwrap(), Duration::from_secs(3600));
        assert!("999ms".parse::<Timeout>().is_err());
        assert!("1h 1ms".parse::<Timeout>().is_err());
        assert!("-5s".parse::<Timeout>().is_err());
        assert!("soon".parse::<Timeout>().is_err());
    }
}
