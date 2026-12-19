//! The file catalogue and the records that hold its files.

use sqlx::{FromRow, Row, postgres::PgRow};

use crate::{
    Connection, Error, Record, View,
    models::{File, FileId, PrintedPieceId, PrintedPieceVersionId, ProductId, ProductVariantId, ProductVersionId},
};

type FileRecord = Record<File>;

/// A file with the number of records that hold it.
#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct FileListing {
    #[sqlx(flatten)]
    #[cfg_attr(feature = "serde", serde(flatten))]
    pub file: FileRecord,
    /// A record that takes the file for more than one purpose counts once.
    #[cfg_attr(feature = "utoipa", schema(minimum = 0))]
    pub uses: i64,
}

/// One purpose for which a record holds a file.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize),
    serde(tag = "kind", rename_all = "snake_case")
)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum FileUse {
    PrintedPieceModel {
        printed_piece_id: PrintedPieceId,
        printed_piece_version_id: PrintedPieceVersionId,
        /// What names the piece version to a person, such as `ONDRA-SOCLE-L v1`.
        label: String,
    },
    ProductModel {
        product_id: ProductId,
        product_version_id: ProductVersionId,
        /// What names the product version to a person, such as `Lampe Ondra Mira v2`.
        label: String,
    },
    ProductAttachment {
        product_id: ProductId,
        product_version_id: ProductVersionId,
        /// What names the product version to a person, such as `Lampe Ondra Mira v2`.
        label: String,
    },
    VariantPhoto {
        product_id: ProductId,
        product_version_id: ProductVersionId,
        product_variant_id: ProductVariantId,
        /// What names the variant to a person: its SKU.
        label: String,
    },
}

/// Which file's uses to find; by default, all uses.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct FileUseFilter {
    pub file_id: Option<FileId>,
}

/// Which library files to list; by default, all files.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct FileListingFilter {
    /// Only files used by this product version or its variants. Use counts still cover the whole library.
    pub product_version_id: Option<ProductVersionId>,
}

impl<C: Connection> View<FileListing> for C {
    type Filter = FileListingFilter;

    async fn find(&mut self, filter: FileListingFilter) -> Result<Vec<FileListing>, Error> {
        let files = sqlx::query_as(concat!(
            "WITH uses AS (",
            include_str!("../../sql/file_uses.sql"),
            ")
             SELECT files.*, coalesce(use_totals.uses, 0) AS uses
             FROM files
             LEFT JOIN (
                 SELECT file_id, count(DISTINCT (entity_kind, entity_id)) AS uses,
                     bool_or(entity_kind IN ('product_version', 'variant') AND version_id = $1) AS used_by_version
                 FROM uses GROUP BY file_id
             ) AS use_totals ON use_totals.file_id = files.id
             WHERE $1::bigint IS NULL OR use_totals.used_by_version
             ORDER BY files.name, files.id",
        ))
        .bind(filter.product_version_id)
        .fetch_all(self.executor())
        .await?;

        Ok(files)
    }
}

impl FromRow<'_, PgRow> for FileUse {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        let label = row.try_get("label")?;

        match row.try_get("kind")? {
            "printed_piece_model" => Ok(Self::PrintedPieceModel {
                printed_piece_id: row.try_get("parent_id")?,
                printed_piece_version_id: row.try_get("version_id")?,
                label,
            }),
            "product_model" => Ok(Self::ProductModel {
                product_id: row.try_get("parent_id")?,
                product_version_id: row.try_get("version_id")?,
                label,
            }),
            "product_attachment" => Ok(Self::ProductAttachment {
                product_id: row.try_get("parent_id")?,
                product_version_id: row.try_get("version_id")?,
                label,
            }),
            "variant_photo" => Ok(Self::VariantPhoto {
                product_id: row.try_get("parent_id")?,
                product_version_id: row.try_get("version_id")?,
                product_variant_id: row.try_get("variant_id")?,
                label,
            }),
            _ => Err(sqlx::Error::ColumnDecode {
                index: "kind".to_owned(),
                source: "unknown file use".into(),
            }),
        }
    }
}

impl<C: Connection> View<FileUse> for C {
    type Filter = FileUseFilter;

    async fn find(&mut self, filter: FileUseFilter) -> Result<Vec<FileUse>, Error> {
        let uses = sqlx::query_as(concat!(
            "WITH uses AS (",
            include_str!("../../sql/file_uses.sql"),
            ")
             SELECT uses.kind, uses.parent_id, uses.version_id, uses.variant_id,
                 CASE uses.entity_kind
                     WHEN 'printed_piece_version' THEN piece.reference || ' v' || piece_version.number
                     WHEN 'product_version' THEN concat_ws(' ', category.name, collection.name, product.name)
                         || ' v' || product_version.number
                     WHEN 'variant' THEN variant.sku
                 END AS label
             FROM uses
             LEFT JOIN printed_piece_versions AS piece_version
                 ON uses.entity_kind = 'printed_piece_version' AND piece_version.id = uses.version_id
             LEFT JOIN printed_pieces AS piece ON piece.id = piece_version.printed_piece_id
             LEFT JOIN product_versions AS product_version
                 ON uses.entity_kind = 'product_version' AND product_version.id = uses.version_id
             LEFT JOIN products AS product ON product.id = product_version.product_id
             LEFT JOIN referential_entries AS category ON category.id = product.category_id
             LEFT JOIN referential_entries AS collection ON collection.id = product.collection_id
             LEFT JOIN product_variants AS variant
                 ON uses.entity_kind = 'variant' AND variant.id = uses.variant_id
             WHERE $1::bigint IS NULL OR uses.file_id = $1
             ORDER BY uses.file_id, uses.kind, uses.parent_id, uses.version_id, uses.variant_id",
        ))
        .bind(filter.file_id)
        .fetch_all(self.executor())
        .await?;

        Ok(uses)
    }
}
