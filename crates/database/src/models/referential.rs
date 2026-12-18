//! The referentials fields pick from, built in such as the collections or created by the user such as Couleur.

use std::num::NonZeroUsize;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{
    AssertSqlSafe, FromRow, Postgres, Row,
    postgres::{PgArguments, PgRow},
    query::QueryAs,
};

use crate::{
    Apply, Connection, DeletionImpact, Entity, Error, Executor, Expandable, Expanded, Handle, Identity, IsolationLevel,
    NewEntity, ReadOnlyRepository, Record, Repository, SqlCompat, Transaction, Validated,
    handle::AsRepository,
    impact::IMPACT_ITEMS_SQL,
    models::{BuiltinReferential, ProductVariant, ReferentialEntryId},
    types::{Abbreviation, NonBlank},
};

/// Why a referential breaks one of its rules, or cannot be changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ReferentialError {
    /// A built-in referential is neither created, renamed nor deleted.
    #[error("the referential is built in")]
    Builtin,
    /// A referential the user creates gives its entries codes.
    #[error("a referential the user creates cannot be plain")]
    Plain,
}

/// What the entries of a referential hold beside their name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(type_name = "referential_shape", rename_all = "snake_case")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "snake_case"))]
pub enum ReferentialShape {
    /// Nothing else.
    Plain,
    /// A code for SKUs.
    Code,
    /// A code for SKUs and, optionally, the shade of the colour.
    Colour,
}

/// The identifier of a referential.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ReferentialId(pub i64);

/// Which referential it is: a built-in one, or one the user created.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "snake_case"))]
pub enum ReferentialKind {
    /// A referential the application defines, which the interface names in each language.
    Builtin(BuiltinReferential),
    /// A referential the user created, such as Couleur, under its name, unique among referentials.
    #[cfg_attr(feature = "serde", serde(rename = "name"))]
    #[cfg_attr(feature = "utoipa", schema(rename = "name"))]
    Custom(NonBlank),
}

/// A list fields pick from, whose entries hold what its shape says. Renaming it renames it wherever it is used.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Referential {
    #[cfg_attr(feature = "serde", serde(flatten))]
    pub kind: ReferentialKind,
    /// Set when the referential is created, and kept.
    pub shape: ReferentialShape,
}

/// A referential the user creates, without entries.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct NewReferential {
    /// Unique among referentials.
    pub name: NonBlank,
    /// What its entries hold beside their name: `code` or `colour`, kept once created.
    pub shape: ReferentialShape,
}

/// The fields of a referential the user created that a client may change.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ReferentialPatch {
    /// Unique among referentials.
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub name: Option<NonBlank>,
}

/// How many entries a referential holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, FromRow)]
pub struct ReferentialMetadata {
    #[sqlx(try_from = "i64")]
    pub size: u64,
}

impl ReferentialKind {
    /// How a new entry of this referential is coded from its name: by its letters in a built-in referential, and by
    /// its words in one the user created.
    pub(super) const fn abbreviation(&self) -> Abbreviation {
        match self {
            Self::Builtin(_) => Abbreviation::Letters,
            Self::Custom(_) => Abbreviation::Words,
        }
    }
}

impl Referential {
    /// The query reading the referentials, only those of `ids` when set, and at most `size` of them from the
    /// `offset`-th when set, the built-in ones first, then the others by name.
    fn query(
        ids: Option<&[ReferentialId]>,
        offset: usize,
        size: Option<NonZeroUsize>,
    ) -> QueryAs<'_, Postgres, Record<Self>, PgArguments> {
        sqlx::query_as(
            "SELECT id, builtin, name, shape FROM referentials WHERE ($1::bigint[] IS NULL OR id = ANY($1)) \
             ORDER BY builtin NULLS LAST, name LIMIT $2 OFFSET $3",
        )
        .bind(ids)
        .bind(size.map(|size| size.get().to_sql()))
        .bind(offset.to_sql())
    }
}

impl Expanded<Referential> {
    /// The query reading the referentials as [`Referential::query`] does, each with how many entries it holds.
    fn query(
        ids: Option<&[ReferentialId]>,
        offset: usize,
        size: Option<NonZeroUsize>,
    ) -> QueryAs<'_, Postgres, Record<Self>, PgArguments> {
        sqlx::query_as(
            "SELECT id, builtin, name, shape, \
             (SELECT count(*) FROM referential_entries WHERE referential_id = referentials.id) AS size \
             FROM referentials WHERE ($1::bigint[] IS NULL OR id = ANY($1)) \
             ORDER BY builtin NULLS LAST, name LIMIT $2 OFFSET $3",
        )
        .bind(ids)
        .bind(size.map(|size| size.get().to_sql()))
        .bind(offset.to_sql())
    }
}

impl FromRow<'_, PgRow> for Referential {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        let kind = match (row.try_get("builtin")?, row.try_get("name")?) {
            (Some(builtin), None) => ReferentialKind::Builtin(builtin),
            (None, Some(name)) => ReferentialKind::Custom(name),
            _ => {
                return Err(sqlx::Error::ColumnDecode {
                    index: "builtin".to_owned(),
                    source: "a referential is either built in or named".into(),
                });
            }
        };

        Ok(Self {
            kind,
            shape: row.try_get("shape")?,
        })
    }
}

impl Identity for Referential {
    type Id = ReferentialId;
}

impl Expandable for Referential {
    type Metadata = ReferentialMetadata;
}

impl Entity for Referential {
    type Context = ();
    type New = NewReferential;
    type Effect = ();

    /// Rejects a plain referential the user created.
    fn validate(self, _: &Self::Context) -> Result<Validated<Self>, Error> {
        if matches!(self.kind, ReferentialKind::Custom(_)) && self.shape == ReferentialShape::Plain {
            return Err(ReferentialError::Plain.into());
        }

        Ok(Validated::new(self))
    }
}

impl<C: Connection> Handle<'_, C, Referential, AsRepository> {
    /// The referential `id`, locked until the transaction ends. Fails with [`Error::NotFound`] when it does not exist.
    pub(super) async fn lock(mut self, id: ReferentialId) -> Result<Referential, Error> {
        sqlx::query_as("SELECT builtin, name, shape FROM referentials WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    /// Deletes the referential `id` as [`Repository::delete`] does and returns the storage keys of the files it
    /// removes. After the outermost transaction commits, check which keys are still kept before discarding contents.
    pub async fn delete_with_removed_file_keys(mut self, id: ReferentialId) -> Result<Vec<String>, Error> {
        let mut transaction = self.begin().await?;

        if let ReferentialKind::Builtin(_) = transaction.repository::<Referential>().lock(id).await?.kind {
            return Err(ReferentialError::Builtin.into());
        }

        let value_ids: Vec<ReferentialEntryId> =
            sqlx::query_scalar("SELECT id FROM referential_entries WHERE referential_id = $1")
                .bind(id)
                .fetch_all(transaction.executor())
                .await?;

        let removed_file_keys = transaction
            .repository::<ProductVariant>()
            .delete_taking(&value_ids)
            .await?;

        sqlx::query("DELETE FROM referentials WHERE id = $1")
            .bind(id)
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(removed_file_keys)
    }
}

impl<C: Connection> ReadOnlyRepository<Referential> for C {
    type Filter = ();

    async fn find(&mut self, (): ()) -> Result<Vec<Record<Referential>>, Error> {
        Ok(Referential::query(None, 0, None).fetch_all(self.executor()).await?)
    }

    async fn fetch_by_id(&mut self, id: ReferentialId) -> Result<Record<Referential>, Error> {
        Referential::query(Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[ReferentialId]) -> Result<Vec<Record<Referential>>, Error> {
        Ok(Referential::query(Some(ids), 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar("SELECT count(*) FROM referentials")
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<Referential>>, Error> {
        Ok(Referential::query(None, offset, Some(size))
            .fetch_all(self.executor())
            .await?)
    }
}

impl<C: Connection> ReadOnlyRepository<Expanded<Referential>> for C {
    type Filter = ();

    async fn find(&mut self, (): ()) -> Result<Vec<Record<Expanded<Referential>>>, Error> {
        Ok(Expanded::<Referential>::query(None, 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn fetch_by_id(&mut self, id: ReferentialId) -> Result<Record<Expanded<Referential>>, Error> {
        Expanded::<Referential>::query(Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[ReferentialId]) -> Result<Vec<Record<Expanded<Referential>>>, Error> {
        Ok(Expanded::<Referential>::query(Some(ids), 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        self.repository::<Referential>().count().await
    }

    async fn fetch_scan(
        &mut self,
        offset: usize,
        size: NonZeroUsize,
    ) -> Result<Vec<Record<Expanded<Referential>>>, Error> {
        Ok(Expanded::<Referential>::query(None, offset, Some(size))
            .fetch_all(self.executor())
            .await?)
    }
}

impl NewEntity<Referential> for NewReferential {
    async fn insert_into<C: Repository<Referential>>(&self, connection: &mut C) -> Result<Record<Referential>, Error> {
        let mut transaction = connection.begin().await?;
        let referential = Referential {
            kind: ReferentialKind::Custom(self.name.clone()),
            shape: self.shape,
        };
        let record = Repository::<Referential>::insert(&mut transaction, referential.validate(&())?).await?;

        transaction.commit().await?;
        Ok(record)
    }
}

impl Apply for Referential {
    type Patch = ReferentialPatch;

    async fn apply(self, patch: Self::Patch, _: &mut Transaction<'_>) -> Result<Self, Error> {
        let ReferentialKind::Custom(name) = self.kind.clone() else {
            return Err(ReferentialError::Builtin.into());
        };

        let name = patch.name.unwrap_or(name);

        Ok(Referential {
            kind: ReferentialKind::Custom(name.clone()),
            shape: self.shape,
        })
    }
}

impl<C: Connection> Repository<Referential> for C {
    async fn lock(&mut self, id: ReferentialId) -> Result<Referential, Error> {
        self.repository::<Referential>().lock(id).await
    }

    async fn insert(&mut self, row: Validated<Referential>) -> Result<Record<Referential>, Error> {
        let mut transaction = self.begin().await?;
        let row = Repository::<Referential>::validate_row(&mut transaction, row.into_inner(), None).await?;
        let ReferentialKind::Custom(name) = &row.kind else {
            return Err(ReferentialError::Builtin.into());
        };
        let id = sqlx::query_scalar("INSERT INTO referentials (name, shape) VALUES ($1, $2) RETURNING id")
            .bind(name)
            .bind(row.shape)
            .fetch_one(transaction.executor())
            .await?;
        transaction.commit().await?;

        Ok(Record {
            id,
            data: row.into_inner(),
        })
    }

    async fn update(
        &mut self,
        id: ReferentialId,
        row: Validated<Referential>,
    ) -> Result<(Record<Referential>, ()), Error> {
        let mut transaction = self.begin().await?;
        let row = Repository::<Referential>::validate_row(&mut transaction, row.into_inner(), None).await?;
        let ReferentialKind::Custom(name) = &row.kind else {
            return Err(ReferentialError::Builtin.into());
        };
        let updated = sqlx::query("UPDATE referentials SET name = $2 WHERE id = $1 AND builtin IS NULL AND shape = $3")
            .bind(id)
            .bind(name)
            .bind(row.shape)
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

    /// Deletes a referential the user created for good, with its entries, the options using it as their attribute
    /// and the variants taking one of its values, with their photos unless something else holds them. Fails with
    /// [`Error::NotFound`] when it does not exist, and [`Error::InvalidValue`] when it is built in.
    async fn delete(&mut self, id: ReferentialId) -> Result<(), Error> {
        self.repository::<Referential>()
            .delete_with_removed_file_keys(id)
            .await?;

        Ok(())
    }

    /// Its values, which are part of it, and the options using it, each taking the variants taking one of its values.
    /// Fails with [`Error::InvalidValue`] when it is built in.
    async fn deletion_impact(&mut self, id: ReferentialId) -> Result<Vec<DeletionImpact>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;

        if let ReferentialKind::Builtin(_) = transaction.repository::<Referential>().fetch_by_id(id).await?.kind {
            return Err(ReferentialError::Builtin.into());
        }

        let rows = sqlx::query_as(AssertSqlSafe(format!(
            "WITH {IMPACT_ITEMS_SQL} SELECT NULL::text AS taker_kind, NULL::bigint AS taker_id, items.*, 'deleted' AS effect, NULL AS field \
             FROM impact_items AS items \
             JOIN referential_entries AS entries ON items.kind = 'referential_entry' AND items.id = entries.id \
             WHERE entries.referential_id = $1 \
             UNION ALL SELECT NULL, NULL, items.*, 'deleted', NULL FROM impact_items AS items \
             JOIN product_version_options AS options ON items.kind = 'product_version_option' AND items.id = options.id \
             WHERE options.referential_id = $1 \
             UNION ALL SELECT 'product_version_option', options.id, items.*, 'deleted', NULL FROM impact_items AS items \
             JOIN product_variant_values AS variant_values \
             ON items.kind = 'product_variant' AND items.id = variant_values.variant_id \
             JOIN product_version_options AS options ON options.id = variant_values.option_id \
             WHERE options.referential_id = $1 \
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
        Database, Item, ItemKind, Parent,
        testing::{
            assert_deletion_impact_contract, assert_expanded_repository_contract, assert_repository_contract, name,
            referential, store_colours, touched,
        },
    };

    #[test]
    fn only_built_in_referentials_are_plain() {
        let couleur = |shape| Referential {
            kind: ReferentialKind::Custom(NonBlank::new("Couleur").unwrap()),
            shape,
        };

        assert!(couleur(ReferentialShape::Colour).validate(&()).is_ok());
        assert!(couleur(ReferentialShape::Code).validate(&()).is_ok());
        assert!(matches!(
            couleur(ReferentialShape::Plain).validate(&()),
            Err(Error::InvalidValue(_))
        ));
        assert!(
            Referential {
                kind: ReferentialKind::Builtin(BuiltinReferential::MaterialCategory),
                shape: ReferentialShape::Plain,
            }
            .validate(&())
            .is_ok()
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_repository_contract(pool: PgPool) {
        let mut database = Database::from(pool);
        let rows = assert_repository_contract::<Referential, _, _>(
            &mut database,
            ["Size", "Finish", "Colour"].map(|label| {
                let new = referential(label);
                let expected = Referential {
                    kind: ReferentialKind::Custom(new.name.clone()),
                    shape: new.shape,
                };

                (new, expected)
            }),
            Clone::clone,
            || ReferentialPatch {
                name: Some(name("Surface")),
            },
            |row| row.kind = ReferentialKind::Custom(name("Surface")),
            |row| match &row.kind {
                ReferentialKind::Custom(label) => label,
                ReferentialKind::Builtin(_) => unreachable!(),
            },
        )
        .await;

        assert_expanded_repository_contract(&mut database, rows).await;
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn deleting_an_attribute_deletes_its_values_and_the_options_using_it_with_their_variants(pool: PgPool) {
        let mut database = Database::from(pool);
        let colours = store_colours(&mut database).await;
        let taille = database
            .repository::<Referential>()
            .insert(&referential("Taille"))
            .await
            .unwrap();
        let version_parents = [
            (ItemKind::Product, colours.product),
            (ItemKind::ProductVersion, colours.product_version),
        ];
        let value = |index: usize, label: &str| {
            touched(
                ItemKind::ReferentialEntry,
                *colours.values[index],
                label,
                &[(ItemKind::Referential, colours.couleur)],
                None,
            )
        };
        let variant = |index: usize, label: &str| Item {
            kind: ItemKind::ProductVariant,
            id: colours.variants[index],
            label: label.to_owned(),
            parents: version_parents.map(|(kind, id)| Parent { kind, id }).to_vec(),
        };

        assert_deletion_impact_contract::<Referential>(
            &mut database,
            Some(taille.id),
            ReferentialId(colours.couleur),
            &[
                DeletionImpact {
                    takes: vec![variant(1, "FLOOR-BL"), variant(0, "FLOOR-CA")],
                    ..touched(
                        ItemKind::ProductVersionOption,
                        colours.option,
                        "Lamp Ondra Floor v1 · Couleur",
                        &version_parents,
                        None,
                    )
                },
                value(1, "Blé"),
                value(0, "Café"),
                value(3, "Lin"),
                value(2, "Noir"),
            ],
        )
        .await;

        let collections = sqlx::query_scalar("SELECT id FROM referentials WHERE builtin = 'collection'")
            .fetch_one(database.executor())
            .await
            .unwrap();

        assert!(matches!(
            database.repository::<Referential>().deletion_impact(collections).await,
            Err(Error::InvalidValue(_))
        ));
    }
}
