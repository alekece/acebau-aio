//! Lists read a page at a time.

use std::num::NonZeroUsize;

#[cfg(feature = "serde")]
use serde::Deserialize;
use thiserror::Error as ThisError;

/// An offset without a limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ThisError)]
#[error("an offset needs a limit")]
pub struct OffsetWithoutLimitError;

/// A page of values, such as records, in their natural order, and how many values the whole list holds. Its OpenAPI
/// schema is named after the values', followed by `Page`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Page<R> {
    pub records: Vec<R>,
    /// How many values the whole list holds.
    pub total: usize,
    /// The offset of the following page; none on the last page.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub next: Option<usize>,
}

impl<R> Page<R> {
    /// The page of `records` read from the `offset`-th of `total` values. Another page follows while the values
    /// read end before `total`.
    pub(crate) fn new(records: Vec<R>, offset: usize, total: usize) -> Self {
        let end = offset.saturating_add(records.len());
        let next = (!records.is_empty() && end < total).then_some(end);

        Self { records, total, next }
    }

    /// The same page with each value turned into another by `f`.
    pub fn map<U>(self, f: impl FnMut(R) -> U) -> Page<U> {
        Page {
            records: self.records.into_iter().map(f).collect(),
            total: self.total,
            next: self.next,
        }
    }
}

#[cfg(feature = "utoipa")]
impl<R: utoipa::ToSchema> utoipa::PartialSchema for Page<R> {
    fn schema() -> utoipa::openapi::RefOr<utoipa::openapi::schema::Schema> {
        use utoipa::openapi::{
            Ref,
            schema::{ArrayBuilder, ObjectBuilder, Type},
        };

        let total = ObjectBuilder::new()
            .schema_type(Type::Integer)
            .minimum(Some(0))
            .description(Some("How many values the whole list holds."));

        let next = ObjectBuilder::new()
            .schema_type(Type::Integer)
            .minimum(Some(0))
            .description(Some("The offset of the following page; absent on the last page."));

        ObjectBuilder::new()
            .property("records", ArrayBuilder::new().items(Ref::from_schema_name(R::name())))
            .required("records")
            .property("total", total)
            .required("total")
            .property("next", next)
            .into()
    }
}

#[cfg(feature = "utoipa")]
impl<R: utoipa::ToSchema> utoipa::ToSchema for Page<R> {
    fn name() -> std::borrow::Cow<'static, str> {
        format!("{}Page", R::name()).into()
    }

    fn schemas(schemas: &mut Vec<(String, utoipa::openapi::RefOr<utoipa::openapi::schema::Schema>)>) {
        schemas.push((R::name().into(), R::schema()));
        R::schemas(schemas);
    }
}

/// Which values of a list to read, in the list's natural order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize), serde(try_from = "PageParams"))]
pub enum PageQuery {
    /// Every value.
    All,
    /// At most `limit` values from the `offset`-th.
    Page { limit: NonZeroUsize, offset: usize },
}

/// Described by the query parameters it is read from.
#[cfg(feature = "utoipa")]
impl utoipa::IntoParams for PageQuery {
    fn into_params(
        parameter_in_provider: impl Fn() -> Option<utoipa::openapi::path::ParameterIn>,
    ) -> Vec<utoipa::openapi::path::Parameter> {
        PageParams::into_params(parameter_in_provider)
    }
}

impl TryFrom<PageParams> for PageQuery {
    type Error = OffsetWithoutLimitError;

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
            } => Err(OffsetWithoutLimitError),
        }
    }
}

/// The query parameters a [`PageQuery`] is read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::IntoParams), into_params(parameter_in = Query))]
pub(crate) struct PageParams {
    /// The most values to read, at least 1; every value when left out.
    #[cfg_attr(feature = "utoipa", param(value_type = Option<usize>, minimum = 1))]
    pub(crate) limit: Option<NonZeroUsize>,
    /// How many values to skip before reading, 0 when left out; only with a limit.
    pub(crate) offset: Option<usize>,
}
