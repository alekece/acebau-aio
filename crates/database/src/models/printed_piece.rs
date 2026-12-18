//! Pieces printed in 3D, kept with every version of their model, and their PostgreSQL storage.

use std::num::NonZeroUsize;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{AssertSqlSafe, FromRow, Postgres, Row, postgres::PgRow, query::QueryAs};

use crate::{
    Apply, Connection, DeletionImpact, Entity, Error, Executor, Expandable, Expanded, Handle, Identity, IsolationLevel,
    NewEntity, ReadOnlyRepository, Record, Repository, SqlCompat, Transaction, Validated,
    handle::AsRepository,
    impact::IMPACT_ITEMS_SQL,
    models::{CurrentProfiles, File, FileId, PrintedPieceVersion, PrintedPieceVersionId},
    types::{NonBlank, Positive},
};

/// The identifier of a printed piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PrintedPieceId(pub i64);

/// A piece printed in 3D, kept with every version of its model so an old piece can be printed again.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PrintedPiece {
    /// Unique among pieces: the product, the piece and the size, such as `ONDRA-SOCLE-M`.
    pub reference: NonBlank,
    /// The version shown and printed, one of the piece's own.
    pub current_version_id: PrintedPieceVersionId,
    /// The number given to the piece's latest version; a deleted version's number is never given again.
    #[cfg_attr(feature = "utoipa", schema(value_type = i32, minimum = 1))]
    pub last_version_number: Positive<i32>,
}

/// A printed piece to create, with its version 1, which is current.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct NewPrintedPiece {
    /// Unique among pieces.
    pub reference: NonBlank,
    /// The description of version 1.
    #[cfg_attr(feature = "serde", serde(default))]
    pub description: Option<NonBlank>,
    /// The file of version 1, when it has one.
    #[cfg_attr(feature = "serde", serde(default))]
    pub file_id: Option<FileId>,
}

/// The fields of a printed piece to change; a field left out keeps its value.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PrintedPiecePatch {
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub reference: Option<NonBlank>,
    /// One of the piece's versions, which becomes current.
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub current_version_id: Option<PrintedPieceVersionId>,
}

/// What is read beside a printed piece: its current version and that version's print profiles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrintedPieceMetadata {
    pub current_version: PrintedPieceVersion,
    pub current_profiles: CurrentProfiles,
}

impl Identity for PrintedPiece {
    type Id = PrintedPieceId;
}

impl Entity for PrintedPiece {
    type Context = ();
    type New = NewPrintedPiece;
    type Effect = ();
}

impl Expandable for PrintedPiece {
    type Metadata = PrintedPieceMetadata;
}

impl PrintedPiece {
    /// The pieces among `ids`, or every piece without them, ordered by reference, from `offset`, at most `limit`, each
    /// with its current version, how many profiles it has and the best rated of them, then the fastest.
    fn query<'q, O>(
        ids: Option<&'q [PrintedPieceId]>,
        offset: usize,
        limit: Option<NonZeroUsize>,
    ) -> QueryAs<'q, Postgres, O, sqlx::postgres::PgArguments>
    where
        O: for<'r> FromRow<'r, PgRow>,
    {
        sqlx::query_as(
            "SELECT printed_pieces.*, version.number AS current_number, \
             version.description AS current_description, version.file_id AS current_file_id, \
             coalesce(best.profile_count, 0) AS profile_count, best.id AS best_id, \
             best.printed_piece_version_id AS best_printed_piece_version_id, \
             best.machine_model_id AS best_machine_model_id, best.nozzle_diameter AS best_nozzle_diameter, \
             best.printing_time AS best_printing_time, best.filament_mass AS best_filament_mass, \
             best.pieces_per_plate AS best_pieces_per_plate, best.quality AS best_quality \
             FROM printed_pieces JOIN printed_piece_versions AS version ON version.id = current_version_id \
             LEFT JOIN LATERAL ( \
                 SELECT *, count(*) OVER () AS profile_count FROM print_profiles \
                 WHERE printed_piece_version_id = current_version_id \
                 ORDER BY quality DESC, printing_time, id LIMIT 1 \
             ) AS best ON true \
             WHERE $1::bigint[] IS NULL OR printed_pieces.id = ANY($1) \
             ORDER BY reference LIMIT $2 OFFSET $3",
        )
        .bind(ids)
        .bind(limit.map(|limit| limit.get().to_sql()))
        .bind(offset.to_sql())
    }
}

impl FromRow<'_, PgRow> for PrintedPieceMetadata {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            current_version: PrintedPieceVersion {
                printed_piece_id: row.try_get("id")?,
                number: row.try_get("current_number")?,
                description: row.try_get("current_description")?,
                file_id: row.try_get("current_file_id")?,
            },
            current_profiles: CurrentProfiles::from_row(row)?,
        })
    }
}

impl<C: Connection> ReadOnlyRepository<PrintedPiece> for C {
    type Filter = ();

    async fn find(&mut self, (): ()) -> Result<Vec<Record<PrintedPiece>>, Error> {
        Ok(PrintedPiece::query(None, 0, None).fetch_all(self.executor()).await?)
    }

    async fn fetch_by_id(&mut self, id: PrintedPieceId) -> Result<Record<PrintedPiece>, Error> {
        PrintedPiece::query(Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[PrintedPieceId]) -> Result<Vec<Record<PrintedPiece>>, Error> {
        Ok(PrintedPiece::query(Some(ids), 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar("SELECT count(*) FROM printed_pieces")
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<PrintedPiece>>, Error> {
        Ok(PrintedPiece::query(None, offset, Some(size))
            .fetch_all(self.executor())
            .await?)
    }
}

impl<C: Connection> ReadOnlyRepository<Expanded<PrintedPiece>> for C {
    type Filter = ();

    async fn find(&mut self, (): ()) -> Result<Vec<Record<Expanded<PrintedPiece>>>, Error> {
        Ok(PrintedPiece::query(None, 0, None).fetch_all(self.executor()).await?)
    }

    async fn fetch_by_id(&mut self, id: PrintedPieceId) -> Result<Record<Expanded<PrintedPiece>>, Error> {
        PrintedPiece::query(Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[PrintedPieceId]) -> Result<Vec<Record<Expanded<PrintedPiece>>>, Error> {
        Ok(PrintedPiece::query(Some(ids), 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        self.repository::<PrintedPiece>().count().await
    }

    async fn fetch_scan(
        &mut self,
        offset: usize,
        size: NonZeroUsize,
    ) -> Result<Vec<Record<Expanded<PrintedPiece>>>, Error> {
        Ok(PrintedPiece::query(None, offset, Some(size))
            .fetch_all(self.executor())
            .await?)
    }
}

impl NewEntity<PrintedPiece> for NewPrintedPiece {
    async fn insert_into<C: Repository<PrintedPiece>>(
        &self,
        connection: &mut C,
    ) -> Result<Record<PrintedPiece>, Error> {
        let mut transaction = connection.begin().await?;
        let record = transaction
            .repository::<PrintedPiece>()
            .insert_first_version(self.reference.clone(), self.description.clone(), self.file_id)
            .await?;
        transaction.commit().await?;
        Ok(record)
    }
}

impl Apply for PrintedPiece {
    type Patch = PrintedPiecePatch;

    async fn apply(self, patch: Self::Patch, _: &mut Transaction<'_>) -> Result<Self, Error> {
        Ok(Self {
            reference: patch.reference.unwrap_or(self.reference),
            current_version_id: patch.current_version_id.unwrap_or(self.current_version_id),
            ..self
        })
    }
}

impl<C: Connection> Repository<PrintedPiece> for C {
    async fn lock(&mut self, id: PrintedPieceId) -> Result<PrintedPiece, Error> {
        sqlx::query_as("SELECT * FROM printed_pieces WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn insert(&mut self, row: Validated<PrintedPiece>) -> Result<Record<PrintedPiece>, Error> {
        if *row.last_version_number != 1 {
            return Err(Error::InvalidValue("a new printed piece starts at version one".into()));
        }
        let mut transaction = self.begin().await?;
        let row = Repository::<PrintedPiece>::validate_row(&mut transaction, row.into_inner(), None).await?;
        let record = transaction
            .repository::<PrintedPiece>()
            .insert_first_version(row.reference.clone(), None, None)
            .await?;

        transaction.commit().await?;

        Ok(record)
    }

    async fn update(
        &mut self,
        id: PrintedPieceId,
        row: Validated<PrintedPiece>,
    ) -> Result<(Record<PrintedPiece>, ()), Error> {
        let mut transaction = self.begin().await?;
        let row = Repository::<PrintedPiece>::validate_row(&mut transaction, row.into_inner(), None).await?;
        sqlx::query("SET CONSTRAINTS printed_pieces_current_version_fkey IMMEDIATE")
            .execute(transaction.executor())
            .await?;

        let stored = transaction.repository::<PrintedPiece>().lock(id).await?;
        if stored.last_version_number != row.last_version_number {
            return Err(Error::InvalidValue(
                "the last version number in a piece update cannot change".into(),
            ));
        }
        let record = sqlx::query_as(
            "UPDATE printed_pieces SET reference = $2, \
             current_version_id = $3 WHERE id = $1 RETURNING *",
        )
        .bind(id)
        .bind(&row.reference)
        .bind(row.current_version_id)
        .fetch_optional(transaction.executor())
        .await?
        .ok_or(Error::NotFound)?;

        sqlx::query("SET CONSTRAINTS printed_pieces_current_version_fkey DEFERRED")
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok((record, ()))
    }

    /// Deletes the piece for good, with its versions, their print profiles, the recipe lines using them and the files
    /// no other version holds.
    async fn delete(&mut self, id: PrintedPieceId) -> Result<(), Error> {
        self.repository::<PrintedPiece>()
            .delete_with_removed_file_keys(id)
            .await?;

        Ok(())
    }

    /// Its versions, which are part of it, each taking its print profiles, and the recipe lines using them, which name
    /// `printed_piece_version_id`.
    async fn deletion_impact(&mut self, id: PrintedPieceId) -> Result<Vec<DeletionImpact>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;

        transaction.repository::<PrintedPiece>().ensure_exists(id).await?;

        let rows = sqlx::query_as(AssertSqlSafe(format!(
            "WITH {IMPACT_ITEMS_SQL} SELECT NULL::text AS taker_kind, NULL::bigint AS taker_id, items.*, 'deleted' AS effect, NULL AS field \
             FROM impact_items AS items \
             JOIN printed_piece_versions AS versions ON items.kind = 'printed_piece_version' AND items.id = versions.id \
             WHERE versions.printed_piece_id = $1 \
             UNION ALL SELECT 'printed_piece_version', versions.id, items.*, 'deleted', NULL \
             FROM impact_items AS items \
             JOIN print_profiles AS profiles ON items.kind = 'print_profile' AND items.id = profiles.id \
             JOIN printed_piece_versions AS versions ON versions.id = profiles.printed_piece_version_id \
             WHERE versions.printed_piece_id = $1 \
             UNION ALL SELECT NULL, NULL, items.*, 'deleted', 'printed_piece_version_id' FROM impact_items AS items \
             JOIN recipe_lines AS lines ON items.kind = 'recipe_line' AND items.id = lines.id \
             WHERE lines.printed_piece_id = $1 \
             ORDER BY kind, label, id",
        )))
        .bind(id)
        .fetch_all(transaction.executor())
        .await?;

        transaction.commit().await?;

        Ok(DeletionImpact::from_rows(rows))
    }
}

impl<C: Connection> Handle<'_, C, PrintedPiece, AsRepository> {
    async fn insert_first_version(
        mut self,
        reference: NonBlank,
        description: Option<NonBlank>,
        file_id: Option<FileId>,
    ) -> Result<Record<PrintedPiece>, Error> {
        let current_version_id: PrintedPieceVersionId =
            sqlx::query_scalar("SELECT nextval(pg_get_serial_sequence('printed_piece_versions', 'id'))")
                .fetch_one(self.executor())
                .await?;
        let record: Record<PrintedPiece> = sqlx::query_as(
            "INSERT INTO printed_pieces (reference, current_version_id, last_version_number) \
             VALUES ($1, $2, 1) RETURNING *",
        )
        .bind(reference)
        .bind(current_version_id)
        .fetch_one(self.executor())
        .await?;

        sqlx::query(
            "INSERT INTO printed_piece_versions \
             (id, printed_piece_id, number, description, file_id) VALUES ($1, $2, 1, $3, $4)",
        )
        .bind(current_version_id)
        .bind(record.id)
        .bind(description)
        .bind(file_id)
        .execute(self.executor())
        .await?;

        Ok(record)
    }

    /// Deletes the piece as [`Repository::delete`] does and returns the storage keys of the files it removes.
    /// After the outermost transaction commits, check which keys are still kept before discarding contents.
    pub async fn delete_with_removed_file_keys(mut self, id: PrintedPieceId) -> Result<Vec<String>, Error> {
        let mut transaction = self.begin().await?;

        transaction.repository::<PrintedPiece>().lock(id).await?;

        let file_ids: Vec<Option<FileId>> =
            sqlx::query_scalar("SELECT file_id FROM printed_piece_versions WHERE printed_piece_id = $1 FOR UPDATE")
                .bind(id)
                .fetch_all(transaction.executor())
                .await?;

        sqlx::query("DELETE FROM printed_pieces WHERE id = $1")
            .bind(id)
            .execute(transaction.executor())
            .await?;

        let file_ids: Vec<_> = file_ids.into_iter().flatten().collect();
        let removed_file_keys = transaction.repository::<File>().delete_unheld(&file_ids).await?;

        transaction.commit().await?;

        Ok(removed_file_keys)
    }

    /// The files of the versions of the piece `id`, each once; none when it does not exist.
    pub async fn files(mut self, id: PrintedPieceId) -> Result<Vec<Record<File>>, Error> {
        let records = sqlx::query_as(
            "SELECT * FROM files WHERE id IN \
             (SELECT file_id FROM printed_piece_versions WHERE printed_piece_id = $1) ORDER BY name, id",
        )
        .bind(id)
        .fetch_all(self.executor())
        .await?;

        Ok(records)
    }

    /// The piece `id`, locked until the transaction ends. Fails with [`Error::NotFound`] when it does not exist.
    pub(super) async fn lock(mut self, id: PrintedPieceId) -> Result<PrintedPiece, Error> {
        sqlx::query_as("SELECT * FROM printed_pieces WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database, Item, ItemKind, ReferenceField,
        models::PrintedPieceVersion,
        testing::{
            assert_deletion_impact_contract, assert_expanded_repository_contract, assert_repository_contract, file,
            name, piece, store_catalogue, touched,
        },
    };

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_repository_contract(pool: PgPool) {
        let mut database = Database::from(pool);
        let rows = assert_repository_contract::<PrintedPiece, _, _>(
            &mut database,
            ["Foot", "Base", "Arm"].map(|label| (piece(label), name(label))),
            |row| row.reference.clone(),
            || PrintedPiecePatch {
                reference: Some(name("Stand")),
                ..Default::default()
            },
            |row| row.reference = name("Stand"),
            |row| &row.reference,
        )
        .await;

        assert_expanded_repository_contract(&mut database, rows).await;
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_whole_row_insert_reserves_the_following_first_version_id(pool: PgPool) {
        let mut database = Database::from(pool);
        let first = database
            .repository::<PrintedPiece>()
            .insert(&piece("FIRST"))
            .await
            .unwrap();
        let mut whole_row = first.data.clone();
        whole_row.reference = name("WHOLE");
        let whole = database
            .repository::<PrintedPiece>()
            .insert(&whole_row.validate(&()).unwrap())
            .await
            .unwrap();
        let ordinary = database
            .repository::<PrintedPiece>()
            .insert(&piece("ORDINARY"))
            .await
            .unwrap();

        assert_ne!(first.current_version_id, whole.current_version_id);
        assert_ne!(whole.current_version_id, ordinary.current_version_id);
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_piece_and_its_versions_can_be_deleted_with_immediate_constraints(pool: PgPool) {
        let mut database = Database::from(pool);
        let file_id = database
            .repository::<File>()
            .insert(&file("base.3mf"))
            .await
            .unwrap()
            .id;
        let new = NewPrintedPiece {
            file_id: Some(file_id),
            ..piece("BASE")
        };
        let id = database.repository::<PrintedPiece>().insert(&new).await.unwrap().id;
        let mut transaction = database.begin().await.unwrap();

        sqlx::query("SET CONSTRAINTS printed_pieces_current_version_fkey IMMEDIATE")
            .execute(transaction.executor())
            .await
            .unwrap();

        transaction.repository::<PrintedPiece>().delete(id).await.unwrap();
        transaction.commit().await.unwrap();

        assert!(matches!(
            database.repository::<PrintedPiece>().fetch_by_id(id).await,
            Err(Error::NotFound)
        ));
        assert!(matches!(
            database.repository::<File>().fetch_by_id(file_id).await,
            Err(Error::NotFound)
        ));
        assert!(
            database
                .repository::<PrintedPieceVersion>()
                .fetch_all()
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn deleting_a_piece_takes_its_versions_with_their_profiles_and_the_recipe_lines_using_them(pool: PgPool) {
        let mut database = Database::from(pool);
        let catalogue = store_catalogue(&mut database).await;
        let profile = touched(
            ItemKind::PrintProfile,
            catalogue.print_profile,
            "DESK-FOOT v1 · Bambu Lab P1S · 0.4 mm",
            &[
                (ItemKind::PrintedPiece, catalogue.printed_piece),
                (ItemKind::PrintedPieceVersion, catalogue.printed_piece_version),
            ],
            None,
        );

        assert_deletion_impact_contract::<PrintedPiece>(
            &mut database,
            None,
            PrintedPieceId(catalogue.printed_piece),
            &[
                DeletionImpact {
                    takes: vec![Item {
                        kind: profile.kind,
                        id: profile.id,
                        label: profile.label,
                        parents: profile.parents,
                    }],
                    ..touched(
                        ItemKind::PrintedPieceVersion,
                        catalogue.printed_piece_version,
                        "DESK-FOOT v1",
                        &[(ItemKind::PrintedPiece, catalogue.printed_piece)],
                        None,
                    )
                },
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
}
