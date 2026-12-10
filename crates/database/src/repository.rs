use std::future::Future;

use deranged::RangedU32;

use crate::{Entity, Error, Executor, Expandable, Expanded, Identity, Record, Transaction, Validated};

/// How many values a page holds at most.
pub type PageSize = RangedU32<1, 100>;

/// Values read a page at a time, and the cursor that reads the page after them.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(bound(serialize = "T: serde::Serialize, T::Id: serde::Serialize"))
)]
pub struct Page<T: Identity> {
    pub records: Vec<Record<T>>,
    /// The identifier to read the next page after; none on the last page.
    pub next: Option<T::Id>,
}

impl<T: Identity> Page<T> {
    /// The last page, holding `records`.
    pub fn last(records: Vec<Record<T>>) -> Self {
        Self { records, next: None }
    }

    /// The page of `size` values from `records`, read up to one beyond it: a value beyond the page means another
    /// page follows.
    pub(crate) fn new(mut records: Vec<Record<T>>, size: PageSize) -> Self
    where
        T::Id: Clone,
    {
        let size = size.get() as usize;

        if records.len() <= size {
            return Self::last(records);
        }

        records.truncate(size);

        let next = records.last().map(|record| record.id.clone());

        Self { records, next }
    }

    /// The bound a query reads one beyond a page of `size` with.
    pub(crate) fn limit(size: PageSize) -> i64 {
        i64::from(size.get()) + 1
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
                schema::{ArrayBuilder, ObjectBuilder, OneOfBuilder, Type},
            },
        };

        let next = OneOfBuilder::new()
            .item(T::Id::schema())
            .item(ObjectBuilder::new().schema_type(Type::Null))
            .description(Some(
                "The identifier to read the next page after; null on the last page.",
            ));

        ObjectBuilder::new()
            .property(
                "records",
                ArrayBuilder::new().items(Ref::from_schema_name(Record::<T>::name())),
            )
            .required("records")
            .property("next", next)
            .required("next")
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

    /// The values `ids` name, each once, in identifier order. Fails with [`Error::NotFound`] when one does not
    /// exist.
    fn fetch_many(&mut self, ids: &[T::Id]) -> impl Future<Output = Result<Vec<Record<T>>, Error>> + Send;

    /// The page of at most `size` values, in identifier order, after the value `after`, or from the first one when it
    /// is none, with the cursor of the page after it. Values added above the cursor and values deleted between pages
    /// do not make another value skipped or read twice. An in-flight insert below the cursor can be missed by an
    /// ongoing scan.
    fn fetch_scan(
        &mut self,
        after: Option<T::Id>,
        size: PageSize,
    ) -> impl Future<Output = Result<Page<T>, Error>> + Send;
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
