//! Products and their PostgreSQL storage.

use std::{collections::HashSet, num::NonZeroUsize};

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{AssertSqlSafe, Postgres, postgres::PgArguments, query::QueryAs};

#[cfg(feature = "utoipa")]
use crate::models::referential_entry::schema::ReferentialEntryRef as ReferentialEntryRefSchema;
use crate::{
    Connection, DeletionImpact, Entity, Error, Executor, Handle, Identity, IsolationLevel, NewEntity,
    ReadOnlyRepository, Record, Repository, SqlCompat, Transaction, Validated,
    handle::AsRepository,
    impact::IMPACT_ITEMS_SQL,
    models::{
        Collections, ProductCategories, ProductVersionId, ReferentialEntry, ReferentialEntryId, ReferentialEntryRef,
    },
    types::{Abbreviation, Code, NonBlank, Positive},
};

/// The identifier of a product.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductId(pub i64);

/// A product, named by its category, its collection and an optional name of its own, such as « Lampe Ondra Mira ».
/// Unique among products: its category, its collection and its name, of which only one product per category and
/// collection may lack it.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Product {
    /// An entry of the product categories, such as Lampe.
    #[cfg_attr(feature = "utoipa", schema(value_type = ReferentialEntryId))]
    pub category_id: ReferentialEntryId<ProductCategories>,
    /// An entry of the collections, such as Ondra.
    #[cfg_attr(feature = "utoipa", schema(value_type = ReferentialEntryId))]
    pub collection_id: ReferentialEntryId<Collections>,
    /// What tells the product apart from the others of its category and collection, such as Mira.
    pub name: Option<NonBlank>,
    /// The code SKUs use for the name, unique among products; present exactly when the name is.
    pub code: Option<Code>,
    /// Its current version, one of its own; none until the product has a version.
    pub current_version_id: Option<ProductVersionId>,
    /// The number given to the product's latest version, none until it has one; a deleted version's number is never
    /// given again.
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<i32>, minimum = 1))]
    pub last_version_number: Option<Positive<i32>>,
}

/// A product to create.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct NewProduct {
    /// Its category, an entry of the product categories, which gain an entry given by a name they lack.
    #[cfg_attr(feature = "utoipa", schema(value_type = ReferentialEntryRefSchema))]
    pub category: ReferentialEntryRef<ProductCategories>,
    /// Its collection, an entry of the collections, which gain an entry given by a name they lack.
    #[cfg_attr(feature = "utoipa", schema(value_type = ReferentialEntryRefSchema))]
    pub collection: ReferentialEntryRef<Collections>,
    /// Its own name, which gets a code: its first three letters in capitals, numbered when another product has them.
    #[cfg_attr(feature = "serde", serde(default))]
    pub name: Option<NonBlank>,
}

/// The fields of a product to change; a field left out keeps its value, and `null` clears the name with its code.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductPatch {
    /// Its category, as [`NewProduct::category`] gives it.
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(
        feature = "utoipa",
        schema(nullable = false, value_type = Option<ReferentialEntryRefSchema>)
    )]
    pub category: Option<ReferentialEntryRef<ProductCategories>>,
    /// Its collection, as [`NewProduct::collection`] gives it.
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(
        feature = "utoipa",
        schema(nullable = false, value_type = Option<ReferentialEntryRefSchema>)
    )]
    pub collection: Option<ReferentialEntryRef<Collections>>,
    /// Its own name. A renamed product keeps its code; a product given its first name gets one.
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(feature = "utoipa", schema(nullable = true))]
    pub name: Option<Option<NonBlank>>,
    /// One of the product's versions, which becomes current.
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub current_version_id: Option<ProductVersionId>,
}

impl Identity for Product {
    type Id = ProductId;
}

impl Entity for Product {
    const TABLE: &'static str = "products";
    type Patch = ProductPatch;
    type Context = ();
    type New = NewProduct;

    fn validate(self, (): &()) -> Result<Validated<Self>, Error> {
        if self.name.is_some() != self.code.is_some() {
            return Err(Error::InvalidValue(
                "a product name and its SKU code must be present together".into(),
            ));
        }
        if self.last_version_number.is_none() && self.current_version_id.is_some() {
            return Err(Error::ForeignKeyViolation);
        }
        if self.last_version_number.is_some() && self.current_version_id.is_none() {
            return Err(Error::InvalidValue(
                "a versioned product must have a current version".into(),
            ));
        }

        Ok(Validated::new(self))
    }
}

impl Product {
    /// The query reading, ordered by category, collection then name, every product or only those of `ids` when set,
    /// and at most `size` of them from the `offset`-th when set.
    fn query(
        ids: Option<&[ProductId]>,
        offset: usize,
        size: Option<NonZeroUsize>,
    ) -> QueryAs<'_, Postgres, Record<Self>, PgArguments> {
        sqlx::query_as(
            "SELECT products.id, products.category_id, products.collection_id, products.name, products.code, \
             products.current_version_id, products.last_version_number \
             FROM products \
             JOIN referential_entries AS category ON category.id = products.category_id \
             JOIN referential_entries AS collection ON collection.id = products.collection_id \
             WHERE ($1::bigint[] IS NULL OR products.id = ANY($1)) \
             ORDER BY category.name, collection.name, products.name NULLS FIRST, products.id \
             LIMIT $2 OFFSET $3",
        )
        .bind(ids)
        .bind(size.map(|size| size.get().to_sql()))
        .bind(offset.to_sql())
    }
}

impl<C: Connection> Handle<'_, C, Product, AsRepository> {
    /// The code of a product newly named `name`: its abbreviation, numbered when another product has it. Fails with
    /// [`Error::InvalidValue`] when `name` has no letter to make a code from.
    async fn code_of(mut self, name: &NonBlank) -> Result<Code, Error> {
        let taken: HashSet<Code> = sqlx::query_scalar("SELECT code FROM products WHERE code IS NOT NULL")
            .fetch_all(self.executor())
            .await?
            .into_iter()
            .collect();

        Ok(Code::abbreviate(name, &taken, Abbreviation::Letters)?)
    }
}

impl<C: Connection> ReadOnlyRepository<Product> for C {
    type Filter = ();

    async fn find(&mut self, (): ()) -> Result<Vec<Record<Product>>, Error> {
        Ok(Product::query(None, 0, None).fetch_all(self.executor()).await?)
    }

    async fn fetch_by_id(&mut self, id: ProductId) -> Result<Record<Product>, Error> {
        Product::query(Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[ProductId]) -> Result<Vec<Record<Product>>, Error> {
        Ok(Product::query(Some(ids), 0, None).fetch_all(self.executor()).await?)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar("SELECT count(*) FROM products")
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<Product>>, Error> {
        Ok(Product::query(None, offset, Some(size))
            .fetch_all(self.executor())
            .await?)
    }
}

impl NewEntity<Product> for NewProduct {
    async fn insert_into<C: Repository<Product>>(&self, connection: &mut C) -> Result<Record<Product>, Error> {
        let mut transaction = connection.begin().await?;
        let category_id = transaction
            .repository::<ReferentialEntry>()
            .resolve(&self.category)
            .await?;
        let collection_id = transaction
            .repository::<ReferentialEntry>()
            .resolve(&self.collection)
            .await?;

        let code = match &self.name {
            Some(name) => Some(transaction.repository::<Product>().code_of(name).await?),
            None => None,
        };

        let product = Product {
            category_id,
            collection_id,
            name: self.name.clone(),
            code,
            current_version_id: None,
            last_version_number: None,
        };
        let record = Repository::<Product>::insert(&mut transaction, product.validate(&Default::default())?).await?;

        transaction.commit().await?;
        Ok(record)
    }
}

impl From<ProductPatch> for crate::FieldPatch<Product, ProductPatch> {
    fn from(input: ProductPatch) -> Self {
        Self::new(input, |row, patch| {
            Ok(Product {
                current_version_id: patch.current_version_id.or(row.current_version_id),
                ..row
            })
        })
    }
}

impl<C: Connection> Repository<Product> for C {
    async fn apply(transaction: &mut Transaction<'_>, mut row: Product, patch: ProductPatch) -> Result<Product, Error> {
        let category_id = match &patch.category {
            Some(category) => transaction.repository::<ReferentialEntry>().resolve(category).await?,
            None => row.category_id,
        };
        let collection_id = match &patch.collection {
            Some(collection) => transaction.repository::<ReferentialEntry>().resolve(collection).await?,
            None => row.collection_id,
        };

        let name = patch.name.clone().unwrap_or(row.name);
        let code = match (&name, row.code) {
            (None, _) => None,
            (Some(_), Some(code)) => Some(code),
            (Some(name), None) => Some(transaction.repository::<Product>().code_of(name).await?),
        };

        row.category_id = category_id;
        row.collection_id = collection_id;
        row.code = code;
        row.name = name;
        crate::FieldPatch::<Product, _>::from(patch).on(row)
    }

    async fn insert(&mut self, row: Validated<Product>) -> Result<Record<Product>, Error> {
        let mut transaction = self.begin().await?;
        let row = Repository::<Product>::validate_row(&mut transaction, row.into_inner(), None).await?;
        if row.current_version_id.is_some() || row.last_version_number.is_some() {
            return Err(Error::InvalidValue("a new product has no versions".into()));
        }
        let id = sqlx::query_scalar(
            "INSERT INTO products (category_id, collection_id, name, code) VALUES ($1, $2, $3, $4) RETURNING id",
        )
        .bind(row.category_id)
        .bind(row.collection_id)
        .bind(&row.name)
        .bind(&row.code)
        .fetch_one(transaction.executor())
        .await?;
        transaction.commit().await?;

        Ok(Record {
            id,
            data: row.into_inner(),
        })
    }

    async fn update(&mut self, id: ProductId, row: Validated<Product>) -> Result<Record<Product>, Error> {
        let mut transaction = self.begin().await?;
        let row = Repository::<Product>::validate_row(&mut transaction, row.into_inner(), None).await?;
        let stored = transaction.repository::<Product>().lock(id).await?;
        if stored.last_version_number != row.last_version_number {
            return Err(Error::InvalidValue(
                "the last version number in a product update cannot change".into(),
            ));
        }

        sqlx::query("SET CONSTRAINTS products_current_version_fkey IMMEDIATE")
            .execute(transaction.executor())
            .await?;
        sqlx::query(
            "UPDATE products SET category_id = $2, collection_id = $3, name = $4, code = $5, current_version_id = $6 \
                     WHERE id = $1",
        )
        .bind(id)
        .bind(row.category_id)
        .bind(row.collection_id)
        .bind(&row.name)
        .bind(&row.code)
        .bind(row.current_version_id)
        .execute(transaction.executor())
        .await?;
        sqlx::query("SET CONSTRAINTS products_current_version_fkey DEFERRED")
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(Record {
            id,
            data: row.into_inner(),
        })
    }

    /// Deletes the product with its versions and variants. Their files remain available.
    async fn delete(&mut self, id: ProductId) -> Result<(), Error> {
        let result = sqlx::query("DELETE FROM products WHERE id = $1")
            .bind(id)
            .execute(self.executor())
            .await?;
        if result.rows_affected() == 0 {
            return Err(Error::NotFound);
        }
        Ok(())
    }

    /// Its versions, which are part of it, each taking its variants.
    async fn deletion_impact(&mut self, id: ProductId) -> Result<Vec<DeletionImpact>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;

        transaction.repository::<Product>().ensure_exists(id).await?;

        let rows = sqlx::query_as(AssertSqlSafe(format!(
            "WITH {IMPACT_ITEMS_SQL} SELECT NULL::text AS taker_kind, NULL::bigint AS taker_id, items.*, 'deleted' AS effect, NULL AS field \
             FROM impact_items AS items \
             JOIN product_versions AS versions ON items.kind = 'product_version' AND items.id = versions.id \
             WHERE versions.product_id = $1 \
             UNION ALL SELECT 'product_version', versions.id, items.*, 'deleted', NULL FROM impact_items AS items \
             JOIN product_variants AS variants ON items.kind = 'product_variant' AND items.id = variants.id \
             JOIN product_versions AS versions ON versions.id = variants.product_version_id \
             WHERE versions.product_id = $1 \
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
        Database, Item, ItemKind,
        testing::{
            assert_deletion_impact_contract, assert_repository_contract, name, product, store_catalogue, touched,
        },
    };

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn whole_product_writes_keep_the_name_code_pair_and_current_version(pool: PgPool) {
        let mut database = Database::from(pool);
        let desk = database.repository::<Product>().insert(&product("Desk")).await.unwrap();
        let unnamed = Product {
            name: None,
            ..desk.data.clone()
        };
        let uncoded = Product {
            code: None,
            ..desk.data
        };
        for invalid in [unnamed, uncoded] {
            assert!(matches!(
                invalid.validate(&Default::default()),
                Err(Error::InvalidValue(_))
            ));
        }

        let workshop = crate::testing::store_environment(&mut database, "Workshop").await;
        database
            .repository::<crate::models::ProductVersion>()
            .insert(&(desk.id, crate::testing::first_version(workshop)))
            .await
            .unwrap();
        let existing = database.repository::<Product>().fetch_by_id(desk.id).await.unwrap();
        let mut replacement = existing.data.clone();
        replacement.current_version_id = None;
        assert!(matches!(
            replacement.clone().validate(&Default::default()),
            Err(Error::InvalidValue(_))
        ));
        replacement.last_version_number = None;
        let result = database
            .repository::<Product>()
            .update(desk.id, replacement.validate(&Default::default()).unwrap())
            .await;
        assert!(matches!(result, Err(Error::InvalidValue(_))));
        assert_eq!(
            database.repository::<Product>().fetch_by_id(desk.id).await.unwrap(),
            existing
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_repository_contract(pool: PgPool) {
        let mut database = Database::from(pool);
        let category_id = database
            .repository::<ReferentialEntry>()
            .resolve::<ProductCategories>(&ReferentialEntryRef::Name(name("Lamp")))
            .await
            .unwrap();

        let collection_id = database
            .repository::<ReferentialEntry>()
            .resolve::<Collections>(&ReferentialEntryRef::Name(name("Ondra")))
            .await
            .unwrap();

        assert_repository_contract::<Product, _, _>(
            &mut database,
            [("Desk", "DES"), ("Floor", "FLO"), ("Bed", "BED")].map(|(label, code)| {
                (
                    product(label),
                    Product {
                        category_id,
                        collection_id,
                        name: Some(name(label)),
                        code: Some(Code::new(code).unwrap()),
                        current_version_id: None,
                        last_version_number: None,
                    },
                )
            }),
            Clone::clone,
            || ProductPatch {
                name: Some(Some(name("Wall"))),
                ..Default::default()
            },
            |row| row.name = Some(name("Wall")),
            |row| &row.name,
        )
        .await;
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_failed_application_rolls_back_named_references_it_created(pool: PgPool) {
        let mut database = Database::from(pool);
        let product = database
            .repository::<Product>()
            .insert(&NewProduct {
                name: None,
                ..product("Desk")
            })
            .await
            .unwrap();
        let entries_before = database
            .repository::<ReferentialEntry>()
            .fetch_all()
            .await
            .unwrap()
            .len();

        let result = database
            .repository::<Product>()
            .patch(
                product.id,
                ProductPatch {
                    category: Some(ReferentialEntryRef::Name(name("Furniture"))),
                    name: Some(Some(name("123"))),
                    ..Default::default()
                },
            )
            .await;

        assert!(result.is_err());
        assert_eq!(
            database
                .repository::<ReferentialEntry>()
                .fetch_all()
                .await
                .unwrap()
                .len(),
            entries_before
        );
        assert_eq!(
            database.repository::<Product>().fetch_by_id(product.id).await.unwrap(),
            product
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn deleting_a_product_takes_its_versions_with_their_variants(pool: PgPool) {
        let mut database = Database::from(pool);
        let catalogue = store_catalogue(&mut database).await;
        let floor = database
            .repository::<Product>()
            .insert(&product("Floor"))
            .await
            .unwrap();
        let variant = touched(
            ItemKind::ProductVariant,
            catalogue.product_variant,
            "DESK-A",
            &[
                (ItemKind::Product, catalogue.product),
                (ItemKind::ProductVersion, catalogue.product_version),
            ],
            None,
        );

        assert_deletion_impact_contract::<Product>(
            &mut database,
            Some(floor.id),
            ProductId(catalogue.product),
            &[DeletionImpact {
                takes: vec![Item {
                    kind: variant.kind,
                    id: variant.id,
                    label: variant.label,
                    parents: variant.parents,
                }],
                ..touched(
                    ItemKind::ProductVersion,
                    catalogue.product_version,
                    "Lamp Ondra Desk v1",
                    &[(ItemKind::Product, catalogue.product)],
                    None,
                )
            }],
        )
        .await;
    }
}
