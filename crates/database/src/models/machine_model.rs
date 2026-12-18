//! Printer machine models and their PostgreSQL storage.

use std::num::NonZeroUsize;

use acebau_unit::{Power, PricePerPeriod, Time};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::AssertSqlSafe;
use struct_patch::Patch;

use crate::{
    Apply, Connection, DeletionImpact, Entity, Error, Executor, Identity, IsolationLevel, ReadOnlyRepository, Record,
    Repository, SqlCompat, Transaction, Validated,
    impact::IMPACT_ITEMS_SQL,
    types::{NonBlank, NonNegative, Positive},
};

/// The identifier of a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct MachineModelId(pub i64);

/// A printer model machines are bought as, such as the Bambu Lab H2D. Prices exclude VAT.
#[derive(Debug, Clone, PartialEq, Eq, Patch, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[patch(attribute(cfg_attr(
    feature = "serde",
    serde_with::apply(
        Option<Option<_>> => #[serde(default, with = "::serde_with::rust::double_option")],
        Option<NonBlank> => #[serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")],
        Option<Positive<_>> => #[serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")],
    )
)))]
#[patch(attribute(cfg_attr(
    feature = "utoipa",
    serde_with::apply(
        Option<Option<_>> => #[schema(nullable = true)],
        Option<NonBlank> => #[schema(nullable = false)],
        Option<Positive<_>> => #[schema(nullable = false)],
    )
)))]
#[patch(attribute(derive(Debug, Default, PartialEq)))]
#[patch(attribute(cfg_attr(feature = "serde", derive(Deserialize))))]
#[patch(attribute(cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))))]
pub struct MachineModel {
    /// With the name, unique among machine models.
    pub brand: NonBlank,
    /// The name within the brand.
    pub name: NonBlank,
    /// The average power a machine of this model draws while printing, above 0.
    pub power_consumption: Positive<Power>,
    /// The printing hours a machine of this model is expected to last, above 0.
    pub average_lifetime: Positive<Time>,
    /// What a machine of this model costs to maintain, at least 0.
    #[cfg_attr(feature = "serde", serde(default))]
    pub maintenance_cost: Option<NonNegative<PricePerPeriod>>,
}

impl Identity for MachineModel {
    type Id = MachineModelId;
}

impl Entity for MachineModel {
    type Context = ();
    type New = Validated<Self>;
    type Effect = ();
}

impl<C: Connection> ReadOnlyRepository<MachineModel> for C {
    type Filter = ();

    async fn find(&mut self, (): ()) -> Result<Vec<Record<MachineModel>>, Error> {
        let records = sqlx::query_as("SELECT * FROM machine_models ORDER BY brand, name")
            .fetch_all(self.executor())
            .await?;

        Ok(records)
    }

    async fn fetch_by_id(&mut self, id: MachineModelId) -> Result<Record<MachineModel>, Error> {
        sqlx::query_as("SELECT * FROM machine_models WHERE id = $1")
            .bind(id)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[MachineModelId]) -> Result<Vec<Record<MachineModel>>, Error> {
        let records = sqlx::query_as("SELECT * FROM machine_models WHERE id = ANY($1) ORDER BY brand, name")
            .bind(ids)
            .fetch_all(self.executor())
            .await?;

        Ok(records)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar("SELECT count(*) FROM machine_models")
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<MachineModel>>, Error> {
        let records = sqlx::query_as("SELECT * FROM machine_models ORDER BY brand, name LIMIT $1 OFFSET $2")
            .bind(size.get().to_sql())
            .bind(offset.to_sql())
            .fetch_all(self.executor())
            .await?;

        Ok(records)
    }
}

impl Apply for MachineModel {
    type Patch = MachineModelPatch;

    async fn apply(self, patch: Self::Patch, _: &mut Transaction<'_>) -> Result<Self, Error> {
        let mut row = self;
        struct_patch::Patch::apply(&mut row, patch);
        Ok(row)
    }
}

impl<C: Connection> Repository<MachineModel> for C {
    async fn lock(&mut self, id: MachineModelId) -> Result<MachineModel, Error> {
        sqlx::query_as("SELECT * FROM machine_models WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn insert(&mut self, row: Validated<MachineModel>) -> Result<Record<MachineModel>, Error> {
        let mut transaction = self.begin().await?;
        let row = Repository::<MachineModel>::validate_row(&mut transaction, row.into_inner(), None).await?;
        let id = sqlx::query_scalar(
            "INSERT INTO machine_models (brand, name, power_consumption, average_lifetime, maintenance_cost) \
             VALUES ($1, $2, $3, $4, $5) RETURNING id",
        )
        .bind(&row.brand)
        .bind(&row.name)
        .bind(row.power_consumption)
        .bind(row.average_lifetime)
        .bind(row.maintenance_cost)
        .fetch_one(transaction.executor())
        .await?;
        transaction.commit().await?;

        Ok(Record {
            id,
            data: row.into_inner(),
        })
    }

    async fn update(
        &mut self,
        id: MachineModelId,
        row: Validated<MachineModel>,
    ) -> Result<(Record<MachineModel>, ()), Error> {
        let mut transaction = self.begin().await?;
        let row = Repository::<MachineModel>::validate_row(&mut transaction, row.into_inner(), None).await?;
        let query = "UPDATE machine_models SET \
                     brand = $2, \
                     name = $3, \
                     power_consumption = $4, \
                     average_lifetime = $5, \
                     maintenance_cost = $6 \
                     WHERE id = $1";
        let updated = sqlx::query(query)
            .bind(id)
            .bind(&row.brand)
            .bind(&row.name)
            .bind(row.power_consumption)
            .bind(row.average_lifetime)
            .bind(row.maintenance_cost)
            .execute(transaction.executor())
            .await?;

        if updated.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        transaction.commit().await?;

        Ok((
            Record {
                id,
                data: row.into_inner(),
            },
            (),
        ))
    }

    async fn delete(&mut self, id: MachineModelId) -> Result<(), Error> {
        let result = sqlx::query("DELETE FROM machine_models WHERE id = $1")
            .bind(id)
            .execute(self.executor())
            .await?;

        if result.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        Ok(())
    }

    /// Its machines and the print profiles for it, each naming `machine_model_id`.
    async fn deletion_impact(&mut self, id: MachineModelId) -> Result<Vec<DeletionImpact>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;

        transaction.repository::<MachineModel>().ensure_exists(id).await?;

        let rows = sqlx::query_as(AssertSqlSafe(format!(
            "WITH {IMPACT_ITEMS_SQL} SELECT items.*, 'deleted' AS effect, 'machine_model_id' AS field \
             FROM impact_items AS items JOIN machines ON items.kind = 'machine' AND items.id = machines.id \
             WHERE machines.machine_model_id = $1 \
             UNION ALL SELECT items.*, 'deleted', 'machine_model_id' FROM impact_items AS items \
             JOIN print_profiles AS profiles ON items.kind = 'print_profile' AND items.id = profiles.id \
             WHERE profiles.machine_model_id = $1 \
             ORDER BY kind, label, id",
        )))
        .bind(id)
        .fetch_all(transaction.executor())
        .await?;

        transaction.commit().await?;

        Ok(DeletionImpact::from_rows(rows))
    }

    /// Gives its machines and the print profiles for it the replacement model, then deletes it. Fails with
    /// [`ReplacementError::Duplicates`](crate::ReplacementError::Duplicates) naming its print profiles for a piece version and nozzle diameter the
    /// replacement already has a profile for.
    async fn replace(&mut self, id: MachineModelId, replacement_id: MachineModelId) -> Result<(), Error> {
        let mut transaction = self.begin().await?;

        let replacement = transaction
            .repository::<MachineModel>()
            .replacement(id, replacement_id)
            .await?;

        replacement
            .refuse_duplicates(
                transaction.executor(),
                AssertSqlSafe(format!(
                    "WITH {IMPACT_ITEMS_SQL} SELECT items.* FROM impact_items AS items \
                     JOIN print_profiles AS profiles ON items.kind = 'print_profile' AND items.id = profiles.id \
                     WHERE profiles.machine_model_id = $1 AND EXISTS ( \
                         SELECT FROM print_profiles AS kept WHERE kept.machine_model_id = $2 \
                         AND kept.printed_piece_version_id = profiles.printed_piece_version_id \
                         AND kept.nozzle_diameter = profiles.nozzle_diameter \
                     ) \
                     ORDER BY label, id",
                )),
            )
            .await?;

        for query in [
            "UPDATE machines SET machine_model_id = $2 WHERE machine_model_id = $1",
            "UPDATE print_profiles SET machine_model_id = $2 WHERE machine_model_id = $1",
        ] {
            sqlx::query(query)
                .bind(id)
                .bind(replacement_id)
                .execute(transaction.executor())
                .await?;
        }

        transaction.repository::<MachineModel>().delete(id).await?;
        transaction.commit().await?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[cfg(feature = "serde")]
    use rust_decimal::dec;
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database, ItemKind, ReferenceField, ReplacementError,
        testing::{
            assert_deletion_impact_contract, assert_replacement_contract, assert_repository_contract, name,
            store_catalogue, touched, validated,
        },
    };

    #[cfg(feature = "serde")]
    #[test]
    fn models_deserialize_only_when_valid_with_maintenance_defaulting_to_none() {
        let model: MachineModel = serde_json::from_str(
            r#"{"brand": " Bambu Lab ", "name": " H2D ", "power_consumption": "200", "average_lifetime": "78840000"}"#,
        )
        .unwrap();

        assert_eq!(model.brand.as_str(), "Bambu Lab");
        assert_eq!(model.name.as_str(), "H2D");
        assert_eq!(*model.power_consumption, Power::from_kilowatts(dec!(0.2)));
        assert_eq!(*model.average_lifetime, Time::from_hours(21_900));
        assert_eq!(model.maintenance_cost, None);

        for invalid in [
            r#"{"brand": " ", "name": "H2D", "power_consumption": "1", "average_lifetime": "1"}"#,
            r#"{"brand": "a", "name": "H2D", "power_consumption": "0", "average_lifetime": "1"}"#,
            r#"{"brand": "a", "name": "H2D", "power_consumption": "1", "average_lifetime": "-1"}"#,
            r#"{"brand": "a", "name": "H2D", "power_consumption": "1", "average_lifetime": "1", "maintenance_cost": "-1"}"#,
        ] {
            assert!(serde_json::from_str::<MachineModel>(invalid).is_err(), "{invalid}");
        }
    }

    #[cfg(feature = "serde")]
    #[test]
    fn patches_hold_only_the_fields_sent_each_validated() {
        let patch: MachineModelPatch = serde_json::from_str(r#"{"maintenance_cost": "165"}"#).unwrap();

        assert_eq!(
            patch,
            MachineModelPatch {
                maintenance_cost: Some(Some(
                    NonNegative::new(PricePerPeriod::from_euros_per_year(165)).unwrap()
                )),
                ..MachineModelPatch::default()
            }
        );
        assert!(serde_json::from_str::<MachineModelPatch>(r#"{"power_consumption": "0"}"#).is_err());
        assert!(serde_json::from_str::<MachineModelPatch>(r#"{"power_consumption": null}"#).is_err());
        assert_eq!(
            serde_json::from_str::<MachineModelPatch>(r#"{"maintenance_cost": null}"#)
                .unwrap()
                .maintenance_cost,
            Some(None)
        );
    }

    fn model(label: &str) -> MachineModel {
        MachineModel {
            brand: name("Bambu Lab"),
            name: name(label),
            power_consumption: Positive::new(Power::from_watts(100)).unwrap(),
            average_lifetime: Positive::new(Time::from_hours(500)).unwrap(),
            maintenance_cost: None,
        }
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_repository_contract(pool: PgPool) {
        assert_repository_contract::<MachineModel, _, _>(
            &mut Database::from(pool),
            ["A1", "P1S", "H2D"].map(|label| validated(model(label))),
            Clone::clone,
            || MachineModelPatch {
                name: Some(name("X1")),
                ..Default::default()
            },
            |row| row.name = name("X1"),
            |row| &row.name,
        )
        .await;
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn deleting_a_model_takes_its_machines_and_print_profiles(pool: PgPool) {
        let mut database = Database::from(pool);
        let catalogue = store_catalogue(&mut database).await;

        assert_deletion_impact_contract::<MachineModel>(
            &mut database,
            Some(MachineModelId(2)),
            MachineModelId(1),
            &[
                touched(
                    ItemKind::Machine,
                    catalogue.machine,
                    "Bambi",
                    &[],
                    Some(ReferenceField::MachineModelId),
                ),
                touched(
                    ItemKind::PrintProfile,
                    catalogue.print_profile,
                    "DESK-FOOT v1 · Bambu Lab P1S · 0.4 mm",
                    &[
                        (ItemKind::PrintedPiece, catalogue.printed_piece),
                        (ItemKind::PrintedPieceVersion, catalogue.printed_piece_version),
                    ],
                    Some(ReferenceField::MachineModelId),
                ),
            ],
        )
        .await;
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_replacement_takes_the_machines_and_print_profiles_of_a_deleted_model(pool: PgPool) {
        let mut database = Database::from(pool);

        store_catalogue(&mut database).await;
        assert_replacement_contract::<MachineModel>(
            &mut database,
            MachineModelId(1),
            MachineModelId(2),
            MachineModelId(999),
        )
        .await;
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_replacement_with_a_profile_for_the_same_piece_version_and_nozzle_is_refused(pool: PgPool) {
        let mut database = Database::from(pool);
        let catalogue = store_catalogue(&mut database).await;

        sqlx::query(
            "INSERT INTO print_profiles (printed_piece_version_id, machine_model_id, nozzle_diameter, printing_time, \
             filament_mass, pieces_per_plate, quality) VALUES ($1, 2, 400, 1, 1, 1, 1)",
        )
        .bind(catalogue.printed_piece_version)
        .execute(database.executor())
        .await
        .unwrap();

        let error = database
            .repository::<MachineModel>()
            .replace(MachineModelId(1), MachineModelId(2))
            .await
            .unwrap_err();

        let Error::Replacement(ReplacementError::Duplicates(duplicates)) = error else {
            panic!("{error:?}")
        };

        assert_eq!(
            duplicates.iter().map(|item| (item.kind, item.id)).collect::<Vec<_>>(),
            [(ItemKind::PrintProfile, catalogue.print_profile)]
        );
        assert_eq!(
            database
                .repository::<MachineModel>()
                .deletion_impact(MachineModelId(1))
                .await
                .unwrap()
                .len(),
            2,
            "a refused replacement changes nothing"
        );
    }
}
