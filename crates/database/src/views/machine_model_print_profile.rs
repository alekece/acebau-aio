//! The print profiles of machine models, named by the printed pieces they print.

#[cfg(feature = "serde")]
use serde::Serialize;

use crate::{
    Connection, Error, View,
    models::{MachineModelId, PrintProfileId},
    types::{NonBlank, Positive},
};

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

/// Which print profiles to find: every one, or only those of a machine model.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct MachineModelPrintProfileFilter {
    pub machine_model_id: Option<MachineModelId>,
}

impl<C: Connection> View<MachineModelPrintProfile> for C {
    type Filter = MachineModelPrintProfileFilter;

    /// The profiles `filter` keeps, by printed piece reference then version number; none for an unknown model.
    async fn find(&mut self, filter: MachineModelPrintProfileFilter) -> Result<Vec<MachineModelPrintProfile>, Error> {
        let profiles = sqlx::query_as(
            "SELECT print_profiles.id, printed_pieces.reference AS printed_piece_reference, \
             printed_piece_versions.number AS version_number FROM print_profiles \
             JOIN printed_piece_versions ON printed_piece_versions.id = print_profiles.printed_piece_version_id \
             JOIN printed_pieces ON printed_pieces.id = printed_piece_versions.printed_piece_id \
             WHERE $1::bigint IS NULL OR print_profiles.machine_model_id = $1 \
             ORDER BY printed_pieces.reference, printed_piece_versions.number, print_profiles.id",
        )
        .bind(filter.machine_model_id)
        .fetch_all(self.executor())
        .await?;

        Ok(profiles)
    }
}

#[cfg(test)]
mod tests {
    use acebau_unit::{Length, Mass, Time};
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database, Executor,
        models::{NewPrintProfile, PrintProfile, PrintedPiece},
        testing::{assert_view_contract, name, piece},
        types::Rating,
    };

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_view_contract(pool: PgPool) {
        let mut database = Database::from(pool);

        let [small, large]: [MachineModelId; 2] = sqlx::query_scalar(
            "INSERT INTO machine_models (brand, name, power_consumption, average_lifetime) \
             VALUES ('Fabrova', 'Mini', 120, 78840000), ('Fabrova', 'Maxi', 300, 78840000) RETURNING id",
        )
        .fetch_all(database.executor())
        .await
        .unwrap()
        .try_into()
        .unwrap();

        let mut version_ids = Vec::new();

        for reference in ["VASE-B", "VASE-A"] {
            let stored = database
                .repository::<PrintedPiece>()
                .insert(&piece(reference))
                .await
                .unwrap();

            version_ids.push(stored.current_version_id);
        }

        let mut profiles = Vec::new();

        for (version_id, reference, machine_model_id) in [
            (version_ids[0], "VASE-B", small),
            (version_ids[1], "VASE-A", large),
            (version_ids[1], "VASE-A", small),
        ] {
            let new = NewPrintProfile {
                machine_model_id,
                nozzle_diameter: Positive::new(Length::from_micrometres(400)).unwrap(),
                printing_time: Positive::new(Time::from_seconds(3600)).unwrap(),
                filament_mass: Positive::new(Mass::from_grams(50)).unwrap(),
                pieces_per_plate: None,
                quality: Rating::new(4).unwrap(),
            };

            let id = database
                .repository::<PrintProfile>()
                .insert(&(version_id, new))
                .await
                .unwrap()
                .id;

            profiles.push(MachineModelPrintProfile {
                id,
                printed_piece_reference: name(reference),
                version_number: Positive::new(1).unwrap(),
            });
        }

        let [vase_b_small, vase_a_large, vase_a_small] = profiles.try_into().unwrap();

        let filter = MachineModelPrintProfileFilter {
            machine_model_id: Some(small),
        };

        assert_view_contract(
            &mut database,
            &[vase_a_large.clone(), vase_a_small.clone(), vase_b_small.clone()],
            filter,
            &[vase_a_small, vase_b_small],
        )
        .await;
    }
}
