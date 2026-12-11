//! The versions of products and their PostgreSQL storage.

use std::{num::NonZeroUsize, str::FromStr};

use acebau_unit::{Decimal, Price};
use derive_more::Display;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    Connection, Entity, Error, Executor, Identity, ReadOnlyRepository, Record, Repository, SqlCompat,
    models::ProductId,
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
    /// The version on sale would stop being so without another version chosen in its place.
    #[error("the version on sale stays so until another version of its product is chosen")]
    StaysOnSale,
}

/// The identifier of a product version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductVersionId(pub i64);

/// What divides a price excluding VAT to give the price a reseller pays, at least 1: 2.2 by default. Read from and
/// written as the exact decimal it holds, such as `2.2`.
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent, no_pg_array)]
#[cfg_attr(
    feature = "serde",
    derive(serde_with::DeserializeFromStr, serde_with::SerializeDisplay)
)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(value_type = acebau_unit::Fraction))]
pub struct ResellerDivider(Decimal);

/// A version of a product, with the price it sells at.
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
    /// Whether it is the version of its product on sale, which exactly one version of a product is.
    pub on_sale: bool,
}

/// A version to add to a product, which becomes the one on sale. A field left out takes the value of the product's
/// latest version, or for its first version, no description and a reseller divider of 2.2.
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
    /// `true` chooses the version as the one on sale in place of the product's other versions; the version on sale
    /// stays so until another version is chosen.
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub on_sale: Option<bool>,
}

/// Which product versions to find: every one, or only those of a product.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ProductVersionFilter {
    pub product_id: Option<ProductId>,
}

impl ResellerDivider {
    pub const DEFAULT: Self = Self(Decimal::from_parts(22, 0, 0, false, 1));

    pub fn new(divider: Decimal) -> Result<Self, ProductVersionError> {
        if divider < Decimal::ONE {
            return Err(ProductVersionError::InvalidResellerDivider);
        }

        Ok(Self(divider))
    }

    pub fn get(self) -> Decimal {
        self.0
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

impl<C: Connection> ReadOnlyRepository<ProductVersion> for C {
    type Filter = ProductVersionFilter;

    /// The versions `filter` keeps, by product then number.
    async fn find(&mut self, filter: ProductVersionFilter) -> Result<Vec<Record<ProductVersion>>, Error> {
        let records = sqlx::query_as(
            "SELECT * FROM product_versions WHERE $1::bigint IS NULL OR product_id = $1 ORDER BY product_id, number",
        )
        .bind(filter.product_id)
        .fetch_all(self.executor())
        .await?;

        Ok(records)
    }

    async fn fetch_by_id(&mut self, id: ProductVersionId) -> Result<Record<ProductVersion>, Error> {
        sqlx::query_as("SELECT * FROM product_versions WHERE id = $1")
            .bind(id)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[ProductVersionId]) -> Result<Vec<Record<ProductVersion>>, Error> {
        let records = sqlx::query_as("SELECT * FROM product_versions WHERE id = ANY($1) ORDER BY product_id, number")
            .bind(ids)
            .fetch_all(self.executor())
            .await?;

        Ok(records)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar("SELECT count(*) FROM product_versions")
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<ProductVersion>>, Error> {
        let records = sqlx::query_as("SELECT * FROM product_versions ORDER BY product_id, number LIMIT $1 OFFSET $2")
            .bind(size.get().to_sql())
            .bind(offset.to_sql())
            .fetch_all(self.executor())
            .await?;

        Ok(records)
    }
}

impl<C: Connection> Repository<ProductVersion> for C {
    /// Adds a version to the product, numbered after its latest one, and puts it on sale in place of the others.
    /// Fails with [`Error::NotFound`] when the product does not exist, and with [`Error::InvalidValue`] when its
    /// first version comes without a price.
    async fn insert(
        &mut self,
        (product_id, new): &(ProductId, NewProductVersion),
    ) -> Result<Record<ProductVersion>, Error> {
        let mut transaction = self.begin().await?;

        sqlx::query("SELECT id FROM products WHERE id = $1 FOR UPDATE")
            .bind(product_id)
            .fetch_optional(transaction.executor())
            .await?
            .ok_or(Error::NotFound)?;

        let latest: Option<ProductVersion> =
            sqlx::query_as("SELECT * FROM product_versions WHERE product_id = $1 ORDER BY number DESC LIMIT 1")
                .bind(product_id)
                .fetch_optional(transaction.executor())
                .await?;

        let number = latest.as_ref().map_or(1, |version| *version.number + 1);
        let version = ProductVersion {
            product_id: *product_id,
            number: Positive::new(number)?,
            price: new
                .price
                .or(latest.as_ref().map(|version| version.price))
                .ok_or(ProductVersionError::MissingPrice)?,
            reseller_divider: new
                .reseller_divider
                .or(latest.as_ref().map(|version| version.reseller_divider))
                .unwrap_or(ResellerDivider::DEFAULT),
            description: new
                .description
                .clone()
                .unwrap_or_else(|| latest.and_then(|version| version.description)),
            on_sale: true,
        };

        sqlx::query("UPDATE product_versions SET on_sale = false WHERE product_id = $1 AND on_sale")
            .bind(product_id)
            .execute(transaction.executor())
            .await?;

        let id = sqlx::query_scalar(
            "INSERT INTO product_versions (product_id, number, price, reseller_divider, description, on_sale) \
             VALUES ($1, $2, $3, $4, $5, $6) RETURNING id",
        )
        .bind(version.product_id)
        .bind(version.number)
        .bind(version.price)
        .bind(version.reseller_divider)
        .bind(&version.description)
        .bind(version.on_sale)
        .fetch_one(transaction.executor())
        .await?;

        transaction.commit().await?;

        Ok(Record { id, data: version })
    }

    /// Changes the version as [`Repository::update`] does; choosing it as the one on sale takes the others off sale.
    /// Fails with [`Error::InvalidValue`] when it would take the version on sale off sale.
    async fn update(
        &mut self,
        id: ProductVersionId,
        patch: ProductVersionPatch,
    ) -> Result<Record<ProductVersion>, Error> {
        let query = "UPDATE product_versions SET price = $2, reseller_divider = $3, description = $4, on_sale = $5 \
                     WHERE id = $1";
        let mut transaction = self.begin().await?;

        let record: Record<ProductVersion> = sqlx::query_as("SELECT * FROM product_versions WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(transaction.executor())
            .await?
            .ok_or(Error::NotFound)?;

        let stored = record.data;
        let was_on_sale = stored.on_sale;
        let version = ProductVersion {
            price: patch.price.unwrap_or(stored.price),
            reseller_divider: patch.reseller_divider.unwrap_or(stored.reseller_divider),
            description: patch.description.unwrap_or(stored.description),
            on_sale: patch.on_sale.unwrap_or(stored.on_sale),
            ..stored
        };

        if was_on_sale && !version.on_sale {
            return Err(ProductVersionError::StaysOnSale.into());
        }

        if version.on_sale && !was_on_sale {
            sqlx::query("UPDATE product_versions SET on_sale = false WHERE product_id = $1 AND on_sale")
                .bind(version.product_id)
                .execute(transaction.executor())
                .await?;
        }

        sqlx::query(query)
            .bind(id)
            .bind(version.price)
            .bind(version.reseller_divider)
            .bind(&version.description)
            .bind(version.on_sale)
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(Record { id, data: version })
    }

    /// Deletes a version that is not on sale for good. Fails with [`Error::NotFound`] when it does not exist, and
    /// with [`Error::InvalidValue`] when it is on sale.
    async fn delete(&mut self, id: ProductVersionId) -> Result<(), Error> {
        let mut transaction = self.begin().await?;

        let on_sale: bool = sqlx::query_scalar("SELECT on_sale FROM product_versions WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(transaction.executor())
            .await?
            .ok_or(Error::NotFound)?;

        if on_sale {
            return Err(ProductVersionError::StaysOnSale.into());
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

    use super::*;

    #[test]
    fn reseller_dividers_are_exact_decimals_of_at_least_1() {
        assert_eq!(ResellerDivider::DEFAULT.get(), dec!(2.2));
        assert_eq!("1".parse::<ResellerDivider>().unwrap().get(), dec!(1));

        for invalid in ["0.99", "-2", "deux", ""] {
            assert_eq!(
                invalid.parse::<ResellerDivider>(),
                Err(ProductVersionError::InvalidResellerDivider),
                "{invalid}"
            );
        }
    }
}
