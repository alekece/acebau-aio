//! Environments and their PostgreSQL storage.

use std::num::NonZeroUsize;

use acebau_unit::{PricePerEnergy, PricePerPeriod, PricePerTime, Scalar};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::AssertSqlSafe;
use struct_patch::Patch;

use crate::{
    Apply, Connection, DeletionImpact, Entity, Error, Executor, Handle, Identity, IsolationLevel, Item,
    ReadOnlyRepository, Record, ReplacementError, Repository, SqlCompat, Transaction, Validated,
    handle::AsRepository,
    impact::{IMPACT_ITEMS_SQL, ItemRow},
    models::{ProductId, ProductVersion, ProductVersionId},
    types::{NonBlank, NonNegative, Percentage},
};

/// Why an environment breaks one of its own rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum EnvironmentError {
    /// Its machines would never print.
    #[error("the usage is 0")]
    ZeroUsage,
}

/// The identifier of an environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct EnvironmentId(pub i64);

/// A place machines run in, such as the home workshop. Prices exclude VAT.
#[derive(Debug, Clone, PartialEq, Eq, Patch, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[patch(attribute(cfg_attr(
    feature = "serde",
    serde_with::apply(
        Option<Option<_>> => #[serde(default, with = "::serde_with::rust::double_option")],
        Option<NonBlank> => #[serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")],
        Option<NonNegative<_>> => #[serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")],
        Option<Percentage> => #[serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")],
    )
)))]
#[patch(attribute(cfg_attr(
    feature = "utoipa",
    serde_with::apply(
        Option<Option<_>> => #[schema(nullable = true)],
        Option<NonBlank> => #[schema(nullable = false)],
        Option<NonNegative<_>> => #[schema(nullable = false)],
        Option<Percentage> => #[schema(nullable = false)] #[doc = "The share of time its machines are expected to print, above 0 and at most 1."],
    )
)))]
#[patch(attribute(derive(Debug, Default, PartialEq)))]
#[patch(attribute(cfg_attr(feature = "serde", derive(Deserialize))))]
#[patch(attribute(cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))))]
pub struct Environment {
    /// Unique among environments.
    pub name: NonBlank,
    /// What electricity costs there, at least 0.
    pub electricity_price: NonNegative<PricePerEnergy>,
    /// The share of time its machines are expected to print, above 0 and at most 1.
    pub usage: Percentage,
    /// Costs of the place, such as rent, shared across its machines' printing hours, at least 0.
    #[cfg_attr(feature = "serde", serde(default))]
    pub fixed_costs: Option<NonNegative<PricePerPeriod>>,
    /// What an hour of work costs for the people who work there, at least 0.
    pub labour_rate: NonNegative<PricePerTime>,
}

impl Identity for Environment {
    type Id = EnvironmentId;
}

impl Entity for Environment {
    type Context = ();
    type New = Validated<Self>;
    type Effect = ();

    /// Rejects a usage of 0: machines that never print have no hourly cost.
    fn validate(self, _: &Self::Context) -> Result<Validated<Self>, Error> {
        if *self.usage == Scalar::default() {
            return Err(EnvironmentError::ZeroUsage.into());
        }

        Ok(Validated::new(self))
    }
}

impl<C: Connection> ReadOnlyRepository<Environment> for C {
    type Filter = ();

    async fn find(&mut self, (): ()) -> Result<Vec<Record<Environment>>, Error> {
        let records = sqlx::query_as("SELECT * FROM environments ORDER BY name")
            .fetch_all(self.executor())
            .await?;

        Ok(records)
    }

    async fn fetch_by_id(&mut self, id: EnvironmentId) -> Result<Record<Environment>, Error> {
        sqlx::query_as("SELECT * FROM environments WHERE id = $1")
            .bind(id)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[EnvironmentId]) -> Result<Vec<Record<Environment>>, Error> {
        let records = sqlx::query_as("SELECT * FROM environments WHERE id = ANY($1) ORDER BY name")
            .bind(ids)
            .fetch_all(self.executor())
            .await?;

        Ok(records)
    }

    async fn count(&mut self) -> Result<usize, Error> {
        let count = sqlx::query_scalar("SELECT count(*) FROM environments")
            .fetch_one(self.executor())
            .await?;

        usize::from_sql(count)
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<Environment>>, Error> {
        let records = sqlx::query_as("SELECT * FROM environments ORDER BY name LIMIT $1 OFFSET $2")
            .bind(size.get().to_sql())
            .bind(offset.to_sql())
            .fetch_all(self.executor())
            .await?;

        Ok(records)
    }
}

impl Apply for Environment {
    type Patch = EnvironmentPatch;

    async fn apply(self, patch: Self::Patch, _: &mut Transaction<'_>) -> Result<Self, Error> {
        let mut row = self;
        struct_patch::Patch::apply(&mut row, patch);
        Ok(row)
    }
}

impl<C: Connection> Repository<Environment> for C {
    async fn lock(&mut self, id: EnvironmentId) -> Result<Environment, Error> {
        sqlx::query_as("SELECT * FROM environments WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn insert(&mut self, row: Validated<Environment>) -> Result<Record<Environment>, Error> {
        let mut transaction = self.begin().await?;
        let row = Repository::<Environment>::validate_row(&mut transaction, row.into_inner(), None).await?;
        let id = sqlx::query_scalar(
            "INSERT INTO environments (name, electricity_price, usage, fixed_costs, labour_rate) \
             VALUES ($1, $2, $3, $4, $5) RETURNING id",
        )
        .bind(&row.name)
        .bind(row.electricity_price)
        .bind(row.usage)
        .bind(row.fixed_costs)
        .bind(row.labour_rate)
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
        id: EnvironmentId,
        row: Validated<Environment>,
    ) -> Result<(Record<Environment>, ()), Error> {
        let mut transaction = self.begin().await?;
        let row = Repository::<Environment>::validate_row(&mut transaction, row.into_inner(), None).await?;
        let query = "UPDATE environments SET \
                     name = $2, \
                     electricity_price = $3, \
                     usage = $4, \
                     fixed_costs = $5, \
                     labour_rate = $6 \
                     WHERE id = $1";
        let updated = sqlx::query(query)
            .bind(id)
            .bind(&row.name)
            .bind(row.electricity_price)
            .bind(row.usage)
            .bind(row.fixed_costs)
            .bind(row.labour_rate)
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

    /// Deletes the environment for good, with its machines and the product versions made there, each as deleting the
    /// version does. Fails with [`ReplacementError::Required`] naming the versions made there that are the current
    /// version of a product with versions made elsewhere: another version of each must become current first.
    async fn delete(&mut self, id: EnvironmentId) -> Result<(), Error> {
        self.repository::<Environment>()
            .delete_with_removed_file_keys(id)
            .await?;

        Ok(())
    }

    /// Its machines and the product versions made there, each naming `environment_id`; a version takes its variants,
    /// and its product when every version of the product is made there.
    async fn deletion_impact(&mut self, id: EnvironmentId) -> Result<Vec<DeletionImpact>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;

        transaction.repository::<Environment>().ensure_exists(id).await?;

        let rows = sqlx::query_as(AssertSqlSafe(format!(
            "WITH {IMPACT_ITEMS_SQL} , versions AS (SELECT id, product_id FROM product_versions WHERE environment_id = $1) \
             SELECT NULL::text AS taker_kind, NULL::bigint AS taker_id, items.*, 'deleted' AS effect, \
             'environment_id' AS field \
             FROM impact_items AS items JOIN machines ON items.kind = 'machine' AND items.id = machines.id \
             WHERE machines.environment_id = $1 \
             UNION ALL SELECT NULL, NULL, items.*, 'deleted', 'environment_id' \
             FROM impact_items AS items JOIN versions ON items.kind = 'product_version' AND items.id = versions.id \
             UNION ALL SELECT 'product_version', versions.id, items.*, 'deleted', NULL FROM impact_items AS items \
             JOIN product_variants AS variants ON items.kind = 'product_variant' AND items.id = variants.id \
             JOIN versions ON versions.id = variants.product_version_id \
             UNION ALL SELECT 'product_version', versions.id, items.*, 'deleted', NULL \
             FROM impact_items AS items JOIN versions ON items.kind = 'product' AND items.id = versions.product_id \
             WHERE NOT EXISTS ( \
                 SELECT FROM product_versions AS others \
                 WHERE others.product_id = versions.product_id AND others.environment_id IS DISTINCT FROM $1 \
             ) \
             ORDER BY kind, label, id",
        )))
        .bind(id)
        .fetch_all(transaction.executor())
        .await?;

        transaction.commit().await?;

        Ok(DeletionImpact::from_rows(rows))
    }

    /// Gives its machines and the product versions made there the replacement environment, then deletes it.
    async fn replace(&mut self, id: EnvironmentId, replacement_id: EnvironmentId) -> Result<(), Error> {
        let mut transaction = self.begin().await?;

        transaction
            .repository::<Environment>()
            .replacement(id, replacement_id)
            .await?;

        for query in [
            "UPDATE machines SET environment_id = $2 WHERE environment_id = $1",
            "UPDATE product_versions SET environment_id = $2 WHERE environment_id = $1",
        ] {
            sqlx::query(query)
                .bind(id)
                .bind(replacement_id)
                .execute(transaction.executor())
                .await?;
        }

        transaction.repository::<Environment>().delete(id).await?;
        transaction.commit().await?;

        Ok(())
    }
}

impl<C: Connection> Handle<'_, C, Environment, AsRepository> {
    /// Deletes the environment as [`Repository::delete`] does and returns the storage keys of the files it removes.
    /// After the outermost transaction commits, check which keys are still kept before discarding contents.
    pub async fn delete_with_removed_file_keys(mut self, id: EnvironmentId) -> Result<Vec<String>, Error> {
        let mut transaction = self.begin().await?;

        sqlx::query("SELECT FROM environments WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(transaction.executor())
            .await?
            .ok_or(Error::NotFound)?;

        let rows: Vec<ItemRow> = sqlx::query_as(AssertSqlSafe(format!(
            "WITH {IMPACT_ITEMS_SQL} SELECT items.* FROM impact_items AS items \
             JOIN products ON items.kind = 'product_version' AND items.id = products.current_version_id \
             JOIN product_versions AS versions ON versions.id = products.current_version_id \
             WHERE versions.environment_id = $1 AND EXISTS ( \
                 SELECT FROM product_versions AS others \
                 WHERE others.product_id = products.id AND others.environment_id IS DISTINCT FROM $1 \
             ) \
             ORDER BY label, id",
        )))
        .bind(id)
        .fetch_all(transaction.executor())
        .await?;

        let current_versions: Vec<Item> = rows.into_iter().map(Item::from).collect();

        if !current_versions.is_empty() {
            return Err(ReplacementError::Required(current_versions).into());
        }

        // A current version goes last, so a product whose versions are all made here has no other left by then.
        let versions: Vec<(ProductId, ProductVersionId)> = sqlx::query_as(
            "SELECT versions.product_id, versions.id \
             FROM product_versions AS versions JOIN products ON products.id = versions.product_id \
             WHERE versions.environment_id = $1 ORDER BY versions.id = products.current_version_id, versions.id",
        )
        .bind(id)
        .fetch_all(transaction.executor())
        .await?;

        let mut removed_file_keys = Vec::new();

        for (product_id, version_id) in versions {
            let version_file_keys = transaction
                .repository::<ProductVersion>()
                .delete_of(product_id, version_id, None)
                .await?;

            removed_file_keys.extend(version_file_keys);
        }

        sqlx::query("DELETE FROM environments WHERE id = $1")
            .bind(id)
            .execute(transaction.executor())
            .await?;

        transaction.commit().await?;

        Ok(removed_file_keys)
    }
}

#[cfg(test)]
mod tests {
    use acebau_unit::Decimal;
    use rust_decimal::dec;
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database, Effect, Item, ItemKind, Parent, ReferenceField,
        models::{NewProductVariant, Product, ProductPatch, ProductVariant},
        testing::{
            assert_deletion_impact_contract, assert_replacement_contract, assert_repository_contract, first_version,
            name, product, store_catalogue, store_environment, validated,
        },
        types::Sku,
    };

    fn environment(usage: Decimal) -> Environment {
        Environment {
            name: NonBlank::new("Local").unwrap(),
            electricity_price: NonNegative::new(PricePerEnergy::from_euros_per_kilowatt_hour(dec!(0.2016))).unwrap(),
            usage: Percentage::new(Scalar::from_number(usage)).unwrap(),
            fixed_costs: None,
            labour_rate: NonNegative::new(PricePerTime::from_euros_per_hour(20)).unwrap(),
        }
    }

    #[test]
    fn environments_are_valid_only_with_a_usage_above_0() {
        assert!(environment(dec!(0.001)).validate(&()).is_ok());
        assert!(environment(dec!(1)).validate(&()).is_ok());
        assert!(matches!(
            environment(dec!(0)).validate(&()),
            Err(Error::InvalidValue(_))
        ));
    }

    #[cfg(feature = "serde")]
    #[test]
    fn new_environments_deserialize_only_when_valid_with_fixed_costs_defaulting_to_none() {
        let environment: Environment = serde_json::from_str(
            r#"{"name": " Local ", "electricity_price": "0.2016", "usage": "0.35", "labour_rate": "20"}"#,
        )
        .unwrap();

        assert_eq!(environment.name.as_str(), "Local");
        assert_eq!(environment.fixed_costs, None);
        assert_eq!(*environment.labour_rate, PricePerTime::from_euros_per_hour(20));

        for invalid in [
            r#"{"name": " ", "electricity_price": "0", "usage": "1", "labour_rate": "0"}"#,
            r#"{"name": "a", "electricity_price": "-1", "usage": "1", "labour_rate": "0"}"#,
            r#"{"name": "a", "electricity_price": "0", "usage": "1.01", "labour_rate": "0"}"#,
            r#"{"name": "a", "electricity_price": "0", "usage": "1", "labour_rate": "0", "fixed_costs": "-1"}"#,
        ] {
            assert!(serde_json::from_str::<Environment>(invalid).is_err(), "{invalid}");
        }
    }

    #[cfg(feature = "serde")]
    #[test]
    fn validated_environments_deserialize_only_when_their_whole_rules_hold() {
        let valid = r#"{"name": "Local", "electricity_price": "0", "usage": "0.35", "labour_rate": "0"}"#;
        let unused = r#"{"name": "Local", "electricity_price": "0", "usage": "0", "labour_rate": "0"}"#;

        assert!(serde_json::from_str::<Validated<Environment>>(valid).is_ok());
        assert!(serde_json::from_str::<Environment>(unused).is_ok());
        assert!(serde_json::from_str::<Validated<Environment>>(unused).is_err());
    }

    #[cfg(feature = "serde")]
    #[test]
    fn patches_hold_only_the_fields_sent_each_validated() {
        let patch: EnvironmentPatch = serde_json::from_str(r#"{"labour_rate": "25"}"#).unwrap();

        assert_eq!(
            patch,
            EnvironmentPatch {
                labour_rate: Some(NonNegative::new(PricePerTime::from_euros_per_hour(25)).unwrap()),
                ..EnvironmentPatch::default()
            }
        );
        assert_eq!(
            serde_json::from_str::<EnvironmentPatch>("{}").unwrap(),
            EnvironmentPatch::default()
        );
        assert!(serde_json::from_str::<EnvironmentPatch>(r#"{"usage": "2"}"#).is_err());
        assert!(serde_json::from_str::<EnvironmentPatch>(r#"{"labour_rate": null}"#).is_err());
        assert_eq!(
            serde_json::from_str::<EnvironmentPatch>(r#"{"fixed_costs": null}"#)
                .unwrap()
                .fixed_costs,
            Some(None)
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_repository_contract(pool: PgPool) {
        assert_repository_contract::<Environment, _, _>(
            &mut Database::from(pool),
            ["Rennes", "Lorient", "Brest"].map(|label| {
                validated(Environment {
                    name: name(label),
                    ..environment(dec!(0.35))
                })
            }),
            Clone::clone,
            || EnvironmentPatch {
                name: Some(name("Vannes")),
                ..Default::default()
            },
            |row| row.name = name("Vannes"),
            |row| &row.name,
        )
        .await;
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn deleting_an_environment_takes_its_machines_and_the_product_versions_made_there(pool: PgPool) {
        let mut database = Database::from(pool);
        let mut environments = Vec::new();

        for label in ["Atelier", "Annexe", "Vannes"] {
            let (new, _) = validated(Environment {
                name: name(label),
                ..environment(dec!(0.35))
            });

            environments.push(database.repository::<Environment>().insert(&new).await.unwrap().id);
        }

        let [workshop, annex, unused] = environments[..] else {
            unreachable!()
        };

        let machine_id: i64 = sqlx::query_scalar(
            "WITH model AS (INSERT INTO machine_models (brand, name, power_consumption, average_lifetime) \
             VALUES ('Bambu Lab', 'P1S', 1, 1) RETURNING id) \
             INSERT INTO machines (nickname, machine_model_id, environment_id, purchase_price, nozzle_diameter, \
             printed_time) SELECT 'Bambi', id, $1, 0, 400, 0 FROM model RETURNING id",
        )
        .bind(workshop)
        .fetch_one(database.executor())
        .await
        .unwrap();

        let mut versions = Vec::new();

        for (label, environment_ids) in [("Desk", [workshop, workshop]), ("Floor", [annex, workshop])] {
            let product_id = database
                .repository::<Product>()
                .insert(&product(label))
                .await
                .unwrap()
                .id;

            for environment_id in environment_ids {
                let version = database
                    .repository::<ProductVersion>()
                    .insert(&(product_id, first_version(environment_id)))
                    .await
                    .unwrap();

                versions.push((product_id, version.id));
            }
        }

        let [(desk, desk_v1), (_, desk_v2), (floor, floor_v1), (_, floor_v2)] = versions[..] else {
            unreachable!()
        };

        let deleted_alone = sqlx::query("DELETE FROM environments WHERE id = $1")
            .bind(workshop)
            .execute(database.executor())
            .await;

        assert!(
            deleted_alone.is_err(),
            "an environment is never deleted before the versions made there"
        );

        let variant = database
            .repository::<ProductVariant>()
            .insert(&(
                desk_v2,
                NewProductVariant {
                    values: Vec::new(),
                    photo_file_id: None,
                    price: None,
                    length: None,
                    width: None,
                    height: None,
                    weight: None,
                    copy_recipe_from: None,
                    sku: Some(Sku::new("DESK-A").unwrap()),
                },
            ))
            .await
            .unwrap();

        let parent = |kind, id| Parent { kind, id };
        let item = |kind, id, label: &str, parents| Item {
            kind,
            id,
            label: label.to_owned(),
            parents,
        };
        let referring = |kind, id, label: &str, parents, takes| DeletionImpact {
            kind,
            id,
            label: label.to_owned(),
            effect: Effect::Deleted,
            field: Some(ReferenceField::EnvironmentId),
            parents,
            takes,
        };
        let desk_item = item(ItemKind::Product, desk.0, "Lamp Ondra Desk", vec![]);
        let desk_parents = vec![parent(ItemKind::Product, desk.0)];
        let impacts = database
            .repository::<Environment>()
            .deletion_impact(workshop)
            .await
            .unwrap();
        let error = database.repository::<Environment>().delete(workshop).await.unwrap_err();

        let Error::Replacement(ReplacementError::Required(versions)) = error else {
            panic!("{error:?}")
        };

        assert_eq!(
            versions,
            [item(
                ItemKind::ProductVersion,
                floor_v2.0,
                "Lamp Ondra Floor v2",
                vec![parent(ItemKind::Product, floor.0)]
            )],
            "a current version with versions made elsewhere needs another current version first"
        );
        assert_eq!(
            database
                .repository::<Environment>()
                .deletion_impact(workshop)
                .await
                .unwrap(),
            impacts,
            "a refused deletion changes nothing"
        );

        let patch = ProductPatch {
            current_version_id: Some(floor_v1),
            ..ProductPatch::default()
        };

        database.repository::<Product>().patch(floor, patch).await.unwrap();

        assert_deletion_impact_contract::<Environment>(
            &mut database,
            Some(unused),
            workshop,
            &[
                referring(ItemKind::Machine, machine_id, "Bambi", vec![], vec![]),
                referring(
                    ItemKind::ProductVersion,
                    desk_v1.0,
                    "Lamp Ondra Desk v1",
                    desk_parents.clone(),
                    vec![desk_item.clone()],
                ),
                referring(
                    ItemKind::ProductVersion,
                    desk_v2.0,
                    "Lamp Ondra Desk v2",
                    desk_parents.clone(),
                    vec![
                        desk_item,
                        item(
                            ItemKind::ProductVariant,
                            variant.id.0,
                            "DESK-A",
                            vec![
                                parent(ItemKind::Product, desk.0),
                                parent(ItemKind::ProductVersion, desk_v2.0),
                            ],
                        ),
                    ],
                ),
                referring(
                    ItemKind::ProductVersion,
                    floor_v2.0,
                    "Lamp Ondra Floor v2",
                    vec![parent(ItemKind::Product, floor.0)],
                    vec![],
                ),
            ],
        )
        .await;

        let floor = database.repository::<Product>().fetch_by_id(floor).await.unwrap();

        assert_eq!(
            floor.current_version_id,
            Some(floor_v1),
            "a product keeps its versions made elsewhere"
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_replacement_takes_the_machines_and_product_versions_of_a_deleted_environment(pool: PgPool) {
        let mut database = Database::from(pool);

        store_catalogue(&mut database).await;

        let annex = store_environment(&mut database, "Annexe").await;
        let workshop = database
            .repository::<Environment>()
            .fetch_all()
            .await
            .unwrap()
            .into_iter()
            .find(|record| record.id != annex)
            .unwrap()
            .id;

        assert_replacement_contract::<Environment>(&mut database, workshop, annex, EnvironmentId(999)).await;
    }
}
