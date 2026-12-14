//! The print profiles of printed piece versions, and their PostgreSQL storage.

use std::num::NonZeroUsize;

use acebau_unit::{Length, Mass, Time};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{
    FromRow, Postgres, Row,
    postgres::{PgArguments, PgRow},
    query::QueryAs,
};
use struct_patch::Patch;

use crate::{
    Apply, Connection, Entity, Error, Executor, Handle, Identity, ReadOnlyRepository, Record, Repository, SqlCompat,
    handle::AsRepository,
    models::{MachineModelId, PrintedPieceId, PrintedPieceVersionId},
    types::{NonBlank, Positive, Rating},
};

/// The identifier of a print profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct PrintProfileId(pub i64);

/// How a version of a printed piece prints on a machine model with a nozzle diameter. A version has one profile per
/// machine model and nozzle diameter.
#[derive(Debug, Clone, PartialEq, Eq, Patch, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[patch(attribute(cfg_attr(
    feature = "serde",
    serde_with::apply(
        Option<_> => #[serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")],
    )
)))]
#[patch(attribute(cfg_attr(
    feature = "utoipa",
    serde_with::apply(
        Option<_> => #[schema(nullable = false)],
    )
)))]
#[patch(attribute(derive(Debug, Default, PartialEq)))]
#[patch(attribute(cfg_attr(feature = "serde", derive(Deserialize))))]
#[patch(attribute(cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))))]
pub struct PrintProfile {
    /// The version it describes; it never changes.
    #[patch(skip)]
    pub printed_piece_version_id: PrintedPieceVersionId,
    pub machine_model_id: MachineModelId,
    pub nozzle_diameter: Positive<Length>,
    /// How long printing one piece takes.
    pub printing_time: Positive<Time>,
    /// The filament one piece takes.
    pub filament_mass: Positive<Mass>,
    /// The most pieces a plate holds.
    #[cfg_attr(feature = "utoipa", schema(value_type = i32, minimum = 1))]
    pub pieces_per_plate: Positive<i32>,
    /// How well the piece comes out, from 1 to 5 stars.
    pub quality: Rating,
}

/// A print profile to add to a version, which the route adding it names.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct NewPrintProfile {
    pub machine_model_id: MachineModelId,
    pub nozzle_diameter: Positive<Length>,
    pub printing_time: Positive<Time>,
    pub filament_mass: Positive<Mass>,
    /// The most pieces a plate holds, 1 when left out.
    #[cfg_attr(
        feature = "serde",
        serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")
    )]
    #[cfg_attr(feature = "utoipa", schema(nullable = false, value_type = Option<i32>, minimum = 1))]
    pub pieces_per_plate: Option<Positive<i32>>,
    pub quality: Rating,
}

/// Which print profiles to find: every one, or only those of a version.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PrintProfileFilter {
    /// Only the profiles of the version with this identifier.
    pub printed_piece_version: Option<PrintedPieceVersionId>,
}

/// A print profile of a machine model, named by the printed piece and version it belongs to.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct MachineModelPrintProfile {
    pub id: PrintProfileId,
    /// The reference of the printed piece.
    pub printed_piece_reference: NonBlank,
    /// The number of the version, among the piece's versions.
    #[cfg_attr(feature = "utoipa", schema(value_type = i32, minimum = 1))]
    pub version_number: Positive<i32>,
}

/// The print profiles of a printed piece's current version, read beside the piece: how many there are and the best.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentProfiles {
    pub count: usize,
    /// The best rated profile, then the fastest; none without profiles.
    pub best: Option<Record<PrintProfile>>,
}

impl Identity for PrintProfile {
    type Id = PrintProfileId;
}

impl Entity for PrintProfile {
    type New = (PrintedPieceVersionId, NewPrintProfile);
    type Patch = PrintProfilePatch;
}

impl PrintProfile {
    /// The query reading, by version, machine model and nozzle diameter, the profiles `filter` keeps, only those of
    /// `ids` when set, and at most `size` of them from the `offset`-th when set.
    fn query(
        filter: PrintProfileFilter,
        ids: Option<&[PrintProfileId]>,
        offset: usize,
        size: Option<NonZeroUsize>,
    ) -> QueryAs<'_, Postgres, Record<Self>, PgArguments> {
        sqlx::query_as(
            "SELECT * FROM print_profiles \
             WHERE ($1::bigint IS NULL OR printed_piece_version_id = $1) AND ($2::bigint[] IS NULL OR id = ANY($2)) \
             ORDER BY printed_piece_version_id, machine_model_id, nozzle_diameter LIMIT $3 OFFSET $4",
        )
        .bind(filter.printed_piece_version)
        .bind(ids)
        .bind(size.map(|size| size.get().to_sql()))
        .bind(offset.to_sql())
    }
}

impl PrintProfileFilter {
    /// The profiles of the version `printed_piece_version_id`.
    pub fn from_printed_piece_version(printed_piece_version_id: PrintedPieceVersionId) -> Self {
        Self {
            printed_piece_version: Some(printed_piece_version_id),
        }
    }
}

impl FromRow<'_, PgRow> for CurrentProfiles {
    /// Reads the `profile_count` column and the best profile from the columns prefixed `best_`, null without one.
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        let count: i64 = row.try_get("profile_count")?;
        let best_id: Option<PrintProfileId> = row.try_get("best_id")?;

        let best = match best_id {
            None => None,
            Some(id) => Some(Record {
                id,
                data: PrintProfile {
                    printed_piece_version_id: row.try_get("best_printed_piece_version_id")?,
                    machine_model_id: row.try_get("best_machine_model_id")?,
                    nozzle_diameter: row.try_get("best_nozzle_diameter")?,
                    printing_time: row.try_get("best_printing_time")?,
                    filament_mass: row.try_get("best_filament_mass")?,
                    pieces_per_plate: row.try_get("best_pieces_per_plate")?,
                    quality: row.try_get("best_quality")?,
                },
            }),
        };

        Ok(Self {
            count: usize::try_from(count).map_err(|error| sqlx::Error::Decode(error.into()))?,
            best,
        })
    }
}

impl<C: Connection> Handle<'_, C, PrintProfile, AsRepository> {
    /// The profiles of the machine model `machine_model_id`, by printed piece reference then version number; none for
    /// an unknown model.
    pub async fn of_machine_model(
        mut self,
        machine_model_id: MachineModelId,
    ) -> Result<Vec<MachineModelPrintProfile>, Error> {
        Ok(sqlx::query_as(
            "SELECT print_profiles.id, printed_pieces.reference AS printed_piece_reference, \
             printed_piece_versions.number AS version_number FROM print_profiles \
             JOIN printed_piece_versions ON printed_piece_versions.id = print_profiles.printed_piece_version_id \
             JOIN printed_pieces ON printed_pieces.id = printed_piece_versions.printed_piece_id \
             WHERE print_profiles.machine_model_id = $1 \
             ORDER BY printed_pieces.reference, printed_piece_versions.number, print_profiles.id",
        )
        .bind(machine_model_id)
        .fetch_all(self.executor())
        .await?)
    }

    /// Gives the version `to` a copy of each profile of the version `from`.
    pub(super) async fn copy_all(
        mut self,
        from: PrintedPieceVersionId,
        to: PrintedPieceVersionId,
    ) -> Result<(), Error> {
        sqlx::query(
            "INSERT INTO print_profiles \
             (printed_piece_version_id, machine_model_id, nozzle_diameter, printing_time, filament_mass, \
             pieces_per_plate, quality) \
             SELECT $2, machine_model_id, nozzle_diameter, printing_time, filament_mass, pieces_per_plate, quality \
             FROM print_profiles WHERE printed_piece_version_id = $1 ORDER BY id",
        )
        .bind(from)
        .bind(to)
        .execute(self.executor())
        .await?;

        Ok(())
    }

    /// Changes the profile `id` of the version `printed_piece_version_id` of the piece `printed_piece_id` as
    /// [`Repository::update`] does. Fails with [`Error::NotFound`] for another version's profile.
    pub async fn update_of(
        mut self,
        printed_piece_id: PrintedPieceId,
        printed_piece_version_id: PrintedPieceVersionId,
        id: PrintProfileId,
        patch: PrintProfilePatch,
    ) -> Result<Record<PrintProfile>, Error> {
        let mut transaction = self.begin().await?;

        sqlx::query_scalar::<_, PrintProfileId>(
            "SELECT print_profiles.id FROM print_profiles \
             JOIN printed_piece_versions ON printed_piece_versions.id = print_profiles.printed_piece_version_id \
             WHERE print_profiles.id = $1 AND printed_piece_version_id = $2 AND printed_piece_id = $3 \
             FOR UPDATE OF print_profiles",
        )
        .bind(id)
        .bind(printed_piece_version_id)
        .bind(printed_piece_id)
        .fetch_optional(transaction.executor())
        .await?
        .ok_or(Error::NotFound)?;

        let record = transaction.repository::<PrintProfile>().update(id, patch).await?;

        transaction.commit().await?;

        Ok(record)
    }

    /// Deletes the profile `id` of the version `printed_piece_version_id` of the piece `printed_piece_id` as
    /// [`Repository::delete`] does. Fails with [`Error::NotFound`] for another version's profile.
    pub async fn delete_of(
        mut self,
        printed_piece_id: PrintedPieceId,
        printed_piece_version_id: PrintedPieceVersionId,
        id: PrintProfileId,
    ) -> Result<(), Error> {
        let result = sqlx::query(
            "DELETE FROM print_profiles USING printed_piece_versions \
             WHERE print_profiles.id = $1 AND printed_piece_version_id = $2 \
             AND printed_piece_versions.id = $2 AND printed_piece_id = $3",
        )
        .bind(id)
        .bind(printed_piece_version_id)
        .bind(printed_piece_id)
        .execute(self.executor())
        .await?;

        if result.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        Ok(())
    }
}

impl<C: Connection> ReadOnlyRepository<PrintProfile> for C {
    type Filter = PrintProfileFilter;

    async fn find(&mut self, filter: PrintProfileFilter) -> Result<Vec<Record<PrintProfile>>, Error> {
        Ok(PrintProfile::query(filter, None, 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn fetch_by_id(&mut self, id: PrintProfileId) -> Result<Record<PrintProfile>, Error> {
        PrintProfile::query(PrintProfileFilter::default(), Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[PrintProfileId]) -> Result<Vec<Record<PrintProfile>>, Error> {
        Ok(PrintProfile::query(PrintProfileFilter::default(), Some(ids), 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar("SELECT count(*) FROM print_profiles")
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<PrintProfile>>, Error> {
        Ok(
            PrintProfile::query(PrintProfileFilter::default(), None, offset, Some(size))
                .fetch_all(self.executor())
                .await?,
        )
    }
}

impl<C: Connection> Repository<PrintProfile> for C {
    /// Stores a new profile of a version. Fails with [`Error::UniqueViolation`] when the version has a profile for its
    /// machine model and nozzle diameter, and [`Error::ForeignKeyViolation`] when the version or the machine model does
    /// not exist.
    async fn insert(
        &mut self,
        (printed_piece_version_id, new): &(PrintedPieceVersionId, NewPrintProfile),
    ) -> Result<Record<PrintProfile>, Error> {
        let profile = PrintProfile {
            printed_piece_version_id: *printed_piece_version_id,
            machine_model_id: new.machine_model_id,
            nozzle_diameter: new.nozzle_diameter,
            printing_time: new.printing_time,
            filament_mass: new.filament_mass,
            pieces_per_plate: new.pieces_per_plate.map_or_else(|| Positive::new(1), Ok)?,
            quality: new.quality,
        }
        .validate()?;

        let id = sqlx::query_scalar(
            "INSERT INTO print_profiles \
             (printed_piece_version_id, machine_model_id, nozzle_diameter, printing_time, filament_mass, \
             pieces_per_plate, quality) \
             VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
        )
        .bind(profile.printed_piece_version_id)
        .bind(profile.machine_model_id)
        .bind(profile.nozzle_diameter)
        .bind(profile.printing_time)
        .bind(profile.filament_mass)
        .bind(profile.pieces_per_plate)
        .bind(profile.quality)
        .fetch_one(self.executor())
        .await?;

        Ok(Record {
            id,
            data: profile.into_inner(),
        })
    }

    /// Changes the profile as [`Repository::update`] does. Fails as [`Repository::insert`] does too.
    async fn update(&mut self, id: PrintProfileId, patch: PrintProfilePatch) -> Result<Record<PrintProfile>, Error> {
        let mut transaction = self.begin().await?;

        let stored: PrintProfile = sqlx::query_as("SELECT * FROM print_profiles WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(transaction.executor())
            .await?
            .ok_or(Error::NotFound)?;

        let profile = patch.apply(stored).validate()?;

        sqlx::query(
            "UPDATE print_profiles SET machine_model_id = $2, nozzle_diameter = $3, printing_time = $4, \
             filament_mass = $5, pieces_per_plate = $6, quality = $7 WHERE id = $1",
        )
        .bind(id)
        .bind(profile.machine_model_id)
        .bind(profile.nozzle_diameter)
        .bind(profile.printing_time)
        .bind(profile.filament_mass)
        .bind(profile.pieces_per_plate)
        .bind(profile.quality)
        .execute(transaction.executor())
        .await?;

        transaction.commit().await?;

        Ok(Record {
            id,
            data: profile.into_inner(),
        })
    }

    async fn delete(&mut self, id: PrintProfileId) -> Result<(), Error> {
        let result = sqlx::query("DELETE FROM print_profiles WHERE id = $1")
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
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database,
        models::{NewPrintedPiece, PrintedPiece},
        testing::{assert_repository_contract, name},
    };

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_repository_contract(pool: PgPool) {
        let mut database = Database::from(pool);

        let piece = NewPrintedPiece {
            reference: name("ONDRA-SOCLE-M"),
            description: None,
            file_id: None,
        };

        let version_id = database
            .repository::<PrintedPiece>()
            .insert(&piece)
            .await
            .unwrap()
            .current_version_id;

        let machine_model_id = sqlx::query_scalar(
            "INSERT INTO machine_models (brand, name, power_consumption, average_lifetime) \
             VALUES ('Bambu Lab', 'P1S', 200, 78840000) RETURNING id",
        )
        .fetch_one(database.executor())
        .await
        .unwrap();

        assert_repository_contract::<PrintProfile, _, _>(
            &mut database,
            [600, 400, 200].map(|micrometres| {
                let new = NewPrintProfile {
                    machine_model_id,
                    nozzle_diameter: Positive::new(Length::new(micrometres)).unwrap(),
                    printing_time: Positive::new(Time::new(5040)).unwrap(),
                    filament_mass: Positive::new(Mass::new(70)).unwrap(),
                    pieces_per_plate: None,
                    quality: Rating::new(5).unwrap(),
                };
                let expected = PrintProfile {
                    printed_piece_version_id: version_id,
                    machine_model_id: new.machine_model_id,
                    nozzle_diameter: new.nozzle_diameter,
                    printing_time: new.printing_time,
                    filament_mass: new.filament_mass,
                    pieces_per_plate: Positive::new(1).unwrap(),
                    quality: new.quality,
                };

                ((version_id, new), expected)
            }),
            Clone::clone,
            || PrintProfilePatch {
                quality: Some(Rating::new(3).unwrap()),
                ..Default::default()
            },
            |row| row.quality = Rating::new(3).unwrap(),
            |row| &row.nozzle_diameter,
        )
        .await;
    }
}
