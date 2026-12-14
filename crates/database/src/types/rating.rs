use derive_more::{Deref, Display};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Why a number is not a rating.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("a rating is from 1 to 5")]
pub struct RatingError;

/// A quality rating from 1 to 5 stars.
#[derive(Debug, Deref, Display, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent, no_pg_array)]
#[cfg_attr(
    feature = "serde",
    derive(Serialize, Deserialize),
    serde(try_from = "i16", into = "i16")
)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(value_type = i16, minimum = 1, maximum = 5))]
pub struct Rating(i16);

impl Rating {
    pub fn new(stars: i16) -> Result<Self, RatingError> {
        if !(1..=5).contains(&stars) {
            return Err(RatingError);
        }

        Ok(Self(stars))
    }
}

impl TryFrom<i16> for Rating {
    type Error = RatingError;

    fn try_from(stars: i16) -> Result<Self, Self::Error> {
        Self::new(stars)
    }
}

impl From<Rating> for i16 {
    fn from(rating: Rating) -> Self {
        rating.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rating_is_from_1_to_5() {
        for stars in 1..=5 {
            assert_eq!(*Rating::new(stars).unwrap(), stars);
        }

        for stars in [0, 6, -1] {
            assert_eq!(Rating::new(stars), Err(RatingError));
        }
    }
}
