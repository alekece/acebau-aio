//! The files of product versions, such as a notice, a visual or a label, and their PostgreSQL storage.

use std::num::NonZeroUsize;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{Postgres, postgres::PgArguments, query::QueryAs};
use struct_patch::Patch;

#[cfg(feature = "utoipa")]
use crate::models::referential_entry::schema::ReferentialEntryRef as ReferentialEntryRefSchema;
use crate::{
    ChildOf, Connection, Entity, Error, Executor, Handle, Identity, PreviewDeletion, ReadOnlyRepository, Record,
    Repository, SqlCompat, Transaction, Validated,
    handle::AsRepository,
    models::{
        FileField, FileId, FileTypes, ProductVersion, ProductVersionId, ReferentialEntry, ReferentialEntryId,
        ReferentialEntryRef,
    },
    repository::Update,
};

/// The link between a product version and a library file, with its purpose on that version.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[derive(Patch)]
#[patch(attribute(derive(Debug, Default, Clone, PartialEq, Eq)))]
pub struct ProductVersionFile {
    pub file_id: FileId,
    /// The version it belongs to; it never changes.
    #[patch(skip)]
    pub product_version_id: ProductVersionId,
    /// An entry of the file types, such as Notice.
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<ReferentialEntryId>))]
    #[patch(skip_wrap)]
    pub file_type_id: Option<ReferentialEntryId<FileTypes>>,
}

/// A file to add to a product version.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct NewProductVersionFile {
    /// The file, received beforehand.
    pub file_id: FileId,
    /// Its optional attachment classification, an entry of the file types. A new name adds a classification.
    #[cfg_attr(feature = "serde", serde(default))]
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<ReferentialEntryRefSchema>))]
    pub file_type: Option<ReferentialEntryRef<FileTypes>>,
}

/// Which files of product versions to find: every one, or only those of a version.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ProductVersionFileFilter {
    /// Only the files of the version with this identifier.
    pub product_version: Option<ProductVersionId>,
}

impl ProductVersionFileFilter {
    /// The files of the version `product_version_id`.
    pub fn from_product_version(product_version_id: ProductVersionId) -> Self {
        Self::default().with_product_version(product_version_id)
    }

    /// This filter narrowed to the files of the version `product_version_id`.
    pub const fn with_product_version(mut self, product_version_id: ProductVersionId) -> Self {
        self.product_version = Some(product_version_id);
        self
    }
}

impl Identity for ProductVersionFile {
    type Id = i64;

    const TABLE: &'static str = "product_version_files";
}

impl Entity for ProductVersionFile {
    type Context = ();
    type New = (ProductVersionId, NewProductVersionFile);
    type Patch = ProductVersionFilePatch;
}

impl ChildOf<ProductVersion> for ProductVersionFile {
    const PARENT_KEY: &'static str = "product_version_id";

    fn parent_id(&self) -> Option<ProductVersionId> {
        Some(self.product_version_id)
    }
}

impl ProductVersionFile {
    /// The files among `ids`, or every file without them, that `filter` keeps, ordered by version then by name, from
    /// `offset`, at most `limit`.
    fn query<'q>(
        filter: ProductVersionFileFilter,
        ids: Option<&'q [i64]>,
        offset: usize,
        limit: Option<NonZeroUsize>,
    ) -> QueryAs<'q, Postgres, Record<Self>, PgArguments> {
        sqlx::query_as(
            "SELECT product_version_files.* FROM product_version_files \
             JOIN files ON files.id = product_version_files.file_id \
             WHERE ($1::bigint IS NULL OR product_version_id = $1) \
             AND ($2::bigint[] IS NULL OR product_version_files.id = ANY($2)) \
             ORDER BY product_version_id, files.name, product_version_files.file_id LIMIT $3 OFFSET $4",
        )
        .bind(filter.product_version)
        .bind(ids)
        .bind(limit.map(|limit| limit.get().to_sql()))
        .bind(offset.to_sql())
    }
}

impl<C: Connection> Handle<'_, C, ProductVersionFile, AsRepository> {
    /// The attachment of `file` to `version`.
    pub async fn attachment(mut self, version: ProductVersionId, file: FileId) -> Result<i64, Error> {
        sqlx::query_scalar("SELECT id FROM product_version_files WHERE product_version_id = $1 AND file_id = $2")
            .bind(version)
            .bind(file)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }
}

impl Handle<'_, Transaction<'_>, ProductVersionFile, AsRepository> {
    /// Gives the version `to` a link to each file of the version `from`, with its purpose.
    pub(super) async fn copy_all(mut self, from: ProductVersionId, to: ProductVersionId) -> Result<(), Error> {
        let ids = sqlx::query_scalar(
            "INSERT INTO product_version_files (file_id, product_version_id, file_type_id)
            SELECT file_id, $2, file_type_id FROM product_version_files WHERE product_version_id = $1
            RETURNING file_id",
        )
        .bind(from)
        .bind(to)
        .fetch_all(self.executor())
        .await?;

        for id in ids {
            FileField::Attachment.check(&mut **self, id).await?;
        }

        Ok(())
    }
}

impl<C: Connection> ReadOnlyRepository<ProductVersionFile> for C {
    type Filter = ProductVersionFileFilter;

    async fn find(&mut self, filter: ProductVersionFileFilter) -> Result<Vec<Record<ProductVersionFile>>, Error> {
        Ok(ProductVersionFile::query(filter, None, 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn fetch_many(&mut self, ids: &[i64]) -> Result<Vec<Record<ProductVersionFile>>, Error> {
        Ok(
            ProductVersionFile::query(ProductVersionFileFilter::default(), Some(ids), 0, None)
                .fetch_all(self.executor())
                .await?,
        )
    }

    async fn fetch_scan(
        &mut self,
        offset: usize,
        size: NonZeroUsize,
    ) -> Result<Vec<Record<ProductVersionFile>>, Error> {
        Ok(
            ProductVersionFile::query(ProductVersionFileFilter::default(), None, offset, Some(size))
                .fetch_all(self.executor())
                .await?,
        )
    }
}

impl<C: Connection> Repository<ProductVersionFile> for C {
    /// Adds a file to the version, adding a type given by name to the file types when they lack it. Fails with
    /// [`Error::ForeignKeyViolation`] when the version or file is missing, the file is protected or the type is no
    /// file type, and with [`Error::UniqueViolation`] when the file is already attached to this version.
    async fn insert(
        &mut self,
        (product_version_id, new): &(ProductVersionId, NewProductVersionFile),
    ) -> Result<Record<ProductVersionFile>, Error> {
        let mut transaction = self.begin().await?;

        FileField::Attachment.check(&mut transaction, new.file_id).await?;

        let file_type_id = match &new.file_type {
            Some(file_type) => Some(transaction.repository::<ReferentialEntry>().resolve(file_type).await?),
            None => None,
        };

        let file = ProductVersionFile {
            file_id: new.file_id,
            product_version_id: *product_version_id,
            file_type_id,
        }
        .validate(&Default::default())?;

        let id = sqlx::query_scalar(
            "INSERT INTO product_version_files (file_id, product_version_id, file_type_id) VALUES ($1, $2, $3) RETURNING id",
        )
        .bind(new.file_id)
        .bind(file.product_version_id)
        .bind(file.file_type_id)
        .fetch_one(transaction.executor())
        .await?;

        transaction.commit().await?;

        Ok(Record {
            id,
            data: file.into_inner(),
        })
    }

    async fn context(&mut self, id: Option<i64>, row: &ProductVersionFile) -> Result<(), Error> {
        if let Some(id) = id
            && self.repository::<ProductVersionFile>().fetch_by_id(id).await?.file_id != row.file_id
        {
            FileField::Attachment.check(self, row.file_id).await?;
        }

        Ok(())
    }

    /// Removes the file from its version for good.
    async fn delete(&mut self, id: i64) -> Result<(), Error> {
        let result = sqlx::query("DELETE FROM product_version_files WHERE id = $1")
            .bind(id)
            .execute(self.executor())
            .await?;

        if result.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        Ok(())
    }
}

impl<C: Connection> Update<ProductVersionFile> for C {
    async fn update(
        &mut self,
        id: i64,
        row: Validated<ProductVersionFile>,
    ) -> Result<Record<ProductVersionFile>, Error> {
        sqlx::query_as(
            "UPDATE product_version_files SET file_type_id = $3, file_id = $4 WHERE id = $1 AND product_version_id = $2 \
             RETURNING *",
        )
        .bind(id)
        .bind(row.product_version_id)
        .bind(row.file_type_id)
        .bind(row.file_id)
        .fetch_optional(self.executor())
        .await?
        .ok_or(Error::NotFound)
    }
}

impl<C: Connection> PreviewDeletion<ProductVersionFile> for C {}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database,
        models::{File, Product, ProductVersion},
        testing::{assert_repository_contract, file, first_version, name, product, store_environment},
    };

    thread_local! {
        /// The file type a patch gives, which the contract's plain functions read.
        static LABEL_ID: Cell<Option<ReferentialEntryId<FileTypes>>> = const { Cell::new(None) };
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

        let notice = ReferentialEntryRef::Name(name("Notice"));
        let mut files = Vec::new();

        for label in ["c", "a", "b"] {
            files.push(database.repository::<File>().insert(&file(label)).await.unwrap());
        }

        let notice_id = database
            .repository::<ReferentialEntry>()
            .resolve(&notice)
            .await
            .unwrap();

        let label_id = database
            .repository::<ReferentialEntry>()
            .resolve(&ReferentialEntryRef::<FileTypes>::Name(name("Label")))
            .await
            .unwrap();

        LABEL_ID.with(|id| id.set(Some(label_id)));

        let rows: [_; 3] = std::array::from_fn(|index| {
            (
                (
                    version.id,
                    NewProductVersionFile {
                        file_id: files[index].id,
                        file_type: Some(notice.clone()),
                    },
                ),
                ProductVersionFile {
                    file_id: files[index].id,
                    product_version_id: version.id,
                    file_type_id: Some(notice_id),
                },
            )
        });

        assert_repository_contract::<ProductVersionFile, _, _>(
            &mut database,
            rows,
            Clone::clone,
            || ProductVersionFilePatch {
                file_id: None,
                file_type_id: LABEL_ID.with(Cell::get),
            },
            |row| row.file_type_id = LABEL_ID.with(Cell::get),
            |row| &row.id,
        )
        .await;
    }
}
