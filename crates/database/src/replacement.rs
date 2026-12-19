//! Deletions that give what refers to the deleted item another item of its kind.

use std::future::Future;

use sqlx::{PgExecutor, Postgres, SqlSafeStr};
use thiserror::Error;

use crate::{Connection, Entity, Error, Handle, Item, ReadOnlyRepository, handle::AsRepository, impact::ItemRow};

/// Why a replacement cannot take the place of a deleted item.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ReplacementError {
    /// These items would be deleted unless a replacement takes their place.
    #[error("items would be deleted unless a replacement takes their place")]
    Required(Vec<Item>),
    /// The replacement is not another existing item of the deleted item's kind.
    #[error("the replacement is not another item of the deleted item's kind")]
    Unknown,
    /// The replacement counts quantities in another unit than these items, which refer to the deleted item.
    #[error("the replacement is counted in another unit than the items referring to the deleted item")]
    OtherUnit(Vec<Item>),
    /// These items, which refer to the deleted item, would duplicate items of the replacement.
    #[error("items referring to the deleted item would duplicate items of the replacement")]
    Duplicates(Vec<Item>),
}

/// The item `replacement_id` checked to take the place of the deleted item `id`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Replacement<Id> {
    id: Id,
    replacement_id: Id,
}

impl<Id: PartialEq> Replacement<Id> {
    /// The item `replacement_id` taking the place of the item `id`, once `found`, which looks the replacement up among
    /// the items that can take its place, succeeds. Fails with [`ReplacementError::Unknown`] when the replacement is
    /// the item itself or `found` fails with [`Error::NotFound`], and as `found` does otherwise.
    pub(crate) async fn check<T>(
        id: Id,
        replacement_id: Id,
        found: impl Future<Output = Result<T, Error>>,
    ) -> Result<Self, Error> {
        if replacement_id == id {
            return Err(ReplacementError::Unknown.into());
        }

        match found.await {
            Ok(_) => Ok(Self { id, replacement_id }),
            Err(Error::NotFound) => Err(ReplacementError::Unknown.into()),
            Err(error) => Err(error),
        }
    }
}

impl<Id> Replacement<Id>
where
    Id: Send + for<'q> sqlx::Encode<'q, Postgres> + sqlx::Type<Postgres>,
{
    /// Fails with [`ReplacementError::Duplicates`] naming the items `query` reads, when it reads any. The query reads
    /// items as [`ItemRow`] does, with the deleted item as `$1` and the replacement as `$2`.
    pub(crate) async fn refuse_duplicates<'e>(
        self,
        executor: impl PgExecutor<'e>,
        query: impl SqlSafeStr,
    ) -> Result<(), Error> {
        let rows: Vec<ItemRow> = sqlx::query_as(query)
            .bind(self.id)
            .bind(self.replacement_id)
            .fetch_all(executor)
            .await?;

        if rows.is_empty() {
            return Ok(());
        }

        Err(ReplacementError::Duplicates(rows.into_iter().map(Item::from).collect()).into())
    }
}

impl<C: Connection + ReadOnlyRepository<E>, E: Entity> Handle<'_, C, E, AsRepository>
where
    E::Id: Copy + PartialEq + Send,
{
    /// The record `replacement_id` taking the place of the record `id`. Fails with [`Error::NotFound`] when the record
    /// does not exist, and with [`ReplacementError::Unknown`] when the replacement is the record itself or does not
    /// exist.
    pub(crate) async fn replacement(mut self, id: E::Id, replacement_id: E::Id) -> Result<Replacement<E::Id>, Error> {
        ReadOnlyRepository::<E>::ensure_exists(&mut **self, id).await?;

        let found = ReadOnlyRepository::<E>::ensure_exists(&mut **self, replacement_id);

        Replacement::check(id, replacement_id, found).await
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use sqlx::{AssertSqlSafe, PgPool, Postgres};

    use crate::{
        Connection, Database, Effect, Entity, Executor, ItemKind, ReferenceField, Repository, Transaction,
        models::{
            Collections, Environment, EnvironmentId, Filament, FilamentId, FilamentKinds, File, FileTypes,
            MachineModel, MachineModelId, Material, MaterialCategories, MaterialId, MaterialKind, MaterialUnit,
            NewMaterial, NewReferentialEntry, ProductCategories, ReferentialEntry, ReferentialEntryId,
            ReferentialEntryRef, ReferentialId,
        },
        testing::{file, name, store_catalogue, store_colours, store_environment},
    };

    /// How a foreign key to a replaceable kind behaves when the referenced item is deleted or replaced.
    #[derive(Clone, Copy)]
    enum LinkBehavior {
        /// `deletion_impact` names it with this field and `replace` moves its rows to the replacement.
        Moved(ReferenceField),
        /// Part of the item: `deletion_impact` marks it deleted with no field and `replace` deletes it with the item.
        Part,
    }

    #[derive(Clone, Copy)]
    struct ForeignKeyLink {
        table: &'static str,
        column: &'static str,
        item_kind: ItemKind,
        behavior: LinkBehavior,
    }

    impl ForeignKeyLink {
        fn moved(table: &'static str, column: &'static str, item_kind: ItemKind, field: ReferenceField) -> Self {
            Self {
                table,
                column,
                item_kind,
                behavior: LinkBehavior::Moved(field),
            }
        }

        fn part(table: &'static str, column: &'static str, item_kind: ItemKind) -> Self {
            Self {
                table,
                column,
                item_kind,
                behavior: LinkBehavior::Part,
            }
        }

        fn is_reported_in(self, impacts: &[crate::DeletionImpact]) -> bool {
            match self.behavior {
                LinkBehavior::Moved(field) => impacts
                    .iter()
                    .any(|impact| impact.kind == self.item_kind && impact.field == Some(field)),
                LinkBehavior::Part => impacts.iter().any(|impact| {
                    impact.kind == self.item_kind && impact.effect == Effect::Deleted && impact.field.is_none()
                }),
            }
        }
    }

    /// Every `(schema, table, column)` with a foreign key constraint targeting `target_table` in the current schema.
    async fn foreign_keys_to(database: &mut Database, target_table: &str) -> BTreeSet<(String, String, String)> {
        let rows: Vec<(String, String, String)> = sqlx::query_as(
            "SELECT DISTINCT src_ns.nspname::text, src.relname::text, src_att.attname::text \
             FROM pg_constraint AS c \
             JOIN pg_class AS src ON src.oid = c.conrelid \
             JOIN pg_namespace AS src_ns ON src_ns.oid = src.relnamespace \
             JOIN pg_class AS dst ON dst.oid = c.confrelid \
             JOIN pg_namespace AS dst_ns ON dst_ns.oid = dst.relnamespace \
             JOIN LATERAL unnest(c.conkey, c.confkey) AS cols(con_attnum, conf_attnum) ON true \
             JOIN pg_attribute AS src_att ON src_att.attrelid = c.conrelid AND src_att.attnum = cols.con_attnum \
             JOIN pg_attribute AS dst_att ON dst_att.attrelid = c.confrelid AND dst_att.attnum = cols.conf_attnum \
             WHERE c.contype = 'f' \
               AND dst.relname = $1 \
               AND dst_ns.nspname = current_schema() \
               AND ( \
                   dst_att.attname = 'id' \
                   OR NOT EXISTS ( \
                       SELECT FROM pg_attribute AS pk_att \
                       WHERE pk_att.attrelid = c.confrelid \
                         AND pk_att.attnum = ANY(c.confkey) \
                         AND pk_att.attname = 'id' \
                   ) \
               ) \
             ORDER BY 1, 2, 3",
        )
        .bind(target_table)
        .fetch_all(database.executor())
        .await
        .unwrap();

        rows.into_iter().collect()
    }

    /// How many rows in `table` hold `id` in `column`.
    async fn count_references<Id>(database: &mut Database, table: &str, column: &str, id: Id) -> i64
    where
        Id: Send + for<'q> sqlx::Encode<'q, Postgres> + sqlx::Type<Postgres>,
    {
        sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT count(*) FROM {table} WHERE {column} = $1"
        )))
        .bind(id)
        .fetch_one(database.executor())
        .await
        .unwrap()
    }

    /// Asserts that `covered` matches every foreign key to `target_table` recorded in `pg_constraint`.
    async fn assert_all_foreign_keys_covered(database: &mut Database, target_table: &str, covered: &[ForeignKeyLink]) {
        let actual = foreign_keys_to(database, target_table).await;
        let schema: String = sqlx::query_scalar("SELECT current_schema()")
            .fetch_one(database.executor())
            .await
            .unwrap();
        let expected: BTreeSet<_> = covered
            .iter()
            .map(|link| (schema.clone(), link.table.to_owned(), link.column.to_owned()))
            .collect();
        let uncovered: Vec<_> = actual.difference(&expected).collect();
        let stale: Vec<_> = expected.difference(&actual).collect();

        assert!(
            uncovered.is_empty() && stale.is_empty(),
            "foreign keys to {target_table} do not match coverage: uncovered={uncovered:?}, stale={stale:?}"
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn foreign_keys_to_includes_references_from_other_schemas(pool: PgPool) {
        let mut database = Database::from(pool);

        sqlx::query("CREATE SCHEMA scratch")
            .execute(database.executor())
            .await
            .unwrap();
        sqlx::query("CREATE TABLE scratch.environment_links (environment_id BIGINT REFERENCES environments)")
            .execute(database.executor())
            .await
            .unwrap();

        let links = foreign_keys_to(&mut database, "environments").await;

        assert!(links.contains(&(
            "scratch".to_owned(),
            "environment_links".to_owned(),
            "environment_id".to_owned(),
        )));
    }

    /// Checks that `deletion_impact` reports every link in `links` for `id`, and that `replace(id, replacement_id)`
    /// moves every `Moved` link's rows to `replacement_id` and deletes every `Part` link's rows.
    async fn assert_links_covered<E>(
        database: &mut Database,
        id: E::Id,
        replacement_id: E::Id,
        links: &[ForeignKeyLink],
    ) where
        E: Entity,
        E::Id: Copy + PartialEq + std::fmt::Debug + Send + for<'q> sqlx::Encode<'q, Postgres> + sqlx::Type<Postgres>,
        Database: Repository<E>,
        for<'t> Transaction<'t>: Repository<E>,
    {
        let impacts = database.repository::<E>().deletion_impact(id).await.unwrap();
        let mut counts = Vec::with_capacity(links.len());

        for &link in links {
            let old_count = count_references(database, link.table, link.column, id).await;
            let replacement_before = count_references(database, link.table, link.column, replacement_id).await;

            assert!(
                old_count > 0,
                "{}.{} has no row referencing {id:?} before replace",
                link.table,
                link.column
            );
            assert!(
                link.is_reported_in(&impacts),
                "deletion_impact did not report {}.{} as {:?}: {impacts:?}",
                link.table,
                link.column,
                link.item_kind
            );

            counts.push((link, old_count, replacement_before));
        }

        database.repository::<E>().replace(id, replacement_id).await.unwrap();

        let replacement_impacts = database
            .repository::<E>()
            .deletion_impact(replacement_id)
            .await
            .unwrap();

        for (link, old_count, replacement_before) in counts {
            assert_eq!(
                count_references(database, link.table, link.column, id).await,
                0,
                "{}.{} still references deleted {id:?} after replace",
                link.table,
                link.column
            );

            match link.behavior {
                LinkBehavior::Moved(_) => {
                    assert_eq!(
                        count_references(database, link.table, link.column, replacement_id).await,
                        replacement_before + old_count,
                        "{}.{} was not moved to replacement {replacement_id:?}",
                        link.table,
                        link.column
                    );
                    assert!(
                        link.is_reported_in(&replacement_impacts),
                        "deletion_impact on replacement did not report moved {}.{}",
                        link.table,
                        link.column
                    );
                }
                LinkBehavior::Part => {
                    assert_eq!(
                        count_references(database, link.table, link.column, replacement_id).await,
                        replacement_before,
                        "part {}.{} moved to replacement {replacement_id:?} instead of being deleted",
                        link.table,
                        link.column
                    );
                }
            }
        }
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn every_foreign_key_to_environments_is_covered_by_impact_and_replacement(pool: PgPool) {
        let mut database = Database::from(pool);

        store_catalogue(&mut database).await;

        let replacement_id = store_environment(&mut database, "Annexe").await;
        let links = [
            ForeignKeyLink::moved(
                "machines",
                "environment_id",
                ItemKind::Machine,
                ReferenceField::EnvironmentId,
            ),
            ForeignKeyLink::moved(
                "product_versions",
                "environment_id",
                ItemKind::ProductVersion,
                ReferenceField::EnvironmentId,
            ),
        ];

        assert_all_foreign_keys_covered(&mut database, "environments", &links).await;
        assert_links_covered::<Environment>(&mut database, EnvironmentId(1), replacement_id, &links).await;
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn every_foreign_key_to_machine_models_is_covered_by_impact_and_replacement(pool: PgPool) {
        let mut database = Database::from(pool);

        store_catalogue(&mut database).await;

        let links = [
            ForeignKeyLink::moved(
                "machines",
                "machine_model_id",
                ItemKind::Machine,
                ReferenceField::MachineModelId,
            ),
            ForeignKeyLink::moved(
                "print_profiles",
                "machine_model_id",
                ItemKind::PrintProfile,
                ReferenceField::MachineModelId,
            ),
        ];

        assert_all_foreign_keys_covered(&mut database, "machine_models", &links).await;
        assert_links_covered::<MachineModel>(&mut database, MachineModelId(1), MachineModelId(2), &links).await;
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn every_foreign_key_to_materials_is_covered_by_impact_and_replacement(pool: PgPool) {
        let mut database = Database::from(pool);

        store_catalogue(&mut database).await;

        let replacement = database
            .repository::<Material>()
            .insert(&NewMaterial {
                name: name("Câble tressé"),
                category: None,
                unit: MaterialUnit::Metre,
                kind: MaterialKind::Component,
                note: None,
            })
            .await
            .unwrap();

        let links = [
            ForeignKeyLink::part("offers", "material_id", ItemKind::Offer),
            ForeignKeyLink::moved(
                "recipe_lines",
                "material_id",
                ItemKind::RecipeLine,
                ReferenceField::MaterialId,
            ),
        ];

        assert_all_foreign_keys_covered(&mut database, "materials", &links).await;
        assert_links_covered::<Material>(&mut database, MaterialId(1), replacement.id, &links).await;
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn every_foreign_key_to_filaments_is_covered_by_impact_and_replacement(pool: PgPool) {
        let mut database = Database::from(pool);

        store_catalogue(&mut database).await;

        let links = [
            ForeignKeyLink::part("offers", "filament_id", ItemKind::Offer),
            ForeignKeyLink::moved(
                "recipe_lines",
                "filament_id",
                ItemKind::RecipeLine,
                ReferenceField::FilamentId,
            ),
        ];

        assert_all_foreign_keys_covered(&mut database, "filaments", &links).await;
        assert_links_covered::<Filament>(&mut database, FilamentId(1), FilamentId(2), &links).await;
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn every_foreign_key_to_referential_entries_is_covered_by_impact_and_replacement(pool: PgPool) {
        let mut database = Database::from(pool);
        let catalogue = store_catalogue(&mut database).await;
        let colours = store_colours(&mut database).await;

        let material_category = database
            .repository::<ReferentialEntry>()
            .resolve::<MaterialCategories>(&ReferentialEntryRef::Name(name("Électricité")))
            .await
            .unwrap();
        let material_category_replacement = database
            .repository::<ReferentialEntry>()
            .resolve::<MaterialCategories>(&ReferentialEntryRef::Name(name("Quincaillerie")))
            .await
            .unwrap();

        sqlx::query("UPDATE materials SET category_id = $1 WHERE id = 1")
            .bind(material_category)
            .execute(database.executor())
            .await
            .unwrap();

        let filament_kind = database
            .repository::<ReferentialEntry>()
            .resolve::<FilamentKinds>(&ReferentialEntryRef::Name(name("PLA")))
            .await
            .unwrap();
        let filament_kind_replacement = database
            .repository::<ReferentialEntry>()
            .resolve::<FilamentKinds>(&ReferentialEntryRef::Name(name("PETG")))
            .await
            .unwrap();

        let (filament_colour, tint): (ReferentialEntryId, ReferentialId) = sqlx::query_as(
            "SELECT colours.id, colours.referential_id FROM filaments \
             JOIN referential_entries AS colours ON colours.id = filaments.colour_id WHERE filaments.id = 1",
        )
        .fetch_one(database.executor())
        .await
        .unwrap();
        let grey = NewReferentialEntry {
            name: name("Grey"),
            code: None,
            shade: None,
        };

        let filament_colour_replacement = database
            .repository::<ReferentialEntry>()
            .find_or_insert(tint, &grey)
            .await
            .unwrap();

        let product_category = database
            .repository::<ReferentialEntry>()
            .resolve::<ProductCategories>(&ReferentialEntryRef::Name(name("Lamp")))
            .await
            .unwrap();
        let product_category_replacement = database
            .repository::<ReferentialEntry>()
            .resolve::<ProductCategories>(&ReferentialEntryRef::Name(name("Sconce")))
            .await
            .unwrap();

        let collection = database
            .repository::<ReferentialEntry>()
            .resolve::<Collections>(&ReferentialEntryRef::Name(name("Orbit")))
            .await
            .unwrap();
        let collection_replacement = database
            .repository::<ReferentialEntry>()
            .resolve::<Collections>(&ReferentialEntryRef::Name(name("Sol")))
            .await
            .unwrap();

        let file_type = database
            .repository::<ReferentialEntry>()
            .resolve::<FileTypes>(&ReferentialEntryRef::Name(name("Notice")))
            .await
            .unwrap();
        let file_type_replacement = database
            .repository::<ReferentialEntry>()
            .resolve::<FileTypes>(&ReferentialEntryRef::Name(name("Fiche")))
            .await
            .unwrap();
        let stored_file = database.repository::<File>().insert(&file("notice.pdf")).await.unwrap();

        sqlx::query(
            "INSERT INTO product_version_files (product_version_id, file_id, file_type_id) VALUES ($1, $2, $3)",
        )
        .bind(catalogue.product_version)
        .bind(stored_file.id)
        .bind(file_type)
        .execute(database.executor())
        .await
        .unwrap();

        let cases: [(ReferentialEntryId, ReferentialEntryId, ForeignKeyLink); 7] = [
            (
                ReferentialEntryId::new(*material_category),
                ReferentialEntryId::new(*material_category_replacement),
                ForeignKeyLink::moved(
                    "materials",
                    "category_id",
                    ItemKind::Material,
                    ReferenceField::CategoryId,
                ),
            ),
            (
                ReferentialEntryId::new(*filament_kind),
                ReferentialEntryId::new(*filament_kind_replacement),
                ForeignKeyLink::moved("filaments", "kind_id", ItemKind::Filament, ReferenceField::KindId),
            ),
            (
                filament_colour,
                filament_colour_replacement,
                ForeignKeyLink::moved("filaments", "colour_id", ItemKind::Filament, ReferenceField::ColourId),
            ),
            (
                ReferentialEntryId::new(*product_category),
                ReferentialEntryId::new(*product_category_replacement),
                ForeignKeyLink::moved("products", "category_id", ItemKind::Product, ReferenceField::CategoryId),
            ),
            (
                ReferentialEntryId::new(*collection),
                ReferentialEntryId::new(*collection_replacement),
                ForeignKeyLink::moved(
                    "products",
                    "collection_id",
                    ItemKind::Product,
                    ReferenceField::CollectionId,
                ),
            ),
            (
                ReferentialEntryId::new(*file_type),
                ReferentialEntryId::new(*file_type_replacement),
                ForeignKeyLink::moved(
                    "product_version_files",
                    "file_type_id",
                    ItemKind::ProductVersionFile,
                    ReferenceField::FileTypeId,
                ),
            ),
            (
                colours.values[0],
                colours.values[3],
                ForeignKeyLink::moved(
                    "product_version_option_values",
                    "entry_id",
                    ItemKind::ProductVersionOption,
                    ReferenceField::ValueIds,
                ),
            ),
        ];

        let all_links: Vec<_> = cases.iter().map(|(_, _, link)| *link).collect();

        assert_all_foreign_keys_covered(&mut database, "referential_entries", &all_links).await;

        for (id, replacement_id, link) in cases {
            assert_links_covered::<ReferentialEntry>(&mut database, id, replacement_id, &[link]).await;
        }
    }
}
