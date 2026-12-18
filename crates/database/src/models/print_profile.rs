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
    Apply, Child, ChildRepository, Connection, Entity, Error, Executor, Handle, Identity, ReadOnlyRepository, Record,
    Repository, Scoped, SqlCompat,
    handle::AsRepository,
    models::{MachineModelId, PrintedPieceId, PrintedPieceVersionId},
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
    /// Only profiles of versions belonging to this piece.
    pub printed_piece: Option<PrintedPieceId>,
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
             AND ($5::bigint IS NULL OR EXISTS (SELECT FROM printed_piece_versions \
                 WHERE id = print_profiles.printed_piece_version_id AND printed_piece_id = $5)) \
             ORDER BY printed_piece_version_id, machine_model_id, nozzle_diameter LIMIT $3 OFFSET $4",
        )
        .bind(filter.printed_piece_version)
        .bind(ids)
        .bind(size.map(|size| size.get().to_sql()))
        .bind(offset.to_sql())
        .bind(filter.printed_piece)
    }
}

impl PrintProfileFilter {
    /// The profiles of the version `printed_piece_version_id`.
    pub fn from_printed_piece_version(printed_piece_version_id: PrintedPieceVersionId) -> Self {
        Self {
            printed_piece_version: Some(printed_piece_version_id),
            ..Self::default()
        }
    }
}

impl From<(PrintedPieceId, PrintedPieceVersionId)> for PrintProfileFilter {
    fn from((piece, version): (PrintedPieceId, PrintedPieceVersionId)) -> Self {
        Self {
            printed_piece: Some(piece),
            printed_piece_version: Some(version),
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

impl Child for PrintProfile {
    type Parent = (PrintedPieceId, PrintedPieceVersionId);
}

impl<C: Connection> ChildRepository<PrintProfile> for Scoped<'_, C, PrintProfile> {
    type New = NewPrintProfile;

    async fn find(&mut self) -> Result<Vec<Record<PrintProfile>>, Error> {
        self.connection
            .repository::<PrintProfile>()
            .find(self.parent.into())
            .await
    }

    async fn fetch_by_id(&mut self, id: PrintProfileId) -> Result<Record<PrintProfile>, Error> {
        PrintProfile::query(self.parent.into(), Some(&[id]), 0, None)
            .fetch_optional(self.connection.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn insert(&mut self, new: &NewPrintProfile) -> Result<Record<PrintProfile>, Error> {
        self.connection
            .repository::<PrintProfile>()
            .insert_under(Some(self.parent.0), self.parent.1, new)
            .await
    }

    async fn update(&mut self, id: PrintProfileId, patch: PrintProfilePatch) -> Result<Record<PrintProfile>, Error> {
        self.connection
            .repository::<PrintProfile>()
            .apply_patch(Some(self.parent), id, patch)
            .await
    }

    async fn replace(&mut self, id: PrintProfileId, replacement_id: PrintProfileId) -> Result<(), Error> {
        let pair = sqlx::query_scalar(
            "SELECT p.id FROM print_profiles p JOIN printed_piece_versions v ON v.id = p.printed_piece_version_id \
            WHERE p.id IN ($1, $2) AND v.printed_piece_id = $3 AND v.id = $4 ORDER BY p.id FOR UPDATE OF p",
        )
        .bind(id)
        .bind(replacement_id)
        .bind(self.parent.0)
        .bind(self.parent.1);

        self.replace_unreferenced(id, replacement_id, pair).await
    }

    /// Deletes the profile `id` of the version `printed_piece_version_id` of the piece `printed_piece_id` as
    /// [`Repository::delete`] does. Fails with [`Error::NotFound`] for another version's profile.
    async fn delete(&mut self, id: PrintProfileId) -> Result<(), Error> {
        let (printed_piece_id, printed_piece_version_id) = self.parent;
        let result = sqlx::query(
            "DELETE FROM print_profiles USING printed_piece_versions \
             WHERE print_profiles.id = $1 AND printed_piece_version_id = $2 \
             AND printed_piece_versions.id = $2 AND printed_piece_id = $3",
        )
        .bind(id)
        .bind(printed_piece_version_id)
        .bind(printed_piece_id)
        .execute(self.connection.executor())
        .await?;

        if result.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        Ok(())
    }
}

impl<C: Connection> Handle<'_, C, PrintProfile, AsRepository> {
    /// Stores a new profile of a version. Fails with [`Error::UniqueViolation`] when the version has a profile for its
    /// machine model and nozzle diameter, and [`Error::ForeignKeyViolation`] when the version or the machine model does
    /// not exist.
    async fn insert_under(
        mut self,
        piece_id: Option<PrintedPieceId>,
        printed_piece_version_id: PrintedPieceVersionId,
        new: &NewPrintProfile,
    ) -> Result<Record<PrintProfile>, Error> {
        let profile = PrintProfile {
            printed_piece_version_id,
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
             SELECT id, $2, $3, $4, $5, $6, $7 FROM printed_piece_versions \
             WHERE id = $1 AND ($8::bigint IS NULL OR printed_piece_id = $8) RETURNING id",
        )
        .bind(profile.printed_piece_version_id)
        .bind(profile.machine_model_id)
        .bind(profile.nozzle_diameter)
        .bind(profile.printing_time)
        .bind(profile.filament_mass)
        .bind(profile.pieces_per_plate)
        .bind(profile.quality)
        .bind(piece_id)
        .fetch_optional(self.executor())
        .await?
        .ok_or(Error::NotFound)?;

        Ok(Record {
            id,
            data: profile.into_inner(),
        })
    }

    /// Changes the profile as [`Repository::update`] does. Fails as [`Repository::insert`] does too.
    async fn apply_patch(
        mut self,
        parent: Option<(PrintedPieceId, PrintedPieceVersionId)>,
        id: PrintProfileId,
        patch: PrintProfilePatch,
    ) -> Result<Record<PrintProfile>, Error> {
        let mut transaction = self.begin().await?;

        let (piece_id, version_id) = parent.unzip();

        let stored: PrintProfile = sqlx::query_as(
            "SELECT p.* FROM print_profiles p JOIN printed_piece_versions v ON v.id = p.printed_piece_version_id \
             WHERE p.id = $1 AND ($2::bigint IS NULL OR (v.printed_piece_id = $2 AND v.id = $3)) FOR UPDATE OF p",
        )
        .bind(id)
        .bind(piece_id)
        .bind(version_id)
        .fetch_optional(transaction.executor())
        .await?
        .ok_or(Error::NotFound)?;

        let profile = patch.apply(stored).validate()?;

        sqlx::query(
            "UPDATE print_profiles SET machine_model_id = $2, nozzle_diameter = $3, printing_time = $4, \
             filament_mass = $5, pieces_per_plate = $6, quality = $7 FROM printed_piece_versions v \
             WHERE print_profiles.id = $1 AND v.id = print_profiles.printed_piece_version_id \
             AND ($8::bigint IS NULL OR (v.printed_piece_id = $8 AND v.id = $9))",
        )
        .bind(id)
        .bind(profile.machine_model_id)
        .bind(profile.nozzle_diameter)
        .bind(profile.printing_time)
        .bind(profile.filament_mass)
        .bind(profile.pieces_per_plate)
        .bind(profile.quality)
        .bind(piece_id)
        .bind(version_id)
        .execute(transaction.executor())
        .await?;

        transaction.commit().await?;

        Ok(Record {
            id,
            data: profile.into_inner(),
        })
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
    async fn insert(
        &mut self,
        (version_id, new): &(PrintedPieceVersionId, NewPrintProfile),
    ) -> Result<Record<PrintProfile>, Error> {
        self.repository::<PrintProfile>()
            .insert_under(None, *version_id, new)
            .await
            .map_err(|error| match error {
                Error::NotFound => Error::ForeignKeyViolation,
                other => other,
            })
    }

    async fn update(&mut self, id: PrintProfileId, patch: PrintProfilePatch) -> Result<Record<PrintProfile>, Error> {
        self.repository::<PrintProfile>().apply_patch(None, id, patch).await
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
}
