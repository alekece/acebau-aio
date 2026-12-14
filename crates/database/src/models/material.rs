//! Materials and their PostgreSQL storage.

use std::num::NonZeroUsize;

use acebau_unit::{Decimal, Fraction, Price};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{
    FromRow, Postgres, Row,
    postgres::{PgArguments, PgRow},
    query::QueryAs,
};

use crate::{
    Connection, Entity, Error, Executor, Expandable, Expanded, Identity, ReadOnlyRepository, Record, Repository,
    SqlCompat,
    models::{MaterialCategories, ReferentialEntry, ReferentialEntryId, ReferentialEntryRef, UnitPrice},
    types::{NonBlank, NonNegative, Positive},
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
    /// An entry of the material categories; deleting the entry empties it.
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

/// What is read beside a material: the unit prices of its offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaterialMetadata {
    pub offer_prices: Vec<UnitPrice>,
}

impl MaterialMetadata {
    /// The lowest unit price among the material's offers, compared exactly; none without offers.
    pub fn best_price(&self) -> Option<UnitPrice> {
        self.offer_prices.iter().copied().min()
    }
}

impl FromRow<'_, PgRow> for MaterialMetadata {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        let lot_prices: Vec<Decimal> = row.try_get("offer_lot_prices")?;
        let quantities: Vec<Decimal> = row.try_get("offer_quantities")?;

        let offer_prices = lot_prices
            .into_iter()
            .zip(quantities)
            .map(|(lot_price, quantity_per_lot)| {
                Some(UnitPrice {
                    lot_price: NonNegative::new(Price::new(lot_price)).ok()?,
                    quantity_per_lot: Positive::new(Fraction::new(quantity_per_lot)).ok()?,
                })
            })
            .collect::<Option<_>>()
            .ok_or_else(|| sqlx::Error::Decode("an offer's lot price or quantity per lot is out of bounds".into()))?;

        Ok(Self { offer_prices })
    }
}

impl Identity for Material {
    type Id = MaterialId;
}

impl Expandable for Material {
    type Metadata = MaterialMetadata;
}

impl Entity for Material {
    type New = NewMaterial;
    type Patch = MaterialPatch;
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

impl<C: Connection> Repository<Material> for C {
    /// Stores a new material, adding a category given by name to the material categories when they lack it.
    /// Fails with [`Error::UniqueViolation`] when another material has its name, and [`Error::ForeignKeyViolation`]
    /// when its category is no material category.
    async fn insert(&mut self, new: &NewMaterial) -> Result<Record<Material>, Error> {
        let mut transaction = self.begin().await?;

        let material = Material {
            name: new.name.clone(),
            category_id: Material::category_id(new.category.as_ref(), &mut transaction).await?,
            unit: new.unit,
            kind: new.kind,
            note: new.note.clone(),
        }
        .validate()?;

        let id = sqlx::query_scalar(
            "INSERT INTO materials (name, category_id, unit, kind, note) VALUES ($1, $2, $3, $4, $5) RETURNING id",
        )
        .bind(&material.name)
        .bind(material.category_id)
        .bind(material.unit)
        .bind(material.kind)
        .bind(&material.note)
        .fetch_one(transaction.executor())
        .await?;

        transaction.commit().await?;

        Ok(Record {
            id,
            data: material.into_inner(),
        })
    }

    /// Changes the material as [`Repository::update`] does, adding a category given by name to the material
    /// categories when they lack it. Fails as [`Repository::insert`] does too, and with
    /// [`Error::ForeignKeyViolation`] when it changes the unit of a material that has offers.
    async fn update(&mut self, id: MaterialId, patch: MaterialPatch) -> Result<Record<Material>, Error> {
        let query = "UPDATE materials SET name = $2, category_id = $3, unit = $4, kind = $5, note = $6 WHERE id = $1";
        let mut transaction = self.begin().await?;

        let record: Record<Material> = sqlx::query_as("SELECT * FROM materials WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(transaction.executor())
            .await?
            .ok_or(Error::NotFound)?;

        let stored = record.data;

        let category_id = match patch.category {
            Some(category) => Material::category_id(category.as_ref(), &mut transaction).await?,
            None => stored.category_id,
        };

        let material = Material {
            name: patch.name.unwrap_or(stored.name),
            category_id,
            unit: patch.unit.unwrap_or(stored.unit),
            kind: patch.kind.unwrap_or(stored.kind),
            note: patch.note.unwrap_or(stored.note),
        }
        .validate()?;

        sqlx::query(query)
            .bind(id)
            .bind(&material.name)
            .bind(material.category_id)
            .bind(material.unit)
            .bind(material.kind)
            .bind(&material.note)
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(Record {
            id,
            data: material.into_inner(),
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
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database,
        testing::{assert_expanded_repository_contract, assert_repository_contract, name},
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

        assert_expanded_repository_contract(&mut database, rows).await;
    }
}
