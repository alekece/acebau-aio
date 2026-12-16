//! The recipes of product variants, one line per printed piece or material a variant is made of, and their PostgreSQL
//! storage.

use std::num::NonZeroUsize;

use acebau_unit::Scalar;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{
    FromRow, Postgres, Row,
    postgres::{PgArguments, PgRow},
    query::QueryAs,
};
use thiserror::Error;

use crate::{
    Connection, Entity, Error, Executor, Handle, Identity, ReadOnlyRepository, Record, Repository, SqlCompat,
    handle::AsRepository,
    models::{
        FilamentId, MaterialId, MaterialUnit, PrintedPieceId, PrintedPieceVersionId, ProductId, ProductVariant,
        ProductVariantId, ProductVersionId,
    },
    types::Positive,
};

/// Why a change to a recipe line breaks a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum RecipeLineError {
    /// The change is of the other kind of element: a piece's on a material's line, or the reverse.
    #[error("the change is of the other kind of element than the line's")]
    OtherElement,
    /// The material the change gives is counted in another unit than the line's quantity.
    #[error("the material is counted in another unit than the line's")]
    OtherUnit,
}

/// The identifier of a line of a variant's recipe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct RecipeLineId(pub i64);

/// What a recipe line uses, and how much of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize), serde(tag = "kind", rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum RecipeElement {
    /// A printed piece, used in one of its versions and printed in a filament.
    PrintedPiece {
        printed_piece_id: PrintedPieceId,
        /// One of the piece's versions; a copy of the line keeps it.
        printed_piece_version_id: PrintedPieceVersionId,
        filament_id: FilamentId,
        /// How many of the piece the variant takes.
        #[cfg_attr(feature = "utoipa", schema(value_type = i32, minimum = 1))]
        count: Positive<i32>,
    },
    /// A material, in its unit.
    Material {
        material_id: MaterialId,
        /// How much of the material the variant takes, in the material's unit.
        #[cfg_attr(feature = "utoipa", schema(value_type = Positive<Scalar>))]
        quantity: Positive<Scalar>,
    },
}

/// A line of a variant's recipe: a printed piece or a material it is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct RecipeLine {
    /// The variant whose recipe it is in; it never changes.
    pub product_variant_id: ProductVariantId,
    /// What it uses; the piece never changes, and the material only for one counted in the same unit.
    #[sqlx(flatten)]
    #[cfg_attr(feature = "serde", serde(flatten))]
    pub element: RecipeElement,
    /// Whether it counts as packaging: it uses a material of the packaging kind.
    pub packaging: bool,
}

/// A line to add to a variant's recipe, which the route adding it names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(Deserialize),
    serde(tag = "kind", rename_all = "snake_case")
)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum NewRecipeLine {
    /// A printed piece, used in one of its versions and printed in a filament.
    PrintedPiece {
        printed_piece_id: PrintedPieceId,
        /// One of the piece's versions; its current one when left out.
        #[cfg_attr(feature = "serde", serde(default))]
        printed_piece_version_id: Option<PrintedPieceVersionId>,
        filament_id: FilamentId,
        /// How many of the piece the variant takes.
        #[cfg_attr(feature = "utoipa", schema(value_type = i32, minimum = 1))]
        count: Positive<i32>,
    },
    /// A material, in its unit.
    Material {
        material_id: MaterialId,
        /// How much of the material the variant takes, in the material's unit.
        #[cfg_attr(feature = "utoipa", schema(value_type = Positive<Scalar>))]
        quantity: Positive<Scalar>,
    },
}

/// The fields of a recipe line to change, of the kind of element the line has; a field left out keeps its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(Deserialize),
    serde(tag = "kind", rename_all = "snake_case")
)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum RecipeLinePatch {
    /// The version, the filament and the count of a line of a printed piece.
    PrintedPiece {
        /// One of the piece's versions.
        #[cfg_attr(
            feature = "serde",
            serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
        )]
        #[cfg_attr(feature = "utoipa", schema(nullable = false))]
        printed_piece_version_id: Option<PrintedPieceVersionId>,
        #[cfg_attr(
            feature = "serde",
            serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
        )]
        #[cfg_attr(feature = "utoipa", schema(nullable = false))]
        filament_id: Option<FilamentId>,
        #[cfg_attr(
            feature = "serde",
            serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
        )]
        #[cfg_attr(feature = "utoipa", schema(nullable = false, value_type = Option<i32>, minimum = 1))]
        count: Option<Positive<i32>>,
    },
    /// The material and the quantity of a line of a material.
    Material {
        /// Another material counted in the same unit as the line's, which keeps its quantity.
        #[cfg_attr(
            feature = "serde",
            serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
        )]
        #[cfg_attr(feature = "utoipa", schema(nullable = false))]
        material_id: Option<MaterialId>,
        #[cfg_attr(
            feature = "serde",
            serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
        )]
        #[cfg_attr(feature = "utoipa", schema(nullable = false, value_type = Option<Positive<Scalar>>))]
        quantity: Option<Positive<Scalar>>,
    },
}

/// Which recipe lines to find: every one, or only those of a variant or of the variants of a product version.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RecipeLineFilter {
    /// Only the lines of the variant with this identifier.
    pub product_variant: Option<ProductVariantId>,
    /// Only the lines of the variants of the version with this identifier.
    pub product_version: Option<ProductVersionId>,
}

/// The columns a recipe line stores its element in, those of the other kind of element empty.
struct RecipeElementColumns {
    printed_piece_id: Option<PrintedPieceId>,
    printed_piece_version_id: Option<PrintedPieceVersionId>,
    filament_id: Option<FilamentId>,
    count: Option<Positive<i32>>,
    material_id: Option<MaterialId>,
    quantity: Option<Positive<Scalar>>,
}

impl RecipeLinePatch {
    /// `element` changed as this patch says. Fails with [`RecipeLineError::OtherElement`] when this patch is of the
    /// other kind of element.
    fn apply(self, element: RecipeElement) -> Result<RecipeElement, RecipeLineError> {
        match (self, element) {
            (
                Self::PrintedPiece {
                    printed_piece_version_id: new_printed_piece_version_id,
                    filament_id: new_filament_id,
                    count: new_count,
                },
                RecipeElement::PrintedPiece {
                    printed_piece_id,
                    printed_piece_version_id,
                    filament_id,
                    count,
                },
            ) => Ok(RecipeElement::PrintedPiece {
                printed_piece_id,
                printed_piece_version_id: new_printed_piece_version_id.unwrap_or(printed_piece_version_id),
                filament_id: new_filament_id.unwrap_or(filament_id),
                count: new_count.unwrap_or(count),
            }),
            (
                Self::Material {
                    material_id: new_material_id,
                    quantity: new_quantity,
                },
                RecipeElement::Material { material_id, quantity },
            ) => Ok(RecipeElement::Material {
                material_id: new_material_id.unwrap_or(material_id),
                quantity: new_quantity.unwrap_or(quantity),
            }),
            _ => Err(RecipeLineError::OtherElement),
        }
    }
}

impl From<RecipeElement> for RecipeElementColumns {
    fn from(element: RecipeElement) -> Self {
        match element {
            RecipeElement::PrintedPiece {
                printed_piece_id,
                printed_piece_version_id,
                filament_id,
                count,
            } => Self {
                printed_piece_id: Some(printed_piece_id),
                printed_piece_version_id: Some(printed_piece_version_id),
                filament_id: Some(filament_id),
                count: Some(count),
                material_id: None,
                quantity: None,
            },
            RecipeElement::Material { material_id, quantity } => Self {
                printed_piece_id: None,
                printed_piece_version_id: None,
                filament_id: None,
                count: None,
                material_id: Some(material_id),
                quantity: Some(quantity),
            },
        }
    }
}

impl FromRow<'_, PgRow> for RecipeElement {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        let printed_piece_id = row.try_get("printed_piece_id")?;
        let material_id = row.try_get("material_id")?;

        match (printed_piece_id, material_id) {
            (Some(printed_piece_id), None) => Ok(Self::PrintedPiece {
                printed_piece_id,
                printed_piece_version_id: row.try_get("printed_piece_version_id")?,
                filament_id: row.try_get("filament_id")?,
                count: row.try_get("count")?,
            }),
            (None, Some(material_id)) => Ok(Self::Material {
                material_id,
                quantity: row.try_get("quantity")?,
            }),
            _ => Err(sqlx::Error::ColumnDecode {
                index: "printed_piece_id".to_owned(),
                source: "a recipe line uses exactly one printed piece or material".into(),
            }),
        }
    }
}

impl RecipeLineFilter {
    /// The lines of the variant `product_variant_id`.
    pub fn from_product_variant(product_variant_id: ProductVariantId) -> Self {
        Self {
            product_variant: Some(product_variant_id),
            ..Self::default()
        }
    }

    /// The lines of the variants of the version `product_version_id`.
    pub fn from_product_version(product_version_id: ProductVersionId) -> Self {
        Self {
            product_version: Some(product_version_id),
            ..Self::default()
        }
    }
}

impl Identity for RecipeLine {
    type Id = RecipeLineId;
}

impl Entity for RecipeLine {
    type New = (ProductVariantId, NewRecipeLine);
    type Patch = RecipeLinePatch;
}

impl RecipeLine {
    /// The lines among `ids`, or every line without them, that `filter` keeps, ordered by variant, its printed pieces
    /// first, then its other materials and its packaging, each group from the first added, from `offset`, at most
    /// `limit`.
    fn query<'q>(
        filter: RecipeLineFilter,
        ids: Option<&'q [RecipeLineId]>,
        offset: usize,
        limit: Option<NonZeroUsize>,
    ) -> QueryAs<'q, Postgres, Record<Self>, PgArguments> {
        sqlx::query_as(
            "SELECT recipe_lines.*, coalesce(materials.kind = 'packaging', false) AS packaging FROM recipe_lines \
             LEFT JOIN materials ON materials.id = recipe_lines.material_id \
             WHERE ($1::bigint IS NULL OR product_variant_id = $1) \
             AND ($2::bigint[] IS NULL OR recipe_lines.id = ANY($2)) \
             AND ($5::bigint IS NULL OR product_variant_id IN \
             (SELECT id FROM product_variants WHERE product_version_id = $5)) \
             ORDER BY product_variant_id, materials.kind NULLS FIRST, recipe_lines.id LIMIT $3 OFFSET $4",
        )
        .bind(filter.product_variant)
        .bind(ids)
        .bind(limit.map(|limit| limit.get().to_sql()))
        .bind(offset.to_sql())
        .bind(filter.product_version)
    }
}

impl<C: Connection> Handle<'_, C, RecipeLine, AsRepository> {
    /// Gives the variant `to` a copy of each line of the variant `from`.
    pub(super) async fn copy_all(mut self, from: ProductVariantId, to: ProductVariantId) -> Result<(), Error> {
        sqlx::query(
            "INSERT INTO recipe_lines (product_variant_id, printed_piece_id, printed_piece_version_id, filament_id, \
             count, material_id, material_unit, quantity) \
             SELECT $2, printed_piece_id, printed_piece_version_id, filament_id, count, material_id, material_unit, \
             quantity FROM recipe_lines WHERE product_variant_id = $1 ORDER BY id",
        )
        .bind(from)
        .bind(to)
        .execute(self.executor())
        .await?;

        Ok(())
    }

    /// Changes the line `id` of the variant `product_variant_id` of the version `product_version_id` of the product
    /// `product_id` as [`Repository::update`] does. Fails with [`Error::NotFound`] when the product has no such
    /// version, the version no such variant or the variant no such line.
    pub async fn update_of(
        mut self,
        product_id: ProductId,
        product_version_id: ProductVersionId,
        product_variant_id: ProductVariantId,
        id: RecipeLineId,
        patch: RecipeLinePatch,
    ) -> Result<Record<RecipeLine>, Error> {
        let mut transaction = self.begin().await?;

        transaction
            .repository::<ProductVariant>()
            .fetch_of(product_id, product_version_id, product_variant_id)
            .await?;

        let line = transaction.repository::<RecipeLine>().fetch_by_id(id).await?;

        if line.product_variant_id != product_variant_id {
            return Err(Error::NotFound);
        }

        let record = transaction.repository::<RecipeLine>().update(id, patch).await?;

        transaction.commit().await?;

        Ok(record)
    }

    /// Deletes the line `id` of the variant `product_variant_id` of the version `product_version_id` of the product
    /// `product_id` for good. Fails with [`Error::NotFound`] when the product has no such version, the version no such
    /// variant or the variant no such line.
    pub async fn delete_of(
        mut self,
        product_id: ProductId,
        product_version_id: ProductVersionId,
        product_variant_id: ProductVariantId,
        id: RecipeLineId,
    ) -> Result<(), Error> {
        let mut transaction = self.begin().await?;

        transaction
            .repository::<ProductVariant>()
            .fetch_of(product_id, product_version_id, product_variant_id)
            .await?;

        let result = sqlx::query("DELETE FROM recipe_lines WHERE id = $1 AND product_variant_id = $2")
            .bind(id)
            .bind(product_variant_id)
            .execute(transaction.executor())
            .await?;

        if result.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        transaction.commit().await?;

        Ok(())
    }
}

impl<C: Connection> ReadOnlyRepository<RecipeLine> for C {
    type Filter = RecipeLineFilter;

    async fn find(&mut self, filter: RecipeLineFilter) -> Result<Vec<Record<RecipeLine>>, Error> {
        Ok(RecipeLine::query(filter, None, 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn fetch_by_id(&mut self, id: RecipeLineId) -> Result<Record<RecipeLine>, Error> {
        RecipeLine::query(RecipeLineFilter::default(), Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[RecipeLineId]) -> Result<Vec<Record<RecipeLine>>, Error> {
        Ok(RecipeLine::query(RecipeLineFilter::default(), Some(ids), 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar("SELECT count(*) FROM recipe_lines")
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<RecipeLine>>, Error> {
        Ok(RecipeLine::query(RecipeLineFilter::default(), None, offset, Some(size))
            .fetch_all(self.executor())
            .await?)
    }
}

impl<C: Connection> Repository<RecipeLine> for C {
    /// Adds a line to the variant's recipe, using its piece's current version when it names none. Fails with
    /// [`Error::ForeignKeyViolation`] when the variant, the piece, the filament or the material does not exist, or the
    /// version is not one of the piece's.
    async fn insert(
        &mut self,
        (product_variant_id, new): &(ProductVariantId, NewRecipeLine),
    ) -> Result<Record<RecipeLine>, Error> {
        let mut transaction = self.begin().await?;

        let (element, material_unit) = match *new {
            NewRecipeLine::PrintedPiece {
                printed_piece_id,
                printed_piece_version_id,
                filament_id,
                count,
            } => {
                let printed_piece_version_id = match printed_piece_version_id {
                    Some(printed_piece_version_id) => printed_piece_version_id,
                    None => sqlx::query_scalar("SELECT current_version_id FROM printed_pieces WHERE id = $1")
                        .bind(printed_piece_id)
                        .fetch_optional(transaction.executor())
                        .await?
                        .ok_or(Error::ForeignKeyViolation)?,
                };

                let element = RecipeElement::PrintedPiece {
                    printed_piece_id,
                    printed_piece_version_id,
                    filament_id,
                    count,
                };

                (element, None)
            }
            NewRecipeLine::Material { material_id, quantity } => {
                let material_unit: MaterialUnit = sqlx::query_scalar("SELECT unit FROM materials WHERE id = $1")
                    .bind(material_id)
                    .fetch_optional(transaction.executor())
                    .await?
                    .ok_or(Error::ForeignKeyViolation)?;

                (RecipeElement::Material { material_id, quantity }, Some(material_unit))
            }
        };

        let columns = RecipeElementColumns::from(element);

        let id = sqlx::query_scalar(
            "INSERT INTO recipe_lines (product_variant_id, printed_piece_id, printed_piece_version_id, filament_id, \
             count, material_id, material_unit, quantity) VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING id",
        )
        .bind(product_variant_id)
        .bind(columns.printed_piece_id)
        .bind(columns.printed_piece_version_id)
        .bind(columns.filament_id)
        .bind(columns.count)
        .bind(columns.material_id)
        .bind(material_unit)
        .bind(columns.quantity)
        .fetch_one(transaction.executor())
        .await?;

        let record = transaction.repository::<RecipeLine>().fetch_by_id(id).await?;

        transaction.commit().await?;

        Ok(record)
    }

    /// Changes the line as [`Repository::update`] does. Fails with [`Error::InvalidValue`] when the change is of the other
    /// kind of element than the line's or gives a material counted in another unit, and with
    /// [`Error::ForeignKeyViolation`] when the filament or the material does not exist or the version is not one of the
    /// piece's.
    async fn update(&mut self, id: RecipeLineId, patch: RecipeLinePatch) -> Result<Record<RecipeLine>, Error> {
        let mut transaction = self.begin().await?;

        let material_unit: Option<MaterialUnit> =
            sqlx::query_scalar("SELECT material_unit FROM recipe_lines WHERE id = $1 FOR UPDATE")
                .bind(id)
                .fetch_optional(transaction.executor())
                .await?
                .ok_or(Error::NotFound)?;

        let stored = transaction.repository::<RecipeLine>().fetch_by_id(id).await?;
        let element = patch.apply(stored.element)?;

        let columns = RecipeElementColumns::from(element);

        if let RecipeLinePatch::Material {
            material_id: Some(material_id),
            ..
        } = patch
        {
            let unit: MaterialUnit = sqlx::query_scalar("SELECT unit FROM materials WHERE id = $1")
                .bind(material_id)
                .fetch_optional(transaction.executor())
                .await?
                .ok_or(Error::ForeignKeyViolation)?;

            if Some(unit) != material_unit {
                return Err(RecipeLineError::OtherUnit.into());
            }
        }

        sqlx::query(
            "UPDATE recipe_lines SET printed_piece_version_id = $2, filament_id = $3, count = $4, material_id = $5, \
             quantity = $6 WHERE id = $1",
        )
        .bind(id)
        .bind(columns.printed_piece_version_id)
        .bind(columns.filament_id)
        .bind(columns.count)
        .bind(columns.material_id)
        .bind(columns.quantity)
        .execute(transaction.executor())
        .await?;

        let record = transaction.repository::<RecipeLine>().fetch_by_id(id).await?;

        transaction.commit().await?;

        Ok(record)
    }

    /// Deletes the line for good.
    async fn delete(&mut self, id: RecipeLineId) -> Result<(), Error> {
        let result = sqlx::query("DELETE FROM recipe_lines WHERE id = $1")
            .bind(id)
            .execute(self.executor())
            .await?;

        if result.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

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
        models::{Material, MaterialKind, NewMaterial, NewProductVariant, PrintedPiece, Product, ProductVersion},
        testing::{
            assert_repository_contract, first_version, name, piece, product, store_environment, store_filaments,
        },
        types::Sku,
    };

    fn count(count: i32) -> Positive<i32> {
        Positive::new(count).unwrap()
    }

    fn quantity(quantity: rust_decimal::Decimal) -> Positive<Scalar> {
        Positive::new(Scalar::from_number(quantity)).unwrap()
    }

    #[test]
    fn a_change_keeps_to_the_fields_of_the_line_s_element() {
        let piece = RecipeElement::PrintedPiece {
            printed_piece_id: PrintedPieceId(1),
            printed_piece_version_id: PrintedPieceVersionId(2),
            filament_id: FilamentId(3),
            count: count(1),
        };
        let material = RecipeElement::Material {
            material_id: MaterialId(4),
            quantity: quantity(dec!(1.5)),
        };

        assert_eq!(
            RecipeLinePatch::PrintedPiece {
                printed_piece_version_id: None,
                filament_id: None,
                count: Some(count(2)),
            }
            .apply(piece),
            Ok(RecipeElement::PrintedPiece {
                printed_piece_id: PrintedPieceId(1),
                printed_piece_version_id: PrintedPieceVersionId(2),
                filament_id: FilamentId(3),
                count: count(2),
            })
        );
        assert_eq!(
            RecipeLinePatch::Material {
                material_id: None,
                quantity: Some(quantity(dec!(2))),
            }
            .apply(material),
            Ok(RecipeElement::Material {
                material_id: MaterialId(4),
                quantity: quantity(dec!(2)),
            })
        );
        assert_eq!(
            RecipeLinePatch::Material {
                material_id: Some(MaterialId(5)),
                quantity: None,
            }
            .apply(material),
            Ok(RecipeElement::Material {
                material_id: MaterialId(5),
                quantity: quantity(dec!(1.5)),
            })
        );
        assert_eq!(
            RecipeLinePatch::Material {
                material_id: None,
                quantity: Some(quantity(dec!(2))),
            }
            .apply(piece),
            Err(RecipeLineError::OtherElement)
        );
        assert_eq!(
            RecipeLinePatch::PrintedPiece {
                printed_piece_version_id: None,
                filament_id: Some(FilamentId(3)),
                count: None,
            }
            .apply(material),
            Err(RecipeLineError::OtherElement)
        );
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

        let variant = database
            .repository::<ProductVariant>()
            .insert(&(
                version.id,
                NewProductVariant {
                    values: Vec::new(),
                    photo_file_id: None,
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

        let foot = database
            .repository::<PrintedPiece>()
            .insert(&piece("DESK-FOOT"))
            .await
            .unwrap();
        let filament_id = FilamentId(1);

        store_filaments(&mut database).await;

        let mut materials = Vec::new();

        for (label, kind) in [("Cable", MaterialKind::Component), ("Box", MaterialKind::Packaging)] {
            let material = database
                .repository::<Material>()
                .insert(&NewMaterial {
                    name: name(label),
                    category: None,
                    unit: MaterialUnit::Metre,
                    kind,
                    note: None,
                })
                .await
                .unwrap();

            materials.push(material.id);
        }

        let line = |element, packaging| RecipeLine {
            product_variant_id: variant.id,
            element,
            packaging,
        };
        let cable = RecipeElement::Material {
            material_id: materials[0],
            quantity: quantity(dec!(1.5)),
        };
        let box_ = RecipeElement::Material {
            material_id: materials[1],
            quantity: quantity(dec!(1)),
        };

        let rows = [
            (
                (
                    variant.id,
                    NewRecipeLine::Material {
                        material_id: materials[0],
                        quantity: quantity(dec!(1.5)),
                    },
                ),
                line(cable, false),
            ),
            (
                (
                    variant.id,
                    NewRecipeLine::PrintedPiece {
                        printed_piece_id: foot.id,
                        printed_piece_version_id: None,
                        filament_id,
                        count: count(4),
                    },
                ),
                line(
                    RecipeElement::PrintedPiece {
                        printed_piece_id: foot.id,
                        printed_piece_version_id: foot.current_version_id,
                        filament_id,
                        count: count(4),
                    },
                    false,
                ),
            ),
            (
                (
                    variant.id,
                    NewRecipeLine::Material {
                        material_id: materials[1],
                        quantity: quantity(dec!(1)),
                    },
                ),
                line(box_, true),
            ),
        ];

        assert_repository_contract::<RecipeLine, _, _>(
            &mut database,
            rows,
            Clone::clone,
            || RecipeLinePatch::PrintedPiece {
                printed_piece_version_id: None,
                filament_id: None,
                count: Some(count(2)),
            },
            |row| {
                if let RecipeElement::PrintedPiece { count: stored, .. } = &mut row.element {
                    *stored = count(2);
                }
            },
            |row| &row.id,
        )
        .await;
    }
}
