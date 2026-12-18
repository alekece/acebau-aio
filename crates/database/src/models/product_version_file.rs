//! The files of product versions, such as a notice, a visual or a label, and their PostgreSQL storage.

use std::num::NonZeroUsize;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{Postgres, postgres::PgArguments, query::QueryAs};

#[cfg(feature = "utoipa")]
use crate::models::referential_entry::schema::ReferentialEntryRef as ReferentialEntryRefSchema;
use crate::{
    Child, ChildRepository, Connection, Entity, Error, Executor, Handle, Identity, ReadOnlyRepository, Record,
    Repository, Scoped, SqlCompat,
    handle::AsRepository,
    models::{
        File, FileId, FileTypes, ProductId, ProductVersion, ProductVersionId, ReferentialEntry, ReferentialEntryId,
        ReferentialEntryRef,
    },
};

/// A file of a product version, such as its notice, with its type, identified by the file itself: a file belongs to at
/// most one version.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductVersionFile {
    /// The version it belongs to; it never changes.
    pub product_version_id: ProductVersionId,
    /// An entry of the file types, such as Notice.
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<ReferentialEntryId>))]
    pub file_type_id: Option<ReferentialEntryId<FileTypes>>,
}

/// A file to add to a product version.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct NewProductVersionFile {
    /// The file, received beforehand.
    pub file_id: FileId,
    /// Its type, an entry of the file types, which gain an entry given by a name they lack.
    #[cfg_attr(feature = "utoipa", schema(value_type = ReferentialEntryRefSchema))]
    pub file_type: ReferentialEntryRef<FileTypes>,
}

/// The fields of a product version's file to change; a field left out keeps its value.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ProductVersionFilePatch {
    /// Its type, as [`NewProductVersionFile::file_type`] gives it.
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(
        feature = "utoipa",
        schema(nullable = false, value_type = Option<ReferentialEntryRefSchema>)
    )]
    pub file_type: Option<ReferentialEntryRef<FileTypes>>,
}

/// Which files of product versions to find: every one, or only those of a version.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ProductVersionFileFilter {
    /// Only the children of this product.
    pub product: Option<ProductId>,
    /// Only the files of the version with this identifier.
    pub product_version: Option<ProductVersionId>,
}

impl From<(ProductId, ProductVersionId)> for ProductVersionFileFilter {
    fn from(parent: (ProductId, ProductVersionId)) -> Self {
        Self {
            product: Some(parent.0),
            product_version: Some(parent.1),
        }
    }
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
    type Id = FileId;
}

impl Child for ProductVersionFile {
    type Parent = (ProductId, ProductVersionId);
}

impl Entity for ProductVersionFile {
    type New = (ProductVersionId, NewProductVersionFile);
    type Patch = ProductVersionFilePatch;
}

impl ProductVersionFile {
    /// The files among `ids`, or every file without them, that `filter` keeps, ordered by version then by name, from
    /// `offset`, at most `limit`.
    fn query<'q>(
        filter: ProductVersionFileFilter,
        ids: Option<&'q [FileId]>,
        offset: usize,
        limit: Option<NonZeroUsize>,
    ) -> QueryAs<'q, Postgres, Record<Self>, PgArguments> {
        sqlx::query_as(
            "SELECT product_version_files.file_id AS id, product_version_id, file_type_id FROM product_version_files \
             JOIN files ON files.id = product_version_files.file_id \
             WHERE ($1::bigint IS NULL OR product_version_id = $1) \
             AND ($2::bigint[] IS NULL OR product_version_files.file_id = ANY($2)) \
             AND ($5::bigint IS NULL OR product_version_id IN (SELECT id FROM product_versions WHERE product_id = $5)) \
             ORDER BY product_version_id, files.name, product_version_files.file_id LIMIT $3 OFFSET $4",
        )
        .bind(filter.product_version)
        .bind(ids)
        .bind(limit.map(|limit| limit.get().to_sql()))
        .bind(offset.to_sql())
        .bind(filter.product)
    }
}

impl<'a, C: Connection> Handle<'a, C, ProductVersionFile, AsRepository> {
    /// Access to the siblings of `id`, or [`Error::NotFound`] if it does not exist.
    async fn scope(mut self, id: FileId) -> Result<Scoped<'a, C, ProductVersionFile>, Error> {
        let parent = sqlx::query_as(
            "SELECT product_versions.product_id, product_versions.id FROM product_version_files \
             JOIN product_versions ON product_versions.id = product_version_files.product_version_id \
             WHERE product_version_files.file_id = $1",
        )
        .bind(id)
        .fetch_optional(self.executor())
        .await?
        .ok_or(Error::NotFound)?;

        Ok(self.of(parent))
    }

    async fn insert_under(
        mut self,
        parent: Option<ProductId>,
        product_version_id: ProductVersionId,
        new: &NewProductVersionFile,
    ) -> Result<Record<ProductVersionFile>, Error> {
        let mut transaction = self.begin().await?;

        if let Some(product_id) = parent {
            transaction
                .repository::<ProductVersion>()
                .lock(Some(product_id), product_version_id)
                .await?;
        }

        let file_type_id = transaction
            .repository::<ReferentialEntry>()
            .resolve(&new.file_type)
            .await?;

        let file = ProductVersionFile {
            product_version_id,
            file_type_id: Some(file_type_id),
        };

        let inserted = sqlx::query(
            "INSERT INTO product_version_files (file_id, product_version_id, file_type_id) SELECT $1, id, $3 FROM \
             product_versions WHERE id = $2 AND ($4::bigint IS NULL OR product_id = $4)",
        )
        .bind(new.file_id)
        .bind(file.product_version_id)
        .bind(file.file_type_id)
        .bind(parent)
        .execute(transaction.executor())
        .await?;

        if inserted.rows_affected() == 0 {
            return Err(Error::ForeignKeyViolation);
        }
        transaction.commit().await?;

        Ok(Record {
            id: new.file_id,
            data: file,
        })
    }

    /// Gives the version `to` a copy of each file of the version `from`, with its type, sharing its content.
    pub(super) async fn copy_all(mut self, from: ProductVersionId, to: ProductVersionId) -> Result<(), Error> {
        let mut transaction = self.begin().await?;

        let files = ProductVersionFile::query(ProductVersionFileFilter::from_product_version(from), None, 0, None)
            .fetch_all(transaction.executor())
            .await?;

        for file in files {
            let copy = transaction.repository::<File>().copy(file.id).await?;

            sqlx::query(
                "INSERT INTO product_version_files (file_id, product_version_id, file_type_id) VALUES ($1, $2, $3)",
            )
            .bind(copy.id)
            .bind(to)
            .bind(file.file_type_id)
            .execute(transaction.executor())
            .await?;
        }

        transaction.commit().await?;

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

    async fn fetch_by_id(&mut self, id: FileId) -> Result<Record<ProductVersionFile>, Error> {
        ProductVersionFile::query(ProductVersionFileFilter::default(), Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[FileId]) -> Result<Vec<Record<ProductVersionFile>>, Error> {
        Ok(
            ProductVersionFile::query(ProductVersionFileFilter::default(), Some(ids), 0, None)
                .fetch_all(self.executor())
                .await?,
        )
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar("SELECT count(*) FROM product_version_files")
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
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
    /// [`Error::ForeignKeyViolation`] when the version or the file does not exist, or the type is no file type, and
    /// with [`Error::UniqueViolation`] when the file already belongs to a version.
    async fn insert(
        &mut self,
        (product_version_id, new): &(ProductVersionId, NewProductVersionFile),
    ) -> Result<Record<ProductVersionFile>, Error> {
        self.repository::<ProductVersionFile>()
            .insert_under(None, *product_version_id, new)
            .await
    }

    /// Changes the file as [`Repository::update`] does, adding a type given by name to the file types when they lack
    /// it. Fails with [`Error::ForeignKeyViolation`] when the type is no file type.
    async fn update(
        &mut self,
        id: FileId,
        patch: ProductVersionFilePatch,
    ) -> Result<Record<ProductVersionFile>, Error> {
        self.repository::<ProductVersionFile>()
            .scope(id)
            .await?
            .update(id, patch)
            .await
    }

    /// Removes the file from its version for good, and deletes it unless something else holds it.
    async fn delete(&mut self, id: FileId) -> Result<(), Error> {
        self.repository::<ProductVersionFile>()
            .scope(id)
            .await?
            .delete(id)
            .await
    }
}

impl<C: Connection> ChildRepository<ProductVersionFile> for Scoped<'_, C, ProductVersionFile> {
    type New = NewProductVersionFile;

    async fn find(&mut self) -> Result<Vec<Record<ProductVersionFile>>, Error> {
        Ok(
            ProductVersionFile::query(ProductVersionFileFilter::from(self.parent), None, 0, None)
                .fetch_all(self.connection.executor())
                .await?,
        )
    }

    async fn fetch_by_id(&mut self, id: FileId) -> Result<Record<ProductVersionFile>, Error> {
        ProductVersionFile::query(ProductVersionFileFilter::from(self.parent), Some(&[id]), 0, None)
            .fetch_optional(self.connection.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    /// Changes the file `id` of the version `product_version_id` of the product `product_id` as
    /// [`Repository::update`] does. Fails with [`Error::NotFound`] when the product has no such version or the version
    /// no such file.
    async fn update(
        &mut self,
        id: FileId,
        patch: ProductVersionFilePatch,
    ) -> Result<Record<ProductVersionFile>, Error> {
        let (product_id, product_version_id) = self.parent;
        let mut transaction = self.connection.begin().await?;

        let stored: ProductVersionFile = sqlx::query_as(
            "SELECT product_version_id, file_type_id FROM product_version_files \
             JOIN product_versions ON product_versions.id = product_version_files.product_version_id \
             WHERE product_version_files.file_id = $1 AND product_version_id = $2 AND product_versions.product_id = $3 \
             FOR UPDATE OF product_version_files",
        )
        .bind(id)
        .bind(product_version_id)
        .bind(product_id)
        .fetch_optional(transaction.executor())
        .await?
        .ok_or(Error::NotFound)?;

        let file_type_id = match &patch.file_type {
            Some(file_type) => Some(transaction.repository::<ReferentialEntry>().resolve(file_type).await?),
            None => stored.file_type_id,
        };

        let file = ProductVersionFile { file_type_id, ..stored };

        sqlx::query(
            "UPDATE product_version_files SET file_type_id = $2 FROM product_versions v WHERE file_id = $1 AND v.id = \
             product_version_id AND v.product_id = $3 AND v.id = $4",
        )
        .bind(id)
        .bind(file.file_type_id)
        .bind(product_id)
        .bind(product_version_id)
        .execute(transaction.executor())
        .await?;

        transaction.commit().await?;

        Ok(Record { id, data: file })
    }

    async fn insert(&mut self, new: &NewProductVersionFile) -> Result<Record<ProductVersionFile>, Error> {
        self.connection
            .repository::<ProductVersionFile>()
            .insert_under(Some(self.parent.0), self.parent.1, new)
            .await
    }

    async fn delete(&mut self, id: FileId) -> Result<(), Error> {
        self.delete_with_removed_file_keys(id).await?;
        Ok(())
    }

    async fn replace(&mut self, id: FileId, replacement_id: FileId) -> Result<(), Error> {
        let pair = sqlx::query_scalar(
            "SELECT c.file_id FROM product_version_files c JOIN product_versions v ON v.id = c.product_version_id WHERE \
             c.file_id IN ($1, $2) AND v.product_id = $3 AND v.id = $4 ORDER BY c.file_id FOR UPDATE OF c",
        ).bind(id).bind(replacement_id).bind(self.parent.0).bind(self.parent.1);

        self.replace_unreferenced(id, replacement_id, pair).await
    }
}

impl<C: Connection> Scoped<'_, C, ProductVersionFile> {
    /// Deletes the file `id` of the version `product_version_id` of the product `product_id` as
    /// [`Repository::delete`] does and returns the storage keys of the files it removes. Fails with
    /// [`Error::NotFound`] when the product has no such version or the version no such file.
    /// After the outermost transaction commits, check which keys are still kept before discarding contents.
    pub async fn delete_with_removed_file_keys(&mut self, id: FileId) -> Result<Vec<String>, Error> {
        let (product_id, product_version_id) = self.parent;
        let mut transaction = self.connection.begin().await?;

        let deleted = sqlx::query(
            "DELETE FROM product_version_files USING product_versions \
             WHERE product_version_files.file_id = $1 AND product_version_id = $2 \
             AND product_versions.id = product_version_files.product_version_id AND product_versions.product_id = $3",
        )
        .bind(id)
        .bind(product_version_id)
        .bind(product_id)
        .execute(transaction.executor())
        .await?;

        if deleted.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        let removed_file_keys = transaction.repository::<File>().delete_unheld(&[id]).await?;

        transaction.commit().await?;

        Ok(removed_file_keys)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database,
        models::{Product, ProductVersion},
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
                        file_type: notice.clone(),
                    },
                ),
                ProductVersionFile {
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
                file_type: Some(ReferentialEntryRef::Name(name("Label"))),
            },
            |row| row.file_type_id = LABEL_ID.with(Cell::get),
            |row| &row.id,
        )
        .await;
    }
}
