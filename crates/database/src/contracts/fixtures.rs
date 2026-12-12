use acebau_unit::{DataSize, Fraction, Length, Power, Price, PricePerEnergy, PricePerTime, Time};
use rust_decimal::dec;
use sqlx::PgPool;
use time::OffsetDateTime;

use super::{expanded, repository, singleton, view};
use crate::{
    Connection, Database, Entity, Executor, Validated,
    models::*,
    types::{FileName, NonBlank, NonNegative, Percentage, Positive, Shade},
    views::{FilamentBrand, FilamentColour, OfferPrice, OfferPriceFilter},
};

fn name(text: &str) -> NonBlank {
    NonBlank::new(text).unwrap()
}

fn environment(city: &str) -> Validated<Environment> {
    Environment {
        name: name(city),
        electricity_price: NonNegative::new(PricePerEnergy::new(dec!(0.2))).unwrap(),
        usage: Percentage::new(Fraction::new(dec!(0.35))).unwrap(),
        fixed_costs: None,
        labour_rate: NonNegative::new(PricePerTime::new(20)).unwrap(),
    }
    .validate()
    .unwrap()
}

fn model(label: &str) -> Validated<MachineModel> {
    MachineModel {
        brand: name("Bambu Lab"),
        name: name(label),
        power_consumption: Positive::new(Power::from_watts(100)).unwrap(),
        average_lifetime: Positive::new(Time::from_hours(500)).unwrap(),
        maintenance_cost: None,
    }
    .validate()
    .unwrap()
}

#[sqlx::test(migrator = "crate::MIGRATOR")]
async fn environments(pool: PgPool) {
    repository::<Environment, _>(
        &mut Database::from(pool),
        ["Rennes", "Lorient", "Brest"].map(environment),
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
    repository::<MachineModel, _>(
        &mut Database::from(pool),
        ["A1", "P1S", "H2D"].map(model),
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
    let place = database
        .repository::<Environment>()
        .insert(&environment("Brest"))
        .await
        .unwrap();

    let printer = database
        .repository::<MachineModel>()
        .insert(&model("P1S"))
        .await
        .unwrap();

    let machines = ["Rose", "Vert", "Bleu"].map(|nickname| {
        Machine {
            nickname: name(nickname),
            machine_model_id: printer.id,
            environment_id: place.id,
            purchase_price: NonNegative::new(Price::new(200)).unwrap(),
            additional_parts: None,
            nozzle_diameter: Positive::new(Length::from_micrometres(400)).unwrap(),
            purchase_date: None,
            printed_time: NonNegative::new(Time::from_hours(1)).unwrap(),
            state: MachineState::Available,
        }
        .validate()
        .unwrap()
    });

    let rows = repository::<Machine, _>(
        &mut database,
        machines,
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

fn supplier(label: &str) -> Validated<Supplier> {
    Supplier {
        name: name(label),
        website: None,
        email: None,
        phone: None,
        note: None,
    }
    .validate()
    .unwrap()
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
    repository::<Supplier, _>(
        &mut Database::from(pool),
        ["Delta", "Beta", "Alpha"].map(supplier),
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
    repository::<Material, _>(
        &mut Database::from(pool),
        ["Tape", "Cord", "Cable"].map(material),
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
    let filaments =
        [("Prusa", "Grey"), ("Polymaker", "Silver"), ("Elegoo", "Pearl")].map(|(brand, colour)| NewFilament {
            brand: name(brand),
            kind: ReferentialEntryRef::Name(name("PLA")),
            colour: name(colour),
            shade: shade.clone(),
            note: None,
        });

    repository::<Filament, _>(
        &mut database,
        filaments,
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
        .insert(&supplier("Alpha"))
        .await
        .unwrap();

    let cable = database
        .repository::<Material>()
        .insert(&material("Cable"))
        .await
        .unwrap();

    let offers = [20, 15, 10].map(|price| {
        Offer {
            item: OfferItem::Material(cable.id),
            supplier_id: vendor.id,
            brand: None,
            link: None,
            lot_price: NonNegative::new(Price::new(price)).unwrap(),
            quantity_per_lot: Positive::new(dec!(10)).unwrap(),
        }
        .validate()
        .unwrap()
    });

    let (records, _) = repository::<Offer, _>(
        &mut database,
        offers,
        || OfferPatch {
            brand: Some(Some(name("Acme"))),
            ..Default::default()
        },
        |row| row.brand = Some(name("Acme")),
        |row| &row.id,
    )
    .await;

    // Fix the day independently of when each offer was stored.
    let changed_on = OffsetDateTime::UNIX_EPOCH.date();

    sqlx::query("UPDATE offer_prices SET changed_on = $1")
        .bind(changed_on)
        .execute(database.executor())
        .await
        .unwrap();

    let prices: Vec<_> = records
        .iter()
        .map(|record| OfferPrice {
            offer_id: record.id,
            changed_on,
            lot_price: record.lot_price,
            quantity_per_lot: record.quantity_per_lot,
        })
        .collect();

    let filter = OfferPriceFilter {
        offer_id: Some(records[1].id),
    };

    view(&mut database, &prices, filter, &prices[1..]).await;
}

#[sqlx::test(migrator = "crate::MIGRATOR")]
async fn files(pool: PgPool) {
    let files = ["tmp", "base", "arm"].map(|label| {
        File {
            name: FileName::new(label).unwrap(),
            storage_key: label.to_owned(),
            size: DataSize::from_bytes(12),
            added_at: OffsetDateTime::UNIX_EPOCH,
        }
        .validate()
        .unwrap()
    });

    repository::<File, _>(
        &mut Database::from(pool),
        files,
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
    let rows = repository::<PrintedPiece, _>(
        &mut database,
        ["Foot", "Base", "Arm"].map(piece),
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

    repository::<PrintedPieceVersion, _>(
        &mut database,
        [NewPrintedPieceVersion {
            printed_piece_id: base.id,
            copy_from: None,
        }; 3],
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
    repository::<Product, _>(
        &mut Database::from(pool),
        ["Desk", "Floor", "Bed"].map(product),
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
    let versions = [50, 60, 70].map(|price| {
        (
            desk.id,
            NewProductVersion {
                price: Some(NonNegative::new(Price::new(price)).unwrap()),
                ..Default::default()
            },
        )
    });

    repository::<ProductVersion, _>(
        &mut database,
        versions,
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
    let rows = repository::<Referential, _>(
        &mut database,
        ["Size", "Finish", "Colour"].map(referential),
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
    let entries = ["Small", "Medium", "Large"].map(|label| NewReferentialEntry {
        referential_id: sizes.id,
        name: name(label),
        code: None,
        shade: None,
    });

    let rows = repository::<ReferentialEntry, _>(
        &mut database,
        entries,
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
