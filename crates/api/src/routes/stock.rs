//! Counts and balances for a single workshop.

use std::num::NonZeroUsize;

use acebau_database::{
    Connection, Database, IsolationLevel,
    models::{
        EnvironmentId, FilamentId,
        stock::{
            HistoryPage, MovementOrder, StockCount, StockDetail, StockEdit, StockKind, StockList, StockMovementPage,
            StockReference, Workshop,
        },
    },
    types::NonBlank,
};
use axum::{extract::State, http::StatusCode};
use serde::Deserialize;

use crate::{json::Json, path::Path, query::Query, response::ErrorResponse};

#[derive(Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
#[serde(deny_unknown_fields)]
pub struct WorkshopQuery {
    /// Required unless the workshop is the only one.
    environment_id: Option<EnvironmentId>,
}

#[derive(Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
#[serde(deny_unknown_fields)]
pub struct MovementsQuery {
    /// Required unless the workshop is the only one.
    environment_id: Option<EnvironmentId>,
    /// Restrict to one reference, together with id.
    kind: Option<StockKind>,
    /// The identifier of the reference of this kind.
    id: Option<i64>,
    /// Required for a printed piece version and forbidden otherwise.
    filament_id: Option<FilamentId>,
    /// The most movements to return, capped at 20. Defaults to 20.
    #[param(value_type = Option<usize>, minimum = 1)]
    limit: Option<NonZeroUsize>,
    /// How many movements to skip. Defaults to zero.
    offset: Option<usize>,
    /// Order over the whole selection. By default the latest recorded movement comes first.
    #[param(inline, nullable = false)]
    sort: Option<MovementOrder>,
    /// Reverse the selected sort order.
    descending: Option<bool>,
}

#[derive(Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
#[serde(deny_unknown_fields)]
pub struct StockQuery {
    /// Required unless the workshop is the only one.
    environment_id: Option<EnvironmentId>,
    /// Required for a printed piece version and forbidden otherwise.
    filament_id: Option<FilamentId>,
}

#[derive(Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Path)]
pub struct StockPath {
    kind: StockKind,
    /// The filament, material, printed piece version or finished variant identifier.
    id: i64,
}

/// Changes the bin without recording a movement. Omission keeps it, null clears it.
#[derive(Deserialize, utoipa::ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StockBinPatch {
    #[serde(default, with = "serde_with::rust::double_option")]
    #[schema(nullable = true)]
    bin: Option<Option<NonBlank>>,
}

/// Lists the workshop's stock, grouped by filament range or product where applicable.
#[utoipa::path(
    get, path = "/api/stock/{kind}", tag = "stock",
    params(("kind" = StockKind, Path, description = "Which references to list"), WorkshopQuery),
    responses(
        (status = OK, description = "The references and totals, excluding uncounted quantities", body = StockList),
        (status = NOT_FOUND, description = "Unknown workshop or stock kind", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Missing workshop choice or invalid query", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "Database unavailable", body = ErrorResponse),
    ),
)]
pub async fn list_stock(
    State(mut database): State<Database>,
    Path(kind): Path<StockKind>,
    Query(query): Query<WorkshopQuery>,
) -> Result<Json<StockList>, ErrorResponse> {
    let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;
    let workshop = Workshop::resolve(&mut transaction, query.environment_id).await?;
    let list = workshop.list(&mut transaction, kind).await?;

    transaction.commit().await?;

    Ok(Json(list))
}

/// Lists a page of workshop movements, including records of deleted references.
#[utoipa::path(
    get, path = "/api/stock/movements", tag = "stock",
    params(MovementsQuery),
    responses(
        (status = OK, description = "Up to 20 movements and the offset of the next page", body = StockMovementPage),
        (status = NOT_FOUND, description = "Unknown workshop", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Missing workshop choice or invalid query", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "Database unavailable", body = ErrorResponse),
    ),
)]
pub async fn list_stock_movements(
    State(mut database): State<Database>,
    Query(query): Query<MovementsQuery>,
) -> Result<Json<StockMovementPage>, ErrorResponse> {
    let reference = StockReference::filter(query.kind, query.id, query.filament_id)?;

    let page = HistoryPage {
        offset: query.offset.unwrap_or_default(),
        limit: query.limit,
        sort: query.sort,
        descending: query.descending.unwrap_or_default(),
    };

    let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;
    let workshop = Workshop::resolve(&mut transaction, query.environment_id).await?;
    let history = workshop.history(&mut transaction, reference, page).await?;

    transaction.commit().await?;

    Ok(Json(history))
}

/// Reads the balance, bin and movements for one workshop reference.
#[utoipa::path(
    get, path = "/api/stock/{kind}/{id}", tag = "stock",
    params(StockPath, StockQuery),
    responses(
        (status = OK, description = "The reference and history", body = StockDetail),
        (status = NOT_FOUND, description = "Unknown workshop or reference", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Missing workshop choice or invalid reference", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "Database unavailable", body = ErrorResponse),
    ),
)]
pub async fn get_stock(
    State(mut database): State<Database>,
    Path(path): Path<StockPath>,
    Query(query): Query<StockQuery>,
) -> Result<Json<StockDetail>, ErrorResponse> {
    let reference = StockReference::new(path.kind, path.id, query.filament_id)?;
    let detail = StockDetail::apply(&mut database, query.environment_id, reference, None).await?;

    Ok(Json(detail))
}

/// Assigns or clears a storage bin without changing the physical count.
#[utoipa::path(
    patch, path = "/api/stock/{kind}/{id}", tag = "stock",
    params(StockPath, StockQuery), request_body = StockBinPatch,
    responses(
        (status = OK, description = "The reference as saved", body = StockDetail),
        (status = NOT_FOUND, description = "Unknown workshop or reference", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Missing workshop choice, invalid reference or malformed bin", body = ErrorResponse),
        (status = CONFLICT, description = "Concurrent update", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "Database unavailable", body = ErrorResponse),
    ),
)]
pub async fn update_stock_bin(
    State(mut database): State<Database>,
    Path(path): Path<StockPath>,
    Query(query): Query<StockQuery>,
    Json(patch): Json<StockBinPatch>,
) -> Result<Json<StockDetail>, ErrorResponse> {
    let reference = StockReference::new(path.kind, path.id, query.filament_id)?;

    let detail = StockDetail::apply(
        &mut database,
        query.environment_id,
        reference,
        patch.bin.map(StockEdit::Bin),
    )
    .await?;

    Ok(Json(detail))
}

/// Sets the physical balance, including zero. A piece can be counted in a filament before its first recipe.
#[utoipa::path(
    post, path = "/api/stock/{kind}/{id}/counts", tag = "stock",
    params(StockPath, StockQuery), request_body = StockCount,
    responses(
        (status = CREATED, description = "The new balance and movement history", body = StockDetail),
        (status = NOT_FOUND, description = "Unknown workshop or reference", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Missing workshop choice, invalid reference, quantity or unit", body = ErrorResponse),
        (status = CONFLICT, description = "Concurrent update", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "Database unavailable", body = ErrorResponse),
    ),
)]
pub async fn count_stock(
    State(mut database): State<Database>,
    Path(path): Path<StockPath>,
    Query(query): Query<StockQuery>,
    Json(count): Json<StockCount>,
) -> Result<(StatusCode, Json<StockDetail>), ErrorResponse> {
    let reference = StockReference::new(path.kind, path.id, query.filament_id)?;

    let detail = StockDetail::apply(
        &mut database,
        query.environment_id,
        reference,
        Some(StockEdit::Count(count)),
    )
    .await?;

    Ok((StatusCode::CREATED, Json(detail)))
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::testing::TestApp;

    async fn workshop(app: &TestApp, name: &str) -> Value {
        let new = json!({"name": name, "electricity_price": "0.2", "usage": "0.5", "labour_rate": "20"});

        app.create("/api/environments", &new).await["id"].clone()
    }

    async fn filament(app: &TestApp, colour: &str) -> Value {
        let new = json!({"brand":"Lunel", "kind":{"name":"PLA"}, "colour":colour, "shade":"#b9c9b8"});

        app.create("/api/filaments", &new).await["id"].clone()
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn counts_set_the_balance_in_one_workshop_and_preserve_every_snapshot(pool: PgPool) {
        let app = TestApp::new(pool);
        let id = filament(&app, "Mist").await;
        let reference = format!("/api/stock/filament/{id}");

        assert_eq!(app.get(&reference).await.1["code"], "invalid_input");

        let main = workshop(&app, "Hill").await;
        let first = app.get(&reference).await;

        assert_eq!(first.0, StatusCode::OK, "{}", first.1);
        assert_eq!(first.1["environment_id"], main);
        assert_eq!(first.1["history"], json!({"records":[],"total":0}));

        for field in ["physical", "reserved", "available", "bin"] {
            assert_eq!(first.1["item"][field], Value::Null);
        }

        let annex = workshop(&app, "Valley").await;
        let here = format!("{reference}?environment_id={main}");
        let there = format!("{reference}?environment_id={annex}");
        let counts = format!("{reference}/counts?environment_id={main}");

        assert_eq!(app.get(&there).await.1["item"], first.1["item"]);
        assert_eq!(app.get("/api/stock/filament").await.1["code"], "invalid_input");
        assert_eq!(app.get(&reference).await.1["code"], "invalid_input");
        assert_eq!(
            app.json(
                "POST",
                &format!("{reference}/counts"),
                &json!({"quantity":"1","unit":"gram"})
            )
            .await
            .1["code"],
            "invalid_input"
        );

        let bin = app.json("PATCH", &here, &json!({"bin":"B-07"})).await;

        assert_eq!(bin.0, StatusCode::OK, "{}", bin.1);
        assert_eq!(bin.1["item"]["bin"], "B-07");
        assert_eq!(bin.1["item"]["physical"], Value::Null);
        assert_eq!(bin.1["history"], json!({"records":[],"total":0}));

        for (quantity, unit, expected, change, reorder) in [
            ("1.25", "kilogram", "1250", Value::Null, false),
            ("900", "gram", "900", json!("-350"), true),
            ("0", "gram", "0", json!("-900"), true),
        ] {
            let count = json!({"quantity":quantity, "unit":unit, "note":"Shelf count"});
            let saved = app.create(&counts, &count).await;
            let fresh = app.get(&here).await.1;

            assert_eq!(fresh, saved);
            assert_eq!(fresh["item"]["physical"], expected);
            assert_eq!(fresh["item"]["available"], expected);
            assert_eq!(fresh["item"]["reserved"], "0");
            assert_eq!(fresh["item"]["bin"], "B-07");
            assert_eq!(fresh["item"]["reorder"], reorder);
            assert_eq!(fresh["history"]["records"][0]["change"], change);
            assert_eq!(fresh["history"]["records"][0]["balance"], expected);
        }

        assert_eq!(app.get(&there).await.1["item"], first.1["item"]);

        let catalogue = format!("/api/filaments/{id}");

        assert_eq!(
            app.json("PATCH", &catalogue, &json!({"colour":"Cloud"})).await.0,
            StatusCode::OK
        );

        let after = app.get(&here).await.1;
        let history = after["history"]["records"].as_array().unwrap();

        assert_eq!(after["item"]["name"], "Lunel · PLA · Cloud");
        assert_eq!(after["item"]["physical"], "0");
        assert_eq!(history.len(), 3);

        for (entry, balance) in history.iter().zip(["0", "900", "1250"]) {
            assert_eq!(entry["operation"], "count");
            assert_eq!(entry["environment_name"], "Hill");
            assert_eq!(entry["name"], "Lunel · PLA · Mist");
            assert_eq!(entry["note"], "Shelf count");
            assert_eq!(entry["unit"], "gram");
            assert_eq!(entry["balance"], balance);
            assert!(entry["occurred_at"].as_str().unwrap().ends_with('Z'));
        }

        assert_eq!(app.delete(&catalogue).await.0, StatusCode::NO_CONTENT);
        assert_eq!(app.get(&here).await.1["code"], "not_found");
        assert_eq!(
            app.get(&format!("/api/stock/movements?environment_id={main}")).await.1,
            after["history"]
        );
        assert_eq!(
            app.get(&format!("/api/stock/movements?environment_id={annex}")).await.1,
            json!({"records":[],"total":0})
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn movement_pages_bound_reads_and_edits_and_sort_the_whole_selection(pool: PgPool) {
        let app = TestApp::new(pool);
        let id = filament(&app, "Mist").await;
        let second = filament(&app, "Fog").await;
        let reference = format!("/api/stock/filament/{id}");
        let counts = format!("{reference}/counts");
        let history = format!("/api/stock/movements?kind=filament&id={id}");

        workshop(&app, "Hill").await;

        for quantity in 1..=22 {
            let count = json!({"unit":"gram", "quantity":quantity.to_string(), "note":format!("Lot {quantity:02}")});
            let saved = app.create(&counts, &count).await;

            assert_eq!(saved["history"]["total"], quantity);
            assert_eq!(saved["history"]["records"].as_array().unwrap().len(), quantity.min(20));
        }

        app.create(
            &format!("/api/stock/filament/{second}/counts"),
            &json!({"unit":"gram","quantity":"500"}),
        )
        .await;

        let first = app.get(&reference).await.1;
        let bin = app.json("PATCH", &reference, &json!({"bin":"Crate 7"})).await.1;
        let workshop = app.get("/api/stock/movements?limit=99999").await.1;

        assert_eq!(first["history"], bin["history"]);
        assert_eq!(first["history"]["records"].as_array().unwrap().len(), 20);
        assert_eq!(first["history"]["next"], 20);
        assert_eq!(first["history"]["total"], 22);
        assert_eq!(workshop["records"].as_array().unwrap().len(), 20);
        assert_eq!(workshop["next"], 20);
        assert_eq!(workshop["total"], 23);

        let last = app.get(&format!("{history}&offset=20")).await.1;

        assert_eq!(last["records"].as_array().unwrap().len(), 2);
        assert_eq!(last["records"][1]["note"], "Lot 01");
        assert!(last.get("next").is_none());

        for sort in ["date", "balance", "movement"] {
            let url = format!("{history}&sort={sort}&offset=1&limit=2");
            let ordered = app.get(&url).await.1;
            let descending = app.get(&format!("{url}&descending=true")).await.1;

            assert_eq!(ordered["records"][0]["balance"], "2");
            assert_eq!(descending["records"][0]["balance"], "21");
            assert_eq!(ordered["next"], 3);
        }

        let changes = app.get(&format!("{history}&sort=change&limit=1")).await.1;

        assert_eq!(changes["records"][0]["change"], "1");

        for invalid in ["limit=0", "sort=unknown", "kind=filament", "id=1", "filament_id=1"] {
            let response = app.get(&format!("/api/stock/movements?{invalid}")).await;

            assert_eq!(response.1["code"], "invalid_input");
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn ranges_distinguish_unknown_partial_and_complete_exact_totals(pool: PgPool) {
        let app = TestApp::new(pool);
        let first = filament(&app, "Mist").await;
        let second = filament(&app, "Fog").await;
        let range = "/api/stock/filament";

        workshop(&app, "Hill").await;
        app.create(
            "/api/filaments",
            &json!({"brand":"Lunel", "kind":{"name":"PETG"}, "colour":"Mist", "shade":"#b9c9b8"}),
        )
        .await;

        let list = app.get(range).await.1;
        let group = &list["groups"][1];

        assert_eq!(list["total"], 3);
        assert_eq!(list["uncounted"], 3);
        assert_eq!(list["groups"].as_array().unwrap().len(), 2);
        assert_eq!(group["name"], "Lunel · PLA");
        assert_eq!(group["total"], 2);
        assert_eq!(group["uncounted"], 2);
        assert_eq!(group["physical"], Value::Null);
        assert_eq!(group["reorder"], false);

        let count = |id: &Value| format!("{range}/{id}/counts");
        let grams = |quantity: &str| json!({"unit":"gram", "quantity":quantity});

        app.create(&count(&first), &grams("600")).await;

        let partial = app.get(range).await.1;
        let group = &partial["groups"][1];

        assert_eq!(partial["uncounted"], 2);
        assert_eq!(group["uncounted"], 1);
        assert_eq!(group["physical"], "600");
        assert_eq!(group["available"], "600");
        assert_eq!(group["reserved"], "0");
        assert_eq!(group["reorder"], true);

        let max = "79228162514264337593543950335";

        app.create(&count(&first), &grams(max)).await;
        app.create(&count(&second), &grams("0.001")).await;

        let full = app.get(range).await.1;
        let group = &full["groups"][1];

        assert_eq!(group["uncounted"], 0);
        assert_eq!(group["physical"], format!("{max}.001"));
        assert_eq!(group["available"], group["physical"]);

        let tiny = app.create(&count(&first), &grams("0.001")).await;

        assert_eq!(
            tiny["history"]["records"][0]["change"],
            "-79228162514264337593543950334.999"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn pieces_pair_each_version_with_a_recipe_or_counted_filament(pool: PgPool) {
        let app = TestApp::new(pool);
        let (variant, _) = app.create_variant("Cloud").await;

        let piece = app
            .create("/api/printed-pieces", &json!({"reference":"CLOUD-BASE"}))
            .await;

        let first = &piece["current_version"]["id"];

        let second = app
            .create(&format!("/api/printed-pieces/{}/versions", piece["id"]), &json!({}))
            .await;

        let mist = filament(&app, "Mist").await;
        let fog = filament(&app, "Fog").await;
        let pieces = "/api/stock/printed_piece";

        assert_eq!(app.get(pieces).await.1["total"], 0);

        let line = json!({
            "kind":"printed_piece", "printed_piece_id":piece["id"], "printed_piece_version_id":first,
            "filament_id":mist, "count":2
        });

        app.create(&format!("{variant}/recipe-lines"), &line).await;

        let recipes = app.get(pieces).await.1;

        assert_eq!(recipes["total"], 1);
        assert_eq!(recipes["uncounted"], 1);
        assert_eq!(
            recipes["groups"][0]["items"][0]["name"],
            "CLOUD-BASE · V1 · Lunel · PLA · Mist"
        );

        for (version, colour, pieces_count) in [(first, &mist, "3"), (first, &fog, "6"), (&second["id"], &mist, "0")] {
            let url = format!("{pieces}/{version}/counts?filament_id={colour}");

            app.create(&url, &json!({"quantity":pieces_count,"unit":"piece"})).await;
        }

        assert_eq!(app.delete(&variant).await.0, StatusCode::NO_CONTENT);

        let list = app.get(pieces).await.1;

        assert_eq!(list["total"], 3);
        assert_eq!(list["uncounted"], 0);

        for (version, colour, balance) in [(first, &mist, "3"), (first, &fog, "6"), (&second["id"], &mist, "0")] {
            let item = app.get(&format!("{pieces}/{version}?filament_id={colour}")).await.1;

            assert_eq!(item["item"]["available"], balance);
            assert_eq!(item["item"]["reorder"], false);
            assert_eq!(item["history"]["records"].as_array().unwrap().len(), 1);
            assert_eq!(item["history"]["records"][0]["reference"]["filament_id"], *colour);
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_finished_variant_keeps_its_counted_name_and_sku_after_deletion(pool: PgPool) {
        let app = TestApp::new(pool);
        let (variant, [_, _, created]) = app.create_variant("Cloud").await;
        let path = "/api/stock/product_variant";
        let count = format!("{path}/{}/counts", created["id"]);

        app.create(&count, &json!({"quantity":"4","unit":"piece"})).await;

        let list = app.get(path).await.1;
        let group = &list["groups"][0];

        assert_eq!(group["name"], "Lamp Orbit Cloud");
        assert_eq!(group["items"][0]["sku"], created["sku"]);
        assert_eq!(group["defects"], 0);
        assert_eq!(group["available"], "4");
        assert_eq!(app.delete(&variant).await.0, StatusCode::NO_CONTENT);
        assert_eq!(app.get(path).await.1["total"], 0);

        let history = app.get("/api/stock/movements").await.1;

        assert_eq!(history["records"][0]["name"], "Lamp Orbit Cloud");
        assert_eq!(history["records"][0]["sku"], created["sku"]);
        assert_eq!(history["records"][0]["balance"], "4");
        assert_eq!(history["records"][0]["unit"], "piece");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn packaging_and_fractional_materials_keep_their_own_units_and_bins(pool: PgPool) {
        let app = TestApp::new(pool);

        let packaging = app
            .create(
                "/api/materials",
                &json!({"name":"Box","unit":"piece","kind":"packaging"}),
            )
            .await;

        let cable = app
            .create("/api/materials", &json!({"name":"Cord","unit":"metre"}))
            .await;

        let catalogue = format!("/api/materials/{}", cable["id"]);
        let reference = format!("/api/stock/material/{}", cable["id"]);
        let counts = format!("{reference}/counts");
        let boxes = format!("/api/stock/material/{}/counts", packaging["id"]);

        workshop(&app, "Hill").await;
        app.create(&boxes, &json!({"unit":"piece","quantity":"0"})).await;
        app.create(&counts, &json!({"unit":"metre","quantity":"1.25001"})).await;

        let list = app.get("/api/stock/material").await.1;

        assert_eq!(list["groups"][0]["reorder"], true);
        assert_eq!(list["groups"][1]["reorder"], false);
        assert_eq!(list["groups"][1]["physical"], "1.25001");
        assert_eq!(
            app.json("PATCH", &reference, &json!({"bin":"Crate 7"})).await.0,
            StatusCode::OK
        );

        let refused = app.json("PATCH", &catalogue, &json!({"unit":"piece"})).await;

        assert_eq!(refused.0, StatusCode::CONFLICT);
        assert_eq!(refused.1["code"], "unit_in_use");
        assert_eq!(app.get(&reference).await.1["item"]["physical"], "1.25001");

        app.create(&counts, &json!({"unit":"metre","quantity":"0"})).await;

        for unit in ["piece", "metre", "gram"] {
            let changed = app.json("PATCH", &catalogue, &json!({"unit":unit})).await;
            let stock = app.get(&reference).await.1;

            assert_eq!(changed.0, StatusCode::OK, "{}", changed.1);
            assert_eq!(stock["item"]["unit"], unit);
            assert_eq!(stock["item"]["physical"], "0");
            assert_eq!(stock["item"]["bin"], "Crate 7");
            assert_eq!(stock["history"]["records"][1]["unit"], "metre");
            assert_eq!(stock["history"]["records"][1]["balance"], "1.25001");
        }

        let cleared = app.json("PATCH", &reference, &json!({"bin":null})).await;

        assert_eq!(cleared.0, StatusCode::OK);
        assert_eq!(cleared.1, app.get(&reference).await.1);
        assert_eq!(cleared.1["item"]["bin"], Value::Null);
        assert_eq!(cleared.1["history"]["records"].as_array().unwrap().len(), 2);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn rejects_invalid_identities_and_inexact_or_incompatible_counts_without_writing(pool: PgPool) {
        let app = TestApp::new(pool);
        let (_, [_, _, variant]) = app.create_variant("Cloud").await;
        let id = filament(&app, "Mist").await;
        let grams = format!("/api/stock/filament/{id}/counts");
        let units = format!("/api/stock/product_variant/{}/counts", variant["id"]);

        for (url, body) in [
            (grams.as_str(), json!({"quantity":"-0.1","unit":"gram"})),
            (&grams, json!({"quantity":1,"unit":"gram"})),
            (&grams, json!({"quantity":"1","unit":"metre"})),
            (
                &grams,
                json!({"quantity":"10000000000000000000000000000","unit":"kilogram"}),
            ),
            (&units, json!({"quantity":"1.5","unit":"piece"})),
            (&units, json!({"quantity":"2","unit":"piece","available":"9"})),
            (
                &format!("{grams}?filament_id={id}"),
                json!({"quantity":"1","unit":"gram"}),
            ),
            (
                "/api/stock/printed_piece/1/counts",
                json!({"quantity":"2","unit":"piece"}),
            ),
        ] {
            let error = app.json("POST", url, &body).await;

            assert_eq!(error.0, StatusCode::UNPROCESSABLE_ENTITY, "{url} {body}");
            assert_eq!(error.1["code"], "invalid_input");
        }

        for url in [
            "/api/stock/filament/999/counts",
            "/api/stock/printed_piece/999/counts?filament_id=1",
            "/api/stock/filament/1/counts?environment_id=999",
        ] {
            let response = app.json("POST", url, &json!({"quantity":"1","unit":"gram"})).await;

            assert_eq!(response.0, StatusCode::NOT_FOUND);
            assert_eq!(response.1["code"], "not_found");
        }

        assert_eq!(app.get("/api/stock/movements").await.1, json!({"records":[],"total":0}));
        assert_eq!(app.get("/api/stock/filament").await.1["uncounted"], 1);
    }
}
