//! The options of product versions, each an attribute with the values it uses, and their PostgreSQL storage.

use std::{
    collections::{HashMap, HashSet},
    num::NonZeroUsize,
};

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{Postgres, postgres::PgArguments, query::QueryAs};
use thiserror::Error;

use crate::{
    Apply, Connection, Entity, Error, Executor, Handle, Identity, NewEntity, ReadOnlyRepository, Record, Repository,
    SqlCompat, Transaction, Validated,
    handle::AsRepository,
    models::{
        ProductId, ProductVariant, ProductVariantError, ProductVariantValue, ProductVersionId, ReferentialEntryId,
        ReferentialId,
    },
    types::NonBlank,
};

/// Why an option of a product version breaks a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ProductVersionOptionError {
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
    /// Its attribute, a referential the user created; deleting the attribute deletes the option.
    pub referential_id: ReferentialId,
    /// Its own name; without it, the option takes its attribute's name, renamed with it.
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
/// attribute's name. Choosing another attribute without values leaves the option without values. The variants taking
/// a value the option stops using are deleted.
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

/// What the options of a product version, in their order, do with a variant's values.
pub trait ProductVersionOptionsExt {
    /// `values` sorted in the order of these options; none when an option that uses values lacks its value. Fails with
    /// [`ProductVariantError::InvalidValues`] unless each value is one its option uses, at most one per option.
    fn sort_values(
        &self,
        values: &[ProductVariantValue],
    ) -> Result<Option<Vec<ProductVariantValue>>, ProductVariantError>;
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

/// The owning attribute and the selected entries it contains.
#[derive(Default)]
pub struct OptionContext {
    custom_attribute: Option<bool>,
    matching_entries: usize,
}

impl Entity for ProductVersionOption {
    type Context = OptionContext;
    type New = (ProductVersionId, NewProductVersionOption);
    type Effect = Vec<String>;
    fn validate(self, context: &Self::Context) -> Result<Validated<Self>, Error> {
        let distinct: HashSet<_> = self.value_ids.iter().collect();
        if distinct.len() != self.value_ids.len() {
            return Err(ProductVersionOptionError::InvalidValues.into());
        }
        match context.custom_attribute {
            None => return Err(Error::ForeignKeyViolation),
            Some(false) => return Err(ProductVersionOptionError::BuiltinAttribute.into()),
            Some(true) => {}
        }
        if context.matching_entries != self.value_ids.len() {
            return Err(ProductVersionOptionError::InvalidValues.into());
        }
        Ok(Validated::new(self))
    }
}

impl ProductVersionOption {
    /// The options among `ids`, or every option without them, that `filter` keeps, ordered by version, then from the
    /// first added, from `offset`, at most `limit`.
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
             ORDER BY product_version_id, id LIMIT $3 OFFSET $4",
        )
        .bind(filter.product_version)
        .bind(ids)
        .bind(limit.map(|limit| limit.get().to_sql()))
        .bind(offset.to_sql())
    }
}

impl ProductVersionOptionsExt for [Record<ProductVersionOption>] {
    fn sort_values(
        &self,
        values: &[ProductVariantValue],
    ) -> Result<Option<Vec<ProductVariantValue>>, ProductVariantError> {
        let options: Vec<_> = self.iter().filter(|option| !option.value_ids.is_empty()).collect();

        let sorted = options
            .iter()
            .filter_map(|option| {
                let mut given = values.iter().filter(|value| value.option_id == option.id);

                match (given.next(), given.next()) {
                    (None, _) => None,
                    (Some(value), None) if option.value_ids.contains(&value.value_id) => Some(Ok(*value)),
                    _ => Some(Err(ProductVariantError::InvalidValues)),
                }
            })
            .collect::<Result<Vec<_>, _>>()?;

        if sorted.len() != values.len() {
            return Err(ProductVariantError::InvalidValues);
        }

        Ok((sorted.len() == options.len()).then_some(sorted))
    }
}

impl<C: Connection> Handle<'_, C, ProductVersionOption, AsRepository> {
    /// Gives the option `id` the values of `option` it does not use yet.
    async fn add_values(mut self, id: ProductVersionOptionId, option: &ProductVersionOption) -> Result<(), Error> {
        sqlx::query(
            "INSERT INTO product_version_option_values (option_id, entry_id) SELECT $1, unnest($2::bigint[]) \
             ON CONFLICT DO NOTHING",
        )
        .bind(id)
        .bind(&option.value_ids)
        .execute(self.executor())
        .await?;

        Ok(())
    }

    /// Gives the version `to` a copy of each option of the version `from`, with its values, and returns the copy of
    /// each option by the option it copies.
    pub(super) async fn copy_all(
        mut self,
        from: ProductVersionId,
        to: ProductVersionId,
    ) -> Result<HashMap<ProductVersionOptionId, ProductVersionOptionId>, Error> {
        let mut transaction = self.begin().await?;
        let mut copies = HashMap::new();

        let options =
            ProductVersionOption::query(ProductVersionOptionFilter::from_product_version(from), None, 0, None)
                .fetch_all(transaction.executor())
                .await?;

        for option in options {
            let row = ProductVersionOption {
                product_version_id: to,
                ..option.data
            };
            let row = Repository::<ProductVersionOption>::validate_row(&mut transaction, row, None).await?;
            let id = Repository::<ProductVersionOption>::insert(&mut transaction, row)
                .await?
                .id;

            copies.insert(option.id, id);
        }

        transaction.commit().await?;

        Ok(copies)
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

    /// Locks the option `id` of the version `product_version_id` of the product `product_id` until the transaction
    /// ends. Fails with [`Error::NotFound`] when the product has no such version or the version no such option.
    async fn lock_of(
        mut self,
        product_id: ProductId,
        product_version_id: ProductVersionId,
        id: ProductVersionOptionId,
    ) -> Result<(), Error> {
        self.repository::<crate::models::ProductVersion>()
            .lock_in(Some(product_id), product_version_id)
            .await?;
        let _locked: ProductVersionOptionId = sqlx::query_scalar(
            "SELECT product_version_options.id FROM product_version_options \
             JOIN product_versions ON product_versions.id = product_version_options.product_version_id \
             WHERE product_version_options.id = $1 AND product_version_id = $2 AND product_versions.product_id = $3 \
             FOR UPDATE OF product_version_options",
        )
        .bind(id)
        .bind(product_version_id)
        .bind(product_id)
        .fetch_optional(self.executor())
        .await?
        .ok_or(Error::NotFound)?;

        Ok(())
    }

    /// Changes the option `id` of the version `product_version_id` of the product `product_id` as
    /// [`Repository::patch`] does and returns the storage keys of the files it removes. Fails with
    /// [`Error::NotFound`] when the product has no such version or the version no such option.
    /// After the outermost transaction commits, check which keys are still kept before discarding contents.
    pub async fn patch_of(
        mut self,
        product_id: ProductId,
        product_version_id: ProductVersionId,
        id: ProductVersionOptionId,
        patch: ProductVersionOptionPatch,
    ) -> Result<(Record<ProductVersionOption>, Vec<String>), Error> {
        let mut transaction = self.begin().await?;
        transaction
            .repository::<ProductVersionOption>()
            .lock_of(product_id, product_version_id, id)
            .await?;

        let result = Repository::<ProductVersionOption>::patch(&mut transaction, id, patch).await?;
        transaction.commit().await?;
        Ok(result)
    }

    /// Deletes the option `id` of the version `product_version_id` of the product `product_id` as
    /// [`Repository::delete`] does and returns the storage keys of the files it removes. Fails with
    /// [`Error::NotFound`] when the product has no such version or the version no such option.
    /// After the outermost transaction commits, check which keys are still kept before discarding contents.
    pub async fn delete_of(
        mut self,
        product_id: ProductId,
        product_version_id: ProductVersionId,
        id: ProductVersionOptionId,
    ) -> Result<Vec<String>, Error> {
        let mut transaction = self.begin().await?;

        transaction
            .repository::<ProductVersionOption>()
            .lock_of(product_id, product_version_id, id)
            .await?;

        let removed_file_keys = transaction
            .repository::<ProductVariant>()
            .delete_unpicked(id, &[])
            .await?;

        sqlx::query("DELETE FROM product_version_options WHERE id = $1")
            .bind(id)
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(removed_file_keys)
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

impl NewEntity<ProductVersionOption> for (ProductVersionId, NewProductVersionOption) {
    async fn insert_into<C: Repository<ProductVersionOption>>(
        &self,
        connection: &mut C,
    ) -> Result<Record<ProductVersionOption>, Error> {
        let (product_version_id, new) = self;
        let mut transaction = connection.begin().await?;
        let option = ProductVersionOption {
            product_version_id: *product_version_id,
            referential_id: new.referential_id,
            name: new.name.clone(),
            value_ids: new.value_ids.clone(),
        };

        let row = Repository::<ProductVersionOption>::validate_row(&mut transaction, option, None).await?;
        let record = Repository::<ProductVersionOption>::insert(&mut transaction, row).await?;

        transaction.commit().await?;
        Ok(record)
    }
}

impl Apply for ProductVersionOption {
    type Patch = ProductVersionOptionPatch;

    async fn apply(self, patch: Self::Patch, _: &mut Transaction<'_>) -> Result<Self, Error> {
        let attribute_changed = patch
            .referential_id
            .is_some_and(|referential_id| referential_id != self.referential_id);

        let value_ids = match patch.value_ids {
            Some(value_ids) => value_ids,
            None if attribute_changed => Vec::new(),
            None => self.value_ids,
        };

        Ok(ProductVersionOption {
            product_version_id: self.product_version_id,
            referential_id: patch.referential_id.unwrap_or(self.referential_id),
            name: patch.name.unwrap_or(self.name),
            value_ids,
        })
    }
}

impl<C: Connection> Repository<ProductVersionOption> for C {
    async fn context(
        &mut self,
        row: &ProductVersionOption,
        _: Option<&Record<ProductVersionOption>>,
    ) -> Result<OptionContext, Error> {
        self.repository::<crate::models::ProductVersion>()
            .lock_in(None, row.product_version_id)
            .await
            .map_err(|error| match error {
                Error::NotFound => Error::ForeignKeyViolation,
                error => error,
            })?;
        let custom = sqlx::query_scalar("SELECT builtin IS NULL FROM referentials WHERE id = $1 FOR SHARE")
            .bind(row.referential_id)
            .fetch_optional(self.executor())
            .await?;
        let count: i64 =
            sqlx::query_scalar("SELECT count(*) FROM referential_entries WHERE referential_id = $1 AND id = ANY($2)")
                .bind(row.referential_id)
                .bind(&row.value_ids)
                .fetch_one(self.executor())
                .await?;
        Ok(OptionContext {
            custom_attribute: custom,
            matching_entries: usize::from_sql(count)?,
        })
    }

    async fn lock(&mut self, id: ProductVersionOptionId) -> Result<ProductVersionOption, Error> {
        let (_, version) = self.repository::<ProductVersionOption>().parents_of(id).await?;
        self.repository::<crate::models::ProductVersion>()
            .lock_in(None, version)
            .await?;
        sqlx::query("SELECT id FROM product_version_options WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)?;
        Ok(self.repository::<ProductVersionOption>().fetch_by_id(id).await?.data)
    }

    async fn insert(&mut self, row: Validated<ProductVersionOption>) -> Result<Record<ProductVersionOption>, Error> {
        let mut transaction = self.begin().await?;
        let row = Repository::<ProductVersionOption>::validate_row(&mut transaction, row.into_inner(), None).await?;
        let id = sqlx::query_scalar(
            "INSERT INTO product_version_options (product_version_id, referential_id, name) VALUES ($1, $2, $3) \
                     RETURNING id",
        )
        .bind(row.product_version_id)
        .bind(row.referential_id)
        .bind(&row.name)
        .fetch_one(transaction.executor())
        .await?;

        transaction
            .repository::<ProductVersionOption>()
            .add_values(id, &row)
            .await?;

        let record = transaction.repository::<ProductVersionOption>().fetch_by_id(id).await?;

        transaction.commit().await?;

        Ok(record)
    }

    async fn update(
        &mut self,
        id: ProductVersionOptionId,
        row: Validated<ProductVersionOption>,
    ) -> Result<(Record<ProductVersionOption>, Vec<String>), Error> {
        let mut transaction = self.begin().await?;
        let old = Repository::<ProductVersionOption>::lock(&mut transaction, id).await?;
        if old.product_version_id != row.product_version_id {
            return Err(Error::InvalidValue("the version of an option cannot change".into()));
        }

        let row = Repository::<ProductVersionOption>::validate_row(&mut transaction, row.into_inner(), None).await?;
        sqlx::query("UPDATE product_version_options SET referential_id = $2, name = $3 WHERE id = $1")
            .bind(id)
            .bind(row.referential_id)
            .bind(&row.name)
            .execute(transaction.executor())
            .await?;

        let removed_file_keys = transaction
            .repository::<ProductVariant>()
            .delete_unpicked(id, &row.value_ids)
            .await?;

        sqlx::query("DELETE FROM product_version_option_values WHERE option_id = $1 AND NOT entry_id = ANY($2)")
            .bind(id)
            .bind(&row.value_ids)
            .execute(transaction.executor())
            .await?;

        transaction
            .repository::<ProductVersionOption>()
            .add_values(id, &row)
            .await?;

        let record = transaction.repository::<ProductVersionOption>().fetch_by_id(id).await?;

        transaction.commit().await?;

        Ok((record, removed_file_keys))
    }

    /// Deletes the option for good, with the variants taking one of its values and their photos unless something else
    /// holds them.
    async fn delete(&mut self, id: ProductVersionOptionId) -> Result<(), Error> {
        let (product_id, product_version_id) = self.repository::<ProductVersionOption>().parents_of(id).await?;

        self.repository::<ProductVersionOption>()
            .delete_of(product_id, product_version_id, id)
            .await?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database,
        models::{NewReferentialEntry, Product, ProductVersion, Referential, ReferentialEntry},
        testing::{assert_repository_contract, first_version, name, product, referential, store_environment},
    };

    thread_local! {
        /// The values a patch gives, which the contract's plain functions read.
        static PATCHED_VALUES: Cell<Option<ReferentialEntryId>> = const { Cell::new(None) };
    }

    #[test]
    fn a_variant_takes_one_used_value_of_each_option_with_values() {
        let option = |id, value_ids: &[i64]| Record {
            id: ProductVersionOptionId(id),
            data: ProductVersionOption {
                product_version_id: ProductVersionId(1),
                referential_id: ReferentialId(1),
                name: None,
                value_ids: value_ids.iter().copied().map(ReferentialEntryId::new).collect(),
            },
        };
        let value = |option_id, value_id| ProductVariantValue {
            option_id: ProductVersionOptionId(option_id),
            value_id: ReferentialEntryId::new(value_id),
        };
        let options = [option(1, &[10, 11]), option(2, &[]), option(3, &[30])];

        assert_eq!(
            options.sort_values(&[value(3, 30), value(1, 11)]),
            Ok(Some(vec![value(1, 11), value(3, 30)])),
            "values follow the options, and an option without values takes none"
        );
        assert_eq!(
            options.sort_values(&[value(1, 11)]),
            Ok(None),
            "an option lacks its value"
        );

        for values in [
            vec![value(1, 11), value(1, 10), value(3, 30)],
            vec![value(1, 30), value(3, 30)],
            vec![value(1, 11), value(2, 11), value(3, 30)],
            vec![value(1, 11), value(3, 30), value(4, 40)],
        ] {
            assert_eq!(
                options.sort_values(&values),
                Err(ProductVariantError::InvalidValues),
                "{values:?}"
            );
        }
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn rejects_an_option_repeating_a_value(pool: PgPool) {
        let mut database = Database::from(pool);
        let workshop = store_environment(&mut database, "Workshop").await;
        let desk = database.repository::<Product>().insert(&product("Desk")).await.unwrap();
        let version = database
            .repository::<ProductVersion>()
            .insert(&(desk.id, first_version(workshop)))
            .await
            .unwrap();
        let couleur = database
            .repository::<Referential>()
            .insert(&referential("Couleur"))
            .await
            .unwrap();
        let cafe = database
            .repository::<ReferentialEntry>()
            .insert(&(
                couleur.id,
                NewReferentialEntry {
                    name: name("Café"),
                    code: None,
                    shade: None,
                },
            ))
            .await
            .unwrap();

        let result = database
            .repository::<ProductVersionOption>()
            .insert(&(
                version.id,
                NewProductVersionOption {
                    referential_id: couleur.id,
                    name: None,
                    value_ids: vec![cafe.id, cafe.id],
                },
            ))
            .await;

        assert!(matches!(result, Err(Error::InvalidValue(_))));
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_repository_contract(pool: PgPool) {
        let mut database = Database::from(pool);
        let workshop = store_environment(&mut database, "Workshop").await;
        let desk = database.repository::<Product>().insert(&product("Desk")).await.unwrap();

        let version = database
            .repository::<ProductVersion>()
            .insert(&(desk.id, first_version(workshop)))
            .await
            .unwrap();

        let couleur = database
            .repository::<Referential>()
            .insert(&referential("Couleur"))
            .await
            .unwrap();
        let cafe = database
            .repository::<ReferentialEntry>()
            .insert(&(
                couleur.id,
                NewReferentialEntry {
                    name: name("Café"),
                    code: None,
                    shade: None,
                },
            ))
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
                    referential_id: couleur.id,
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
