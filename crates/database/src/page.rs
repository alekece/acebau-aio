//! Lists read a page at a time.

use std::num::NonZeroUsize;

use derive_where::derive_where;
#[cfg(feature = "serde")]
use serde::Deserialize;
use sqlx::{FromRow, Row, postgres::PgRow};
use thiserror::Error as ThisError;

use crate::{Error, Identity, Record};

/// An offset without a limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ThisError)]
#[error("an offset needs a limit")]
pub struct OffsetWithoutLimit;

/// A page of values, in the type's natural order, and how many values the whole list holds.
#[derive_where(Debug, Clone, PartialEq, Eq; Record<T>)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(bound(serialize = "T: serde::Serialize, T::Id: serde::Serialize"))
)]
pub struct Page<T: Identity> {
    pub records: Vec<Record<T>>,
    /// How many values the whole list holds.
    pub total: usize,
    /// The offset of the following page; none on the last page.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub next: Option<usize>,
}

impl<T: Identity> Page<T> {
    /// The page of `records` read from the `offset`-th of `total` values. Another page follows while the values
    /// read end before `total`.
    pub fn new(records: Vec<Record<T>>, offset: usize, total: usize) -> Self {
        let end = offset.saturating_add(records.len());
        let next = (!records.is_empty() && end < total).then_some(end);

        Self { records, total, next }
    }

    /// The page of the records `rows` hold, read from the `offset`-th value of the list they count. Fails with
    /// [`Error::Query`] when the count is negative or too large.
    pub(crate) fn counted(rows: Vec<Counted<Record<T>>>, offset: usize) -> Result<Self, Error> {
        let total = rows.first().map_or(Ok(0), |row| usize::from_bigint(row.total))?;
        let records = rows.into_iter().filter_map(Counted::into_record).collect();

        Ok(Self::new(records, offset, total))
    }
}

#[cfg(feature = "utoipa")]
impl<T> utoipa::PartialSchema for Page<T>
where
    T: Identity + utoipa::ToSchema,
    T::Id: utoipa::PartialSchema,
{
    fn schema() -> utoipa::openapi::RefOr<utoipa::openapi::schema::Schema> {
        use utoipa::{
            ToSchema,
            openapi::{
                Ref,
                schema::{ArrayBuilder, ObjectBuilder, Type},
            },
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
            .property(
                "records",
                ArrayBuilder::new().items(Ref::from_schema_name(Record::<T>::name())),
            )
            .required("records")
            .property("total", total)
            .required("total")
            .property("next", next)
            .into()
    }
}

#[cfg(feature = "utoipa")]
impl<T> utoipa::ToSchema for Page<T>
where
    T: Identity + utoipa::ToSchema,
    T::Id: utoipa::PartialSchema,
{
    fn name() -> std::borrow::Cow<'static, str> {
        format!("{}Page", T::name()).into()
    }

    fn schemas(schemas: &mut Vec<(String, utoipa::openapi::RefOr<utoipa::openapi::schema::Schema>)>) {
        use utoipa::PartialSchema;

        schemas.push((Record::<T>::name().into(), Record::<T>::schema()));
        <Record<T> as utoipa::ToSchema>::schemas(schemas);
    }
}

/// A row of a query that reads values beside how many values their list holds, in one snapshot: the count, and the
/// record the row holds, none when the row only carries the count of an empty selection. The row holds a record when
/// its `id` column is set.
pub(crate) struct Counted<R> {
    total: i64,
    record: Option<R>,
}

impl<R> Counted<R> {
    /// The record the row holds, if any.
    pub(crate) fn into_record(self) -> Option<R> {
        self.record
    }
}

impl<'r, R: FromRow<'r, PgRow>> FromRow<'r, PgRow> for Counted<R> {
    fn from_row(row: &'r PgRow) -> Result<Self, sqlx::Error> {
        let id: Option<i64> = row.try_get("id")?;

        Ok(Self {
            total: row.try_get("total")?,
            record: id.map(|_| R::from_row(row)).transpose()?,
        })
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

/// A count written to or read from a query as a `bigint`.
pub(crate) trait BigintCount: Sized {
    /// The count as a `bigint`, saturated at its largest value.
    fn to_bigint(self) -> i64;

    /// The count a query read. Fails with [`Error::Query`] when it is negative or too large.
    fn from_bigint(count: i64) -> Result<Self, Error>;
}

impl BigintCount for usize {
    fn to_bigint(self) -> i64 {
        i64::try_from(self).unwrap_or(i64::MAX)
    }

    fn from_bigint(count: i64) -> Result<Self, Error> {
        Self::try_from(count).map_err(|error| Error::Query(sqlx::Error::Decode(Box::new(error))))
    }
}
