//! The versions of products and their PostgreSQL storage.

use std::{num::NonZeroUsize, str::FromStr};

use acebau_unit::{Decimal, Price};
use derive_more::{Deref, Display};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{Postgres, postgres::PgArguments, query::QueryAs};
use thiserror::Error;

use crate::{
    Connection, Entity, Error, Executor, Handle, Identity, ReadOnlyRepository, Record, Repository, SqlCompat,
    handle::AsRepository,
    models::{Product, ProductId, ProductVersionOption},
    types::{NonBlank, NonNegative, Positive},
};

/// Why a product version breaks a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ProductVersionError {
    /// A product's first version comes without a price to start from.
    #[error("a product's first version needs a price")]
    MissingPrice,
    /// A reseller divider is not an exact decimal number of at least 1.
    #[error("a reseller divider is an exact decimal number of at least 1")]
    InvalidResellerDivider,
    /// The version on sale cannot be deleted while it is the product's current version.
    #[error("the version on sale stays until another version of its product is chosen")]
    OnSale,
}

/// The identifier of a product version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductVersionId(pub i64);

/// What divides a price excluding VAT to give the price a reseller pays, at least 1: 2.2 by default. Read from and
/// written as the exact decimal it holds, such as `2.2`.
#[derive(Debug, Deref, Display, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent, no_pg_array)]
#[cfg_attr(
    feature = "serde",
    derive(serde_with::DeserializeFromStr, serde_with::SerializeDisplay)
)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(value_type = acebau_unit::Fraction))]
pub struct ResellerDivider(Decimal);

/// A version of a product, with the price it sells at. The one on sale is the product's current version.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductVersion {
    /// The product it is a version of; it never changes.
    pub product_id: ProductId,
    /// Its number among the product's versions, from 1; it never changes.
    pub number: Positive<i32>,
    /// Its price excluding VAT.
    pub price: NonNegative<Price>,
    pub reseller_divider: ResellerDivider,
    pub description: Option<NonBlank>,
}

/// A version to add to a product, which becomes its current version, the one on sale. A field left out takes the value
/// of the version on sale until then, or for the product's first version, no description and a reseller divider of 2.2.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct NewProductVersion {
    /// Its price excluding VAT, required for the product's first version.
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub price: Option<NonNegative<Price>>,
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub reseller_divider: Option<ResellerDivider>,
    /// Its description; `null` gives it none.
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(feature = "utoipa", schema(nullable = true))]
    pub description: Option<Option<NonBlank>>,
    /// Whether it starts with copies of the options of the version on sale, with their values; `false` by default.
    #[cfg_attr(feature = "serde", serde(default))]
    pub copy_options: bool,
}

/// The fields of a product version to change; a field left out keeps its value, and `null` clears the description.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductVersionPatch {
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub price: Option<NonNegative<Price>>,
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub reseller_divider: Option<ResellerDivider>,
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(feature = "utoipa", schema(nullable = true))]
    pub description: Option<Option<NonBlank>>,
}

/// Which product versions to find: every one, or only those of a product.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ProductVersionFilter {
    /// Only the versions of the product with this identifier.
    pub product: Option<ProductId>,
}

impl ProductVersionFilter {
    /// The versions of the product `product_id`.
    pub fn from_product(product_id: ProductId) -> Self {
        Self::default().with_product(product_id)
    }

    /// This filter narrowed to the versions of the product `product_id`.
    pub const fn with_product(mut self, product_id: ProductId) -> Self {
        self.product = Some(product_id);
        self
    }
}

impl ResellerDivider {
    /// 2.2.
    pub const DEFAULT: Self = Self(Decimal::from_parts(22, 0, 0, false, 1));

    pub fn new(divider: Decimal) -> Result<Self, ProductVersionError> {
        if divider < Decimal::ONE {
            return Err(ProductVersionError::InvalidResellerDivider);
        }

        Ok(Self(divider))
    }
}

impl FromStr for ResellerDivider {
    type Err = ProductVersionError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let divider = Decimal::from_str_exact(text.trim()).map_err(|_| ProductVersionError::InvalidResellerDivider)?;

        Self::new(divider)
    }
}

impl Identity for ProductVersion {
    type Id = ProductVersionId;
}

impl Entity for ProductVersion {
    type New = (ProductId, NewProductVersion);
    type Patch = ProductVersionPatch;
}

impl ProductVersion {
    /// The versions among `ids`, or every version without them, that `filter` keeps, ordered by product then number,
    /// from `offset`, at most `limit`.
    fn query<'q>(
        filter: ProductVersionFilter,
        ids: Option<&'q [ProductVersionId]>,
        offset: usize,
        limit: Option<NonZeroUsize>,
    ) -> QueryAs<'q, Postgres, Record<Self>, PgArguments> {
        sqlx::query_as(
            "SELECT * FROM product_versions \
             WHERE ($1::bigint IS NULL OR product_id = $1) AND ($2::bigint[] IS NULL OR id = ANY($2)) \
             ORDER BY product_id, number LIMIT $3 OFFSET $4",
        )
        .bind(filter.product)
        .bind(ids)
        .bind(limit.map(|limit| limit.get().to_sql()))
        .bind(offset.to_sql())
    }
}

impl<C: Connection> Handle<'_, C, ProductVersion, AsRepository> {
    /// The version `id` of the product `product_id`. Fails with [`Error::NotFound`] when the product has no such
    /// version.
    pub async fn fetch_of(
        mut self,
        product_id: ProductId,
        id: ProductVersionId,
    ) -> Result<Record<ProductVersion>, Error> {
        ProductVersion::query(ProductVersionFilter::from_product(product_id), Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    /// The version on sale of the product `product_id`; none when it has no version.
    async fn current_of(mut self, product_id: ProductId) -> Result<Option<Record<ProductVersion>>, Error> {
        let version = sqlx::query_as(
            "SELECT product_versions.* FROM product_versions \
             JOIN products ON products.current_version_id = product_versions.id WHERE products.id = $1",
        )
        .bind(product_id)
        .fetch_optional(self.executor())
        .await?;

        Ok(version)
    }

    /// The number of the next version of the product `product_id`: 1, then one more than its highest.
    async fn next_number_of(mut self, product_id: ProductId) -> Result<Positive<i32>, Error> {
        let number: i32 =
            sqlx::query_scalar("SELECT coalesce(max(number), 0) + 1 FROM product_versions WHERE product_id = $1")
                .bind(product_id)
                .fetch_one(self.executor())
                .await?;

        Ok(Positive::new(number)?)
    }
}

impl<C: Connection> ReadOnlyRepository<ProductVersion> for C {
    type Filter = ProductVersionFilter;

    async fn find(&mut self, filter: ProductVersionFilter) -> Result<Vec<Record<ProductVersion>>, Error> {
        Ok(ProductVersion::query(filter, None, 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn fetch_by_id(&mut self, id: ProductVersionId) -> Result<Record<ProductVersion>, Error> {
        ProductVersion::query(ProductVersionFilter::default(), Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[ProductVersionId]) -> Result<Vec<Record<ProductVersion>>, Error> {
        Ok(
            ProductVersion::query(ProductVersionFilter::default(), Some(ids), 0, None)
                .fetch_all(self.executor())
                .await?,
        )
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar("SELECT count(*) FROM product_versions")
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<ProductVersion>>, Error> {
        Ok(
            ProductVersion::query(ProductVersionFilter::default(), None, offset, Some(size))
                .fetch_all(self.executor())
                .await?,
        )
    }
}

impl<C: Connection> Repository<ProductVersion> for C {
    /// Adds a version to the product, numbered after its highest one and starting from the one on sale, and makes it
    /// the product's current version.
    /// Fails with [`Error::NotFound`] when the product does not exist, and with [`Error::InvalidValue`] when its
    /// first version comes without a price.
    async fn insert(
        &mut self,
        (product_id, new): &(ProductId, NewProductVersion),
    ) -> Result<Record<ProductVersion>, Error> {
        let mut transaction = self.begin().await?;

        transaction.repository::<Product>().lock(*product_id).await?;

        let source = transaction
            .repository::<ProductVersion>()
            .current_of(*product_id)
            .await?;
        let number = transaction
            .repository::<ProductVersion>()
            .next_number_of(*product_id)
            .await?;

        let version = ProductVersion {
            product_id: *product_id,
            number,
            price: new
                .price
                .or(source.as_ref().map(|version| version.price))
                .ok_or(ProductVersionError::MissingPrice)?,
            reseller_divider: new
                .reseller_divider
                .or(source.as_ref().map(|version| version.reseller_divider))
                .unwrap_or(ResellerDivider::DEFAULT),
            description: new
                .description
                .clone()
                .unwrap_or_else(|| source.as_ref().and_then(|version| version.description.clone())),
        };

        let id = sqlx::query_scalar(
            "INSERT INTO product_versions (product_id, number, price, reseller_divider, description) \
             VALUES ($1, $2, $3, $4, $5) RETURNING id",
        )
        .bind(version.product_id)
        .bind(version.number)
        .bind(version.price)
        .bind(version.reseller_divider)
        .bind(&version.description)
        .fetch_one(transaction.executor())
        .await?;

        if let Some(source) = source.filter(|_| new.copy_options) {
            transaction
                .repository::<ProductVersionOption>()
                .copy_all(source.id, id)
                .await?;
        }

        sqlx::query("UPDATE products SET current_version_id = $2 WHERE id = $1")
            .bind(product_id)
            .bind(id)
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(Record { id, data: version })
    }

    /// Changes the version as [`Repository::update`] does.
    async fn update(
        &mut self,
        id: ProductVersionId,
        patch: ProductVersionPatch,
    ) -> Result<Record<ProductVersion>, Error> {
        let mut transaction = self.begin().await?;

        let stored: ProductVersion = sqlx::query_as("SELECT * FROM product_versions WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(transaction.executor())
            .await?
            .ok_or(Error::NotFound)?;

        let version = ProductVersion {
            price: patch.price.unwrap_or(stored.price),
            reseller_divider: patch.reseller_divider.unwrap_or(stored.reseller_divider),
            description: patch.description.unwrap_or(stored.description),
            ..stored
        };

        sqlx::query("UPDATE product_versions SET price = $2, reseller_divider = $3, description = $4 WHERE id = $1")
            .bind(id)
            .bind(version.price)
            .bind(version.reseller_divider)
            .bind(&version.description)
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(Record { id, data: version })
    }

    /// Deletes a version that is not on sale for good. Fails with [`Error::NotFound`] when it does not exist, and
    /// with [`Error::InvalidValue`] when it is its product's current version.
    async fn delete(&mut self, id: ProductVersionId) -> Result<(), Error> {
        let mut transaction = self.begin().await?;

        let is_current: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT FROM products WHERE current_version_id = $1) \
             FROM product_versions WHERE id = $1 FOR UPDATE",
        )
        .bind(id)
        .fetch_optional(transaction.executor())
        .await?
        .ok_or(Error::NotFound)?;

        if is_current {
            return Err(ProductVersionError::OnSale.into());
        }

        sqlx::query("DELETE FROM product_versions WHERE id = $1")
            .bind(id)
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal::dec;
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database,
        testing::{assert_repository_contract, name, product},
    };

    #[test]
    fn reseller_dividers_are_exact_decimals_of_at_least_1() {
        assert_eq!(*ResellerDivider::DEFAULT, dec!(2.2));
        assert_eq!(*"1".parse::<ResellerDivider>().unwrap(), dec!(1));

        for invalid in ["0.99", "-2", "deux", ""] {
            assert_eq!(
                invalid.parse::<ResellerDivider>(),
                Err(ProductVersionError::InvalidResellerDivider),
                "{invalid}"
            );
        }
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_repository_contract(pool: PgPool) {
        let mut database = Database::from(pool);
        let desk = database.repository::<Product>().insert(&product("Desk")).await.unwrap();
        let versions = [(1, 50), (2, 60), (3, 70)].map(|(number, price)| {
            let price = NonNegative::new(Price::new(price)).unwrap();

            (
                (
                    desk.id,
                    NewProductVersion {
                        price: Some(price),
                        ..Default::default()
                    },
                ),
                ProductVersion {
                    product_id: desk.id,
                    number: Positive::new(number).unwrap(),
                    price,
                    reseller_divider: ResellerDivider::DEFAULT,
                    description: None,
                },
            )
        });

        assert_repository_contract::<ProductVersion, _, _>(
            &mut database,
            versions,
            Clone::clone,
            || ProductVersionPatch {
                description: Some(Some(name("Wide"))),
                ..Default::default()
            },
            |row| row.description = Some(name("Wide")),
            |row| &row.number,
        )
        .await;
    }
}
