//! Suppliers and their PostgreSQL storage.

use std::num::NonZeroUsize;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::AssertSqlSafe;
use struct_patch::Patch;

use crate::{
    Apply, Connection, DeletionImpact, Entity, Error, Executor, Identity, IsolationLevel, ReadOnlyRepository, Record,
    Repository, SqlCompat, Transaction, Validated,
    impact::IMPACT_ITEMS_SQL,
    types::{Email, NonBlank, PhoneNumber, WebAddress},
};

/// The identifier of a supplier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct SupplierId(pub i64);

/// A shop or brand materials and filaments are bought from, such as Leroy Merlin.
#[derive(Debug, Clone, PartialEq, Eq, Patch, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[patch(attribute(cfg_attr(
    feature = "serde",
    serde_with::apply(
        Option<Option<_>> => #[serde(default, with = "::serde_with::rust::double_option")],
        Option<NonBlank> => #[serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")],
    )
)))]
#[patch(attribute(cfg_attr(
    feature = "utoipa",
    serde_with::apply(
        Option<Option<_>> => #[schema(nullable = true)],
        Option<NonBlank> => #[schema(nullable = false)],
    )
)))]
#[patch(attribute(derive(Debug, Default, PartialEq)))]
#[patch(attribute(cfg_attr(feature = "serde", derive(Deserialize))))]
#[patch(attribute(cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))))]
pub struct Supplier {
    /// Unique among suppliers.
    pub name: NonBlank,
    /// The address of its website.
    #[cfg_attr(feature = "serde", serde(default))]
    pub website: Option<WebAddress>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub email: Option<Email>,
    /// Read as French without a country prefix, and answered in its international E.164 form.
    #[cfg_attr(feature = "serde", serde(default))]
    pub phone: Option<PhoneNumber>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub note: Option<NonBlank>,
}

impl Identity for Supplier {
    type Id = SupplierId;
}

impl Entity for Supplier {
    type Context = ();
    type New = Validated<Self>;
    type Effect = ();
}

impl<C: Connection> ReadOnlyRepository<Supplier> for C {
    type Filter = ();

    async fn find(&mut self, (): ()) -> Result<Vec<Record<Supplier>>, Error> {
        let records = sqlx::query_as("SELECT * FROM suppliers ORDER BY name")
            .fetch_all(self.executor())
            .await?;

        Ok(records)
    }

    async fn fetch_by_id(&mut self, id: SupplierId) -> Result<Record<Supplier>, Error> {
        sqlx::query_as("SELECT * FROM suppliers WHERE id = $1")
            .bind(id)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[SupplierId]) -> Result<Vec<Record<Supplier>>, Error> {
        let records = sqlx::query_as("SELECT * FROM suppliers WHERE id = ANY($1) ORDER BY name")
            .bind(ids)
            .fetch_all(self.executor())
            .await?;

        Ok(records)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar("SELECT count(*) FROM suppliers")
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<Supplier>>, Error> {
        let records = sqlx::query_as("SELECT * FROM suppliers ORDER BY name LIMIT $1 OFFSET $2")
            .bind(size.get().to_sql())
            .bind(offset.to_sql())
            .fetch_all(self.executor())
            .await?;

        Ok(records)
    }
}

impl Apply for Supplier {
    type Patch = SupplierPatch;

    async fn apply(self, patch: Self::Patch, _: &mut Transaction<'_>) -> Result<Self, Error> {
        let mut row = self;
        struct_patch::Patch::apply(&mut row, patch);
        Ok(row)
    }
}

impl<C: Connection> Repository<Supplier> for C {
    async fn lock(&mut self, id: SupplierId) -> Result<Supplier, Error> {
        sqlx::query_as("SELECT * FROM suppliers WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn insert(&mut self, row: Validated<Supplier>) -> Result<Record<Supplier>, Error> {
        let mut transaction = self.begin().await?;
        let row = Repository::<Supplier>::validate_row(&mut transaction, row.into_inner(), None).await?;
        let id = sqlx::query_scalar(
            "INSERT INTO suppliers (name, website, email, phone, note) VALUES ($1, $2, $3, $4, $5) RETURNING id",
        )
        .bind(&row.name)
        .bind(&row.website)
        .bind(&row.email)
        .bind(&row.phone)
        .bind(&row.note)
        .fetch_one(transaction.executor())
        .await?;
        transaction.commit().await?;

        Ok(Record {
            id,
            data: row.into_inner(),
        })
    }

    async fn update(&mut self, id: SupplierId, row: Validated<Supplier>) -> Result<(Record<Supplier>, ()), Error> {
        let mut transaction = self.begin().await?;
        let row = Repository::<Supplier>::validate_row(&mut transaction, row.into_inner(), None).await?;
        let query = "UPDATE suppliers SET name = $2, website = $3, email = $4, phone = $5, note = $6 WHERE id = $1";
        let updated = sqlx::query(query)
            .bind(id)
            .bind(&row.name)
            .bind(&row.website)
            .bind(&row.email)
            .bind(&row.phone)
            .bind(&row.note)
            .execute(transaction.executor())
            .await?;

        if updated.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        transaction.commit().await?;

        Ok((
            Record {
                id,
                data: row.into_inner(),
            },
            (),
        ))
    }

    async fn delete(&mut self, id: SupplierId) -> Result<(), Error> {
        let result = sqlx::query("DELETE FROM suppliers WHERE id = $1")
            .bind(id)
            .execute(self.executor())
            .await?;

        if result.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        Ok(())
    }

    /// Its offers, which are part of it.
    async fn deletion_impact(&mut self, id: SupplierId) -> Result<Vec<DeletionImpact>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;

        transaction.repository::<Supplier>().ensure_exists(id).await?;

        let rows = sqlx::query_as(AssertSqlSafe(format!(
            "WITH {IMPACT_ITEMS_SQL} SELECT items.*, 'deleted' AS effect, NULL AS field \
             FROM impact_items AS items JOIN offers ON items.kind = 'offer' AND items.id = offers.id \
             WHERE offers.supplier_id = $1 \
             ORDER BY kind, label, id",
        )))
        .bind(id)
        .fetch_all(transaction.executor())
        .await?;

        transaction.commit().await?;

        Ok(DeletionImpact::from_rows(rows))
    }
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database, ItemKind,
        testing::{
            assert_deletion_impact_contract, assert_repository_contract, name, store_catalogue, touched, validated,
        },
    };

    fn supplier(label: &str) -> Supplier {
        Supplier {
            name: name(label),
            website: None,
            email: None,
            phone: None,
            note: None,
        }
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_repository_contract(pool: PgPool) {
        assert_repository_contract::<Supplier, _, _>(
            &mut Database::from(pool),
            ["Delta", "Beta", "Alpha"].map(|label| validated(supplier(label))),
            Clone::clone,
            || SupplierPatch {
                note: Some(Some(name("Local"))),
                ..Default::default()
            },
            |row| row.note = Some(name("Local")),
            |row| &row.name,
        )
        .await;
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn deleting_a_supplier_takes_its_offers_which_are_part_of_it(pool: PgPool) {
        let mut database = Database::from(pool);
        let catalogue = store_catalogue(&mut database).await;
        let offer = |id, label, parent| touched(ItemKind::Offer, id, label, &[parent], None);

        assert_deletion_impact_contract::<Supplier>(
            &mut database,
            Some(SupplierId(2)),
            SupplierId(1),
            &[
                offer(
                    catalogue.material_offer,
                    "Câble textile · Leroy Merlin",
                    (ItemKind::Material, 1),
                ),
                offer(
                    catalogue.filament_offer,
                    "Polymaker PLA Silver · Leroy Merlin",
                    (ItemKind::Filament, 1),
                ),
            ],
        )
        .await;
    }
}
