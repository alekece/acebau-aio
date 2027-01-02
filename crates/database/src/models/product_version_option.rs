//! The options of product versions, each an attribute with the values it uses, and their PostgreSQL storage.

use std::{
    collections::{HashMap, HashSet},
    num::NonZeroUsize,
};

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{AssertSqlSafe, Postgres, postgres::PgArguments, query::QueryAs};
use thiserror::Error;

use crate::{
    ChildOf, Connection, DeletionImpact, Entity, Error, Executor, Handle, Identity, IsolationLevel, PreviewDeletion,
    ReadOnlyRepository, Record, Repository, SqlCompat, Validated,
    handle::AsRepository,
    impact::IMPACT_ITEMS_SQL,
    models::{
        ProductVariant, ProductVariantError, ProductVariantFilter, ProductVariantValue, ProductVersion,
        ProductVersionId, ReferentialEntryId, ReferentialId,
    },
    repository::Update,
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
/// attribute's name. Changing the attribute clears the option's values, which the patch may give anew. The variants
/// taking a value the option stops using are deleted.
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

impl struct_patch::Patch<ProductVersionOptionPatch> for ProductVersionOption {
    fn apply(&mut self, patch: ProductVersionOptionPatch) {
        if let Some(attribute) = patch.referential_id {
            if self.referential_id != attribute {
                self.value_ids.clear();
            }

            self.referential_id = attribute;
        }

        if let Some(name) = patch.name {
            self.name = name;
        }

        if let Some(values) = patch.value_ids {
            self.value_ids = values;
        }
    }

    fn into_patch(self) -> ProductVersionOptionPatch {
        ProductVersionOptionPatch {
            referential_id: Some(self.referential_id),
            name: Some(self.name),
            value_ids: Some(self.value_ids),
        }
    }

    fn into_patch_by_diff(self, previous: Self) -> ProductVersionOptionPatch {
        if self == previous {
            Self::new_empty_patch()
        } else {
            self.into_patch()
        }
    }

    fn new_empty_patch() -> ProductVersionOptionPatch {
        Default::default()
    }
}

impl Identity for ProductVersionOption {
    type Id = ProductVersionOptionId;

    const TABLE: &'static str = "product_version_options";
}

impl Entity for ProductVersionOption {
    type Context = ();
    type New = (ProductVersionId, NewProductVersionOption);
    type Patch = ProductVersionOptionPatch;

    /// Fails with [`ProductVersionOptionError::InvalidValues`] when a value is repeated.
    fn validate(self, _: &Self::Context) -> Result<Validated<Self>, Error> {
        let distinct: HashSet<_> = self.value_ids.iter().collect();

        if distinct.len() != self.value_ids.len() {
            return Err(ProductVersionOptionError::InvalidValues.into());
        }

        Ok(Validated::new(self))
    }
}

impl ChildOf<ProductVersion> for ProductVersionOption {
    const PARENT_KEY: &'static str = "product_version_id";

    fn parent_id(&self) -> Option<ProductVersionId> {
        Some(self.product_version_id)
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

            copies.insert(option.id, id);
        }

        transaction.commit().await?;

        Ok(copies)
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
    /// none of its attribute's or repeated, and with [`Error::ForeignKeyViolation`] when the version or the attribute does
    /// not exist.
    async fn insert(
        &mut self,
        (product_version_id, new): &(ProductVersionId, NewProductVersionOption),
    ) -> Result<Record<ProductVersionOption>, Error> {
        let mut transaction = self.begin().await?;

        let option = ProductVersionOption {
            product_version_id: *product_version_id,
            referential_id: new.referential_id,
            name: new.name.clone(),
            value_ids: new.value_ids.clone(),
        };

        transaction
            .repository::<ProductVersionOption>()
            .context(None, &option)
            .await?;
        let option = option.validate(&Default::default())?;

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

    /// Fails with [`Error::ForeignKeyViolation`] when the attribute does not exist,
    /// [`ProductVersionOptionError::BuiltinAttribute`] when it is built in, and
    /// [`ProductVersionOptionError::InvalidValues`] when a value is none of its entries.
    async fn context(&mut self, _: Option<ProductVersionOptionId>, option: &ProductVersionOption) -> Result<(), Error> {
        let is_custom: Option<bool> =
            sqlx::query_scalar("SELECT builtin IS NULL FROM referentials WHERE id = $1 FOR SHARE")
                .bind(option.referential_id)
                .fetch_optional(self.executor())
                .await?;

        match is_custom {
            None => {
                return Err(Error::ForeignKeyViolation);
            }
            Some(false) => return Err(ProductVersionOptionError::BuiltinAttribute.into()),
            Some(true) => {}
        }

        let own_values: i64 =
            sqlx::query_scalar("SELECT count(*) FROM referential_entries WHERE referential_id = $1 AND id = ANY($2)")
                .bind(option.referential_id)
                .bind(&option.value_ids)
                .fetch_one(self.executor())
                .await?;

        if usize::from_sql(own_values)? != option.value_ids.len() {
            return Err(ProductVersionOptionError::InvalidValues.into());
        }

        Ok(())
    }

    async fn lock(&mut self, id: ProductVersionOptionId) -> Result<ProductVersionOption, Error> {
        sqlx::query("SELECT FROM product_version_options WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)?;

        Ok(self.repository::<ProductVersionOption>().fetch_by_id(id).await?.data)
    }

    /// Deletes the option for good, with the variants taking one of its values.
    async fn delete(&mut self, id: ProductVersionOptionId) -> Result<(), Error> {
        let mut transaction = self.begin().await?;

        transaction.repository::<ProductVersionOption>().lock(id).await?;

        let variants = transaction
            .repository::<ProductVariant>()
            .find(ProductVariantFilter::from_option(id))
            .await?;

        for variant in variants {
            transaction.repository::<ProductVariant>().delete(variant.id).await?;
        }

        sqlx::query("DELETE FROM product_version_options WHERE id = $1")
            .bind(id)
            .execute(transaction.executor())
            .await?;

        transaction.commit().await
    }
}

impl<C: Connection> Update<ProductVersionOption> for C {
    async fn update(
        &mut self,
        id: ProductVersionOptionId,
        row: Validated<ProductVersionOption>,
    ) -> Result<Record<ProductVersionOption>, Error> {
        let mut transaction = self.begin().await?;

        sqlx::query(
            "UPDATE product_version_options SET referential_id = $2, name = $3 \
             WHERE id = $1 AND product_version_id = $4 RETURNING id",
        )
        .bind(id)
        .bind(row.referential_id)
        .bind(&row.name)
        .bind(row.product_version_id)
        .fetch_optional(transaction.executor())
        .await?
        .ok_or(Error::NotFound)?;

        let variants = transaction
            .repository::<ProductVariant>()
            .find(ProductVariantFilter::unpicked(id, row.value_ids.as_slice()))
            .await?;

        for variant in variants {
            transaction.repository::<ProductVariant>().delete(variant.id).await?;
        }

        sqlx::query("DELETE FROM product_version_option_values WHERE option_id=$1 AND NOT entry_id=ANY($2)")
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

        Ok(record)
    }
}

impl<C: Connection> PreviewDeletion<ProductVersionOption> for C {
    /// The variants taking a value of this option, including archived variants.
    async fn deletion_impact(&mut self, id: ProductVersionOptionId) -> Result<Vec<DeletionImpact>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;

        transaction
            .repository::<ProductVersionOption>()
            .ensure_exists(id)
            .await?;

        let variants = transaction
            .repository::<ProductVariant>()
            .find(ProductVariantFilter::from_option(id))
            .await?;

        let ids: Vec<_> = variants.into_iter().map(|variant| variant.id).collect();

        let rows = sqlx::query_as(AssertSqlSafe(format!(
            "WITH {IMPACT_ITEMS_SQL} SELECT *, 'deleted' AS effect, NULL AS field FROM impact_items \
             WHERE kind = 'product_variant' AND id = ANY($1) ORDER BY label, id",
        )))
        .bind(ids)
        .fetch_all(transaction.executor())
        .await?;

        transaction.commit().await?;

        Ok(DeletionImpact::from_rows(rows))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database, ItemKind,
        models::{
            NewReferentialEntry, Product, ProductVariantId, ProductVariantPatch, ProductVersion, Referential,
            ReferentialEntry,
        },
        testing::{
            assert_deletion_impact_contract, assert_repository_contract, first_version, name, product, referential,
            store_catalogue, store_colours, store_environment, touched,
        },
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
    async fn deleting_an_option_removes_exactly_the_previewed_variants(pool: PgPool) {
        let mut database = Database::from(pool);
        let colours = store_colours(&mut database).await;
        let control = store_catalogue(&mut database).await;
        let option = ProductVersionOptionId(colours.option);
        let other_version = ProductVersionId(control.product_version);
        let [cafe, ble] = colours.variants;

        database
            .repository::<ProductVariant>()
            .patch(
                ProductVariantId(ble),
                ProductVariantPatch {
                    archived: Some(true),
                    ..Default::default()
                },
            )
            .await
            .unwrap();

        let unused = database
            .repository::<ProductVersionOption>()
            .insert(&(
                ProductVersionId(colours.product_version),
                NewProductVersionOption {
                    referential_id: ReferentialId(colours.couleur),
                    name: Some(name("Socle")),
                    value_ids: Vec::new(),
                },
            ))
            .await
            .unwrap();

        assert!(matches!(
            database
                .repository::<ProductVersionOption>()
                .child::<ProductVersion>(other_version)
                .deletion_impact(option)
                .await,
            Err(Error::NotFound)
        ));

        let parents = [
            (ItemKind::Product, colours.product),
            (ItemKind::ProductVersion, colours.product_version),
        ];
        let expected = [
            touched(ItemKind::ProductVariant, ble, "FLOOR-BL", &parents, None),
            touched(ItemKind::ProductVariant, cafe, "FLOOR-CA", &parents, None),
        ];

        let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await.unwrap();

        assert_eq!(
            transaction
                .repository::<ProductVersionOption>()
                .child::<ProductVersion>(ProductVersionId(colours.product_version))
                .deletion_impact(option)
                .await
                .unwrap(),
            expected
        );
        transaction
            .repository::<ProductVersionOption>()
            .delete(option)
            .await
            .unwrap();

        let survivors = transaction
            .repository::<ProductVariant>()
            .find(ProductVariantFilter::default())
            .await
            .unwrap();

        assert_eq!(
            survivors.into_iter().map(|variant| variant.id.0).collect::<Vec<_>>(),
            [control.product_variant]
        );
        transaction.rollback().await.unwrap();

        assert_deletion_impact_contract::<ProductVersionOption>(&mut database, Some(unused.id), option, &expected)
            .await;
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
