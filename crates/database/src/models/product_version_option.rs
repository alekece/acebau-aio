//! The options of product versions, each an attribute with the values it uses, and their PostgreSQL storage.

use std::{collections::HashSet, num::NonZeroUsize};

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{Postgres, postgres::PgArguments, query::QueryAs};
use thiserror::Error;

use crate::{
    Connection, Entity, Error, Executor, Handle, Identity, ReadOnlyRepository, Record, Repository, SqlCompat,
    handle::AsRepository,
    models::{ProductId, ProductVersionId, ReferentialEntryId, ReferentialId},
    types::NonBlank,
};

/// The query listing, as uses of a referential or of an entry, the options of product versions that `$filter`, an SQL
/// condition on `options`, keeps: each named by its product, its version's number and its own name.
macro_rules! option_uses {
    ($filter:literal) => {
        concat!(
            "SELECT 'product_version_option' AS item, options.id AS item_id, ",
            "concat_ws(' ', category.name, collection.name, products.name, 'v' || product_versions.number) ",
            "|| ' · ' || coalesce(options.name, referentials.name) AS name ",
            "FROM product_version_options AS options ",
            "JOIN product_versions ON product_versions.id = options.product_version_id ",
            "JOIN products ON products.id = product_versions.product_id ",
            "LEFT JOIN referential_entries AS category ON category.id = products.category_id ",
            "LEFT JOIN referential_entries AS collection ON collection.id = products.collection_id ",
            "LEFT JOIN referentials ON referentials.id = options.referential_id ",
            "WHERE ",
            $filter
        )
    };
}

pub(crate) use option_uses;

/// Why an option of a product version breaks a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ProductVersionOptionError {
    /// An option without an attribute has no name to take from it.
    #[error("an option without an attribute needs a name of its own")]
    MissingName,
    /// An option's attribute is a referential the user created, not a built-in one.
    #[error("an option's attribute is a referential the user created")]
    BuiltinAttribute,
    /// An option uses only values of its attribute, each once.
    #[error("an option uses values of its attribute, each once")]
    InvalidValues,
}

/// The identifier of an option of a product version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductVersionOptionId(pub i64);

/// An option of a product version: an attribute, such as Couleur, under its name or a name of its own, such as
/// « Couleur du socle », with the values it uses.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductVersionOption {
    /// The version it is an option of; it never changes.
    pub product_version_id: ProductVersionId,
    /// Its attribute, a referential the user created; none once the attribute is deleted, until another is chosen.
    pub referential_id: Option<ReferentialId>,
    /// Its own name; without it, the option takes its attribute's name, renamed with it. Deleting the attribute gives
    /// the option the attribute's name as its own.
    pub name: Option<NonBlank>,
    /// The values it uses, entries of its attribute, in the attribute's order; deleting a value removes it.
    #[cfg_attr(feature = "utoipa", schema(value_type = Vec<ReferentialEntryId>))]
    pub value_ids: Vec<ReferentialEntryId>,
}

/// An option to add to a product version.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct NewProductVersionOption {
    /// Its attribute, a referential the user created.
    pub referential_id: ReferentialId,
    /// Its own name; without it, the option takes its attribute's name.
    #[cfg_attr(feature = "serde", serde(default))]
    pub name: Option<NonBlank>,
    /// The values it uses, entries of its attribute, each once.
    #[cfg_attr(feature = "serde", serde(default))]
    #[cfg_attr(feature = "utoipa", schema(value_type = Vec<ReferentialEntryId>))]
    pub value_ids: Vec<ReferentialEntryId>,
}

/// The fields of an option to change; a field left out keeps its value, and `null` gives the option back its
/// attribute's name. Choosing another attribute without values leaves the option without values.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductVersionOptionPatch {
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub referential_id: Option<ReferentialId>,
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(feature = "utoipa", schema(nullable = true))]
    pub name: Option<Option<NonBlank>>,
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false, value_type = Option<Vec<ReferentialEntryId>>))]
    pub value_ids: Option<Vec<ReferentialEntryId>>,
}

/// Which options of product versions to find: every one, or only those of a version.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ProductVersionOptionFilter {
    /// Only the options of the version with this identifier.
    pub product_version: Option<ProductVersionId>,
}

impl ProductVersionOptionFilter {
    /// The options of the version `product_version_id`.
    pub fn from_product_version(product_version_id: ProductVersionId) -> Self {
        Self::default().with_product_version(product_version_id)
    }

    /// This filter narrowed to the options of the version `product_version_id`.
    pub const fn with_product_version(mut self, product_version_id: ProductVersionId) -> Self {
        self.product_version = Some(product_version_id);
        self
    }
}

impl Identity for ProductVersionOption {
    type Id = ProductVersionOptionId;
}

impl Entity for ProductVersionOption {
    type New = (ProductVersionId, NewProductVersionOption);
    type Patch = ProductVersionOptionPatch;
}

impl ProductVersionOption {
    /// The options among `ids`, or every option without them, that `filter` keeps, ordered by version, those without
    /// an attribute first, then from the first added, from `offset`, at most `limit`.
    fn query<'q>(
        filter: ProductVersionOptionFilter,
        ids: Option<&'q [ProductVersionOptionId]>,
        offset: usize,
        limit: Option<NonZeroUsize>,
    ) -> QueryAs<'q, Postgres, Record<Self>, PgArguments> {
        sqlx::query_as(
            "SELECT id, product_version_id, referential_id, name, \
             coalesce((SELECT array_agg(entries.id ORDER BY entries.position, entries.id) \
                FROM product_version_option_values AS option_values \
                JOIN referential_entries AS entries ON entries.id = option_values.entry_id \
                WHERE option_values.option_id = product_version_options.id), '{}') AS value_ids \
             FROM product_version_options \
             WHERE ($1::bigint IS NULL OR product_version_id = $1) AND ($2::bigint[] IS NULL OR id = ANY($2)) \
             ORDER BY product_version_id, referential_id IS NOT NULL, id LIMIT $3 OFFSET $4",
        )
        .bind(filter.product_version)
        .bind(ids)
        .bind(limit.map(|limit| limit.get().to_sql()))
        .bind(offset.to_sql())
    }

    /// Checks the rules the option holds on its own. Fails with [`ProductVersionOptionError::MissingName`] when it has
    /// neither an attribute nor a name, and [`ProductVersionOptionError::InvalidValues`] when it repeats a value or
    /// has values without an attribute.
    fn check(&self) -> Result<(), ProductVersionOptionError> {
        if self.referential_id.is_none() && self.name.is_none() {
            return Err(ProductVersionOptionError::MissingName);
        }

        let distinct: HashSet<_> = self.value_ids.iter().collect();

        if distinct.len() != self.value_ids.len() || (self.referential_id.is_none() && !self.value_ids.is_empty()) {
            return Err(ProductVersionOptionError::InvalidValues);
        }

        Ok(())
    }
}

impl<C: Connection> Handle<'_, C, ProductVersionOption, AsRepository> {
    /// Checks the rules of `option` against the stored attributes, keeping its attribute until the transaction ends.
    /// Fails as [`ProductVersionOption::check`] does, with [`ProductVersionOptionError::BuiltinAttribute`] for a
    /// built-in referential, with [`Error::ForeignKeyViolation`] for an attribute that does not exist, and with
    /// [`ProductVersionOptionError::InvalidValues`] for a value of another referential.
    async fn validate(mut self, option: &ProductVersionOption) -> Result<(), Error> {
        option.check()?;

        let Some(referential_id) = option.referential_id else {
            return Ok(());
        };

        let is_custom: Option<bool> =
            sqlx::query_scalar("SELECT builtin IS NULL FROM referentials WHERE id = $1 FOR SHARE")
                .bind(referential_id)
                .fetch_optional(self.executor())
                .await?;

        match is_custom {
            None => {
                return Err(Error::ForeignKeyViolation {
                    constraint: "product_version_options_referential_id_fkey".to_owned(),
                });
            }
            Some(false) => return Err(ProductVersionOptionError::BuiltinAttribute.into()),
            Some(true) => {}
        }

        let own_values: i64 =
            sqlx::query_scalar("SELECT count(*) FROM referential_entries WHERE referential_id = $1 AND id = ANY($2)")
                .bind(referential_id)
                .bind(&option.value_ids)
                .fetch_one(self.executor())
                .await?;

        if usize::from_sql(own_values)? != option.value_ids.len() {
            return Err(ProductVersionOptionError::InvalidValues.into());
        }

        Ok(())
    }

    /// Gives the option `id`, which has no value yet, the values of `option`.
    async fn add_values(mut self, id: ProductVersionOptionId, option: &ProductVersionOption) -> Result<(), Error> {
        sqlx::query("INSERT INTO product_version_option_values (option_id, entry_id) SELECT $1, unnest($2::bigint[])")
            .bind(id)
            .bind(&option.value_ids)
            .execute(self.executor())
            .await?;

        Ok(())
    }

    /// Gives the version `to` a copy of each option of the version `from`, with its values.
    pub(super) async fn copy_all(mut self, from: ProductVersionId, to: ProductVersionId) -> Result<(), Error> {
        let mut transaction = self.begin().await?;

        let options =
            ProductVersionOption::query(ProductVersionOptionFilter::from_product_version(from), None, 0, None)
                .fetch_all(transaction.executor())
                .await?;

        for option in options {
            let id = sqlx::query_scalar(
                "INSERT INTO product_version_options (product_version_id, referential_id, name) VALUES ($1, $2, $3) \
                 RETURNING id",
            )
            .bind(to)
            .bind(option.referential_id)
            .bind(&option.name)
            .fetch_one(transaction.executor())
            .await?;

            transaction
                .repository::<ProductVersionOption>()
                .add_values(id, &option)
                .await?;
        }

        transaction.commit().await?;

        Ok(())
    }

    /// Gives the options of the attribute `referential_id`, about to be deleted, its name `name` when they have none of
    /// their own, so they keep it.
    pub(super) async fn keep_names_of(mut self, referential_id: ReferentialId, name: &NonBlank) -> Result<(), Error> {
        sqlx::query("UPDATE product_version_options SET name = $2 WHERE referential_id = $1 AND name IS NULL")
            .bind(referential_id)
            .bind(name)
            .execute(self.executor())
            .await?;

        Ok(())
    }

    /// The product and the version the option `id` belongs to. Fails with [`Error::NotFound`] when it does not exist.
    async fn parents_of(mut self, id: ProductVersionOptionId) -> Result<(ProductId, ProductVersionId), Error> {
        sqlx::query_as(
            "SELECT product_versions.product_id, product_versions.id FROM product_version_options \
             JOIN product_versions ON product_versions.id = product_version_options.product_version_id \
             WHERE product_version_options.id = $1",
        )
        .bind(id)
        .fetch_optional(self.executor())
        .await?
        .ok_or(Error::NotFound)
    }

    /// Changes the option `id` of the version `product_version_id` of the product `product_id` as
    /// [`Repository::update`] does. Fails with [`Error::NotFound`] when the product has no such version or the version
    /// no such option.
    pub async fn update_of(
        mut self,
        product_id: ProductId,
        product_version_id: ProductVersionId,
        id: ProductVersionOptionId,
        patch: ProductVersionOptionPatch,
    ) -> Result<Record<ProductVersionOption>, Error> {
        let mut transaction = self.begin().await?;

        let _locked: ProductVersionOptionId = sqlx::query_scalar(
            "SELECT product_version_options.id FROM product_version_options \
             JOIN product_versions ON product_versions.id = product_version_options.product_version_id \
             WHERE product_version_options.id = $1 AND product_version_id = $2 AND product_versions.product_id = $3 \
             FOR UPDATE OF product_version_options",
        )
        .bind(id)
        .bind(product_version_id)
        .bind(product_id)
        .fetch_optional(transaction.executor())
        .await?
        .ok_or(Error::NotFound)?;

        let stored = transaction
            .repository::<ProductVersionOption>()
            .fetch_by_id(id)
            .await?
            .data;

        let attribute_changed = patch
            .referential_id
            .is_some_and(|referential_id| Some(referential_id) != stored.referential_id);

        let value_ids = match patch.value_ids {
            Some(value_ids) => value_ids,
            None if attribute_changed => Vec::new(),
            None => stored.value_ids,
        };

        let option = ProductVersionOption {
            product_version_id: stored.product_version_id,
            referential_id: patch.referential_id.or(stored.referential_id),
            name: patch.name.unwrap_or(stored.name),
            value_ids,
        };

        transaction
            .repository::<ProductVersionOption>()
            .validate(&option)
            .await?;

        sqlx::query("UPDATE product_version_options SET referential_id = $2, name = $3 WHERE id = $1")
            .bind(id)
            .bind(option.referential_id)
            .bind(&option.name)
            .execute(transaction.executor())
            .await?;

        sqlx::query("DELETE FROM product_version_option_values WHERE option_id = $1")
            .bind(id)
            .execute(transaction.executor())
            .await?;

        transaction
            .repository::<ProductVersionOption>()
            .add_values(id, &option)
            .await?;

        let record = transaction.repository::<ProductVersionOption>().fetch_by_id(id).await?;

        transaction.commit().await?;

        Ok(record)
    }

    /// Deletes the option `id` of the version `product_version_id` of the product `product_id` for good. Fails with
    /// [`Error::NotFound`] when the product has no such version or the version no such option.
    pub async fn delete_of(
        mut self,
        product_id: ProductId,
        product_version_id: ProductVersionId,
        id: ProductVersionOptionId,
    ) -> Result<(), Error> {
        let result = sqlx::query(
            "DELETE FROM product_version_options USING product_versions \
             WHERE product_version_options.id = $1 AND product_version_id = $2 \
             AND product_versions.id = product_version_options.product_version_id AND product_versions.product_id = $3",
        )
        .bind(id)
        .bind(product_version_id)
        .bind(product_id)
        .execute(self.executor())
        .await?;

        if result.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        Ok(())
    }
}

impl<C: Connection> ReadOnlyRepository<ProductVersionOption> for C {
    type Filter = ProductVersionOptionFilter;

    async fn find(&mut self, filter: ProductVersionOptionFilter) -> Result<Vec<Record<ProductVersionOption>>, Error> {
        Ok(ProductVersionOption::query(filter, None, 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn fetch_by_id(&mut self, id: ProductVersionOptionId) -> Result<Record<ProductVersionOption>, Error> {
        ProductVersionOption::query(ProductVersionOptionFilter::default(), Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[ProductVersionOptionId]) -> Result<Vec<Record<ProductVersionOption>>, Error> {
        Ok(
            ProductVersionOption::query(ProductVersionOptionFilter::default(), Some(ids), 0, None)
                .fetch_all(self.executor())
                .await?,
        )
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar("SELECT count(*) FROM product_version_options")
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(
        &mut self,
        offset: usize,
        size: NonZeroUsize,
    ) -> Result<Vec<Record<ProductVersionOption>>, Error> {
        Ok(
            ProductVersionOption::query(ProductVersionOptionFilter::default(), None, offset, Some(size))
                .fetch_all(self.executor())
                .await?,
        )
    }
}

impl<C: Connection> Repository<ProductVersionOption> for C {
    /// Adds an option to the version. Fails with [`Error::InvalidValue`] when its attribute is built in or a value is
    /// none of its attribute's or repeated, and with [`Error::ForeignKeyViolation`] when the version or the attribute
    /// does not exist.
    async fn insert(
        &mut self,
        (product_version_id, new): &(ProductVersionId, NewProductVersionOption),
    ) -> Result<Record<ProductVersionOption>, Error> {
        let mut transaction = self.begin().await?;

        let option = ProductVersionOption {
            product_version_id: *product_version_id,
            referential_id: Some(new.referential_id),
            name: new.name.clone(),
            value_ids: new.value_ids.clone(),
        };

        transaction
            .repository::<ProductVersionOption>()
            .validate(&option)
            .await?;

        let id = sqlx::query_scalar(
            "INSERT INTO product_version_options (product_version_id, referential_id, name) VALUES ($1, $2, $3) \
             RETURNING id",
        )
        .bind(option.product_version_id)
        .bind(option.referential_id)
        .bind(&option.name)
        .fetch_one(transaction.executor())
        .await?;

        transaction
            .repository::<ProductVersionOption>()
            .add_values(id, &option)
            .await?;

        let record = transaction.repository::<ProductVersionOption>().fetch_by_id(id).await?;

        transaction.commit().await?;

        Ok(record)
    }

    /// Changes the option as [`Repository::update`] does, failing as [`Repository::insert`] does too, and with
    /// [`Error::InvalidValue`] when it would have neither an attribute nor a name.
    async fn update(
        &mut self,
        id: ProductVersionOptionId,
        patch: ProductVersionOptionPatch,
    ) -> Result<Record<ProductVersionOption>, Error> {
        let (product_id, product_version_id) = self.repository::<ProductVersionOption>().parents_of(id).await?;

        self.repository::<ProductVersionOption>()
            .update_of(product_id, product_version_id, id, patch)
            .await
    }

    async fn delete(&mut self, id: ProductVersionOptionId) -> Result<(), Error> {
        let (product_id, product_version_id) = self.repository::<ProductVersionOption>().parents_of(id).await?;

        self.repository::<ProductVersionOption>()
            .delete_of(product_id, product_version_id, id)
            .await
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use acebau_unit::Price;
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database,
        models::{NewProductVersion, NewReferentialEntry, Product, ProductVersion, Referential, ReferentialEntry},
        testing::{assert_repository_contract, name, product, referential},
        types::NonNegative,
    };

    thread_local! {
        /// The values a patch gives, which the contract's plain functions read.
        static PATCHED_VALUES: Cell<Option<ReferentialEntryId>> = const { Cell::new(None) };
    }

    #[test]
    fn an_option_needs_a_name_and_distinct_values_of_its_attribute() {
        let option = |referential_id, name: Option<&str>, value_ids: &[i64]| ProductVersionOption {
            product_version_id: ProductVersionId(1),
            referential_id,
            name: name.map(crate::testing::name),
            value_ids: value_ids.iter().map(|&id| ReferentialEntryId::new(id)).collect(),
        };

        assert_eq!(option(Some(ReferentialId(1)), None, &[1, 2]).check(), Ok(()));
        assert_eq!(option(None, Some("Taille"), &[]).check(), Ok(()));
        assert_eq!(
            option(None, None, &[]).check(),
            Err(ProductVersionOptionError::MissingName)
        );
        assert_eq!(
            option(Some(ReferentialId(1)), None, &[1, 1]).check(),
            Err(ProductVersionOptionError::InvalidValues)
        );
        assert_eq!(
            option(None, Some("Taille"), &[1]).check(),
            Err(ProductVersionOptionError::InvalidValues)
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_repository_contract(pool: PgPool) {
        let mut database = Database::from(pool);
        let desk = database.repository::<Product>().insert(&product("Desk")).await.unwrap();

        let version = database
            .repository::<ProductVersion>()
            .insert(&(
                desk.id,
                NewProductVersion {
                    price: Some(NonNegative::new(Price::new(50)).unwrap()),
                    ..Default::default()
                },
            ))
            .await
            .unwrap();

        let couleur = database
            .repository::<Referential>()
            .insert(&referential("Couleur"))
            .await
            .unwrap();
        let cafe = database
            .repository::<ReferentialEntry>()
            .insert(&NewReferentialEntry {
                referential_id: couleur.id,
                name: name("Café"),
                code: None,
                shade: None,
            })
            .await
            .unwrap();

        PATCHED_VALUES.with(|value| value.set(Some(cafe.id)));

        let rows = ["Socle", "Abat-jour", "Pied"].map(|label| {
            (
                (
                    version.id,
                    NewProductVersionOption {
                        referential_id: couleur.id,
                        name: Some(name(label)),
                        value_ids: Vec::new(),
                    },
                ),
                ProductVersionOption {
                    product_version_id: version.id,
                    referential_id: Some(couleur.id),
                    name: Some(name(label)),
                    value_ids: Vec::new(),
                },
            )
        });

        assert_repository_contract::<ProductVersionOption, _, _>(
            &mut database,
            rows,
            Clone::clone,
            || ProductVersionOptionPatch {
                value_ids: Some(PATCHED_VALUES.with(Cell::get).into_iter().collect()),
                ..Default::default()
            },
            |row| row.value_ids = PATCHED_VALUES.with(Cell::get).into_iter().collect(),
            |row| &row.name,
        )
        .await;
    }
}
