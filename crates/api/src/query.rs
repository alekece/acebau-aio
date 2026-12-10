//! Parameters read from a request's query.

use std::num::NonZeroUsize;

use axum::extract::FromRequestParts;
use serde::Deserialize;
use thiserror::Error as ThisError;
use utoipa::IntoParams;

use crate::response::ErrorResponse;

/// The parameters of a request's query; ones that do not parse are rejected as invalid input.
#[derive(FromRequestParts)]
#[from_request(via(axum::extract::Query), rejection(ErrorResponse))]
pub struct Query<T>(pub T);

/// An offset without a limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ThisError)]
#[error("an offset needs a limit")]
pub struct OffsetWithoutLimit;

/// Which records of a list to read, in the list's natural order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(try_from = "PageParams")]
pub enum PageQuery {
    /// Every record.
    All,
    /// At most `limit` records from the `offset`-th.
    Page { limit: NonZeroUsize, offset: usize },
}

impl TryFrom<PageParams> for PageQuery {
    type Error = OffsetWithoutLimit;

    fn try_from(params: PageParams) -> Result<Self, Self::Error> {
        match params {
            PageParams {
                limit: None,
                offset: None,
            } => Ok(Self::All),
            PageParams {
                limit: Some(limit),
                offset,
            } => Ok(Self::Page {
                limit,
                offset: offset.unwrap_or_default(),
            }),
            PageParams {
                limit: None,
                offset: Some(_),
            } => Err(OffsetWithoutLimit),
        }
    }
}

/// The query parameters of a [`PageQuery`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PageParams {
    /// The most records to read, at least 1; every record when left out.
    #[param(value_type = Option<usize>, minimum = 1)]
    pub limit: Option<NonZeroUsize>,
    /// How many records to skip before reading, 0 when left out; only with a limit.
    pub offset: Option<usize>,
}
