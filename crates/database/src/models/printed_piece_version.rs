//! The versions of a printed piece's model, and their PostgreSQL storage.

use std::num::NonZeroUsize;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{AssertSqlSafe, Postgres, query::QueryAs};

use crate::{
    Child, ChildRepository, Connection, DeletionImpact, Entity, Error, Executor, Identity, IsolationLevel,
    ReadOnlyRepository, Record, ReplacementError, Repository, Scoped, SqlCompat,
    impact::{IMPACT_ITEMS_SQL, ItemRow},
    models::{File, FileId, PrintProfile, PrintedPiece, PrintedPieceId},
    replacement::Replacement,
    types::{NonBlank, Positive},
};

/// The identifier of a version of a printed piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PrintedPieceVersionId(pub i64);

/// A version of a printed piece's model.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PrintedPieceVersion {
    /// The piece it is a version of.
    pub printed_piece_id: PrintedPieceId,
    /// 1 for the piece's first version, then one more than the last number the piece gave; never given again once
    /// the version is deleted.
    #[cfg_attr(feature = "utoipa", schema(value_type = i32, minimum = 1))]
    pub number: Positive<i32>,
    /// Notes that hold for this version, such as how to lay it on the plate.
    pub description: Option<NonBlank>,
    /// Its 3MF model, when it has one.
    pub file_id: Option<FileId>,
}

/// A version to add to a printed piece: blank, or starting from parts of one of the piece's versions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewPrintedPieceVersion {
    /// The version of the same piece to copy the parts asked for from. Without it, the version starts blank.
    pub copy_from: Option<PrintedPieceVersionId>,
    /// Whether a copy starts with the description of the version it copies.
    pub copy_description: bool,
    /// Whether a copy starts with the file of the version it copies, as a copy sharing its content.
    pub copy_file: bool,
    /// Whether a copy starts with copies of the print profiles of the version it copies.
    pub copy_print_profiles: bool,
}

/// The fields of a version to change; a field left out keeps its value, and `null` clears it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PrintedPieceVersionPatch {
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(feature = "utoipa", schema(nullable = true))]
    pub description: Option<Option<NonBlank>>,
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(feature = "utoipa", schema(nullable = true))]
    pub file_id: Option<Option<FileId>>,
}

/// Which versions to find.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PrintedPieceVersionFilter {
    /// Only the versions of the printed piece with this identifier.
    pub printed_piece: Option<PrintedPieceId>,
}

impl PrintedPieceVersionFilter {
    /// The versions of the printed piece `printed_piece_id`.
    pub fn from_printed_piece(printed_piece_id: PrintedPieceId) -> Self {
        Self::default().with_printed_piece(printed_piece_id)
    }

    /// This filter narrowed to the versions of the printed piece `printed_piece_id`.
    pub const fn with_printed_piece(mut self, printed_piece_id: PrintedPieceId) -> Self {
        self.printed_piece = Some(printed_piece_id);
        self
    }
}

impl Identity for PrintedPieceVersion {
    type Id = PrintedPieceVersionId;
}

impl Entity for PrintedPieceVersion {
    type New = (PrintedPieceId, NewPrintedPieceVersion);
    type Patch = PrintedPieceVersionPatch;
}

impl PrintedPieceVersion {
    /// The versions among `ids`, or every version without them, that `filter` keeps, ordered by piece then number,
    /// from `offset`, at most `limit`.
    fn query<'q>(
        filter: PrintedPieceVersionFilter,
        ids: Option<&'q [PrintedPieceVersionId]>,
        offset: usize,
        limit: Option<NonZeroUsize>,
    ) -> QueryAs<'q, Postgres, Record<Self>, sqlx::postgres::PgArguments> {
        sqlx::query_as(
            "SELECT * FROM printed_piece_versions \
             WHERE ($1::bigint IS NULL OR printed_piece_id = $1) AND ($2::bigint[] IS NULL OR id = ANY($2)) \
             ORDER BY printed_piece_id, number LIMIT $3 OFFSET $4",
        )
        .bind(filter.printed_piece)
        .bind(ids)
        .bind(limit.map(|limit| limit.get().to_sql()))
        .bind(offset.to_sql())
    }
}

impl Child for PrintedPieceVersion {
    type Parent = PrintedPieceId;
}

impl<C: Connection> ChildRepository<PrintedPieceVersion> for Scoped<'_, C, PrintedPieceVersion> {
    type New = NewPrintedPieceVersion;

    async fn find(&mut self) -> Result<Vec<Record<PrintedPieceVersion>>, Error> {
        self.connection
            .repository::<PrintedPieceVersion>()
            .find(PrintedPieceVersionFilter::from_printed_piece(self.parent))
            .await
    }

    async fn fetch_by_id(&mut self, id: PrintedPieceVersionId) -> Result<Record<PrintedPieceVersion>, Error> {
        PrintedPieceVersion::query(
            PrintedPieceVersionFilter::from_printed_piece(self.parent),
            Some(&[id]),
            0,
            None,
        )
        .fetch_optional(self.connection.executor())
        .await?
        .ok_or(Error::NotFound)
    }

    async fn insert(&mut self, new: &NewPrintedPieceVersion) -> Result<Record<PrintedPieceVersion>, Error> {
        self.connection
            .repository::<PrintedPieceVersion>()
            .insert(&(self.parent, *new))
            .await
    }

    async fn update(
        &mut self,
        id: PrintedPieceVersionId,
        patch: PrintedPieceVersionPatch,
    ) -> Result<Record<PrintedPieceVersion>, Error> {
        Ok(self.update_with_removed_file_keys(id, patch).await?.0)
    }

    async fn delete(&mut self, id: PrintedPieceVersionId) -> Result<(), Error> {
        self.delete_with_removed_file_keys(id, None).await?;
        Ok(())
    }

    async fn replace(&mut self, id: PrintedPieceVersionId, replacement_id: PrintedPieceVersionId) -> Result<(), Error> {
        self.delete_with_removed_file_keys(id, Some(replacement_id)).await?;
        Ok(())
    }

    /// What deleting the version `id` of the piece `printed_piece_id` deletes with it, as
    /// [`Repository::deletion_impact`] lists it. Fails with [`Error::NotFound`] for another piece's version.
    async fn deletion_impact(&mut self, id: PrintedPieceVersionId) -> Result<Vec<DeletionImpact>, Error> {
        let rows = sqlx::query(AssertSqlSafe(format!(
            "WITH {IMPACT_ITEMS_SQL} SELECT impacts.* FROM printed_piece_versions AS version \
             LEFT JOIN LATERAL ( SELECT items.*, 'deleted' AS effect, NULL AS field FROM impact_items AS items \
             JOIN print_profiles AS profiles ON items.kind = 'print_profile' AND items.id = profiles.id \
             WHERE profiles.printed_piece_version_id = version.id \
             UNION ALL SELECT items.*, 'deleted', 'printed_piece_version_id' FROM impact_items AS items \
             JOIN recipe_lines AS lines ON items.kind = 'recipe_line' AND items.id = lines.id \
             WHERE lines.printed_piece_version_id = version.id \
             UNION ALL SELECT items.*, 'deleted', NULL FROM impact_items AS items \
             WHERE items.kind = 'printed_piece' AND items.id = version.printed_piece_id AND NOT EXISTS ( \
                 SELECT FROM printed_piece_versions WHERE printed_piece_id = version.printed_piece_id AND id <> version.id \
             ) \
             ) AS impacts ON true WHERE version.id = $2 AND version.printed_piece_id = $1 \
             ORDER BY impacts.kind, impacts.label, impacts.id",
        )))
        .bind(self.parent)
        .bind(id)
        .fetch_all(self.connection.executor()).await?;

        DeletionImpact::from_child_rows(rows)
    }
}

impl<C: Connection> ReadOnlyRepository<PrintedPieceVersion> for C {
    type Filter = PrintedPieceVersionFilter;

    async fn find(&mut self, filter: PrintedPieceVersionFilter) -> Result<Vec<Record<PrintedPieceVersion>>, Error> {
        Ok(PrintedPieceVersion::query(filter, None, 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn fetch_by_id(&mut self, id: PrintedPieceVersionId) -> Result<Record<PrintedPieceVersion>, Error> {
        PrintedPieceVersion::query(PrintedPieceVersionFilter::default(), Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[PrintedPieceVersionId]) -> Result<Vec<Record<PrintedPieceVersion>>, Error> {
        Ok(
            PrintedPieceVersion::query(PrintedPieceVersionFilter::default(), Some(ids), 0, None)
                .fetch_all(self.executor())
                .await?,
        )
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar("SELECT count(*) FROM printed_piece_versions")
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(
        &mut self,
        offset: usize,
        size: NonZeroUsize,
    ) -> Result<Vec<Record<PrintedPieceVersion>>, Error> {
        Ok(
            PrintedPieceVersion::query(PrintedPieceVersionFilter::default(), None, offset, Some(size))
                .fetch_all(self.executor())
                .await?,
        )
    }
}

impl<C: Connection> Repository<PrintedPieceVersion> for C {
    /// Adds to the piece a version numbered one more than the last number it gave, and makes it current. Fails with
    /// [`Error::NotFound`] when the piece does not exist or the version to copy is none of its own.
    async fn insert(
        &mut self,
        (printed_piece_id, new): &(PrintedPieceId, NewPrintedPieceVersion),
    ) -> Result<Record<PrintedPieceVersion>, Error> {
        let mut transaction = self.begin().await?;

        let piece = transaction.repository::<PrintedPiece>().lock(*printed_piece_id).await?;

        let number = Positive::new(*piece.last_version_number + 1)?;

        let source = match new.copy_from {
            Some(source_id) => Some(
                transaction
                    .repository::<PrintedPieceVersion>()
                    .of(*printed_piece_id)
                    .fetch_by_id(source_id)
                    .await?,
            ),
            None => None,
        };

        let file_id = match source
            .as_ref()
            .filter(|_| new.copy_file)
            .and_then(|source| source.file_id)
        {
            Some(source_file_id) => Some(transaction.repository::<File>().copy(source_file_id).await?.id),
            None => None,
        };

        let record: Record<PrintedPieceVersion> = sqlx::query_as(
            "INSERT INTO printed_piece_versions (printed_piece_id, number, description, file_id) \
             SELECT id, $2, $3, $4 FROM printed_pieces WHERE id = $1 \
             AND ($5::bigint IS NULL OR EXISTS (SELECT FROM printed_piece_versions WHERE id = $5 AND printed_piece_id = $1)) \
             RETURNING *",
        )
        .bind(*printed_piece_id)
        .bind(number)
        .bind(
            source
                .as_ref()
                .filter(|_| new.copy_description)
                .and_then(|source| source.description.clone()),
        )
        .bind(file_id)
        .bind(new.copy_from)
        .fetch_optional(transaction.executor())
        .await?
        .ok_or(Error::NotFound)?;

        if let Some(source) = source.filter(|_| new.copy_print_profiles) {
            transaction
                .repository::<PrintProfile>()
                .copy_all(source.id, record.id)
                .await?;
        }

        sqlx::query("UPDATE printed_pieces SET current_version_id = $2, last_version_number = $3 WHERE id = $1")
            .bind(*printed_piece_id)
            .bind(record.id)
            .bind(number)
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(record)
    }

    /// Changes the version as [`Repository::update`] does, deleting the file it held when it gives it up and no other
    /// version holds it. Fails with [`Error::ForeignKeyViolation`] when the file does not exist.
    async fn update(
        &mut self,
        id: PrintedPieceVersionId,
        patch: PrintedPieceVersionPatch,
    ) -> Result<Record<PrintedPieceVersion>, Error> {
        let piece_id = self
            .repository::<PrintedPieceVersion>()
            .fetch_by_id(id)
            .await?
            .printed_piece_id;

        let (version, _) = self
            .repository::<PrintedPieceVersion>()
            .of(piece_id)
            .update_with_removed_file_keys(id, patch)
            .await?;

        Ok(version)
    }

    /// Deletes the version for good, with its print profiles, the recipe lines using it and its file when no other
    /// version holds it; deleting the piece's last version deletes the piece. Fails with [`Error::NotFound`] when it
    /// does not exist, including when it is deleted meanwhile, and with [`ReplacementError::Required`] naming it when it
    /// is the piece's current version and the piece has others: [`Repository::replace`] deletes it.
    async fn delete(&mut self, id: PrintedPieceVersionId) -> Result<(), Error> {
        let piece_id = self
            .repository::<PrintedPieceVersion>()
            .fetch_by_id(id)
            .await?
            .printed_piece_id;

        self.repository::<PrintedPieceVersion>()
            .of(piece_id)
            .delete_with_removed_file_keys(id, None)
            .await?;

        Ok(())
    }

    /// Its print profiles, which are part of it, the recipe lines using it, which name `printed_piece_version_id`, and
    /// its piece when it is the piece's last version.
    async fn deletion_impact(&mut self, id: PrintedPieceVersionId) -> Result<Vec<DeletionImpact>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;
        let piece_id = transaction
            .repository::<PrintedPieceVersion>()
            .fetch_by_id(id)
            .await?
            .printed_piece_id;

        let impact = transaction
            .repository::<PrintedPieceVersion>()
            .of(piece_id)
            .deletion_impact(id)
            .await?;

        transaction.commit().await?;

        Ok(impact)
    }

    /// Gives the recipe lines using it the replacement version, another version of its piece, which becomes current
    /// when it was, then deletes it with its print profiles. Fails with [`ReplacementError::Duplicates`] naming its
    /// recipe lines in a variant that has a line of the replacement in the same filament.
    async fn replace(&mut self, id: PrintedPieceVersionId, replacement_id: PrintedPieceVersionId) -> Result<(), Error> {
        let piece_id = self
            .repository::<PrintedPieceVersion>()
            .fetch_by_id(id)
            .await?
            .printed_piece_id;

        self.repository::<PrintedPieceVersion>()
            .of(piece_id)
            .delete_with_removed_file_keys(id, Some(replacement_id))
            .await?;

        Ok(())
    }
}

impl<C: Connection> Scoped<'_, C, PrintedPieceVersion> {
    /// Changes the version as [`Repository::update`] does and returns the storage keys of the files it removes.
    /// Fails with [`Error::NotFound`] for another piece's version.
    /// After the outermost transaction commits, check which keys are still kept before discarding contents.
    pub async fn update_with_removed_file_keys(
        &mut self,
        id: PrintedPieceVersionId,
        patch: PrintedPieceVersionPatch,
    ) -> Result<(Record<PrintedPieceVersion>, Vec<String>), Error> {
        let printed_piece_id = self.parent;
        let mut transaction = self.connection.begin().await?;

        let stored: PrintedPieceVersion =
            sqlx::query_as("SELECT * FROM printed_piece_versions WHERE id = $1 AND printed_piece_id = $2 FOR UPDATE")
                .bind(id)
                .bind(printed_piece_id)
                .fetch_optional(transaction.executor())
                .await?
                .ok_or(Error::NotFound)?;

        let record: Record<PrintedPieceVersion> = sqlx::query_as(
            "UPDATE printed_piece_versions SET description = $2, file_id = $3 WHERE id = $1 AND printed_piece_id = $4 RETURNING *",
        )
        .bind(id)
        .bind(patch.description.unwrap_or(stored.description))
        .bind(patch.file_id.unwrap_or(stored.file_id))
        .bind(printed_piece_id)
        .fetch_one(transaction.executor())
        .await?;

        let removed_file_keys = if stored.file_id == record.file_id {
            Vec::new()
        } else {
            transaction
                .repository::<File>()
                .delete_unheld(stored.file_id.as_slice())
                .await?
        };

        transaction.commit().await?;

        Ok((record, removed_file_keys))
    }

    /// Deletes the version as [`Repository::delete`] does, or as [`Repository::replace`] does when
    /// `replacement_id` is set, and returns the storage keys of the files it removes. Fails with [`Error::NotFound`]
    /// for another piece's version, and with [`ReplacementError::Unknown`] when the replacement is no other version of
    /// the piece. After the outermost transaction commits, check which keys are still kept before discarding contents.
    pub async fn delete_with_removed_file_keys(
        &mut self,
        id: PrintedPieceVersionId,
        replacement_id: Option<PrintedPieceVersionId>,
    ) -> Result<Vec<String>, Error> {
        let printed_piece_id = self.parent;
        let mut transaction = self.connection.begin().await?;
        let piece = transaction.repository::<PrintedPiece>().lock(printed_piece_id).await?;

        let file_id: Option<FileId> = sqlx::query_scalar(
            "SELECT file_id FROM printed_piece_versions WHERE id = $1 AND printed_piece_id = $2 FOR UPDATE",
        )
        .bind(id)
        .bind(printed_piece_id)
        .fetch_optional(transaction.executor())
        .await?
        .ok_or(Error::NotFound)?;

        let is_current = piece.current_version_id == id;

        match replacement_id {
            Some(replacement_id) => {
                let mut versions = transaction.repository::<PrintedPieceVersion>().of(printed_piece_id);
                let replacement = Replacement::check(id, replacement_id, versions.fetch_by_id(replacement_id)).await?;

                replacement
                    .refuse_duplicates(
                        transaction.executor(),
                        AssertSqlSafe(format!(
                            "WITH {IMPACT_ITEMS_SQL} SELECT items.* FROM impact_items AS items \
                             JOIN recipe_lines AS lines ON items.kind = 'recipe_line' AND items.id = lines.id \
                             WHERE lines.printed_piece_version_id = $1 AND EXISTS ( \
                                 SELECT FROM recipe_lines AS kept \
                                 WHERE kept.product_variant_id = lines.product_variant_id \
                                 AND kept.printed_piece_version_id = $2 AND kept.filament_id = lines.filament_id \
                             ) \
                             ORDER BY label, id",
                        )),
                    )
                    .await?;

                sqlx::query(
                    "UPDATE recipe_lines SET printed_piece_version_id = $2 WHERE printed_piece_version_id = $1",
                )
                .bind(id)
                .bind(replacement_id)
                .execute(transaction.executor())
                .await?;

                if is_current {
                    sqlx::query("UPDATE printed_pieces SET current_version_id = $2 WHERE id = $1")
                        .bind(printed_piece_id)
                        .bind(replacement_id)
                        .execute(transaction.executor())
                        .await?;
                }
            }
            None if is_current => {
                let has_others: bool = sqlx::query_scalar(
                    "SELECT EXISTS (SELECT FROM printed_piece_versions WHERE printed_piece_id = $1 AND id <> $2)",
                )
                .bind(printed_piece_id)
                .bind(id)
                .fetch_one(transaction.executor())
                .await?;

                if has_others {
                    let version = sqlx::query_as::<_, ItemRow>(AssertSqlSafe(format!(
                        "WITH {IMPACT_ITEMS_SQL} SELECT * FROM impact_items WHERE kind = 'printed_piece_version' AND id = $1",
                    )))
                    .bind(id)
                    .fetch_one(transaction.executor())
                    .await?;

                    return Err(ReplacementError::Required(vec![version.into()]).into());
                }
            }
            None => {}
        }

        if is_current && replacement_id.is_none() {
            sqlx::query("DELETE FROM printed_pieces WHERE id = $1")
                .bind(printed_piece_id)
                .execute(transaction.executor())
                .await?;
        } else {
            sqlx::query("DELETE FROM printed_piece_versions WHERE id = $1 AND printed_piece_id = $2")
                .bind(id)
                .bind(printed_piece_id)
                .execute(transaction.executor())
                .await?;
        }

        let removed_file_keys = transaction
            .repository::<File>()
            .delete_unheld(file_id.as_slice())
            .await?;

        transaction.commit().await?;

        Ok(removed_file_keys)
    }
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database, ItemKind, ReferenceField,
        testing::{
            assert_deletion_impact_contract, assert_replacement_contract, assert_repository_contract, name, piece,
            store_catalogue, touched,
        },
    };

    /// Adds a blank version to the piece `printed_piece_id`, which becomes current, and returns it.
    async fn add_version(database: &mut Database, printed_piece_id: PrintedPieceId) -> PrintedPieceVersionId {
        let new = (
            printed_piece_id,
            NewPrintedPieceVersion {
                copy_from: None,
                copy_description: false,
                copy_file: false,
                copy_print_profiles: false,
            },
        );

        database
            .repository::<PrintedPieceVersion>()
            .insert(&new)
            .await
            .unwrap()
            .id
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_repository_contract(pool: PgPool) {
        let mut database = Database::from(pool);
        let base = database
            .repository::<PrintedPiece>()
            .insert(&piece("Base"))
            .await
            .unwrap();

        assert_repository_contract::<PrintedPieceVersion, _, _>(
            &mut database,
            [2, 3, 4].map(|number| {
                (
                    (
                        base.id,
                        NewPrintedPieceVersion {
                            copy_from: None,
                            copy_description: false,
                            copy_file: false,
                            copy_print_profiles: false,
                        },
                    ),
                    PrintedPieceVersion {
                        printed_piece_id: base.id,
                        number: Positive::new(number).unwrap(),
                        description: None,
                        file_id: None,
                    },
                )
            }),
            Clone::clone,
            || PrintedPieceVersionPatch {
                description: Some(Some(name("Wide"))),
                ..Default::default()
            },
            |row| row.description = Some(name("Wide")),
            |row| &row.number,
        )
        .await;
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn deleting_a_piece_s_last_version_takes_its_profiles_its_recipe_lines_and_the_piece(pool: PgPool) {
        let mut database = Database::from(pool);
        let catalogue = store_catalogue(&mut database).await;
        let arm = database
            .repository::<PrintedPiece>()
            .insert(&piece("DESK-ARM"))
            .await
            .unwrap();

        add_version(&mut database, arm.id).await;

        assert_deletion_impact_contract::<PrintedPieceVersion>(
            &mut database,
            Some(arm.data.current_version_id),
            PrintedPieceVersionId(catalogue.printed_piece_version),
            &[
                touched(
                    ItemKind::PrintProfile,
                    catalogue.print_profile,
                    "DESK-FOOT v1 · Bambu Lab P1S · 0.4 mm",
                    &[
                        (ItemKind::PrintedPiece, catalogue.printed_piece),
                        (ItemKind::PrintedPieceVersion, catalogue.printed_piece_version),
                    ],
                    None,
                ),
                touched(ItemKind::PrintedPiece, catalogue.printed_piece, "DESK-FOOT", &[], None),
                touched(
                    ItemKind::RecipeLine,
                    catalogue.piece_line,
                    "Lamp Ondra Desk v1 · DESK-A · DESK-FOOT",
                    &[
                        (ItemKind::Product, catalogue.product),
                        (ItemKind::ProductVersion, catalogue.product_version),
                        (ItemKind::ProductVariant, catalogue.product_variant),
                    ],
                    Some(ReferenceField::PrintedPieceVersionId),
                ),
            ],
        )
        .await;
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn deleting_the_current_version_needs_another_version_which_takes_its_recipe_lines(pool: PgPool) {
        let mut database = Database::from(pool);
        let catalogue = store_catalogue(&mut database).await;
        let foot = PrintedPieceId(catalogue.printed_piece);
        let first = PrintedPieceVersionId(catalogue.printed_piece_version);
        let second = add_version(&mut database, foot).await;

        sqlx::query("UPDATE printed_pieces SET current_version_id = $2 WHERE id = $1")
            .bind(foot)
            .bind(first)
            .execute(database.executor())
            .await
            .unwrap();

        let error = database
            .repository::<PrintedPieceVersion>()
            .delete(first)
            .await
            .unwrap_err();

        let Error::Replacement(ReplacementError::Required(versions)) = error else {
            panic!("{error:?}")
        };

        assert_eq!(versions.iter().map(|item| item.id).collect::<Vec<_>>(), [first.0]);

        assert_replacement_contract::<PrintedPieceVersion>(&mut database, first, second, PrintedPieceVersionId(999))
            .await;
        assert_eq!(
            database
                .repository::<PrintedPiece>()
                .fetch_by_id(foot)
                .await
                .unwrap()
                .data
                .current_version_id,
            second,
            "the replacement becomes current"
        );
    }
}
