use acebau_unit::{DataSize, Fraction, Length, Power, Price, PricePerEnergy, PricePerTime, Time};
use rust_decimal::dec;
use sqlx::PgPool;
use time::OffsetDateTime;

use super::{expanded, repository, singleton, view};
use crate::{
    Connection, Database, Entity, Executor, Validated,
    models::*,
    types::{Code, FileName, NonBlank, NonNegative, Percentage, Positive, Shade},
    views::{FilamentBrand, FilamentColour, OfferPrice, OfferPriceFilter},
};

fn name(text: &str) -> NonBlank {
    NonBlank::new(text).unwrap()
}

fn validated<E: Entity + Clone>(entity: E) -> (Validated<E>, E) {
    (entity.clone().validate().unwrap(), entity)
}

fn environment(city: &str) -> Environment {
    Environment {
        name: name(city),
        electricity_price: NonNegative::new(PricePerEnergy::new(dec!(0.2))).unwrap(),
        usage: Percentage::new(Fraction::new(dec!(0.35))).unwrap(),
        fixed_costs: None,
        labour_rate: NonNegative::new(PricePerTime::new(20)).unwrap(),
    }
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
async fn environments(pool: PgPool) {
    repository::<Environment, _, _>(
        &mut Database::from(pool),
        ["Rennes", "Lorient", "Brest"].map(|label| validated(environment(label))),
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
async fn machine_models(pool: PgPool) {
    repository::<MachineModel, _, _>(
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
async fn machines(pool: PgPool) {
    let mut database = Database::from(pool);
    let mut places = Vec::new();

    // Each expanded row keeps the same machine count when another machine is deleted.
    for city in ["Brest", "Lorient", "Rennes"] {
        let place = database
            .repository::<Environment>()
            .insert(&environment(city).validate().unwrap())
            .await
            .unwrap();

        places.push(place.id);
    }

    let printer = database
        .repository::<MachineModel>()
        .insert(&model("P1S").validate().unwrap())
        .await
        .unwrap();

    let machines = [("Rose", places[0]), ("Vert", places[1]), ("Bleu", places[2])].map(|(nickname, environment_id)| {
        validated(Machine {
            nickname: name(nickname),
            machine_model_id: printer.id,
            environment_id,
            purchase_price: NonNegative::new(Price::new(200)).unwrap(),
            additional_parts: None,
            nozzle_diameter: Positive::new(Length::from_micrometres(400)).unwrap(),
            purchase_date: None,
            printed_time: NonNegative::new(Time::from_hours(1)).unwrap(),
            state: MachineState::Available,
        })
    });

    let rows = repository::<Machine, _, _>(
        &mut database,
        machines,
        Clone::clone,
        || MachinePatch {
            state: Some(MachineState::Maintenance),
            ..Default::default()
        },
        |row| row.state = MachineState::Maintenance,
        |row| &row.nickname,
    )
    .await;

    expanded(&mut database, rows).await;
}

fn supplier(label: &str) -> Supplier {
    Supplier {
        name: name(label),
        website: None,
        email: None,
        phone: None,
        note: None,
    }
}

fn material(label: &str) -> NewMaterial {
    NewMaterial {
        name: name(label),
        category: None,
        unit: MaterialUnit::Metre,
        kind: MaterialKind::Component,
        note: None,
    }
}

#[sqlx::test(migrator = "crate::MIGRATOR")]
async fn suppliers(pool: PgPool) {
    repository::<Supplier, _, _>(
        &mut Database::from(pool),
        ["Delta", "Beta", "Alpha"].map(|label| validated(supplier(label))),
        Clone::clone,
        || SupplierPatch {
            note: Some(Some(name("Local"))),
            ..Default::default()
        },
        |row| row.note = Some(name("Local")),
        |row| &row.name,
    )
    .await;
}

#[sqlx::test(migrator = "crate::MIGRATOR")]
async fn materials(pool: PgPool) {
    repository::<Material, _, _>(
        &mut Database::from(pool),
        ["Tape", "Cord", "Cable"].map(|label| {
            let new = material(label);
            let expected = Material {
                name: new.name.clone(),
                category_id: None,
                unit: new.unit,
                kind: new.kind,
                note: new.note.clone(),
            };

            (new, expected)
        }),
        Clone::clone,
        || MaterialPatch {
            kind: Some(MaterialKind::Packaging),
            ..Default::default()
        },
        |row| row.kind = MaterialKind::Packaging,
        |row| &row.name,
    )
    .await;
}

#[sqlx::test(migrator = "crate::MIGRATOR")]
async fn filaments_and_their_brands_and_colours(pool: PgPool) {
    let mut database = Database::from(pool);
    let shade = Shade::new("#cccccc").unwrap();
    let kind_id = database
        .repository::<ReferentialEntry>()
        .resolve::<FilamentKinds>(&ReferentialEntryRef::Name(name("PLA")))
        .await
        .unwrap();

    let filaments = [("Prusa", "Grey"), ("Polymaker", "Silver"), ("Elegoo", "Pearl")].map(|(brand, colour)| {
        let expected = Filament {
            brand: name(brand),
            kind_id: Some(kind_id),
            colour: name(colour),
            shade: shade.clone(),
            note: None,
        };
        let new = NewFilament {
            brand: expected.brand.clone(),
            kind: ReferentialEntryRef::Id(kind_id),
            colour: expected.colour.clone(),
            shade: expected.shade.clone(),
            note: expected.note.clone(),
        };

        (new, expected)
    });

    repository::<Filament, _, _>(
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

    let brands = ["Elegoo", "Polymaker"].map(|brand| FilamentBrand { name: name(brand) });
    let colours = ["Pearl", "Silver"].map(|colour| FilamentColour {
        name: name(colour),
        shade: shade.clone(),
    });

    view(&mut database, &brands, (), &brands).await;
    view(&mut database, &colours, (), &colours).await;
}

#[sqlx::test(migrator = "crate::MIGRATOR")]
async fn offers_and_prices(pool: PgPool) {
    let mut database = Database::from(pool);
    let vendor = database
        .repository::<Supplier>()
        .insert(&supplier("Alpha").validate().unwrap())
        .await
        .unwrap();

    let cable = database
        .repository::<Material>()
        .insert(&material("Cable"))
        .await
        .unwrap();

    let offers = [20, 15, 10].map(|price| {
        validated(Offer {
            item: OfferItem::Material(cable.id),
            supplier_id: vendor.id,
            brand: None,
            link: None,
            lot_price: NonNegative::new(Price::new(price)).unwrap(),
            quantity_per_lot: Positive::new(dec!(10)).unwrap(),
        })
    });

    let rows = repository::<Offer, _, _>(
        &mut database,
        offers,
        Clone::clone,
        || OfferPatch {
            brand: Some(Some(name("Acme"))),
            ..Default::default()
        },
        |row| row.brand = Some(name("Acme")),
        |row| &row.id,
    )
    .await;

    let offer_id = rows.records[1].id;
    let new_price = NonNegative::new(Price::new(12)).unwrap();

    database
        .repository::<Offer>()
        .update(
            offer_id,
            OfferPatch {
                lot_price: Some(new_price),
                ..Default::default()
            },
        )
        .await
        .unwrap();

    // Fix the day independently of when each offer was stored.
    let changed_on = OffsetDateTime::UNIX_EPOCH.date();

    sqlx::query("UPDATE offer_prices SET changed_on = $1")
        .bind(changed_on)
        .execute(database.executor())
        .await
        .unwrap();

    let mut prices: Vec<_> = rows
        .records
        .iter()
        .map(|record| OfferPrice {
            offer_id: record.id,
            changed_on,
            lot_price: record.lot_price,
            quantity_per_lot: record.quantity_per_lot,
        })
        .collect();

    prices.push(OfferPrice {
        lot_price: new_price,
        ..prices[1].clone()
    });

    let filter = OfferPriceFilter {
        offer_id: Some(offer_id),
    };

    view(&mut database, &prices, filter, &prices[1..]).await;
}

#[sqlx::test(migrator = "crate::MIGRATOR")]
async fn files(pool: PgPool) {
    let files = ["tmp", "base", "arm"].map(|label| {
        validated(File {
            name: FileName::new(label).unwrap(),
            storage_key: label.to_owned(),
            size: DataSize::from_bytes(12),
            added_at: OffsetDateTime::UNIX_EPOCH,
        })
    });

    repository::<File, _, _>(
        &mut Database::from(pool),
        files,
        Clone::clone,
        || FilePatch {
            size: Some(DataSize::from_bytes(42)),
            ..Default::default()
        },
        |row| row.size = DataSize::from_bytes(42),
        |row| &row.name,
    )
    .await;
}

fn piece(reference: &str) -> NewPrintedPiece {
    NewPrintedPiece {
        reference: name(reference),
        description: None,
        file_id: None,
    }
}

#[sqlx::test(migrator = "crate::MIGRATOR")]
async fn printed_pieces(pool: PgPool) {
    let mut database = Database::from(pool);
    let rows = repository::<PrintedPiece, _, _>(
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

    expanded(&mut database, rows).await;
}

#[sqlx::test(migrator = "crate::MIGRATOR")]
async fn printed_piece_versions(pool: PgPool) {
    let mut database = Database::from(pool);
    let base = database
        .repository::<PrintedPiece>()
        .insert(&piece("Base"))
        .await
        .unwrap();

    repository::<PrintedPieceVersion, _, _>(
        &mut database,
        [2, 3, 4].map(|number| {
            (
                NewPrintedPieceVersion {
                    printed_piece_id: base.id,
                    copy_from: None,
                },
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

fn product(label: &str) -> NewProduct {
    NewProduct {
        category: ReferentialEntryRef::Name(name("Lamp")),
        collection: ReferentialEntryRef::Name(name("Ondra")),
        name: Some(name(label)),
    }
}

#[sqlx::test(migrator = "crate::MIGRATOR")]
async fn products(pool: PgPool) {
    let mut database = Database::from(pool);
    let category_id = database
        .repository::<ReferentialEntry>()
        .resolve::<ProductCategories>(&ReferentialEntryRef::Name(name("Lamp")))
        .await
        .unwrap();

    let collection_id = database
        .repository::<ReferentialEntry>()
        .resolve::<Collections>(&ReferentialEntryRef::Name(name("Ondra")))
        .await
        .unwrap();

    repository::<Product, _, _>(
        &mut database,
        [("Desk", "DES"), ("Floor", "FLO"), ("Bed", "BED")].map(|(label, code)| {
            (
                product(label),
                Product {
                    category_id: Some(category_id),
                    collection_id: Some(collection_id),
                    name: Some(name(label)),
                    code: Some(Code::new(code).unwrap()),
                    current_version_id: None,
                },
            )
        }),
        Clone::clone,
        || ProductPatch {
            name: Some(Some(name("Wall"))),
            ..Default::default()
        },
        |row| row.name = Some(name("Wall")),
        |row| &row.name,
    )
    .await;
}

#[sqlx::test(migrator = "crate::MIGRATOR")]
async fn product_versions(pool: PgPool) {
    let mut database = Database::from(pool);
    let desk = database.repository::<Product>().insert(&product("Desk")).await.unwrap();
    let versions = [(1, 50), (2, 60), (3, 70)].map(|(number, price)| {
        let price = NonNegative::new(Price::new(price)).unwrap();

        (
            (
                desk.id,
                NewProductVersion {
                    price: Some(price),
                    ..Default::default()
                },
            ),
            ProductVersion {
                product_id: desk.id,
                number: Positive::new(number).unwrap(),
                price,
                reseller_divider: ResellerDivider::DEFAULT,
                description: None,
            },
        )
    });

    repository::<ProductVersion, _, _>(
        &mut database,
        versions,
        Clone::clone,
        || ProductVersionPatch {
            description: Some(Some(name("Wide"))),
            ..Default::default()
        },
        |row| row.description = Some(name("Wide")),
        |row| &row.number,
    )
    .await;
}

fn referential(label: &str) -> NewReferential {
    NewReferential {
        name: name(label),
        shape: ReferentialShape::Code,
    }
}

#[sqlx::test(migrator = "crate::MIGRATOR")]
async fn referentials(pool: PgPool) {
    let mut database = Database::from(pool);
    let rows = repository::<Referential, _, _>(
        &mut database,
        ["Size", "Finish", "Colour"].map(|label| {
            let new = referential(label);
            let expected = Referential {
                kind: ReferentialKind::Custom(new.name.clone()),
                shape: new.shape,
            };

            (new, expected)
        }),
        Clone::clone,
        || ReferentialPatch {
            name: Some(name("Surface")),
        },
        |row| row.kind = ReferentialKind::Custom(name("Surface")),
        |row| match &row.kind {
            ReferentialKind::Custom(label) => label,
            ReferentialKind::Builtin(_) => unreachable!(),
        },
    )
    .await;

    expanded(&mut database, rows).await;
}

#[sqlx::test(migrator = "crate::MIGRATOR")]
async fn referential_entries(pool: PgPool) {
    let mut database = Database::from(pool);
    let sizes = database
        .repository::<Referential>()
        .insert(&referential("Size"))
        .await
        .unwrap();
    let entries = [("Small", "SMA"), ("Medium", "MED"), ("Large", "LAR")].map(|(label, code)| {
        let code = Code::new(code).unwrap();

        (
            NewReferentialEntry {
                referential_id: sizes.id,
                name: name(label),
                code: Some(code.clone()),
                shade: None,
            },
            ReferentialEntry {
                referential_id: sizes.id,
                name: name(label),
                shape: ReferentialEntryShape::Code(code),
            },
        )
    });

    let rows = repository::<ReferentialEntry, _, _>(
        &mut database,
        entries,
        Clone::clone,
        || ReferentialEntryPatch {
            name: Some(name("Regular")),
            ..Default::default()
        },
        |row| row.name = name("Regular"),
        |row| &row.id,
    )
    .await;

    expanded(&mut database, rows).await;
}

#[sqlx::test(migrator = "crate::MIGRATOR")]
async fn settings(pool: PgPool) {
    let mut database = Database::from(pool);
    let initial = Settings {
        shown_cost: ShownCost::Highest,
        ..Default::default()
    };
    let patch = || SettingsPatch {
        length_unit: Some(PreferredLengthUnit::Metre),
        ..Default::default()
    };
    let expected = Settings {
        length_unit: PreferredLengthUnit::Metre,
        ..initial.clone()
    };
    let mut transaction = database.begin().await.unwrap();

    singleton(&mut transaction, &initial, patch(), &expected).await;
    transaction.rollback().await.unwrap();
    singleton(&mut database, &initial, patch(), &expected).await;
}
