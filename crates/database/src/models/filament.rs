//! Filaments and their PostgreSQL storage.

use std::{future::Future, num::NonZeroUsize};

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use struct_patch::Patch;

use crate::{
    Apply, Entity, Error, Executor, Identity, ReadOnlyRepository, Record, Repository, SqlCompat, Validated,
    types::{NonBlank, Shade},
};

/// The identifier of a filament.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct FilamentId(pub i64);

/// One colour of a brand's range of filament, such as Elegoo PLA Matte Café, unique by brand, type and colour.
#[derive(Debug, Clone, PartialEq, Eq, Patch, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[patch(attribute(cfg_attr(
    feature = "serde",
    serde_with::apply(
        Option<Option<_>> => #[serde(default, with = "::serde_with::rust::double_option")],
        Option<NonBlank> => #[serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")],
        Option<Shade> => #[serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")],
    )
)))]
#[patch(attribute(cfg_attr(
    feature = "utoipa",
    serde_with::apply(
        Option<Option<_>> => #[schema(nullable = true)],
        Option<NonBlank> => #[schema(nullable = false)],
        Option<Shade> => #[schema(nullable = false)],
    )
)))]
#[patch(attribute(derive(Debug, Default, PartialEq)))]
#[patch(attribute(cfg_attr(feature = "serde", derive(Deserialize))))]
#[patch(attribute(cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))))]
pub struct Filament {
    /// Such as Elegoo.
    pub brand: NonBlank,
    /// The range of the brand, such as PLA Matte.
    pub r#type: NonBlank,
    /// The name of the colour, such as Café.
    pub colour: NonBlank,
    /// The colour it shows.
    pub shade: Shade,
    #[cfg_attr(feature = "serde", serde(default))]
    pub note: Option<NonBlank>,
}

/// The brands, types and colours filaments already use, each in alphabetical order, for a field to pick from.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct FilamentChoices {
    pub brands: Vec<NonBlank>,
    pub types: Vec<NonBlank>,
    /// Each colour name with each shade it shows.
    pub colours: Vec<FilamentColour>,
}

/// A colour name a filament uses, with the shade it shows.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct FilamentColour {
    pub name: NonBlank,
    pub shade: Shade,
}

/// The stored filaments, with the operations of their own.
pub trait FilamentRepository: Repository<Filament> {
    /// The brands, types and colours the stored filaments use.
    fn choices(&mut self) -> impl Future<Output = Result<FilamentChoices, Error>> + Send;
}

impl Identity for Filament {
    type Id = FilamentId;
}

impl Entity for Filament {
    type New = Validated<Self>;
    type Patch = FilamentPatch;
}

impl<D: Executor> ReadOnlyRepository<Filament> for D {
    type Filter = ();

    async fn find(&mut self, (): ()) -> Result<Vec<Record<Filament>>, Error> {
        let records = sqlx::query_as("SELECT * FROM filaments ORDER BY brand, type, colour")
            .fetch_all(self.executor())
            .await?;

        Ok(records)
    }

    async fn fetch_by_id(&mut self, id: FilamentId) -> Result<Record<Filament>, Error> {
        sqlx::query_as("SELECT * FROM filaments WHERE id = $1")
            .bind(id)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[FilamentId]) -> Result<Vec<Record<Filament>>, Error> {
        let records = sqlx::query_as("SELECT * FROM filaments WHERE id = ANY($1) ORDER BY brand, type, colour")
            .bind(ids)
            .fetch_all(self.executor())
            .await?;

        Ok(records)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar("SELECT count(*) FROM filaments")
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<Filament>>, Error> {
        let records = sqlx::query_as("SELECT * FROM filaments ORDER BY brand, type, colour LIMIT $1 OFFSET $2")
            .bind(size.get().to_sql())
            .bind(offset.to_sql())
            .fetch_all(self.executor())
            .await?;

        Ok(records)
    }
}

impl<D: Executor> Repository<Filament> for D {
    /// Stores a new filament. Fails with [`Error::UniqueViolation`] when another filament has its brand, type and
    /// colour.
    async fn insert(&mut self, entity: &Validated<Filament>) -> Result<Record<Filament>, Error> {
        let filament: &Filament = entity;

        let id = sqlx::query_scalar(
            "INSERT INTO filaments (brand, type, colour, shade, note) VALUES ($1, $2, $3, $4, $5) RETURNING id",
        )
        .bind(&filament.brand)
        .bind(&filament.r#type)
        .bind(&filament.colour)
        .bind(&filament.shade)
        .bind(&filament.note)
        .fetch_one(self.executor())
        .await?;

        Ok(Record {
            id,
            data: filament.clone(),
        })
    }

    async fn update(&mut self, id: FilamentId, patch: FilamentPatch) -> Result<Record<Filament>, Error> {
        let query = "UPDATE filaments SET brand = $2, type = $3, colour = $4, shade = $5, note = $6 WHERE id = $1";
        let mut transaction = self.begin().await?;

        let record: Record<Filament> = sqlx::query_as("SELECT * FROM filaments WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(transaction.executor())
            .await?
            .ok_or(Error::NotFound)?;

        let validated = patch.apply(record.data).validate()?;
        let filament: &Filament = &validated;

        sqlx::query(query)
            .bind(id)
            .bind(&filament.brand)
            .bind(&filament.r#type)
            .bind(&filament.colour)
            .bind(&filament.shade)
            .bind(&filament.note)
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(Record {
            id,
            data: validated.into_inner(),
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
}

impl<D: Executor> FilamentRepository for D {
    async fn choices(&mut self) -> Result<FilamentChoices, Error> {
        let brands = sqlx::query_scalar("SELECT DISTINCT brand FROM filaments ORDER BY brand")
            .fetch_all(self.executor())
            .await?;
        let types = sqlx::query_scalar("SELECT DISTINCT type FROM filaments ORDER BY type")
            .fetch_all(self.executor())
            .await?;
        let colours = sqlx::query_as("SELECT DISTINCT colour AS name, shade FROM filaments ORDER BY name, shade")
            .fetch_all(self.executor())
            .await?;

        Ok(FilamentChoices { brands, types, colours })
    }
}
