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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    },
    ProductModel {
        product_id: ProductId,
        product_version_id: ProductVersionId,
    },
    ProductAttachment {
        product_id: ProductId,
        product_version_id: ProductVersionId,
    },
    VariantPhoto {
        product_id: ProductId,
        product_version_id: ProductVersionId,
        product_variant_id: ProductVariantId,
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
        match row.try_get("kind")? {
            "printed_piece_model" => Ok(Self::PrintedPieceModel {
                printed_piece_id: row.try_get("parent_id")?,
                printed_piece_version_id: row.try_get("version_id")?,
            }),
            "product_model" => Ok(Self::ProductModel {
                product_id: row.try_get("parent_id")?,
                product_version_id: row.try_get("version_id")?,
            }),
            "product_attachment" => Ok(Self::ProductAttachment {
                product_id: row.try_get("parent_id")?,
                product_version_id: row.try_get("version_id")?,
            }),
            "variant_photo" => Ok(Self::VariantPhoto {
                product_id: row.try_get("parent_id")?,
                product_version_id: row.try_get("version_id")?,
                product_variant_id: row.try_get("variant_id")?,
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
             SELECT kind, parent_id, version_id, variant_id
             FROM uses
             WHERE $1::bigint IS NULL OR file_id = $1
             ORDER BY file_id, kind, parent_id, version_id, variant_id",
        ))
        .bind(filter.file_id)
        .fetch_all(self.executor())
        .await?;

        Ok(uses)
    }
}
