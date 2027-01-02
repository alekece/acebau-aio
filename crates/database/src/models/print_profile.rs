//! The print profiles of printed piece versions, and their PostgreSQL storage.

use acebau_unit::{Length, Mass, Time};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Row, postgres::PgRow};
use struct_patch::Patch;

use crate::{
    ChildOf, Connection, Entity, Error, Handle, Identity, PreviewDeletion, ReadOnlyRepository, Record, Replace,
    Repository, Validated,
    handle::AsRepository,
    models::{MachineModelId, PrintedPieceVersion, PrintedPieceVersionId},
    replacement::Replacement,
    repository::Update,
    types::{Positive, Rating},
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

/// The print profiles of a printed piece's current version, read beside the piece: how many there are and the best.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentProfiles {
    pub count: usize,
    /// The best rated profile, then the fastest; none without profiles.
    pub best: Option<Record<PrintProfile>>,
}

impl Identity for PrintProfile {
    type Id = PrintProfileId;

    const TABLE: &'static str = "print_profiles";
    const ORDER_BY: &'static str = "printed_piece_version_id, machine_model_id, nozzle_diameter";
}

impl Entity for PrintProfile {
    type Context = ();
    type New = (PrintedPieceVersionId, NewPrintProfile);
    type Patch = PrintProfilePatch;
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
}

impl ChildOf<PrintedPieceVersion> for PrintProfile {
    const PARENT_KEY: &'static str = "printed_piece_version_id";

    fn parent_id(&self) -> Option<PrintedPieceVersionId> {
        Some(self.printed_piece_version_id)
    }
}

impl<C: Connection> ReadOnlyRepository<PrintProfile> for C {
    type Filter = PrintProfileFilter;

    async fn find(&mut self, filter: PrintProfileFilter) -> Result<Vec<Record<PrintProfile>>, Error> {
        let records = sqlx::query_as(
            "SELECT * FROM print_profiles \
             WHERE ($1::bigint IS NULL OR printed_piece_version_id = $1) \
             ORDER BY printed_piece_version_id, machine_model_id, nozzle_diameter",
        )
        .bind(filter.printed_piece_version)
        .fetch_all(self.executor())
        .await?;

        Ok(records)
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
        .validate(&Default::default())?;

        let id = sqlx::query_scalar(
            "INSERT INTO print_profiles \
             (printed_piece_version_id, machine_model_id, nozzle_diameter, printing_time, filament_mass, \
             pieces_per_plate, quality) VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING id",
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

impl<C: Connection> Update<PrintProfile> for C {
    async fn update(
        &mut self,
        id: PrintProfileId,
        row: Validated<PrintProfile>,
    ) -> Result<Record<PrintProfile>, Error> {
        sqlx::query_as(
            "UPDATE print_profiles SET machine_model_id = $2, nozzle_diameter = $3, printing_time = $4, \
             filament_mass = $5, pieces_per_plate = $6, quality = $7 \
             WHERE id = $1 AND printed_piece_version_id = $8 RETURNING *",
        )
        .bind(id)
        .bind(row.machine_model_id)
        .bind(row.nozzle_diameter)
        .bind(row.printing_time)
        .bind(row.filament_mass)
        .bind(row.pieces_per_plate)
        .bind(row.quality)
        .bind(row.printed_piece_version_id)
        .fetch_optional(self.executor())
        .await?
        .ok_or(Error::NotFound)
    }
}

impl<C: Connection> PreviewDeletion<PrintProfile> for C {}

impl<C: Connection> Replace<PrintProfile> for C {
    /// Deletes the profile only if another profile of the same version can take its place.
    async fn replace(&mut self, id: PrintProfileId, replacement_id: PrintProfileId) -> Result<(), Error> {
        let mut transaction = self.begin().await?;

        let version_id = transaction
            .repository::<PrintProfile>()
            .fetch_by_id(id)
            .await?
            .printed_piece_version_id;

        let found = transaction
            .repository::<PrintProfile>()
            .child::<PrintedPieceVersion>(version_id)
            .lock(replacement_id);

        Replacement::check(id, replacement_id, found).await?;
        transaction.repository::<PrintProfile>().delete(id).await?;
        transaction.commit().await
    }
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database, Executor, ReplacementError,
        models::{NewPrintedPiece, PrintedPiece},
        testing::{assert_replacement_contract, assert_repository_contract, name, piece, store_catalogue},
    };

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_repository_contract(pool: PgPool) {
        let mut database = Database::from(pool);

        let piece = NewPrintedPiece {
            reference: name("ORBIT-SOCLE-M"),
            description: None,
            file_id: None,
            copy_print_profiles_from: None,
        };

        let version_id = database
            .repository::<PrintedPiece>()
            .insert(&piece)
            .await
            .unwrap()
            .current_version_id;

        let machine_model_id = sqlx::query_scalar(
            "INSERT INTO machine_models (brand, name, power_consumption, average_lifetime) \
             VALUES ('Bolt Lab', 'P200', 200, 78840000) RETURNING id",
        )
        .fetch_one(database.executor())
        .await
        .unwrap();

        assert_repository_contract::<PrintProfile, _, _>(
            &mut database,
            [600, 400, 200].map(|micrometres| {
                let new = NewPrintProfile {
                    machine_model_id,
                    nozzle_diameter: Positive::new(Length::from_micrometres(micrometres)).unwrap(),
                    printing_time: Positive::new(Time::from_seconds(5040)).unwrap(),
                    filament_mass: Positive::new(Mass::from_grams(70)).unwrap(),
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

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_profile_of_another_version_cannot_replace_the_original(pool: PgPool) {
        let mut database = Database::from(pool);
        let catalogue = store_catalogue(&mut database).await;
        let original = PrintProfileId(catalogue.print_profile);

        database
            .repository::<PrintedPiece>()
            .insert(&NewPrintedPiece {
                copy_print_profiles_from: Some(PrintedPieceVersionId(catalogue.printed_piece_version)),
                ..piece("ORBIT-SOCLE-M")
            })
            .await
            .unwrap();

        let profiles = database.repository::<PrintProfile>().fetch_all().await.unwrap();
        let other = profiles.iter().find(|profile| profile.id != original).unwrap().id;

        assert!(matches!(
            database.repository::<PrintProfile>().replace(original, other).await,
            Err(Error::Replacement(ReplacementError::Unknown))
        ));
        assert_eq!(
            database.repository::<PrintProfile>().fetch_all().await.unwrap(),
            profiles
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_replacement_keeps_its_profile_until_commit(pool: PgPool) {
        let mut database = Database::from(pool);

        let version_id = database
            .repository::<PrintedPiece>()
            .insert(&piece("ORBIT-SOCLE-M"))
            .await
            .unwrap()
            .current_version_id;

        let profiles: Vec<PrintProfileId> = sqlx::query_scalar(
            "WITH model AS (INSERT INTO machine_models (brand, name, power_consumption, average_lifetime) \
             VALUES ('Bolt Lab', 'P200', 200, 78840000) RETURNING id) \
             INSERT INTO print_profiles (printed_piece_version_id, machine_model_id, nozzle_diameter, printing_time, \
             filament_mass, pieces_per_plate, quality) \
             SELECT $1, model.id, diameter, 5040, 70, 1, 5 FROM model, unnest(ARRAY[400, 600]) AS diameter \
             RETURNING id",
        )
        .bind(version_id)
        .fetch_all(database.executor())
        .await
        .unwrap();

        let mut other = database.clone();
        let mut transaction = database.begin().await.unwrap();

        transaction
            .repository::<PrintProfile>()
            .child::<PrintedPieceVersion>(version_id)
            .replace(profiles[0], profiles[1])
            .await
            .unwrap();

        let lock = sqlx::query("SELECT id FROM print_profiles WHERE id = $1 FOR UPDATE NOWAIT")
            .bind(profiles[1])
            .execute(other.executor())
            .await;

        assert_eq!(
            lock.unwrap_err().as_database_error().unwrap().code().as_deref(),
            Some("55P03")
        );

        transaction.rollback().await.unwrap();

        assert_replacement_contract::<PrintProfile>(&mut database, profiles[0], profiles[1], PrintProfileId(999)).await;
    }
}
