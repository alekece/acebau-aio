//! Materials and their PostgreSQL storage.

use std::num::NonZeroUsize;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{AssertSqlSafe, Postgres, postgres::PgArguments, query::QueryAs};

use crate::{
    Connection, DeletionImpact, Entity, Error, Executor, Expandable, Expanded, Identity, IsolationLevel, Item,
    NewEntity, ReadOnlyRepository, Record, ReplacementError, Repository, SqlCompat, Transaction, Validated,
    impact::{IMPACT_ITEMS_SQL, ItemRow},
    models::{ItemOffers, MaterialCategories, ReferentialEntry, ReferentialEntryId, ReferentialEntryRef},
    types::NonBlank,
};

/// The identifier of a material.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct MaterialId(pub i64);

/// How a product uses a material.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(type_name = "material_unit", rename_all = "lowercase")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "lowercase"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "lowercase"))]
pub enum MaterialUnit {
    /// By the piece, such as a socket.
    Piece,
    /// By the metre, such as a cable.
    Metre,
    /// By the gram, such as glue.
    Gram,
}

/// What a material is used for. A new material is a component.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(type_name = "material_kind", rename_all = "lowercase")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "lowercase"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "lowercase"))]
pub enum MaterialKind {
    /// Goes into the product itself, such as a socket.
    #[default]
    Component,
    /// Packs the product, such as a box; recipes count it as packaging.
    Packaging,
}

/// A supply that goes into a product, such as an E14 socket or a shipping box.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Material {
    /// Unique among materials.
    pub name: NonBlank,
    /// An entry of the material categories.
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<ReferentialEntryId>))]
    pub category_id: Option<ReferentialEntryId<MaterialCategories>>,
    pub unit: MaterialUnit,
    pub kind: MaterialKind,
    /// A short practical detail, such as a compatibility.
    pub note: Option<NonBlank>,
}

/// A material to create.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct NewMaterial {
    /// Unique among materials.
    pub name: NonBlank,
    /// Its category, an entry of the material categories, which gain an entry given by a name they lack.
    #[cfg_attr(feature = "serde", serde(default))]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<crate::models::referential_entry::schema::ReferentialEntryRef>))]
    pub category: Option<ReferentialEntryRef<MaterialCategories>>,
    pub unit: MaterialUnit,
    #[cfg_attr(feature = "serde", serde(default))]
    pub kind: MaterialKind,
    #[cfg_attr(feature = "serde", serde(default))]
    pub note: Option<NonBlank>,
}

/// The fields of a material to change; a field left out keeps its value, and `null` clears an optional one.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct MaterialPatch {
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub name: Option<NonBlank>,
    /// Its category, as [`NewMaterial::category`] gives it.
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(
        feature = "utoipa",
        schema(nullable = true, value_type = Option<crate::models::referential_entry::schema::ReferentialEntryRef>)
    )]
    pub category: Option<Option<ReferentialEntryRef<MaterialCategories>>>,
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub unit: Option<MaterialUnit>,
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub kind: Option<MaterialKind>,
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(feature = "utoipa", schema(nullable = true))]
    pub note: Option<Option<NonBlank>>,
}

impl Identity for Material {
    type Id = MaterialId;
}

impl Expandable for Material {
    type Metadata = ItemOffers;
}

impl Entity for Material {
    const TABLE: &'static str = "materials";
    type Patch = MaterialPatch;
    type Context = ();
    type New = NewMaterial;
}

impl Material {
    /// The query reading, ordered by name, every material or only those of `ids` when set, and at most `size` of them
    /// from the `offset`-th when set.
    fn query(
        ids: Option<&[MaterialId]>,
        offset: usize,
        size: Option<NonZeroUsize>,
    ) -> QueryAs<'_, Postgres, Record<Self>, PgArguments> {
        sqlx::query_as(
            "SELECT * FROM materials WHERE ($1::bigint[] IS NULL OR id = ANY($1)) ORDER BY name LIMIT $2 OFFSET $3",
        )
        .bind(ids)
        .bind(size.map(|size| size.get().to_sql()))
        .bind(offset.to_sql())
    }

    /// The identifier of the material category `category` refers to, added to the material categories when given by a
    /// name they lack.
    async fn category_id(
        category: Option<&ReferentialEntryRef<MaterialCategories>>,
        database: &mut impl Connection,
    ) -> Result<Option<ReferentialEntryId<MaterialCategories>>, Error> {
        Ok(match category {
            Some(category) => Some(database.repository::<ReferentialEntry>().resolve(category).await?),
            None => None,
        })
    }
}

impl<C: Connection> ReadOnlyRepository<Material> for C {
    type Filter = ();

    async fn find(&mut self, (): ()) -> Result<Vec<Record<Material>>, Error> {
        Ok(Material::query(None, 0, None).fetch_all(self.executor()).await?)
    }

    async fn fetch_by_id(&mut self, id: MaterialId) -> Result<Record<Material>, Error> {
        Material::query(Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[MaterialId]) -> Result<Vec<Record<Material>>, Error> {
        Ok(Material::query(Some(ids), 0, None).fetch_all(self.executor()).await?)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar("SELECT count(*) FROM materials")
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<Material>>, Error> {
        Ok(Material::query(None, offset, Some(size))
            .fetch_all(self.executor())
            .await?)
    }
}

impl Expanded<Material> {
    /// The query reading the materials as [`Material::query`] does, each with the unit prices of its offers.
    fn query(
        ids: Option<&[MaterialId]>,
        offset: usize,
        size: Option<NonZeroUsize>,
    ) -> QueryAs<'_, Postgres, Record<Self>, PgArguments> {
        sqlx::query_as(
            "SELECT materials.*, offers.lot_prices AS offer_lot_prices, offers.quantities AS offer_quantities \
             FROM materials CROSS JOIN LATERAL ( \
                 SELECT coalesce(array_agg(lot_price ORDER BY id), '{}') AS lot_prices, \
                 coalesce(array_agg(quantity_per_lot ORDER BY id), '{}') AS quantities \
                 FROM offers WHERE material_id = materials.id \
             ) AS offers \
             WHERE $1::bigint[] IS NULL OR materials.id = ANY($1) ORDER BY name LIMIT $2 OFFSET $3",
        )
        .bind(ids)
        .bind(size.map(|size| size.get().to_sql()))
        .bind(offset.to_sql())
    }
}

impl<C: Connection> ReadOnlyRepository<Expanded<Material>> for C {
    type Filter = ();

    async fn find(&mut self, (): ()) -> Result<Vec<Record<Expanded<Material>>>, Error> {
        Ok(Expanded::<Material>::query(None, 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn fetch_by_id(&mut self, id: MaterialId) -> Result<Record<Expanded<Material>>, Error> {
        Expanded::<Material>::query(Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[MaterialId]) -> Result<Vec<Record<Expanded<Material>>>, Error> {
        Ok(Expanded::<Material>::query(Some(ids), 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        self.repository::<Material>().count().await
    }

    async fn fetch_scan(
        &mut self,
        offset: usize,
        size: NonZeroUsize,
    ) -> Result<Vec<Record<Expanded<Material>>>, Error> {
        Ok(Expanded::<Material>::query(None, offset, Some(size))
            .fetch_all(self.executor())
            .await?)
    }
}

impl NewEntity<Material> for NewMaterial {
    async fn insert_into<C: Repository<Material>>(&self, connection: &mut C) -> Result<Record<Material>, Error> {
        let mut transaction = connection.begin().await?;
        let material = Material {
            name: self.name.clone(),
            category_id: Material::category_id(self.category.as_ref(), &mut transaction).await?,
            unit: self.unit,
            kind: self.kind,
            note: self.note.clone(),
        };
        let record = Repository::<Material>::insert(&mut transaction, material.validate(&Default::default())?).await?;

        transaction.commit().await?;
        Ok(record)
    }
}

impl From<MaterialPatch> for crate::FieldPatch<Material, MaterialPatch> {
    fn from(input: MaterialPatch) -> Self {
        Self::new(input, |row, patch| {
            Ok(Material {
                name: patch.name.unwrap_or(row.name),
                category_id: row.category_id,
                unit: patch.unit.unwrap_or(row.unit),
                kind: patch.kind.unwrap_or(row.kind),
                note: patch.note.unwrap_or(row.note),
            })
        })
    }
}

impl<C: Connection> Repository<Material> for C {
    async fn apply(
        transaction: &mut Transaction<'_>,
        mut row: Material,
        patch: MaterialPatch,
    ) -> Result<Material, Error> {
        let category_id = match &patch.category {
            Some(category) => Material::category_id(category.as_ref(), transaction).await?,
            None => row.category_id,
        };

        row.category_id = category_id;
        crate::FieldPatch::<Material, _>::from(patch).on(row)
    }

    async fn insert(&mut self, row: Validated<Material>) -> Result<Record<Material>, Error> {
        let mut transaction = self.begin().await?;
        let row = Repository::<Material>::validate_row(&mut transaction, row.into_inner(), None).await?;
        let id = sqlx::query_scalar(
            "INSERT INTO materials (name, category_id, unit, kind, note) VALUES ($1, $2, $3, $4, $5) RETURNING id",
        )
        .bind(&row.name)
        .bind(row.category_id)
        .bind(row.unit)
        .bind(row.kind)
        .bind(&row.note)
        .fetch_one(transaction.executor())
        .await?;
        transaction.commit().await?;

        Ok(Record {
            id,
            data: row.into_inner(),
        })
    }

    async fn update(&mut self, id: MaterialId, row: Validated<Material>) -> Result<Record<Material>, Error> {
        let mut transaction = self.begin().await?;
        let row = Repository::<Material>::validate_row(&mut transaction, row.into_inner(), None).await?;
        let query = "UPDATE materials SET name = $2, category_id = $3, unit = $4, kind = $5, note = $6 WHERE id = $1";
        let updated = sqlx::query(query)
            .bind(id)
            .bind(&row.name)
            .bind(row.category_id)
            .bind(row.unit)
            .bind(row.kind)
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

    async fn delete(&mut self, id: MaterialId) -> Result<(), Error> {
        let result = sqlx::query("DELETE FROM materials WHERE id = $1")
            .bind(id)
            .execute(self.executor())
            .await?;

        if result.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        Ok(())
    }

    /// Its offers, which are part of it, and the recipe lines using it, which name `material_id`.
    async fn deletion_impact(&mut self, id: MaterialId) -> Result<Vec<DeletionImpact>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;

        transaction.repository::<Material>().ensure_exists(id).await?;

        let rows = sqlx::query_as(AssertSqlSafe(format!(
            "WITH {IMPACT_ITEMS_SQL} SELECT items.*, 'deleted' AS effect, NULL AS field \
             FROM impact_items AS items JOIN offers ON items.kind = 'offer' AND items.id = offers.id \
             WHERE offers.material_id = $1 \
             UNION ALL SELECT items.*, 'deleted', 'material_id' FROM impact_items AS items \
             JOIN recipe_lines AS lines ON items.kind = 'recipe_line' AND items.id = lines.id \
             WHERE lines.material_id = $1 \
             ORDER BY kind, label, id",
        )))
        .bind(id)
        .fetch_all(transaction.executor())
        .await?;

        transaction.commit().await?;

        Ok(DeletionImpact::from_rows(rows))
    }

    /// Gives the recipe lines using it the replacement material, then deletes it with its offers. Fails with
    /// [`ReplacementError::OtherUnit`] naming its recipe lines when the replacement is counted in another unit, and
    /// with [`ReplacementError::Duplicates`] naming its recipe lines in a variant that has a line of the replacement.
    async fn replace(&mut self, id: MaterialId, replacement_id: MaterialId) -> Result<(), Error> {
        let mut transaction = self.begin().await?;

        let replacement = transaction
            .repository::<Material>()
            .replacement(id, replacement_id)
            .await?;

        let rows: Vec<ItemRow> = sqlx::query_as(AssertSqlSafe(format!(
            "WITH {IMPACT_ITEMS_SQL} SELECT items.* FROM impact_items AS items \
             JOIN recipe_lines AS lines ON items.kind = 'recipe_line' AND items.id = lines.id \
             WHERE lines.material_id = $1 \
             AND lines.material_unit IS DISTINCT FROM (SELECT unit FROM materials WHERE id = $2) \
             ORDER BY label, id",
        )))
        .bind(id)
        .bind(replacement_id)
        .fetch_all(transaction.executor())
        .await?;

        let lines_in_other_unit: Vec<Item> = rows.into_iter().map(Item::from).collect();

        if !lines_in_other_unit.is_empty() {
            return Err(ReplacementError::OtherUnit(lines_in_other_unit).into());
        }

        replacement
            .refuse_duplicates(
                transaction.executor(),
                AssertSqlSafe(format!(
                    "WITH {IMPACT_ITEMS_SQL} SELECT items.* FROM impact_items AS items \
                     JOIN recipe_lines AS lines ON items.kind = 'recipe_line' AND items.id = lines.id \
                     WHERE lines.material_id = $1 AND EXISTS ( \
                         SELECT FROM recipe_lines AS kept WHERE kept.product_variant_id = lines.product_variant_id \
                         AND kept.material_id = $2 \
                     ) \
                     ORDER BY label, id",
                )),
            )
            .await?;

        sqlx::query("UPDATE recipe_lines SET material_id = $2 WHERE material_id = $1")
            .bind(id)
            .bind(replacement_id)
            .execute(transaction.executor())
            .await?;

        transaction.repository::<Material>().delete(id).await?;
        transaction.commit().await?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use acebau_unit::Scalar;
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database, ItemKind, ReferenceField, ReplacementError,
        models::{NewRecipeLine, ProductVariantId, RecipeLine},
        testing::{
            assert_deletion_impact_contract, assert_expanded_repository_contract, assert_replacement_contract,
            assert_repository_contract, name, store_catalogue, touched,
        },
        types::Positive,
    };

    fn material(label: &str) -> NewMaterial {
        NewMaterial {
            name: name(label),
            category: None,
            unit: MaterialUnit::Metre,
            kind: MaterialKind::Component,
            note: None,
        }
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_refused_write_does_not_create_its_category(pool: PgPool) {
        let mut database = Database::from(pool);
        let cable = database
            .repository::<Material>()
            .insert(&material("Cable"))
            .await
            .unwrap();
        database
            .repository::<Material>()
            .insert(&material("Tape"))
            .await
            .unwrap();
        let before = database.repository::<ReferentialEntry>().fetch_all().await.unwrap();

        let patch = MaterialPatch {
            name: Some(name("Tape")),
            category: Some(Some(ReferentialEntryRef::Name(name("Cordage")))),
            ..Default::default()
        };
        let result = database.repository::<Material>().patch(cable.id, patch).await;

        assert!(matches!(result, Err(Error::UniqueViolation(_))));
        assert_eq!(
            database.repository::<Material>().fetch_by_id(cable.id).await.unwrap(),
            cable
        );
        assert_eq!(
            database.repository::<ReferentialEntry>().fetch_all().await.unwrap(),
            before
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn plain_and_expanded_patches_resolve_named_references_the_same_way(pool: PgPool) {
        let mut database = Database::from(pool);
        let plain = database
            .repository::<Material>()
            .insert(&material("Cable"))
            .await
            .unwrap();
        let expanded = database
            .repository::<Material>()
            .expand()
            .insert(&material("Tape"))
            .await
            .unwrap();
        let patch = MaterialPatch {
            category: Some(Some(ReferentialEntryRef::Name(name("Textiles")))),
            ..Default::default()
        };

        let plain = database
            .repository::<Material>()
            .patch(plain.id, patch.clone())
            .await
            .unwrap();
        let expanded = database
            .repository::<Material>()
            .expand()
            .patch(expanded.id, patch)
            .await
            .unwrap();

        assert_eq!(plain.data.category_id, expanded.data.entity.category_id);
        assert_ne!(plain.data.category_id, None);
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_repository_contract(pool: PgPool) {
        let mut database = Database::from(pool);
        let rows = assert_repository_contract::<Material, _, _>(
            &mut database,
            ["Tape", "Cord", "Cable"].map(|label| {
                let new = material(label);
                let expected = Material {
                    name: new.name.clone(),
                    category_id: None,
                    unit: new.unit,
                    kind: new.kind,
                    note: new.note.clone(),
                };

                (new, expected)
            }),
            Clone::clone,
            || MaterialPatch {
                kind: Some(MaterialKind::Packaging),
                ..Default::default()
            },
            |row| row.kind = MaterialKind::Packaging,
            |row| &row.name,
        )
        .await;

        assert_expanded_repository_contract::<Material>(&mut database, rows).await;
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn deleting_a_material_takes_its_offers_and_the_recipe_lines_using_it(pool: PgPool) {
        let mut database = Database::from(pool);
        let catalogue = store_catalogue(&mut database).await;

        assert_deletion_impact_contract::<Material>(
            &mut database,
            Some(MaterialId(2)),
            MaterialId(1),
            &[
                touched(
                    ItemKind::Offer,
                    catalogue.material_offer,
                    "Câble textile · Leroy Merlin",
                    &[(ItemKind::Material, 1)],
                    None,
                ),
                touched(
                    ItemKind::RecipeLine,
                    catalogue.material_line,
                    "Lamp Ondra Desk v1 · DESK-A · Câble textile",
                    &[
                        (ItemKind::Product, catalogue.product),
                        (ItemKind::ProductVersion, catalogue.product_version),
                        (ItemKind::ProductVariant, catalogue.product_variant),
                    ],
                    Some(ReferenceField::MaterialId),
                ),
            ],
        )
        .await;
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_replacement_of_the_same_unit_takes_the_recipe_lines_of_a_deleted_material(pool: PgPool) {
        let mut database = Database::from(pool);
        let catalogue = store_catalogue(&mut database).await;

        let error = database
            .repository::<Material>()
            .replace(MaterialId(1), MaterialId(2))
            .await
            .unwrap_err();

        let Error::Replacement(ReplacementError::OtherUnit(lines)) = error else {
            panic!("{error:?}")
        };

        assert_eq!(
            lines.iter().map(|item| (item.kind, item.id)).collect::<Vec<_>>(),
            [(ItemKind::RecipeLine, catalogue.material_line)],
            "a line keeps its quantity's unit"
        );

        let cord = database
            .repository::<Material>()
            .insert(&material("Cordon"))
            .await
            .unwrap();

        assert_replacement_contract::<Material>(&mut database, MaterialId(1), cord.id, MaterialId(999)).await;
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_replacement_cannot_duplicate_a_recipe_line_of_its_variant(pool: PgPool) {
        let mut database = Database::from(pool);
        let catalogue = store_catalogue(&mut database).await;

        let cord = database
            .repository::<Material>()
            .insert(&material("Cordon"))
            .await
            .unwrap();

        database
            .repository::<RecipeLine>()
            .insert(&(
                ProductVariantId(catalogue.product_variant),
                NewRecipeLine::Material {
                    material_id: cord.id,
                    quantity: Positive::new(Scalar::from_number(2)).unwrap(),
                },
            ))
            .await
            .unwrap();

        let error = database
            .repository::<Material>()
            .replace(MaterialId(1), cord.id)
            .await
            .unwrap_err();

        let Error::Replacement(ReplacementError::Duplicates(duplicates)) = error else {
            panic!("{error:?}")
        };

        assert_eq!(
            duplicates.iter().map(|item| (item.kind, item.id)).collect::<Vec<_>>(),
            [(ItemKind::RecipeLine, catalogue.material_line)],
            "a variant has one line per material"
        );
    }
}
