//! Filtered pages of workshop records.

use std::num::NonZeroUsize;

use sqlx::{Postgres, QueryBuilder};

use crate::{
    Connection, Error, Executor, Handle, Identity, IsolationLevel, Page, ReadOnlyRepository, Record, SqlCompat,
    Transaction,
    handle::AsRepository,
    models::{Environment, EnvironmentId},
};

const STOCK_PAGE_LIMIT: usize = 20;

/// A page of at most 20 stock records, sorted over the full selection.
#[derive(Clone, Copy)]
pub struct StockPage<Order> {
    pub offset: usize,
    pub limit: Option<NonZeroUsize>,
    pub sort: Option<Order>,
    pub descending: bool,
}

impl<Order> Default for StockPage<Order> {
    fn default() -> Self {
        Self {
            offset: 0,
            limit: None,
            sort: None,
            descending: false,
        }
    }
}

impl<Order> StockPage<Order> {
    pub(super) fn size(&self) -> usize {
        self.limit
            .map_or(STOCK_PAGE_LIMIT, NonZeroUsize::get)
            .min(STOCK_PAGE_LIMIT)
    }
}

pub(super) trait StockSelection {
    type Order;

    fn workshop(&mut self) -> &mut Option<EnvironmentId>;
    fn page(&mut self) -> &mut Option<StockPage<Self::Order>>;
    fn column(order: &Self::Order) -> &'static str;
    fn restrict(&self, query: &mut QueryBuilder<Postgres>);
}

impl<C: Connection, T: Identity> Handle<'_, C, T, AsRepository> {
    fn selection(projection: &'static str, filter: &mut impl StockSelection) -> QueryBuilder<Postgres> {
        let mut query = QueryBuilder::new(projection);

        query.push(T::TABLE).push(" WHERE true");

        if let Some(id) = *filter.workshop() {
            query.push(" AND environment_id = ").push_bind(id);
        }

        filter.restrict(&mut query);

        query
    }

    pub(super) async fn stock_records<F: StockSelection>(mut self, mut filter: F) -> Result<Vec<Record<T>>, Error>
    where
        C: ReadOnlyRepository<T, Filter = F>,
    {
        let mut query = Self::selection("SELECT * FROM ", &mut filter);
        let page = filter.page().as_ref();

        query.push(" ORDER BY ");

        if let Some(page) = page
            && let Some(sort) = &page.sort
        {
            query
                .push(F::column(sort))
                .push(if page.descending { " DESC, " } else { " ASC, " });
        }

        query.push(T::ORDER_BY);

        if let Some(page) = page {
            query
                .push(" LIMIT ")
                .push_bind(page.size().to_sql())
                .push(" OFFSET ")
                .push_bind(page.offset.to_sql());
        }

        Ok(query.build_query_as().fetch_all(self.executor()).await?)
    }

    pub(super) async fn workshop_page<F: StockSelection>(mut self, mut filter: F) -> Result<Page<Record<T>>, Error>
    where
        for<'t> Transaction<'t>: ReadOnlyRepository<T, Filter = F>,
    {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;
        let environment_id = *filter.workshop();
        let workshop = transaction.repository::<Environment>().workshop(environment_id).await?;
        let page = transaction.repository::<T>().stock_page(workshop.id, filter).await?;

        transaction.commit().await?;

        Ok(page)
    }
}

impl<T: Identity> Handle<'_, Transaction<'_>, T, AsRepository> {
    pub(super) async fn stock_page<F: StockSelection>(
        mut self,
        environment_id: EnvironmentId,
        mut filter: F,
    ) -> Result<Page<Record<T>>, Error>
    where
        for<'t> Transaction<'t>: ReadOnlyRepository<T, Filter = F>,
    {
        *filter.workshop() = Some(environment_id);

        let offset = filter.page().get_or_insert_default().offset;

        let count = Self::selection("SELECT count(*) FROM ", &mut filter)
            .build_query_scalar()
            .fetch_one(self.executor())
            .await?;

        let records = self.find(filter).await?;

        Ok(Page::new(records, offset, usize::from_sql(count)?))
    }
}
