//! The versions of products and their PostgreSQL storage.

use std::{num::NonZeroUsize, str::FromStr};

use acebau_unit::{Decimal, Exact, Price, Time};
use derive_more::{Deref, Display};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{
    AssertSqlSafe, FromRow, Postgres, Row,
    postgres::{PgArguments, PgRow},
    query::QueryAs,
};
use thiserror::Error;

use crate::{
    Apply, Connection, DeletionImpact, Entity, Error, Executor, Expandable, Expanded, Handle, Identity, IsolationLevel,
    NewEntity, ReadOnlyRepository, Record, ReplacementError, Repository, SqlCompat, Transaction, Validated,
    handle::AsRepository,
    impact::{IMPACT_ITEMS_SQL, ItemRow},
    models::{
        Environment, EnvironmentId, File, FileId, Product, ProductId, ProductVariant, ProductVersionFile,
        ProductVersionOption,
    },
    replacement::Replacement,
    types::{NonBlank, NonNegative, Positive},
};

/// Why a product version breaks a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ProductVersionError {
    /// A product's first version comes without a price to start from.
    #[error("a product's first version needs a price")]
    MissingPrice,
    /// A product's first version comes without a labour time to start from.
    #[error("a product's first version needs a labour time")]
    MissingLabourTime,
    /// A product's first version comes without an environment while there is not exactly one to take.
    #[error("a product's first version needs an environment when there is not exactly one")]
    MissingEnvironment,
    /// A reseller divider is not an exact decimal number of at least 1.
    #[error("a reseller divider is an exact decimal number of at least 1")]
    InvalidResellerDivider,
    /// A version's assembled 3D model is not a 3MF, STEP or STL file.
    #[error("an assembled 3D model is a 3MF, STEP or STL file")]
    InvalidModel,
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
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(value_type = acebau_unit::Scalar))]
pub struct ResellerDivider(Decimal);

/// A version of a product, with the price it sells at.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductVersion {
    /// The product it is a version of; it never changes.
    pub product_id: ProductId,
    /// Its number among the product's versions: 1 for the first, then one more than the last number the product
    /// gave; it never changes and is never given again once the version is deleted.
    pub number: Positive<i32>,
    /// Its price excluding VAT.
    pub price: NonNegative<Price>,
    pub reseller_divider: ResellerDivider,
    /// The working time its variants take to make, printing and packing included.
    pub labour_time: NonNegative<Time>,
    /// The environment its variants are made in, whose available machines print their pieces and whose labour rate
    /// pays their labour time.
    pub environment_id: EnvironmentId,
    pub description: Option<NonBlank>,
    /// Its assembled 3D model, a 3MF, STEP or STL file, when it has one.
    pub model_file_id: Option<FileId>,
}

/// A version to add to a product, which becomes its current version. A field left out takes the value of the current
/// version until then, or for the product's first version, no description, a reseller divider of 2.2 and, when there
/// is exactly one environment, that one.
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
    /// Its labour time, required for the product's first version.
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub labour_time: Option<NonNegative<Time>>,
    /// The environment its variants are made in, required for the product's first version unless there is exactly one.
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub environment_id: Option<EnvironmentId>,
    /// Its description; `null` gives it none.
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(feature = "utoipa", schema(nullable = true))]
    pub description: Option<Option<NonBlank>>,
    /// Whether it starts with the files and the assembled 3D model of the current version, as copies sharing their
    /// content that either version can replace without changing the other; `false` by default.
    #[cfg_attr(feature = "serde", serde(default))]
    pub copy_files: bool,
    /// Whether it starts with copies of the options of the current version, with their values; `false` by default.
    #[cfg_attr(feature = "serde", serde(default))]
    pub copy_options: bool,
    /// Whether it starts with copies of the variants of the current version, keeping their SKUs, along with copies of
    /// its options whose values they take; `false` by default.
    #[cfg_attr(feature = "serde", serde(default))]
    pub copy_variants: bool,
}

/// The fields of a product version to change; a field left out keeps its value, and `null` clears the description or
/// removes the 3D model.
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
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub labour_time: Option<NonNegative<Time>>,
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub environment_id: Option<EnvironmentId>,
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(feature = "utoipa", schema(nullable = true))]
    pub description: Option<Option<NonBlank>>,
    /// Its assembled 3D model, a 3MF, STEP or STL file.
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(feature = "utoipa", schema(nullable = true))]
    pub model_file_id: Option<Option<FileId>>,
}

/// What a version's figures need beside it: the environment its variants are made in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductVersionMetadata {
    pub environment: Environment,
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
    type Context = bool;
    type New = (ProductId, NewProductVersion);
    type Effect = Vec<String>;
    fn validate(self, invalid_model: &Self::Context) -> Result<Validated<Self>, Error> {
        if *invalid_model {
            return Err(ProductVersionError::InvalidModel.into());
        }
        Ok(Validated::new(self))
    }
}

impl Expandable for ProductVersion {
    type Metadata = ProductVersionMetadata;
}

impl ProductVersion {
    /// What a reseller pays for a sale at `price` with this version's divider.
    #[expect(clippy::expect_used, reason = "a reseller divider is at least one")]
    pub fn reseller_price(&self, price: Price) -> Exact<Price> {
        Exact::from(price)
            .checked_divided_by(*self.reseller_divider)
            .expect("a reseller divider is at least one")
    }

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

impl Expanded<ProductVersion> {
    /// What its variants' labour costs: its labour time at its environment's labour rate.
    pub fn labour_cost(&self) -> Exact<Price> {
        Exact::from(*self.metadata.environment.labour_rate).times(Exact::from(*self.entity.labour_time))
    }

    /// The versions among `ids`, or every version without them, that `filter` keeps, ordered by product then number,
    /// from `offset`, at most `limit`, expanded.
    fn query<'q>(
        filter: ProductVersionFilter,
        ids: Option<&'q [ProductVersionId]>,
        offset: usize,
        limit: Option<NonZeroUsize>,
    ) -> QueryAs<'q, Postgres, Record<Self>, PgArguments> {
        sqlx::query_as(
            "SELECT product_versions.*, environments.name AS environment_name, environments.electricity_price, \
             environments.usage, environments.fixed_costs, environments.labour_rate \
             FROM product_versions JOIN environments ON environments.id = product_versions.environment_id \
             WHERE ($1::bigint IS NULL OR product_versions.product_id = $1) \
             AND ($2::bigint[] IS NULL OR product_versions.id = ANY($2)) \
             ORDER BY product_versions.product_id, product_versions.number LIMIT $3 OFFSET $4",
        )
        .bind(filter.product)
        .bind(ids)
        .bind(limit.map(|limit| limit.get().to_sql()))
        .bind(offset.to_sql())
    }
}

impl FromRow<'_, PgRow> for ProductVersionMetadata {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            environment: Environment {
                name: row.try_get("environment_name")?,
                electricity_price: row.try_get("electricity_price")?,
                usage: row.try_get("usage")?,
                fixed_costs: row.try_get("fixed_costs")?,
                labour_rate: row.try_get("labour_rate")?,
            },
        })
    }
}

impl<C: Connection> Handle<'_, C, ProductVersion, AsRepository> {
    /// Locks the version `product_version_id` of the product `product_id`, or of any product without it, until the
    /// transaction ends, so its options and variants change one at a time. Fails with [`Error::NotFound`] when there is no such
    /// version.
    pub(super) async fn lock_in(
        mut self,
        product_id: Option<ProductId>,
        product_version_id: ProductVersionId,
    ) -> Result<(), Error> {
        let _locked: ProductVersionId = sqlx::query_scalar(
            "SELECT id FROM product_versions WHERE id = $1 AND ($2::bigint IS NULL OR product_id = $2) FOR UPDATE",
        )
        .bind(product_version_id)
        .bind(product_id)
        .fetch_optional(self.executor())
        .await?
        .ok_or(Error::NotFound)?;

        Ok(())
    }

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

    /// The current version of the product `product_id`, locked until the transaction ends so its variants stay as
    /// they are; none when it has no version.
    async fn current_of(mut self, product_id: ProductId) -> Result<Option<Record<ProductVersion>>, Error> {
        let version = sqlx::query_as(
            "SELECT product_versions.* FROM product_versions \
             JOIN products ON products.current_version_id = product_versions.id WHERE products.id = $1 \
             FOR UPDATE OF product_versions",
        )
        .bind(product_id)
        .fetch_optional(self.executor())
        .await?;

        Ok(version)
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

impl<C: Connection> ReadOnlyRepository<Expanded<ProductVersion>> for C {
    type Filter = ProductVersionFilter;

    async fn find(&mut self, filter: ProductVersionFilter) -> Result<Vec<Record<Expanded<ProductVersion>>>, Error> {
        Ok(Expanded::<ProductVersion>::query(filter, None, 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn fetch_by_id(&mut self, id: ProductVersionId) -> Result<Record<Expanded<ProductVersion>>, Error> {
        Expanded::<ProductVersion>::query(ProductVersionFilter::default(), Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[ProductVersionId]) -> Result<Vec<Record<Expanded<ProductVersion>>>, Error> {
        Ok(
            Expanded::<ProductVersion>::query(ProductVersionFilter::default(), Some(ids), 0, None)
                .fetch_all(self.executor())
                .await?,
        )
    }

    async fn count(&mut self) -> Result<usize, Error> {
        self.repository::<ProductVersion>().count().await
    }

    async fn fetch_scan(
        &mut self,
        offset: usize,
        size: NonZeroUsize,
    ) -> Result<Vec<Record<Expanded<ProductVersion>>>, Error> {
        Ok(
            Expanded::<ProductVersion>::query(ProductVersionFilter::default(), None, offset, Some(size))
                .fetch_all(self.executor())
                .await?,
        )
    }
}

impl NewEntity<ProductVersion> for (ProductId, NewProductVersion) {
    async fn insert_into<C: Repository<ProductVersion>>(
        &self,
        connection: &mut C,
    ) -> Result<Record<ProductVersion>, Error> {
        let (product_id, new) = self;
        let mut transaction = connection.begin().await?;
        let product = transaction.repository::<Product>().lock(*product_id).await?;
        let number = Positive::new(product.last_version_number.map_or(0, |number| *number) + 1)?;

        let source = transaction
            .repository::<ProductVersion>()
            .current_of(*product_id)
            .await?;

        let copied = source.as_ref().filter(|_| new.copy_files);

        let model_file_id = match copied.and_then(|source| source.model_file_id) {
            Some(source_model_file_id) => Some(transaction.repository::<File>().copy(source_model_file_id).await?.id),
            None => None,
        };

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
            labour_time: new
                .labour_time
                .or(source.as_ref().map(|version| version.labour_time))
                .ok_or(ProductVersionError::MissingLabourTime)?,
            environment_id: match (new.environment_id, &source) {
                (Some(environment_id), _) => environment_id,
                (None, Some(source)) => source.environment_id,
                (None, None) => match transaction.repository::<Environment>().find(()).await?.as_slice() {
                    [only] => only.id,
                    _ => return Err(ProductVersionError::MissingEnvironment.into()),
                },
            },
            description: new
                .description
                .clone()
                .unwrap_or_else(|| source.as_ref().and_then(|version| version.description.clone())),
            model_file_id,
        };

        let row = version;
        let source = source.map(|r| r.id);
        let row = Repository::<ProductVersion>::validate_row(&mut transaction, row, None).await?;
        let record = Repository::<ProductVersion>::insert(&mut transaction, row).await?;
        if let Some(source_id) = source.filter(|_| new.copy_files) {
            transaction
                .repository::<ProductVersionFile>()
                .copy_all(source_id, record.id)
                .await?;
        }

        if let Some(source_id) = source.filter(|_| new.copy_options || new.copy_variants) {
            let option_copies = transaction
                .repository::<ProductVersionOption>()
                .copy_all(source_id, record.id)
                .await?;

            if new.copy_variants {
                transaction
                    .repository::<ProductVariant>()
                    .copy_all(source_id, record.id, &option_copies)
                    .await?;
            }
        }

        transaction.commit().await?;
        Ok(record)
    }
}

impl Apply for ProductVersion {
    type Patch = ProductVersionPatch;

    async fn apply(self, patch: Self::Patch, _: &mut Transaction<'_>) -> Result<Self, Error> {
        let model_file_id = patch.model_file_id.unwrap_or(self.model_file_id);

        Ok(ProductVersion {
            price: patch.price.unwrap_or(self.price),
            reseller_divider: patch.reseller_divider.unwrap_or(self.reseller_divider),
            labour_time: patch.labour_time.unwrap_or(self.labour_time),
            environment_id: patch.environment_id.unwrap_or(self.environment_id),
            description: patch.description.unwrap_or(self.description),
            model_file_id,
            ..self
        })
    }
}

impl<C: Connection> Repository<ProductVersion> for C {
    async fn context(&mut self, row: &ProductVersion, stored: Option<&Record<ProductVersion>>) -> Result<bool, Error> {
        let Some(id) = row
            .model_file_id
            .filter(|id| Some(*id) != stored.and_then(|r| r.model_file_id))
        else {
            return Ok(false);
        };
        let file: Option<File> = sqlx::query_as("SELECT * FROM files WHERE id = $1 FOR SHARE")
            .bind(id)
            .fetch_optional(self.executor())
            .await?;
        Ok(file.is_some_and(|file| !file.is_3d_model()))
    }

    async fn lock(&mut self, id: ProductVersionId) -> Result<ProductVersion, Error> {
        sqlx::query_as("SELECT * FROM product_versions WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn insert(&mut self, row: Validated<ProductVersion>) -> Result<Record<ProductVersion>, Error> {
        let mut transaction = self.begin().await?;
        let parent = transaction.repository::<Product>().lock(row.product_id).await?;
        if (parent.last_version_number.map_or(0, |number| *number)).checked_add(1) != Some(*row.number) {
            return Err(Error::InvalidValue(
                "the version number must follow the last assigned number".into(),
            ));
        }

        let row = Repository::<ProductVersion>::validate_row(&mut transaction, row.into_inner(), None).await?;
        let id = sqlx::query_scalar(
            "INSERT INTO product_versions (product_id, number, price, reseller_divider, labour_time, environment_id, \
                     description, model_file_id) VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING id",
        )
        .bind(row.product_id)
        .bind(row.number)
        .bind(row.price)
        .bind(row.reseller_divider)
        .bind(row.labour_time)
        .bind(row.environment_id)
        .bind(&row.description)
        .bind(row.model_file_id)
        .fetch_one(transaction.executor())
        .await?;

        sqlx::query("UPDATE products SET current_version_id = $2, last_version_number = $3 WHERE id = $1")
            .bind(row.product_id)
            .bind(id)
            .bind(row.number)
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(Record {
            id,
            data: row.into_inner(),
        })
    }

    async fn update(
        &mut self,
        id: ProductVersionId,
        row: Validated<ProductVersion>,
    ) -> Result<(Record<ProductVersion>, Vec<String>), Error> {
        let mut transaction = self.begin().await?;
        let old = Record {
            id,
            data: Repository::<ProductVersion>::lock(&mut transaction, id).await?,
        };

        if old.product_id != row.product_id || old.number != row.number {
            return Err(Error::InvalidValue(
                "the owner and number of a version cannot change".into(),
            ));
        }
        let row = Repository::<ProductVersion>::validate_row(&mut transaction, row.into_inner(), Some(&old)).await?;
        let previous_model_file_id = old.model_file_id;
        sqlx::query(
            "UPDATE product_versions SET price = $2, reseller_divider = $3, labour_time = $4, environment_id = $5, \
                     description = $6, model_file_id = $7 WHERE id = $1",
        )
        .bind(id)
        .bind(row.price)
        .bind(row.reseller_divider)
        .bind(row.labour_time)
        .bind(row.environment_id)
        .bind(&row.description)
        .bind(row.model_file_id)
        .execute(transaction.executor())
        .await?;

        let removed_file_keys = if previous_model_file_id == row.model_file_id {
            Vec::new()
        } else {
            transaction
                .repository::<File>()
                .delete_unheld(previous_model_file_id.as_slice())
                .await?
        };

        transaction.commit().await?;

        Ok((
            Record {
                id,
                data: row.into_inner(),
            },
            removed_file_keys,
        ))
    }

    /// Deletes the version for good, with its variants, and its files, its 3D model and its variants' photos unless
    /// something else holds them; deleting the product's last version deletes the product. Fails with
    /// [`Error::NotFound`] when it does not exist, including when it is deleted meanwhile, and with
    /// [`ReplacementError::Required`] naming it when it is the product's current version and the product has others:
    /// [`Repository::replace`] deletes it.
    async fn delete(&mut self, id: ProductVersionId) -> Result<(), Error> {
        let product_id = self.repository::<ProductVersion>().fetch_by_id(id).await?.product_id;

        self.repository::<ProductVersion>()
            .delete_of(product_id, id, None)
            .await?;

        Ok(())
    }

    /// Its variants, which are part of it, and its product when it is the product's last version.
    async fn deletion_impact(&mut self, id: ProductVersionId) -> Result<Vec<DeletionImpact>, Error> {
        let product_id = self.repository::<ProductVersion>().fetch_by_id(id).await?.product_id;

        self.repository::<ProductVersion>()
            .deletion_impact_of(product_id, id)
            .await
    }

    /// Makes the replacement version, another version of its product, current when the deleted one was, then deletes
    /// it with its variants.
    async fn replace(&mut self, id: ProductVersionId, replacement_id: ProductVersionId) -> Result<(), Error> {
        let product_id = self.repository::<ProductVersion>().fetch_by_id(id).await?.product_id;

        self.repository::<ProductVersion>()
            .delete_of(product_id, id, Some(replacement_id))
            .await?;

        Ok(())
    }
}

impl<C: Connection> Handle<'_, C, ProductVersion, AsRepository> {
    /// Changes the version `id` of the product `product_id` as [`Repository::patch`] does and returns the storage
    /// keys of the files it removes. Fails with [`Error::NotFound`] when the product has no such version.
    /// After the outermost transaction commits, check which keys are still kept before discarding contents.
    pub async fn patch_of(
        mut self,
        product_id: ProductId,
        id: ProductVersionId,
        patch: ProductVersionPatch,
    ) -> Result<(Record<ProductVersion>, Vec<String>), Error> {
        let mut transaction = self.begin().await?;
        let _: ProductVersion =
            sqlx::query_as("SELECT * FROM product_versions WHERE id = $1 AND product_id = $2 FOR UPDATE")
                .bind(id)
                .bind(product_id)
                .fetch_optional(transaction.executor())
                .await?
                .ok_or(Error::NotFound)?;
        let result = Repository::<ProductVersion>::patch(&mut transaction, id, patch).await?;
        transaction.commit().await?;
        Ok(result)
    }

    /// Deletes the version `id` of the product `product_id` as [`Repository::delete`] does, or as
    /// [`Repository::replace`] does when `replacement_id` is set, and returns the storage keys of the files it
    /// removes. Fails with [`Error::NotFound`] when the product has no such version, and with
    /// [`ReplacementError::Unknown`] when the replacement is no other version of the product. After the outermost
    /// transaction commits, check which keys are still kept before discarding contents.
    pub async fn delete_of(
        mut self,
        product_id: ProductId,
        id: ProductVersionId,
        replacement_id: Option<ProductVersionId>,
    ) -> Result<Vec<String>, Error> {
        let mut transaction = self.begin().await?;
        let product = transaction.repository::<Product>().lock(product_id).await?;

        let model_file_id: Option<FileId> = sqlx::query_scalar(
            "SELECT model_file_id FROM product_versions WHERE id = $1 AND product_id = $2 FOR UPDATE",
        )
        .bind(id)
        .bind(product_id)
        .fetch_optional(transaction.executor())
        .await?
        .ok_or(Error::NotFound)?;

        let is_current = product.current_version_id == Some(id);

        match replacement_id {
            Some(replacement_id) => {
                let found = transaction
                    .repository::<ProductVersion>()
                    .fetch_of(product_id, replacement_id);
                Replacement::check(id, replacement_id, found).await?;

                if is_current {
                    sqlx::query("UPDATE products SET current_version_id = $2 WHERE id = $1")
                        .bind(product_id)
                        .bind(replacement_id)
                        .execute(transaction.executor())
                        .await?;
                }
            }
            None if is_current => {
                let has_others: bool = sqlx::query_scalar(
                    "SELECT EXISTS (SELECT FROM product_versions WHERE product_id = $1 AND id <> $2)",
                )
                .bind(product_id)
                .bind(id)
                .fetch_one(transaction.executor())
                .await?;

                if has_others {
                    let version = sqlx::query_as::<_, ItemRow>(AssertSqlSafe(format!(
                        "WITH {IMPACT_ITEMS_SQL} SELECT * FROM impact_items WHERE kind = 'product_version' AND id = $1",
                    )))
                    .bind(id)
                    .fetch_one(transaction.executor())
                    .await?;

                    return Err(ReplacementError::Required(vec![version.into()]).into());
                }
            }
            None => {}
        }

        let mut file_ids: Vec<FileId> =
            sqlx::query_scalar("DELETE FROM product_version_files WHERE product_version_id = $1 RETURNING file_id")
                .bind(id)
                .fetch_all(transaction.executor())
                .await?;

        let photo_file_ids: Vec<Option<FileId>> =
            sqlx::query_scalar("DELETE FROM product_variants WHERE product_version_id = $1 RETURNING photo_file_id")
                .bind(id)
                .fetch_all(transaction.executor())
                .await?;

        if is_current && replacement_id.is_none() {
            sqlx::query("DELETE FROM products WHERE id = $1")
                .bind(product_id)
                .execute(transaction.executor())
                .await?;
        } else {
            sqlx::query("DELETE FROM product_versions WHERE id = $1")
                .bind(id)
                .execute(transaction.executor())
                .await?;
        }

        file_ids.extend(photo_file_ids.into_iter().flatten().chain(model_file_id));

        let removed_file_keys = transaction.repository::<File>().delete_unheld(&file_ids).await?;

        transaction.commit().await?;

        Ok(removed_file_keys)
    }

    /// What deleting the version `id` of the product `product_id` deletes with it, as
    /// [`Repository::deletion_impact`] lists it. Fails with [`Error::NotFound`] when the product has no such version.
    pub async fn deletion_impact_of(
        mut self,
        product_id: ProductId,
        id: ProductVersionId,
    ) -> Result<Vec<DeletionImpact>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;

        transaction
            .repository::<ProductVersion>()
            .fetch_of(product_id, id)
            .await?;

        let rows = sqlx::query_as(AssertSqlSafe(format!(
            "WITH {IMPACT_ITEMS_SQL} SELECT items.*, 'deleted' AS effect, NULL AS field FROM impact_items AS items \
             JOIN product_variants AS variants ON items.kind = 'product_variant' AND items.id = variants.id \
             WHERE variants.product_version_id = $2 \
             UNION ALL SELECT items.*, 'deleted', NULL FROM impact_items AS items \
             WHERE items.kind = 'product' AND items.id = $1 AND NOT EXISTS ( \
                 SELECT FROM product_versions WHERE product_id = $1 AND id <> $2 \
             ) \
             ORDER BY kind, label, id",
        )))
        .bind(product_id)
        .bind(id)
        .fetch_all(transaction.executor())
        .await?;

        transaction.commit().await?;

        Ok(DeletionImpact::from_rows(rows))
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal::dec;
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database, ItemKind,
        models::{NewProductVariant, NewProductVersionFile, ProductPatch, ProductVariant, ReferentialEntryRef},
        testing::{
            assert_deletion_impact_contract, assert_replacement_contract, assert_repository_contract, file,
            first_version, name, product, store_catalogue, store_environment, touched,
        },
        types::Sku,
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
    async fn deleting_a_version_deletes_its_files_its_model_and_its_variants_photos(pool: PgPool) {
        let mut database = Database::from(pool);
        let desk = database.repository::<Product>().insert(&product("Desk")).await.unwrap();
        let workshop = store_environment(&mut database, "Workshop").await;
        let v1 = database
            .repository::<ProductVersion>()
            .insert(&(desk.id, first_version(workshop)))
            .await
            .unwrap();
        let mut file_ids = Vec::new();

        for label in ["desk.stl", "notice.pdf", "desk.jpg"] {
            file_ids.push(database.repository::<File>().insert(&file(label)).await.unwrap().id);
        }

        let patch = ProductVersionPatch {
            model_file_id: Some(Some(file_ids[0])),
            ..Default::default()
        };

        database
            .repository::<ProductVersion>()
            .patch(v1.id, patch)
            .await
            .unwrap();
        database
            .repository::<ProductVersionFile>()
            .insert(&(
                v1.id,
                NewProductVersionFile {
                    file_id: file_ids[1],
                    file_type: ReferentialEntryRef::Name(name("Notice")),
                },
            ))
            .await
            .unwrap();

        database
            .repository::<ProductVariant>()
            .insert(&(
                v1.id,
                NewProductVariant {
                    values: Vec::new(),
                    photo_file_id: Some(file_ids[2]),
                    price: None,
                    length: None,
                    width: None,
                    height: None,
                    weight: None,
                    copy_recipe_from: None,
                    sku: Some(Sku::new("DESK").unwrap()),
                },
            ))
            .await
            .unwrap();
        database
            .repository::<ProductVersion>()
            .insert(&(desk.id, NewProductVersion::default()))
            .await
            .unwrap();

        let removed_file_keys = database
            .repository::<ProductVersion>()
            .delete_of(desk.id, v1.id, None)
            .await
            .unwrap();

        assert_eq!(removed_file_keys.len(), 3);
        assert!(
            database
                .repository::<File>()
                .fetch_many(&file_ids)
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_first_version_needs_a_labour_time_and_takes_the_environment_only_when_there_is_one(pool: PgPool) {
        let mut database = Database::from(pool);
        let desk = database.repository::<Product>().insert(&product("Desk")).await.unwrap();
        let refusal = |result: Result<Record<ProductVersion>, Error>| match result {
            Err(Error::InvalidValue(error)) => Some(error.to_string()),
            _ => None,
        };
        let unplaced = NewProductVersion {
            environment_id: None,
            ..first_version(EnvironmentId(0))
        };

        let without_environment = database
            .repository::<ProductVersion>()
            .insert(&(desk.id, unplaced.clone()))
            .await;

        assert_eq!(
            refusal(without_environment),
            Some(ProductVersionError::MissingEnvironment.to_string())
        );

        let workshop = store_environment(&mut database, "Workshop").await;
        let untimed = NewProductVersion {
            labour_time: None,
            ..first_version(workshop)
        };

        let without_labour_time = database
            .repository::<ProductVersion>()
            .insert(&(desk.id, untimed))
            .await;

        assert_eq!(
            refusal(without_labour_time),
            Some(ProductVersionError::MissingLabourTime.to_string())
        );

        let v1 = database
            .repository::<ProductVersion>()
            .insert(&(desk.id, unplaced.clone()))
            .await
            .unwrap();

        assert_eq!(v1.environment_id, workshop, "the only environment");

        store_environment(&mut database, "Annex").await;
        let floor = database
            .repository::<Product>()
            .insert(&product("Floor"))
            .await
            .unwrap();

        let among_two = database
            .repository::<ProductVersion>()
            .insert(&(floor.id, unplaced))
            .await;

        assert_eq!(
            refusal(among_two),
            Some(ProductVersionError::MissingEnvironment.to_string())
        );

        let v2 = database
            .repository::<ProductVersion>()
            .insert(&(desk.id, NewProductVersion::default()))
            .await
            .unwrap();

        assert_eq!(
            (v2.environment_id, v2.labour_time),
            (workshop, v1.labour_time),
            "a next version starts from the current one"
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_repository_contract(pool: PgPool) {
        let mut database = Database::from(pool);
        let desk = database.repository::<Product>().insert(&product("Desk")).await.unwrap();
        let workshop = store_environment(&mut database, "Workshop").await;
        let versions = [(1, 50), (2, 60), (3, 70)].map(|(number, price)| {
            let price = NonNegative::new(Price::from_euros(price)).unwrap();

            (
                (
                    desk.id,
                    NewProductVersion {
                        price: Some(price),
                        ..first_version(workshop)
                    },
                ),
                ProductVersion {
                    product_id: desk.id,
                    number: Positive::new(number).unwrap(),
                    price,
                    reseller_divider: ResellerDivider::DEFAULT,
                    labour_time: NonNegative::new(Time::from_hours(1)).unwrap(),
                    environment_id: workshop,
                    description: None,
                    model_file_id: None,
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

    /// Stores the product Lamp Ondra Floor with two versions, the second current, and returns the first.
    async fn store_floor_versions(database: &mut Database) -> ProductVersionId {
        let environment_id = store_environment(database, "Annexe").await;
        let floor = database
            .repository::<Product>()
            .insert(&product("Floor"))
            .await
            .unwrap();

        let first = database
            .repository::<ProductVersion>()
            .insert(&(floor.id, first_version(environment_id)))
            .await
            .unwrap();

        database
            .repository::<ProductVersion>()
            .insert(&(floor.id, NewProductVersion::default()))
            .await
            .unwrap();

        first.id
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn deleting_a_product_s_last_version_takes_its_variants_and_the_product(pool: PgPool) {
        let mut database = Database::from(pool);
        let catalogue = store_catalogue(&mut database).await;
        let untouched = store_floor_versions(&mut database).await;

        assert_deletion_impact_contract::<ProductVersion>(
            &mut database,
            Some(untouched),
            ProductVersionId(catalogue.product_version),
            &[
                touched(ItemKind::Product, catalogue.product, "Lamp Ondra Desk", &[], None),
                touched(
                    ItemKind::ProductVariant,
                    catalogue.product_variant,
                    "DESK-A",
                    &[
                        (ItemKind::Product, catalogue.product),
                        (ItemKind::ProductVersion, catalogue.product_version),
                    ],
                    None,
                ),
            ],
        )
        .await;
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn deleting_the_current_version_needs_another_version_which_becomes_current(pool: PgPool) {
        let mut database = Database::from(pool);
        let catalogue = store_catalogue(&mut database).await;
        let desk = ProductId(catalogue.product);
        let first = ProductVersionId(catalogue.product_version);

        let new = NewProductVersion {
            copy_variants: true,
            ..NewProductVersion::default()
        };
        let current = database
            .repository::<ProductVersion>()
            .insert(&(desk, new))
            .await
            .unwrap();

        let error = database
            .repository::<ProductVersion>()
            .delete(current.id)
            .await
            .unwrap_err();

        let Error::Replacement(ReplacementError::Required(versions)) = error else {
            panic!("{error:?}")
        };

        assert_eq!(versions.iter().map(|item| item.id).collect::<Vec<_>>(), [current.id.0]);

        assert_replacement_contract::<ProductVersion>(&mut database, current.id, first, ProductVersionId(999)).await;
        assert_eq!(
            database
                .repository::<Product>()
                .fetch_by_id(desk)
                .await
                .unwrap()
                .data
                .current_version_id,
            Some(first),
            "the replacement becomes current"
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn replacing_a_version_that_is_not_current_keeps_the_current_one(pool: PgPool) {
        let mut database = Database::from(pool);
        let catalogue = store_catalogue(&mut database).await;
        let desk = ProductId(catalogue.product);
        let first = ProductVersionId(catalogue.product_version);

        let current = database
            .repository::<ProductVersion>()
            .insert(&(desk, NewProductVersion::default()))
            .await
            .unwrap();
        let second = database
            .repository::<ProductVersion>()
            .insert(&(desk, NewProductVersion::default()))
            .await
            .unwrap();

        database
            .repository::<Product>()
            .patch(
                desk,
                ProductPatch {
                    current_version_id: Some(current.id),
                    ..ProductPatch::default()
                },
            )
            .await
            .unwrap();

        assert_replacement_contract::<ProductVersion>(&mut database, first, second.id, ProductVersionId(999)).await;
        assert_eq!(
            database
                .repository::<Product>()
                .fetch_by_id(desk)
                .await
                .unwrap()
                .data
                .current_version_id,
            Some(current.id),
            "replacing another version leaves the current one"
        );
    }
}
