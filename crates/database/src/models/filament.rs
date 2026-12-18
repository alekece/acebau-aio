//! Filaments and their PostgreSQL storage.

use std::num::NonZeroUsize;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{AssertSqlSafe, Postgres, postgres::PgArguments, query::QueryAs};

use crate::{
    Connection, DeletionImpact, Entity, Error, Executor, Expandable, Expanded, Identity, IsolationLevel, NewEntity,
    ReadOnlyRepository, Record, Repository, SqlCompat, Transaction, Validated,
    impact::IMPACT_ITEMS_SQL,
    models::{FilamentKinds, ItemOffers, ReferentialEntry, ReferentialEntryId, ReferentialEntryRef},
    types::{NonBlank, Shade},
};

/// The identifier of a filament.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct FilamentId(pub i64);

/// One colour of a brand's range of filament, such as Elegoo PLA Matte Café, unique by brand, kind and colour.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Filament {
    /// Such as Elegoo.
    pub brand: NonBlank,
    /// An entry of the filament kinds, such as PLA Matte.
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<ReferentialEntryId>))]
    pub kind_id: Option<ReferentialEntryId<FilamentKinds>>,
    /// The name of the colour, such as Café.
    pub colour: NonBlank,
    /// The colour it shows.
    pub shade: Shade,
    /// A short practical detail.
    pub note: Option<NonBlank>,
}

/// A filament to create.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct NewFilament {
    pub brand: NonBlank,
    /// Its kind, an entry of the filament kinds, which gain an entry given by a name they lack.
    #[cfg_attr(feature = "utoipa", schema(value_type = crate::models::referential_entry::schema::ReferentialEntryRef))]
    pub kind: ReferentialEntryRef<FilamentKinds>,
    pub colour: NonBlank,
    pub shade: Shade,
    #[cfg_attr(feature = "serde", serde(default))]
    pub note: Option<NonBlank>,
}

/// The fields of a filament to change; a field left out keeps its value, and `null` clears an optional one.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct FilamentPatch {
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub brand: Option<NonBlank>,
    /// Its kind, as [`NewFilament::kind`] gives it.
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(
        feature = "utoipa",
        schema(nullable = false, value_type = Option<crate::models::referential_entry::schema::ReferentialEntryRef>)
    )]
    pub kind: Option<ReferentialEntryRef<FilamentKinds>>,
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub colour: Option<NonBlank>,
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub shade: Option<Shade>,
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(feature = "utoipa", schema(nullable = true))]
    pub note: Option<Option<NonBlank>>,
}

impl Identity for Filament {
    type Id = FilamentId;
}

impl Entity for Filament {
    const TABLE: &'static str = "filaments";
    type Patch = FilamentPatch;
    type Context = ();
    type New = NewFilament;
}

impl Expandable for Filament {
    type Metadata = ItemOffers;
}

impl Filament {
    /// The query reading, ordered by brand, kind and colour, every filament or only those of `ids` when set, and at
    /// most `size` of them from the `offset`-th when set.
    fn query(
        ids: Option<&[FilamentId]>,
        offset: usize,
        size: Option<NonZeroUsize>,
    ) -> QueryAs<'_, Postgres, Record<Self>, PgArguments> {
        sqlx::query_as(
            "SELECT filaments.* FROM filaments LEFT JOIN referential_entries kinds ON kinds.id = filaments.kind_id \
             WHERE ($1::bigint[] IS NULL OR filaments.id = ANY($1)) \
             ORDER BY filaments.brand, kinds.name, filaments.colour, filaments.id LIMIT $2 OFFSET $3",
        )
        .bind(ids)
        .bind(size.map(|size| size.get().to_sql()))
        .bind(offset.to_sql())
    }
}

impl Expanded<Filament> {
    /// The query reading the filaments as [`Filament::query`] does, each with the unit prices of its offers.
    fn query(
        ids: Option<&[FilamentId]>,
        offset: usize,
        size: Option<NonZeroUsize>,
    ) -> QueryAs<'_, Postgres, Record<Self>, PgArguments> {
        sqlx::query_as(
            "SELECT filaments.*, offers.lot_prices AS offer_lot_prices, offers.quantities AS offer_quantities \
             FROM filaments LEFT JOIN referential_entries kinds ON kinds.id = filaments.kind_id \
             CROSS JOIN LATERAL ( \
                 SELECT coalesce(array_agg(lot_price ORDER BY id), '{}') AS lot_prices, \
                 coalesce(array_agg(quantity_per_lot ORDER BY id), '{}') AS quantities \
                 FROM offers WHERE filament_id = filaments.id \
             ) AS offers \
             WHERE ($1::bigint[] IS NULL OR filaments.id = ANY($1)) \
             ORDER BY filaments.brand, kinds.name, filaments.colour, filaments.id LIMIT $2 OFFSET $3",
        )
        .bind(ids)
        .bind(size.map(|size| size.get().to_sql()))
        .bind(offset.to_sql())
    }
}

impl<C: Connection> ReadOnlyRepository<Expanded<Filament>> for C {
    type Filter = ();

    async fn find(&mut self, (): ()) -> Result<Vec<Record<Expanded<Filament>>>, Error> {
        Ok(Expanded::<Filament>::query(None, 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn fetch_by_id(&mut self, id: FilamentId) -> Result<Record<Expanded<Filament>>, Error> {
        Expanded::<Filament>::query(Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[FilamentId]) -> Result<Vec<Record<Expanded<Filament>>>, Error> {
        Ok(Expanded::<Filament>::query(Some(ids), 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        self.repository::<Filament>().count().await
    }

    async fn fetch_scan(
        &mut self,
        offset: usize,
        size: NonZeroUsize,
    ) -> Result<Vec<Record<Expanded<Filament>>>, Error> {
        Ok(Expanded::<Filament>::query(None, offset, Some(size))
            .fetch_all(self.executor())
            .await?)
    }
}

impl<C: Connection> ReadOnlyRepository<Filament> for C {
    type Filter = ();

    async fn find(&mut self, (): ()) -> Result<Vec<Record<Filament>>, Error> {
        Ok(Filament::query(None, 0, None).fetch_all(self.executor()).await?)
    }

    async fn fetch_by_id(&mut self, id: FilamentId) -> Result<Record<Filament>, Error> {
        Filament::query(Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[FilamentId]) -> Result<Vec<Record<Filament>>, Error> {
        Ok(Filament::query(Some(ids), 0, None).fetch_all(self.executor()).await?)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar("SELECT count(*) FROM filaments")
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<Filament>>, Error> {
        Ok(Filament::query(None, offset, Some(size))
            .fetch_all(self.executor())
            .await?)
    }
}

impl NewEntity<Filament> for NewFilament {
    async fn insert_into<C: Repository<Filament>>(&self, connection: &mut C) -> Result<Record<Filament>, Error> {
        let mut transaction = connection.begin().await?;
        let filament = Filament {
            brand: self.brand.clone(),
            kind_id: Some(transaction.repository::<ReferentialEntry>().resolve(&self.kind).await?),
            colour: self.colour.clone(),
            shade: self.shade.clone(),
            note: self.note.clone(),
        };
        let record = Repository::<Filament>::insert(&mut transaction, filament.validate(&Default::default())?).await?;

        transaction.commit().await?;
        Ok(record)
    }
}

impl From<FilamentPatch> for crate::FieldPatch<Filament, FilamentPatch> {
    fn from(input: FilamentPatch) -> Self {
        Self::new(input, |row, patch| {
            Ok(Filament {
                brand: patch.brand.unwrap_or(row.brand),
                kind_id: row.kind_id,
                colour: patch.colour.unwrap_or(row.colour),
                shade: patch.shade.unwrap_or(row.shade),
                note: patch.note.unwrap_or(row.note),
            })
        })
    }
}

impl<C: Connection> Repository<Filament> for C {
    async fn apply(
        transaction: &mut Transaction<'_>,
        mut row: Filament,
        patch: FilamentPatch,
    ) -> Result<Filament, Error> {
        let kind_id = match &patch.kind {
            Some(kind) => Some(transaction.repository::<ReferentialEntry>().resolve(kind).await?),
            None => row.kind_id,
        };

        row.kind_id = kind_id;
        crate::FieldPatch::<Filament, _>::from(patch).on(row)
    }

    async fn insert(&mut self, row: Validated<Filament>) -> Result<Record<Filament>, Error> {
        let mut transaction = self.begin().await?;
        let row = Repository::<Filament>::validate_row(&mut transaction, row.into_inner(), None).await?;
        let id = sqlx::query_scalar(
            "INSERT INTO filaments (brand, kind_id, colour, shade, note) VALUES ($1, $2, $3, $4, $5) RETURNING id",
        )
        .bind(&row.brand)
        .bind(row.kind_id)
        .bind(&row.colour)
        .bind(&row.shade)
        .bind(&row.note)
        .fetch_one(transaction.executor())
        .await?;
        transaction.commit().await?;

        Ok(Record {
            id,
            data: row.into_inner(),
        })
    }

    async fn update(&mut self, id: FilamentId, row: Validated<Filament>) -> Result<Record<Filament>, Error> {
        let mut transaction = self.begin().await?;
        let row = Repository::<Filament>::validate_row(&mut transaction, row.into_inner(), None).await?;
        let query = "UPDATE filaments SET brand = $2, kind_id = $3, colour = $4, shade = $5, note = $6 WHERE id = $1";
        let updated = sqlx::query(query)
            .bind(id)
            .bind(&row.brand)
            .bind(row.kind_id)
            .bind(&row.colour)
            .bind(&row.shade)
            .bind(&row.note)
            .execute(transaction.executor())
            .await?;

        if updated.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        transaction.commit().await?;

        Ok(Record {
            id,
            data: row.into_inner(),
        })
    }

    async fn delete(&mut self, id: FilamentId) -> Result<(), Error> {
        let result = sqlx::query("DELETE FROM filaments WHERE id = $1")
            .bind(id)
            .execute(self.executor())
            .await?;

        if result.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        Ok(())
    }

    /// Its offers, which are part of it, and the recipe lines using it, which name `filament_id`.
    async fn deletion_impact(&mut self, id: FilamentId) -> Result<Vec<DeletionImpact>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;

        transaction.repository::<Filament>().ensure_exists(id).await?;

        let rows = sqlx::query_as(AssertSqlSafe(format!(
            "WITH {IMPACT_ITEMS_SQL} SELECT items.*, 'deleted' AS effect, NULL AS field \
             FROM impact_items AS items JOIN offers ON items.kind = 'offer' AND items.id = offers.id \
             WHERE offers.filament_id = $1 \
             UNION ALL SELECT items.*, 'deleted', 'filament_id' FROM impact_items AS items \
             JOIN recipe_lines AS lines ON items.kind = 'recipe_line' AND items.id = lines.id \
             WHERE lines.filament_id = $1 \
             ORDER BY kind, label, id",
        )))
        .bind(id)
        .fetch_all(transaction.executor())
        .await?;

        transaction.commit().await?;

        Ok(DeletionImpact::from_rows(rows))
    }

    /// Gives the recipe lines using it the replacement filament, then deletes it with its offers. Fails with
    /// [`ReplacementError::Duplicates`](crate::ReplacementError::Duplicates) naming its recipe lines in a variant that has a line of the same piece version
    /// in the replacement.
    async fn replace(&mut self, id: FilamentId, replacement_id: FilamentId) -> Result<(), Error> {
        let mut transaction = self.begin().await?;

        let replacement = transaction
            .repository::<Filament>()
            .replacement(id, replacement_id)
            .await?;

        replacement
            .refuse_duplicates(
                transaction.executor(),
                AssertSqlSafe(format!(
                    "WITH {IMPACT_ITEMS_SQL} SELECT items.* FROM impact_items AS items \
                     JOIN recipe_lines AS lines ON items.kind = 'recipe_line' AND items.id = lines.id \
                     WHERE lines.filament_id = $1 AND EXISTS ( \
                         SELECT FROM recipe_lines AS kept WHERE kept.product_variant_id = lines.product_variant_id \
                         AND kept.printed_piece_version_id = lines.printed_piece_version_id AND kept.filament_id = $2 \
                     ) \
                     ORDER BY label, id",
                )),
            )
            .await?;

        sqlx::query("UPDATE recipe_lines SET filament_id = $2 WHERE filament_id = $1")
            .bind(id)
            .bind(replacement_id)
            .execute(transaction.executor())
            .await?;

        transaction.repository::<Filament>().delete(id).await?;
        transaction.commit().await?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database, ItemKind, ReferenceField, ReplacementError,
        models::{NewRecipeLine, PrintedPieceId, ProductVariantId, RecipeLine},
        testing::{
            assert_deletion_impact_contract, assert_expanded_repository_contract, assert_replacement_contract,
            assert_repository_contract, name, store_catalogue, touched,
        },
        types::Positive,
    };

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_repository_contract(pool: PgPool) {
        let mut database = Database::from(pool);
        let shade = Shade::new("#cccccc").unwrap();
        let kind_id = database
            .repository::<ReferentialEntry>()
            .resolve::<FilamentKinds>(&ReferentialEntryRef::Name(name("PLA")))
            .await
            .unwrap();

        let filaments = [("Prusa", "Grey"), ("Polymaker", "Silver"), ("Elegoo", "Pearl")].map(|(brand, colour)| {
            let expected = Filament {
                brand: name(brand),
                kind_id: Some(kind_id),
                colour: name(colour),
                shade: shade.clone(),
                note: None,
            };
            let new = NewFilament {
                brand: expected.brand.clone(),
                kind: ReferentialEntryRef::Id(kind_id),
                colour: expected.colour.clone(),
                shade: expected.shade.clone(),
                note: expected.note.clone(),
            };

            (new, expected)
        });

        let rows = assert_repository_contract::<Filament, _, _>(
            &mut database,
            filaments,
            Clone::clone,
            || FilamentPatch {
                note: Some(Some(name("Matte"))),
                ..Default::default()
            },
            |row| row.note = Some(name("Matte")),
            |row| &row.brand,
        )
        .await;

        assert_expanded_repository_contract::<Filament>(&mut database, rows).await;
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn deleting_a_filament_takes_its_offers_and_the_recipe_lines_using_it(pool: PgPool) {
        let mut database = Database::from(pool);
        let catalogue = store_catalogue(&mut database).await;

        assert_deletion_impact_contract::<Filament>(
            &mut database,
            Some(FilamentId(2)),
            FilamentId(1),
            &[
                touched(
                    ItemKind::Offer,
                    catalogue.filament_offer,
                    "Polymaker PLA Silver · Leroy Merlin",
                    &[(ItemKind::Filament, 1)],
                    None,
                ),
                touched(
                    ItemKind::RecipeLine,
                    catalogue.piece_line,
                    "Lamp Ondra Desk v1 · DESK-A · DESK-FOOT",
                    &[
                        (ItemKind::Product, catalogue.product),
                        (ItemKind::ProductVersion, catalogue.product_version),
                        (ItemKind::ProductVariant, catalogue.product_variant),
                    ],
                    Some(ReferenceField::FilamentId),
                ),
            ],
        )
        .await;
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_replacement_takes_the_recipe_lines_of_a_deleted_filament(pool: PgPool) {
        let mut database = Database::from(pool);

        store_catalogue(&mut database).await;
        assert_replacement_contract::<Filament>(&mut database, FilamentId(1), FilamentId(2), FilamentId(999)).await;
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_replacement_cannot_duplicate_a_recipe_line_of_its_variant(pool: PgPool) {
        let mut database = Database::from(pool);
        let catalogue = store_catalogue(&mut database).await;

        database
            .repository::<RecipeLine>()
            .insert(&(
                ProductVariantId(catalogue.product_variant),
                NewRecipeLine::PrintedPiece {
                    printed_piece_id: PrintedPieceId(catalogue.printed_piece),
                    printed_piece_version_id: None,
                    filament_id: FilamentId(2),
                    count: Positive::new(1).unwrap(),
                },
            ))
            .await
            .unwrap();

        let error = database
            .repository::<Filament>()
            .replace(FilamentId(1), FilamentId(2))
            .await
            .unwrap_err();

        let Error::Replacement(ReplacementError::Duplicates(duplicates)) = error else {
            panic!("{error:?}")
        };

        assert_eq!(
            duplicates.iter().map(|item| (item.kind, item.id)).collect::<Vec<_>>(),
            [(ItemKind::RecipeLine, catalogue.piece_line)],
            "a variant has one line per piece version and filament"
        );
    }
}
