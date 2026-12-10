//! Materials and their PostgreSQL storage.

use std::num::NonZeroUsize;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{Postgres, postgres::PgArguments, query::QueryAs};
use struct_patch::Patch;

use crate::{
    Apply, Entity, Error, Executor, Identity, ReadOnlyRepository, Record, Repository, SqlCompat, Validated,
    models::{ListKind, ListValueId, ListValueRepository},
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
#[derive(Debug, Clone, PartialEq, Eq, Patch, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[patch(attribute(cfg_attr(
    feature = "serde",
    serde_with::apply(
        Option<Option<_>> => #[serde(default, with = "::serde_with::rust::double_option")],
        Option<NonBlank> => #[serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")],
        Option<MaterialUnit> => #[serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")],
        Option<MaterialKind> => #[serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")],
    )
)))]
#[patch(attribute(cfg_attr(
    feature = "utoipa",
    serde_with::apply(
        Option<Option<_>> => #[schema(nullable = true)],
        Option<NonBlank> => #[schema(nullable = false)],
        Option<MaterialUnit> => #[schema(nullable = false)],
        Option<MaterialKind> => #[schema(nullable = false)],
    )
)))]
#[patch(attribute(derive(Debug, Default, PartialEq)))]
#[patch(attribute(cfg_attr(feature = "serde", derive(Deserialize))))]
#[patch(attribute(cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))))]
pub struct Material {
    /// Unique among materials.
    pub name: NonBlank,
    /// The name of a value of the material categories list, which gains it when it has no such value. Renaming the
    /// value renames it here; deleting the value empties it.
    #[cfg_attr(feature = "serde", serde(default))]
    pub category: Option<NonBlank>,
    pub unit: MaterialUnit,
    #[cfg_attr(feature = "serde", serde(default))]
    pub kind: MaterialKind,
    /// A short practical detail, such as a compatibility.
    #[cfg_attr(feature = "serde", serde(default))]
    pub note: Option<NonBlank>,
}

impl Identity for Material {
    type Id = MaterialId;
}

impl Entity for Material {
    type Patch = MaterialPatch;
}

impl Material {
    /// The query reading, ordered by name, every material or only those of `ids` when set, and at most `size` of them
    /// from the `offset`-th when set, each with its category's name.
    fn query(
        ids: Option<&[MaterialId]>,
        offset: usize,
        size: Option<NonZeroUsize>,
    ) -> QueryAs<'_, Postgres, Record<Self>, PgArguments> {
        sqlx::query_as(
            "SELECT materials.id, materials.name, list_values.name AS category, materials.unit, materials.kind, \
             materials.note \
             FROM materials LEFT JOIN list_values ON list_values.id = materials.category_id \
             WHERE ($1::bigint[] IS NULL OR materials.id = ANY($1)) \
             ORDER BY materials.name LIMIT $2 OFFSET $3",
        )
        .bind(ids)
        .bind(size.map(|size| size.get().to_sql()))
        .bind(offset.to_sql())
    }

    /// The identifier of its category, added to the material categories list when it lacks it.
    async fn category_id(&self, database: &mut impl Executor) -> Result<Option<ListValueId>, Error> {
        Ok(match &self.category {
            Some(category) => Some(database.named(ListKind::MaterialCategory, category).await?),
            None => None,
        })
    }
}

impl<D: Executor> ReadOnlyRepository<Material> for D {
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

impl<D: Executor> Repository<Material> for D {
    /// Stores a new material, adding its category to the material categories list when the list lacks it. Fails with
    /// [`Error::UniqueViolation`] when another material has its name.
    async fn insert(&mut self, entity: &Validated<Material>) -> Result<Record<Material>, Error> {
        let material: &Material = entity;
        let mut transaction = self.begin().await?;
        let category_id = material.category_id(&mut transaction).await?;

        let id = sqlx::query_scalar(
            "INSERT INTO materials (name, category_id, unit, kind, note) VALUES ($1, $2, $3, $4, $5) RETURNING id",
        )
        .bind(&material.name)
        .bind(category_id)
        .bind(material.unit)
        .bind(material.kind)
        .bind(&material.note)
        .fetch_one(transaction.executor())
        .await?;

        transaction.commit().await?;

        Ok(Record {
            id,
            data: material.clone(),
        })
    }

    /// Changes the material as [`Repository::update`] does, adding its new category to the material categories list
    /// when the list lacks it.
    async fn update(&mut self, id: MaterialId, patch: MaterialPatch) -> Result<Record<Material>, Error> {
        let query = "UPDATE materials SET name = $2, category_id = $3, unit = $4, kind = $5, note = $6 WHERE id = $1";
        let mut transaction = self.begin().await?;

        let stored_category_id: Option<ListValueId> =
            sqlx::query_scalar("SELECT category_id FROM materials WHERE id = $1 FOR UPDATE")
                .bind(id)
                .fetch_optional(transaction.executor())
                .await?
                .ok_or(Error::NotFound)?;

        let record = Material::query(Some(&[id]), 0, None)
            .fetch_one(transaction.executor())
            .await?;
        let changes_category = patch.category.is_some();

        let validated = patch.apply(record.data).validate()?;
        let material: &Material = &validated;

        // A category left out keeps its value even when renamed meanwhile, which its name alone would not find.
        let category_id = if changes_category {
            material.category_id(&mut transaction).await?
        } else {
            stored_category_id
        };

        sqlx::query(query)
            .bind(id)
            .bind(&material.name)
            .bind(category_id)
            .bind(material.unit)
            .bind(material.kind)
            .bind(&material.note)
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(Record {
            id,
            data: validated.into_inner(),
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
