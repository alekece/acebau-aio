//! Products and their PostgreSQL storage.

use std::{collections::HashSet, num::NonZeroUsize};

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{Postgres, postgres::PgArguments, query::QueryAs};

use crate::{
    Connection, Entity, Error, Executor, Identity, ReadOnlyRepository, Record, Repository, SqlCompat,
    models::{Collections, ProductCategories, TermId, TermRef},
    types::{Code, NonBlank},
};

/// The identifier of a product.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductId(pub i64);

/// A product, named by its category, its collection and an optional name of its own, such as « Lampe Ondra Mira ».
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Product {
    /// A term of the product categories vocabulary, such as Lampe; deleting the term empties it.
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<TermId>))]
    pub category_id: Option<TermId<ProductCategories>>,
    /// A term of the collections vocabulary, such as Ondra; deleting the term empties it.
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<TermId>))]
    pub collection_id: Option<TermId<Collections>>,
    /// What tells the product apart from the others of its category and collection, such as Mira.
    pub name: Option<NonBlank>,
    /// The code SKUs use for the name, unique among products; present exactly when the name is.
    pub code: Option<Code>,
}

/// A product to create.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct NewProduct {
    /// Its category, a term of the product categories vocabulary, which gains a term given by a name it lacks.
    #[cfg_attr(feature = "utoipa", schema(value_type = crate::models::vocabulary::schema::TermRef))]
    pub category: TermRef<ProductCategories>,
    /// Its collection, a term of the collections vocabulary, which gains a term given by a name it lacks.
    #[cfg_attr(feature = "utoipa", schema(value_type = crate::models::vocabulary::schema::TermRef))]
    pub collection: TermRef<Collections>,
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
        schema(nullable = false, value_type = Option<crate::models::vocabulary::schema::TermRef>)
    )]
    pub category: Option<TermRef<ProductCategories>>,
    /// Its collection, as [`NewProduct::collection`] gives it.
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(
        feature = "utoipa",
        schema(nullable = false, value_type = Option<crate::models::vocabulary::schema::TermRef>)
    )]
    pub collection: Option<TermRef<Collections>>,
    /// Its own name. A renamed product keeps its code; a product given its first name gets one.
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(feature = "utoipa", schema(nullable = true))]
    pub name: Option<Option<NonBlank>>,
}

impl Identity for Product {
    type Id = ProductId;
}

impl Entity for Product {
    type New = NewProduct;
    type Patch = ProductPatch;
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
            "SELECT products.* FROM products \
             LEFT JOIN product_categories ON product_categories.id = products.category_id \
             LEFT JOIN collections ON collections.id = products.collection_id \
             WHERE ($1::bigint[] IS NULL OR products.id = ANY($1)) \
             ORDER BY product_categories.name, collections.name, products.name NULLS FIRST, products.id \
             LIMIT $2 OFFSET $3",
        )
        .bind(ids)
        .bind(size.map(|size| size.get().to_sql()))
        .bind(offset.to_sql())
    }

    /// The code of a product newly named `name`: its abbreviation, numbered when another product has it. Fails with
    /// [`crate::types::CodeError::Unabbreviable`] when `name` has no letter.
    async fn code(name: &NonBlank, database: &mut impl Connection) -> Result<Code, Error> {
        let taken: HashSet<Code> = sqlx::query_scalar("SELECT code FROM products WHERE code IS NOT NULL")
            .fetch_all(database.executor())
            .await?
            .into_iter()
            .collect();

        Ok(Code::abbreviate(name, &taken)?)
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

impl<C: Connection> Repository<Product> for C {
    /// Stores a new product, adding a category or a collection given by name to its vocabulary when it lacks it, and
    /// coding its name. Fails with [`Error::ForeignKeyViolation`] when its category is no product category or its
    /// collection no collection, and with [`Error::InvalidValue`] when its name has no letter to make a code from.
    async fn insert(&mut self, new: &NewProduct) -> Result<Record<Product>, Error> {
        let mut transaction = self.begin().await?;

        let category_id = new.category.id(&mut transaction).await?;
        let collection_id = new.collection.id(&mut transaction).await?;
        let code = match &new.name {
            Some(name) => Some(Product::code(name, &mut transaction).await?),
            None => None,
        };

        let product = Product {
            category_id: Some(category_id),
            collection_id: Some(collection_id),
            name: new.name.clone(),
            code,
        }
        .validate()?;

        let id = sqlx::query_scalar(
            "INSERT INTO products (category_id, collection_id, name, code) VALUES ($1, $2, $3, $4) RETURNING id",
        )
        .bind(product.category_id)
        .bind(product.collection_id)
        .bind(&product.name)
        .bind(&product.code)
        .fetch_one(transaction.executor())
        .await?;

        transaction.commit().await?;

        Ok(Record {
            id,
            data: product.into_inner(),
        })
    }

    /// Changes the product as [`Repository::update`] does, adding a category or a collection given by name to its
    /// vocabulary when it lacks it. Clearing the name clears its code. Fails as [`Repository::insert`] does too.
    async fn update(&mut self, id: ProductId, patch: ProductPatch) -> Result<Record<Product>, Error> {
        let query = "UPDATE products SET category_id = $2, collection_id = $3, name = $4, code = $5 WHERE id = $1";
        let mut transaction = self.begin().await?;

        let record: Record<Product> = sqlx::query_as("SELECT * FROM products WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(transaction.executor())
            .await?
            .ok_or(Error::NotFound)?;

        let stored = record.data;

        let category_id = match patch.category {
            Some(category) => Some(category.id(&mut transaction).await?),
            None => stored.category_id,
        };
        let collection_id = match patch.collection {
            Some(collection) => Some(collection.id(&mut transaction).await?),
            None => stored.collection_id,
        };
        let name = patch.name.unwrap_or(stored.name);
        let code = match (&name, stored.code) {
            (None, _) => None,
            (Some(_), Some(code)) => Some(code),
            (Some(name), None) => Some(Product::code(name, &mut transaction).await?),
        };

        let product = Product {
            category_id,
            collection_id,
            name,
            code,
        }
        .validate()?;

        sqlx::query(query)
            .bind(id)
            .bind(product.category_id)
            .bind(product.collection_id)
            .bind(&product.name)
            .bind(&product.code)
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(Record {
            id,
            data: product.into_inner(),
        })
    }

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
}
