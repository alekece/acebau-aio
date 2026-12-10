use std::{future::Future, num::NonZeroUsize};

use derive_where::derive_where;

use crate::{Entity, Error, Executor, Expandable, Expanded, Identity, Record, Transaction, Validated};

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

/// The stored values of type `T`, read only: entities, or entities expanded with what is read beside them.
pub trait ReadOnlyRepository<T: Identity> {
    /// What narrows down the values to find; its default keeps every value.
    type Filter: Default + Send;

    /// The values `filter` keeps, in the type's natural order.
    fn find(&mut self, filter: Self::Filter) -> impl Future<Output = Result<Vec<Record<T>>, Error>> + Send;

    /// Every value, in the type's natural order, such as by name.
    fn fetch_all(&mut self) -> impl Future<Output = Result<Vec<Record<T>>, Error>> + Send {
        self.find(Self::Filter::default())
    }

    /// The value `id`. Fails with [`Error::NotFound`] when it does not exist.
    fn fetch_by_id(&mut self, id: T::Id) -> impl Future<Output = Result<Record<T>, Error>> + Send;

    /// The values `ids` name that exist, each once, in the type's natural order.
    fn fetch_many(&mut self, ids: &[T::Id]) -> impl Future<Output = Result<Vec<Record<T>>, Error>> + Send;

    /// At most `size` values from the `offset`-th, in the type's natural order, and how many values there are.
    fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> impl Future<Output = Result<Page<T>, Error>> + Send;
}

/// The values of type `T` that have no identity of their own, read only.
pub trait View<T> {
    /// What narrows down the values to find; its default keeps every value.
    type Filter: Default + Send;

    /// The values `filter` keeps, in the type's natural order.
    fn find(&mut self, filter: Self::Filter) -> impl Future<Output = Result<Vec<T>, Error>> + Send;
}

/// The stored records of type `E`, read and written.
pub trait Repository<E: Entity>: ReadOnlyRepository<E> {
    /// Stores a new record. Fails with [`Error::UniqueViolation`] when another record has its name.
    fn insert(&mut self, entity: &Validated<E>) -> impl Future<Output = Result<Record<E>, Error>> + Send;

    /// Patches `id` atomically and writes the resulting validated entity. Fails with [`Error::NotFound`]
    /// when it does not exist and [`Error::UniqueViolation`] when another record has the new name.
    fn update(&mut self, id: E::Id, patch: E::Patch) -> impl Future<Output = Result<Record<E>, Error>> + Send;

    /// Deletes the record `id` for good. Fails with [`Error::NotFound`] when it does not exist.
    fn delete(&mut self, id: E::Id) -> impl Future<Output = Result<(), Error>> + Send;

    /// Stores a new record and reads it back expanded in the same transaction, so it is stored only when it can be
    /// read. Fails as [`Repository::insert`] does.
    fn insert_then_expand(
        &mut self,
        entity: &Validated<E>,
    ) -> impl Future<Output = Result<Record<Expanded<E>>, Error>> + Send
    where
        Self: Executor,
        E: Expandable + Send + Sync,
        E::Id: Send,
        E::Metadata: Send,
        for<'t> Transaction<'t>: Repository<E> + ReadOnlyRepository<Expanded<E>>,
    {
        async move {
            let mut transaction = self.begin().await?;
            let id = Repository::<E>::insert(&mut transaction, entity).await?.id;
            let expanded = ReadOnlyRepository::<Expanded<E>>::fetch_by_id(&mut transaction, id).await?;

            transaction.commit().await?;

            Ok(expanded)
        }
    }

    /// Patches `id` and reads it back expanded in the same transaction, so it changes only when it can be read.
    /// Fails as [`Repository::update`] does.
    fn update_then_expand(
        &mut self,
        id: E::Id,
        patch: E::Patch,
    ) -> impl Future<Output = Result<Record<Expanded<E>>, Error>> + Send
    where
        Self: Executor,
        E: Expandable + Send,
        E::Id: Clone + Send,
        E::Patch: Send,
        E::Metadata: Send,
        for<'t> Transaction<'t>: Repository<E> + ReadOnlyRepository<Expanded<E>>,
    {
        async move {
            let mut transaction = self.begin().await?;

            Repository::<E>::update(&mut transaction, id.clone(), patch).await?;

            let expanded = ReadOnlyRepository::<Expanded<E>>::fetch_by_id(&mut transaction, id).await?;

            transaction.commit().await?;

            Ok(expanded)
        }
    }
}
