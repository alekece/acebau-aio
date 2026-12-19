//! Filaments and their PostgreSQL storage.

use std::num::NonZeroUsize;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{AssertSqlSafe, Postgres, postgres::PgArguments, query::QueryAs};
use struct_patch::Patch;

use crate::{
    Connection, DeletionImpact, Entity, Error, Executor, Expandable, Expanded, Identity, IsolationLevel,
    ReadOnlyRepository, Record, Repository, SqlCompat, Validated,
    impact::IMPACT_ITEMS_SQL,
    models::{
        FilamentKinds, ItemOffers, NewReferentialEntry, ReferentialEntry, ReferentialEntryId, ReferentialEntryRef,
        ReferentialId,
    },
    types::{NonBlank, Shade},
};

/// The identifier of a filament.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(transparent))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct FilamentId(pub i64);

/// One colour of a brand's range of filament, such as Extrudo PLA Matte Café, unique by brand, kind and colour.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[derive(Patch)]
#[patch(attribute(derive(Debug, Default, Clone, PartialEq, Eq)))]
pub struct Filament {
    /// Such as Extrudo.
    pub brand: NonBlank,
    /// An entry of the filament kinds, such as PLA Matte.
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<ReferentialEntryId>))]
    #[patch(skip_wrap)]
    pub kind_id: Option<ReferentialEntryId<FilamentKinds>>,
    /// Its colour, a value of a colour attribute, such as Café of Couleur; deleting the value clears it.
    #[cfg_attr(feature = "utoipa", schema(value_type = Option<ReferentialEntryId>))]
    #[patch(skip_wrap)]
    pub colour_id: Option<ReferentialEntryId>,
    /// The name of its colour value, renamed with it; null without a colour.
    #[patch(skip)]
    pub colour: Option<NonBlank>,
    /// The shade of its colour value; null without a colour or when the value has no shade.
    #[patch(skip)]
    pub shade: Option<Shade>,
    /// A short practical detail.
    pub note: Option<NonBlank>,
}

/// The colour a filament takes: a value of a colour attribute, or one given by name in a colour attribute, added with
/// its shade when the attribute has none of this name.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "snake_case"))]
pub enum FilamentColourRef {
    /// The value with this identifier.
    Id(ReferentialEntryId),
    /// The value of a colour attribute with this name.
    New {
        /// The colour attribute.
        referential_id: ReferentialId,
        name: NonBlank,
        /// The shade of the value when it is added.
        shade: Shade,
    },
}

impl FilamentColourRef {
    /// The identifier of the value it refers to, a value given by name being added to its attribute first, coded,
    /// when it has none. Fails with [`Error::ForeignKeyViolation`] when the attribute does not exist, and otherwise
    /// as [`Repository::insert`] does for an entry.
    pub async fn resolve(&self, connection: &mut impl Connection) -> Result<ReferentialEntryId, Error> {
        let (referential_id, name, shade) = match self {
            Self::Id(id) => return Ok(*id),
            Self::New {
                referential_id,
                name,
                shade,
            } => (*referential_id, name, shade),
        };

        let new = NewReferentialEntry {
            name: name.clone(),
            code: None,
            shade: Some(shade.clone()),
        };

        match connection
            .repository::<ReferentialEntry>()
            .find_or_insert(referential_id, &new)
            .await
        {
            Err(Error::NotFound) => Err(Error::ForeignKeyViolation),
            id => id,
        }
    }
}

/// A filament to create.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct NewFilament {
    pub brand: NonBlank,
    /// Its kind, an entry of the filament kinds, which gain an entry given by a name they lack.
    #[cfg_attr(feature = "utoipa", schema(value_type = crate::models::referential_entry::schema::ReferentialEntryRef))]
    pub kind: ReferentialEntryRef<FilamentKinds>,
    pub colour: FilamentColourRef,
    #[cfg_attr(feature = "serde", serde(default))]
    pub note: Option<NonBlank>,
}

impl Identity for Filament {
    type Id = FilamentId;

    const TABLE: &'static str = "filaments";
}

impl Entity for Filament {
    type Context = ();
    type New = NewFilament;
    type Patch = FilamentPatch;
}

impl Expandable for Filament {
    type Metadata = ItemOffers;
}

impl Filament {
    /// The query reading, ordered by brand, kind and colour, every filament or only those of `ids` when set, and at
    /// most `size` of them from the `offset`-th when set.
    fn query(
        ids: Option<&[FilamentId]>,
        offset: usize,
        size: Option<NonZeroUsize>,
    ) -> QueryAs<'_, Postgres, Record<Self>, PgArguments> {
        sqlx::query_as(
            "SELECT filaments.*, colours.name AS colour, colours.shade FROM filaments \
             LEFT JOIN referential_entries kinds ON kinds.id = filaments.kind_id \
             LEFT JOIN referential_entries colours ON colours.id = filaments.colour_id \
             WHERE ($1::bigint[] IS NULL OR filaments.id = ANY($1)) \
             ORDER BY filaments.brand, kinds.name, colours.name, filaments.id LIMIT $2 OFFSET $3",
        )
        .bind(ids)
        .bind(size.map(|size| size.get().to_sql()))
        .bind(offset.to_sql())
    }
}

impl Expanded<Filament> {
    /// The query reading the filaments as [`Filament::query`] does, each with the unit prices of its offers.
    fn query(
        ids: Option<&[FilamentId]>,
        offset: usize,
        size: Option<NonZeroUsize>,
    ) -> QueryAs<'_, Postgres, Record<Self>, PgArguments> {
        sqlx::query_as(
            "SELECT filaments.*, colours.name AS colour, colours.shade, offers.lot_prices AS offer_lot_prices, \
             offers.quantities AS offer_quantities FROM filaments \
             LEFT JOIN referential_entries kinds ON kinds.id = filaments.kind_id \
             LEFT JOIN referential_entries colours ON colours.id = filaments.colour_id \
             CROSS JOIN LATERAL ( \
                 SELECT coalesce(array_agg(lot_price ORDER BY id), '{}') AS lot_prices, \
                 coalesce(array_agg(quantity_per_lot ORDER BY id), '{}') AS quantities \
                 FROM offers WHERE filament_id = filaments.id \
             ) AS offers \
             WHERE ($1::bigint[] IS NULL OR filaments.id = ANY($1)) \
             ORDER BY filaments.brand, kinds.name, colours.name, filaments.id LIMIT $2 OFFSET $3",
        )
        .bind(ids)
        .bind(size.map(|size| size.get().to_sql()))
        .bind(offset.to_sql())
    }
}

impl<C: Connection> ReadOnlyRepository<Expanded<Filament>> for C {
    type Filter = ();

    async fn find(&mut self, (): ()) -> Result<Vec<Record<Expanded<Filament>>>, Error> {
        Ok(Expanded::<Filament>::query(None, 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn fetch_by_id(&mut self, id: FilamentId) -> Result<Record<Expanded<Filament>>, Error> {
        Expanded::<Filament>::query(Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[FilamentId]) -> Result<Vec<Record<Expanded<Filament>>>, Error> {
        Ok(Expanded::<Filament>::query(Some(ids), 0, None)
            .fetch_all(self.executor())
            .await?)
    }

    async fn fetch_scan(
        &mut self,
        offset: usize,
        size: NonZeroUsize,
    ) -> Result<Vec<Record<Expanded<Filament>>>, Error> {
        Ok(Expanded::<Filament>::query(None, offset, Some(size))
            .fetch_all(self.executor())
            .await?)
    }
}

impl<C: Connection> ReadOnlyRepository<Filament> for C {
    type Filter = ();

    async fn find(&mut self, (): ()) -> Result<Vec<Record<Filament>>, Error> {
        Ok(Filament::query(None, 0, None).fetch_all(self.executor()).await?)
    }

    async fn fetch_by_id(&mut self, id: FilamentId) -> Result<Record<Filament>, Error> {
        Filament::query(Some(&[id]), 0, None)
            .fetch_optional(self.executor())
            .await?
            .ok_or(Error::NotFound)
    }

    async fn fetch_many(&mut self, ids: &[FilamentId]) -> Result<Vec<Record<Filament>>, Error> {
        Ok(Filament::query(Some(ids), 0, None).fetch_all(self.executor()).await?)
    }

    async fn fetch_scan(&mut self, offset: usize, size: NonZeroUsize) -> Result<Vec<Record<Filament>>, Error> {
        Ok(Filament::query(None, offset, Some(size))
            .fetch_all(self.executor())
            .await?)
    }
}

impl<C: Connection> Repository<Filament> for C {
    /// Stores a new filament, adding a kind given by name to the filament kinds and a colour given by name to its
    /// colour attribute when they lack it. Fails with [`Error::UniqueViolation`] when another filament has its brand,
    /// kind and colour, [`Error::ForeignKeyViolation`] when its kind is no filament kind or its colour no value of a
    /// colour attribute, and as [`FilamentColourRef::resolve`] does.
    async fn insert(&mut self, new: &NewFilament) -> Result<Record<Filament>, Error> {
        let mut transaction = self.begin().await?;

        let kind_id = transaction.repository::<ReferentialEntry>().resolve(&new.kind).await?;
        let colour_id = new.colour.resolve(&mut transaction).await?;

        let id = sqlx::query_scalar(
            "INSERT INTO filaments (brand, kind_id, colour_id, note) VALUES ($1, $2, $3, $4) RETURNING id",
        )
        .bind(&new.brand)
        .bind(kind_id)
        .bind(colour_id)
        .bind(&new.note)
        .fetch_one(transaction.executor())
        .await?;

        let record = transaction.repository::<Filament>().fetch_by_id(id).await?;

        transaction.commit().await?;

        Ok(record)
    }

    async fn lock(&mut self, id: FilamentId) -> Result<Filament, Error> {
        sqlx::query_as(
            "SELECT filaments.*, colours.name AS colour, colours.shade FROM filaments \
             LEFT JOIN referential_entries colours ON colours.id = filaments.colour_id \
             WHERE filaments.id = $1 FOR UPDATE OF filaments",
        )
        .bind(id)
        .fetch_optional(self.executor())
        .await?
        .ok_or(Error::NotFound)
    }

    /// Stores the filament's fields. Fails with [`Error::UniqueViolation`] when another filament has its brand, kind
    /// and colour, and [`Error::ForeignKeyViolation`] when its kind is no filament kind or its colour no value of a
    /// colour attribute.
    async fn update(&mut self, id: FilamentId, row: Validated<Filament>) -> Result<Record<Filament>, Error> {
        let mut transaction = self.begin().await?;

        let result =
            sqlx::query("UPDATE filaments SET brand = $2, kind_id = $3, colour_id = $4, note = $5 WHERE id = $1")
                .bind(id)
                .bind(&row.brand)
                .bind(row.kind_id)
                .bind(row.colour_id)
                .bind(&row.note)
                .execute(transaction.executor())
                .await?;

        if result.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        let record = transaction.repository::<Filament>().fetch_by_id(id).await?;

        transaction.commit().await?;

        Ok(record)
    }

    async fn delete(&mut self, id: FilamentId) -> Result<(), Error> {
        let result = sqlx::query("DELETE FROM filaments WHERE id = $1")
            .bind(id)
            .execute(self.executor())
            .await?;

        if result.rows_affected() == 0 {
            return Err(Error::NotFound);
        }

        Ok(())
    }

    /// Its offers, which are part of it, and the recipe lines using it, which name `filament_id`.
    async fn deletion_impact(&mut self, id: FilamentId) -> Result<Vec<DeletionImpact>, Error> {
        let mut transaction = self.begin_with(IsolationLevel::RepeatableRead).await?;

        transaction.repository::<Filament>().ensure_exists(id).await?;

        let rows = sqlx::query_as(AssertSqlSafe(format!(
            "WITH {IMPACT_ITEMS_SQL} SELECT items.*, 'deleted' AS effect, NULL AS field \
             FROM impact_items AS items JOIN offers ON items.kind = 'offer' AND items.id = offers.id \
             WHERE offers.filament_id = $1 \
             UNION ALL SELECT items.*, 'deleted', 'filament_id' FROM impact_items AS items \
             JOIN recipe_lines AS lines ON items.kind = 'recipe_line' AND items.id = lines.id \
             WHERE lines.filament_id = $1 \
             ORDER BY kind, label, id",
        )))
        .bind(id)
        .fetch_all(transaction.executor())
        .await?;

        transaction.commit().await?;

        Ok(DeletionImpact::from_rows(rows))
    }

    /// Gives the recipe lines using it the replacement filament, then deletes it with its offers. Fails with
    /// [`ReplacementError::Duplicates`](crate::ReplacementError::Duplicates) naming its recipe lines in a variant that has a line of the same piece version
    /// in the replacement.
    async fn replace(&mut self, id: FilamentId, replacement_id: FilamentId) -> Result<(), Error> {
        let mut transaction = self.begin().await?;

        let replacement = transaction
            .repository::<Filament>()
            .replacement(id, replacement_id)
            .await?;

        replacement
            .refuse_duplicates(
                transaction.executor(),
                AssertSqlSafe(format!(
                    "WITH {IMPACT_ITEMS_SQL} SELECT items.* FROM impact_items AS items \
                     JOIN recipe_lines AS lines ON items.kind = 'recipe_line' AND items.id = lines.id \
                     WHERE lines.filament_id = $1 AND EXISTS ( \
                         SELECT FROM recipe_lines AS kept WHERE kept.product_variant_id = lines.product_variant_id \
                         AND kept.printed_piece_version_id = lines.printed_piece_version_id AND kept.filament_id = $2 \
                     ) \
                     ORDER BY label, id",
                )),
            )
            .await?;

        sqlx::query("UPDATE recipe_lines SET filament_id = $2 WHERE filament_id = $1")
            .bind(id)
            .bind(replacement_id)
            .execute(transaction.executor())
            .await?;

        transaction.repository::<Filament>().delete(id).await?;
        transaction.commit().await?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database, ItemKind, ReferenceField, ReplacementError,
        models::{
            NewRecipeLine, NewReferential, PrintedPieceId, ProductVariantId, RecipeLine, Referential,
            ReferentialEntryPatch, ReferentialShape,
        },
        testing::{
            assert_deletion_impact_contract, assert_expanded_repository_contract, assert_replacement_contract,
            assert_repository_contract, cleared, name, referential, store_catalogue, touched,
        },
        types::Positive,
    };

    fn shade(text: &str) -> Shade {
        Shade::new(text).unwrap()
    }

    /// Stores the colour attribute `label`.
    async fn store_colour_attribute(database: &mut Database, label: &str) -> ReferentialId {
        let new = NewReferential {
            name: name(label),
            shape: ReferentialShape::Colour,
        };

        database.repository::<Referential>().insert(&new).await.unwrap().id
    }

    /// Stores the PLA filament of the brand `brand` in the colour `colour`.
    async fn store_filament(database: &mut Database, brand: &str, colour: FilamentColourRef) -> Record<Filament> {
        let new = NewFilament {
            brand: name(brand),
            kind: ReferentialEntryRef::Name(name("PLA")),
            colour,
            note: None,
        };

        database.repository::<Filament>().insert(&new).await.unwrap()
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_repository_contract(pool: PgPool) {
        let mut database = Database::from(pool);
        let tint = store_colour_attribute(&mut database, "Tint").await;
        let kind_id = database
            .repository::<ReferentialEntry>()
            .resolve::<FilamentKinds>(&ReferentialEntryRef::Name(name("PLA")))
            .await
            .unwrap();
        let mut colour_ids = Vec::new();

        for colour in ["Grey", "Silver", "Pearl"] {
            let new = NewReferentialEntry {
                name: name(colour),
                code: None,
                shade: Some(shade("#cccccc")),
            };

            colour_ids.push(
                database
                    .repository::<ReferentialEntry>()
                    .find_or_insert(tint, &new)
                    .await
                    .unwrap(),
            );
        }

        let filaments = [("Printwell", "Grey"), ("Plastica", "Silver"), ("Extrudo", "Pearl")]
            .into_iter()
            .zip(colour_ids)
            .map(|((brand, colour), colour_id)| {
                let expected = Filament {
                    brand: name(brand),
                    kind_id: Some(kind_id),
                    colour_id: Some(colour_id),
                    colour: Some(name(colour)),
                    shade: Some(shade("#cccccc")),
                    note: None,
                };
                let new = NewFilament {
                    brand: expected.brand.clone(),
                    kind: ReferentialEntryRef::Id(kind_id),
                    colour: FilamentColourRef::Id(colour_id),
                    note: expected.note.clone(),
                };

                (new, expected)
            })
            .collect::<Vec<_>>()
            .try_into()
            .unwrap();

        let rows = assert_repository_contract::<Filament, _, _>(
            &mut database,
            filaments,
            Clone::clone,
            || FilamentPatch {
                note: Some(Some(name("Matte"))),
                ..Default::default()
            },
            |row| row.note = Some(name("Matte")),
            |row| &row.brand,
        )
        .await;

        assert_expanded_repository_contract(&mut database, rows).await;
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_colour_given_by_name_is_a_value_of_its_attribute_whose_name_and_shade_the_filament_shows(pool: PgPool) {
        let mut database = Database::from(pool);
        let tint = store_colour_attribute(&mut database, "Tint").await;
        let cafe = |text| FilamentColourRef::New {
            referential_id: tint,
            name: name("Café"),
            shade: shade(text),
        };

        let extrudo = store_filament(&mut database, "Extrudo", cafe("#6f4e37")).await;
        let plastica = store_filament(&mut database, "Plastica", cafe("#000000")).await;

        let colour_id = extrudo.data.colour_id.unwrap();
        let value = database
            .repository::<ReferentialEntry>()
            .fetch_by_id(colour_id)
            .await
            .unwrap();

        assert_eq!((value.data.referential_id, value.data.name.as_str()), (tint, "Café"));
        assert_eq!(value.data.shape.shade(), Some(&shade("#6f4e37")));
        assert_eq!(
            (extrudo.data.colour.unwrap().as_str(), extrudo.data.shade.unwrap()),
            ("Café", shade("#6f4e37"))
        );
        assert_eq!(
            (plastica.data.colour_id, plastica.data.shade),
            (Some(colour_id), Some(shade("#6f4e37"))),
            "a name the attribute has takes its value, with its shade"
        );

        let patch = ReferentialEntryPatch {
            name: Some(name("Moka")),
            shade: Some(Some(shade("#5c4033"))),
            ..Default::default()
        };

        database
            .repository::<ReferentialEntry>()
            .patch(colour_id, patch)
            .await
            .unwrap();

        let renamed = database.repository::<Filament>().fetch_by_id(extrudo.id).await.unwrap();

        assert_eq!(
            (renamed.data.colour.unwrap().as_str(), renamed.data.shade.unwrap()),
            ("Moka", shade("#5c4033"))
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_colour_is_a_value_of_a_colour_attribute(pool: PgPool) {
        let mut database = Database::from(pool);
        let finish = database
            .repository::<Referential>()
            .insert(&referential("Finish"))
            .await
            .unwrap()
            .id;
        let matte = NewReferentialEntry {
            name: name("Matte"),
            code: None,
            shade: None,
        };

        let matte = database
            .repository::<ReferentialEntry>()
            .find_or_insert(finish, &matte)
            .await
            .unwrap();

        for colour in [
            FilamentColourRef::Id(matte),
            FilamentColourRef::New {
                referential_id: ReferentialId(999),
                name: name("Café"),
                shade: shade("#6f4e37"),
            },
        ] {
            let new = NewFilament {
                brand: name("Extrudo"),
                kind: ReferentialEntryRef::Name(name("PLA")),
                colour,
                note: None,
            };

            let error = database.repository::<Filament>().insert(&new).await.unwrap_err();

            assert!(matches!(error, Error::ForeignKeyViolation), "{error:?}");
        }
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn deleting_a_colour_value_or_its_attribute_clears_the_filaments_colour(pool: PgPool) {
        let mut database = Database::from(pool);
        let tint = store_colour_attribute(&mut database, "Tint").await;
        let colour = FilamentColourRef::New {
            referential_id: tint,
            name: name("Café"),
            shade: shade("#6f4e37"),
        };

        let filament = store_filament(&mut database, "Extrudo", colour).await;
        let colour_id = filament.data.colour_id.unwrap();
        let expected = [cleared(
            ItemKind::Filament,
            filament.id.0,
            "Extrudo PLA Café",
            &[],
            ReferenceField::ColourId,
        )];

        let impact = database
            .repository::<Referential>()
            .deletion_impact(tint)
            .await
            .unwrap();

        assert!(impact.contains(&expected[0]), "{impact:?}");
        assert_deletion_impact_contract::<ReferentialEntry>(&mut database, None, colour_id, &expected).await;

        let cleared = database
            .repository::<Filament>()
            .fetch_by_id(filament.id)
            .await
            .unwrap();

        assert_eq!(
            (cleared.data.colour_id, cleared.data.colour, cleared.data.shade),
            (None, None, None)
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_colour_value_s_replacement_takes_its_filaments_unless_it_makes_two_alike(pool: PgPool) {
        let mut database = Database::from(pool);
        let tint = store_colour_attribute(&mut database, "Tint").await;
        let colour = |label| FilamentColourRef::New {
            referential_id: tint,
            name: name(label),
            shade: shade("#6f4e37"),
        };

        let cafe = store_filament(&mut database, "Extrudo", colour("Café")).await;
        let moka = store_filament(&mut database, "Extrudo", colour("Moka")).await;
        let [cafe_id, moka_id] = [&cafe, &moka].map(|filament| filament.data.colour_id.unwrap());

        let error = database
            .repository::<ReferentialEntry>()
            .replace(cafe_id, moka_id)
            .await
            .unwrap_err();

        let Error::Replacement(ReplacementError::Duplicates(duplicates)) = error else {
            panic!("{error:?}")
        };

        assert_eq!(
            duplicates.iter().map(|item| (item.kind, item.id)).collect::<Vec<_>>(),
            [(ItemKind::Filament, cafe.id.0)],
            "Extrudo PLA Café would be alike Extrudo PLA Moka"
        );

        database.repository::<Filament>().delete(moka.id).await.unwrap();
        database
            .repository::<ReferentialEntry>()
            .replace(cafe_id, moka_id)
            .await
            .unwrap();

        let moved = database.repository::<Filament>().fetch_by_id(cafe.id).await.unwrap();

        assert_eq!(moved.data.colour.unwrap().as_str(), "Moka");
    }

    /// Applies the migrations before filaments took a colour value, runs `before`, stores the filaments of `filaments`
    /// by brand, colour and shade, then applies the others.
    async fn migrate_filaments(pool: &PgPool, before: &'static str, filaments: &[(&str, &str, &str)]) {
        crate::MIGRATOR.run_to(20, pool).await.unwrap();
        sqlx::raw_sql(before).execute(pool).await.unwrap();

        for (brand, colour, shade) in filaments {
            sqlx::query("INSERT INTO filaments (brand, colour, shade) VALUES ($1, $2, $3)")
                .bind(brand)
                .bind(colour)
                .bind(shade)
                .execute(pool)
                .await
                .unwrap();
        }

        crate::MIGRATOR.run(pool).await.unwrap();
    }

    /// The names, codes and shades of the values of the colour attribute `label`, in their order.
    async fn colour_values(pool: &PgPool, label: &str) -> Vec<(String, String, Option<String>)> {
        sqlx::query_as(
            "SELECT entries.name, entries.code, entries.shade FROM referential_entries AS entries \
             JOIN referentials ON referentials.id = entries.referential_id \
             WHERE referentials.name = $1 AND referentials.shape = 'colour' ORDER BY entries.position",
        )
        .bind(label)
        .fetch_all(pool)
        .await
        .unwrap()
    }

    #[sqlx::test(migrations = false)]
    async fn the_migration_gives_existing_filaments_a_value_of_a_new_colour_attribute(pool: PgPool) {
        migrate_filaments(
            &pool,
            "INSERT INTO referentials (name, shape) VALUES ('Couleur', 'code')",
            &[
                ("Extrudo", "Blanc", "#ffffff"),
                ("Plastica", "Blanc", "#ffffff"),
                ("Extrudo", "Bleu ciel", "#87ceeb"),
            ],
        )
        .await;

        assert_eq!(
            colour_values(&pool, "Couleur des filaments").await,
            [
                ("Blanc".to_owned(), "BL".to_owned(), Some("#ffffff".to_owned())),
                ("Bleu ciel".to_owned(), "BLCI".to_owned(), Some("#87ceeb".to_owned())),
            ],
            "Couleur is taken by an attribute of codes"
        );

        let filaments = Database::from(pool).repository::<Filament>().fetch_all().await.unwrap();

        assert_eq!(
            filaments
                .iter()
                .map(|filament| (
                    filament.data.brand.as_str(),
                    filament.data.colour.as_ref().unwrap().as_str()
                ))
                .collect::<Vec<_>>(),
            [("Extrudo", "Blanc"), ("Extrudo", "Bleu ciel"), ("Plastica", "Blanc")]
        );
    }

    #[sqlx::test(migrations = false)]
    async fn the_migration_gives_existing_filaments_the_values_of_their_names_in_the_first_colour_attribute(
        pool: PgPool,
    ) {
        migrate_filaments(
            &pool,
            "INSERT INTO referentials (name, shape) VALUES ('Tint', 'colour'), ('Paint', 'colour'); \
             INSERT INTO referential_entries (referential_id, shape, position, name, code, shade) \
             SELECT id, shape, 1, 'Blanc', 'BL', NULL FROM referentials WHERE name = 'Tint' \
             UNION ALL SELECT id, shape, 2, 'Noir', 'NO', '#000000' FROM referentials WHERE name = 'Tint'",
            &[
                ("Extrudo", "Blanc", "#ffffff"),
                ("Extrudo", "Noir", "#111111"),
                ("Extrudo", "Café", "#6f4e37"),
            ],
        )
        .await;

        assert_eq!(
            colour_values(&pool, "Tint").await,
            [
                ("Blanc".to_owned(), "BL".to_owned(), Some("#ffffff".to_owned())),
                ("Noir".to_owned(), "NO".to_owned(), Some("#000000".to_owned())),
                ("Café".to_owned(), "CA".to_owned(), Some("#6f4e37".to_owned())),
            ],
            "a value without a shade takes the filament's, and a value with one keeps it"
        );
        assert!(colour_values(&pool, "Paint").await.is_empty());
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn deleting_a_filament_takes_its_offers_and_the_recipe_lines_using_it(pool: PgPool) {
        let mut database = Database::from(pool);
        let catalogue = store_catalogue(&mut database).await;

        assert_deletion_impact_contract::<Filament>(
            &mut database,
            Some(FilamentId(2)),
            FilamentId(1),
            &[
                touched(
                    ItemKind::Offer,
                    catalogue.filament_offer,
                    "Plastica PLA Silver · Loft Depot",
                    &[(ItemKind::Filament, 1)],
                    None,
                ),
                touched(
                    ItemKind::RecipeLine,
                    catalogue.piece_line,
                    "Lamp Orbit Desk v1 · DESK-A · DESK-FOOT",
                    &[
                        (ItemKind::Product, catalogue.product),
                        (ItemKind::ProductVersion, catalogue.product_version),
                        (ItemKind::ProductVariant, catalogue.product_variant),
                    ],
                    Some(ReferenceField::FilamentId),
                ),
            ],
        )
        .await;
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_replacement_takes_the_recipe_lines_of_a_deleted_filament(pool: PgPool) {
        let mut database = Database::from(pool);

        store_catalogue(&mut database).await;
        assert_replacement_contract::<Filament>(&mut database, FilamentId(1), FilamentId(2), FilamentId(999)).await;
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn a_replacement_cannot_duplicate_a_recipe_line_of_its_variant(pool: PgPool) {
        let mut database = Database::from(pool);
        let catalogue = store_catalogue(&mut database).await;

        database
            .repository::<RecipeLine>()
            .insert(&(
                ProductVariantId(catalogue.product_variant),
                NewRecipeLine::PrintedPiece {
                    printed_piece_id: PrintedPieceId(catalogue.printed_piece),
                    printed_piece_version_id: None,
                    filament_id: FilamentId(2),
                    count: Positive::new(1).unwrap(),
                },
            ))
            .await
            .unwrap();

        let error = database
            .repository::<Filament>()
            .replace(FilamentId(1), FilamentId(2))
            .await
            .unwrap_err();

        let Error::Replacement(ReplacementError::Duplicates(duplicates)) = error else {
            panic!("{error:?}")
        };

        assert_eq!(
            duplicates.iter().map(|item| (item.kind, item.id)).collect::<Vec<_>>(),
            [(ItemKind::RecipeLine, catalogue.piece_line)],
            "a variant has one line per piece version and filament"
        );
    }
}
