//! Parameters read from a request's query.

use acebau_database::PageSize;
use axum::extract::FromRequestParts;
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};

use crate::response::ErrorResponse;

/// The parameters of a request's query; ones that do not parse are rejected as invalid input.
#[derive(FromRequestParts)]
#[from_request(via(axum::extract::Query), rejection(ErrorResponse))]
pub struct Query<T>(pub T);

/// Which page of a list to read, the records identified by `Id` being read in identifier order. Without a limit, the
/// list answers every record as one last page, in its natural order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct PageQuery<Id: ToSchema> {
    /// The most records the page holds, from 1 to 100; every record when left out.
    #[param(value_type = Option<u32>, minimum = 1, maximum = 100)]
    pub limit: Option<PageSize>,
    /// The `next` identifier of the previous page, to read the page after it; only with a limit.
    #[param(value_type = Option<i64>)]
    pub after: Option<Id>,
}
