//! Counts and balances for a single workshop.

pub mod defects;

use std::num::NonZeroUsize;

use acebau_database::{
    Connection, Database, IsolationLevel,
    models::{
        EnvironmentId, FilamentId,
        stock::{
            HistoryPage, MovementMode, MovementOrder, OverviewFilter, PurchaseOrder, StockBatch, StockCount,
            StockDetail, StockEdit, StockKind, StockList, StockMovement, StockMovementFilter, StockMovementPage,
            StockOperation, StockOverview, StockPage, StockPeriod, StockPreview, StockReference, StockTrend, Workshop,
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
pub struct StockListQuery {
    /// Required unless the workshop is the only one.
    environment_id: Option<EnvironmentId>,
    /// Group printed piece versions and filaments by their catalogue piece. Defaults to false.
    group_by_piece: Option<bool>,
}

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
pub struct OverviewQuery {
    /// Required unless the workshop is the only one.
    environment_id: Option<EnvironmentId>,
    /// Calendar days through today in Europe/Paris for idle colours. Defaults to 30.
    #[param(inline, nullable = false)]
    days: Option<StockPeriod>,
    /// Rows per panel, capped at 20. Defaults to five.
    #[param(value_type = Option<usize>, minimum = 1)]
    limit: Option<NonZeroUsize>,
    /// How many idle colours to skip.
    idle_offset: Option<usize>,
    /// How many supplies to skip.
    purchase_offset: Option<usize>,
    /// Order over all supplies to replenish. Defaults to least available first.
    #[param(inline, nullable = false)]
    sort: Option<PurchaseOrder>,
    /// Reverse the selected purchase order.
    descending: Option<bool>,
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
    /// Match part of the recorded item name, SKU, note or transfer workshop, ignoring case.
    search: Option<NonBlank>,
    /// Restrict to one type of movement.
    #[param(inline, nullable = false)]
    operation: Option<StockOperation>,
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
#[into_params(parameter_in = Query)]
#[serde(deny_unknown_fields)]
pub struct TrendQuery {
    /// Required unless the workshop is the only one.
    environment_id: Option<EnvironmentId>,
    /// Required for a printed piece version and forbidden otherwise.
    filament_id: Option<FilamentId>,
    /// Calendar days through today in Europe/Paris. Defaults to 30.
    #[param(inline, nullable = false)]
    days: Option<StockPeriod>,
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
    params(("kind" = StockKind, Path, description = "Which references to list"), StockListQuery),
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
    Query(query): Query<StockListQuery>,
) -> Result<Json<StockList>, ErrorResponse> {
    let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;
    let workshop = Workshop::resolve(&mut transaction, query.environment_id).await?;

    let list = workshop
        .list(&mut transaction, kind, query.group_by_piece.unwrap_or_default())
        .await?;

    transaction.commit().await?;

    Ok(Json(list))
}

/// Shows the workshop's alerts, purchase suggestions and idle colours.
#[utoipa::path(
    get, path = "/api/stock/overview", tag = "stock",
    params(OverviewQuery),
    responses(
        (status = OK, description = "Workshop counters and one page per panel", body = StockOverview),
        (status = NOT_FOUND, description = "Unknown workshop", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Missing workshop choice or invalid query", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "Database unavailable", body = ErrorResponse),
    ),
)]
pub async fn get_stock_overview(
    State(mut database): State<Database>,
    Query(query): Query<OverviewQuery>,
) -> Result<Json<StockOverview>, ErrorResponse> {
    let filter = OverviewFilter {
        environment_id: query.environment_id,
        period: query.days.unwrap_or_default(),
        idle_offset: query.idle_offset.unwrap_or_default(),
        purchases: StockPage {
            offset: query.purchase_offset.unwrap_or_default(),
            limit: query.limit.or(NonZeroUsize::new(5)),
            sort: query.sort,
            descending: query.descending.unwrap_or_default(),
        },
    };

    Ok(Json(database.view::<StockOverview>().overview(filter).await?))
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

    let filter = StockMovementFilter {
        environment_id: query.environment_id,
        reference,
        operation: query.operation,
        search: query.search,
        page: Some(page),
    };

    Ok(Json(database.repository::<StockMovement>().history(filter).await?))
}

/// Shows end-of-day physical stock and consumption for a workshop reference.
#[utoipa::path(
    get, path = "/api/stock/{kind}/{id}/trend", tag = "stock",
    params(StockPath, TrendQuery),
    responses(
        (status = OK, description = "The daily balances and activity over the period", body = StockTrend),
        (status = NOT_FOUND, description = "Unknown workshop or reference", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Missing workshop choice or invalid query", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "Database unavailable", body = ErrorResponse),
    ),
)]
pub async fn get_stock_trend(
    State(mut database): State<Database>,
    Path(path): Path<StockPath>,
    Query(query): Query<TrendQuery>,
) -> Result<Json<StockTrend>, ErrorResponse> {
    let reference = StockReference::new(path.kind, path.id, query.filament_id)?;
    let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;
    let workshop = Workshop::resolve(&mut transaction, query.environment_id).await?;
    let trend = workshop
        .trend(&mut transaction, reference, query.days.unwrap_or_default())
        .await?;

    transaction.commit().await?;

    Ok(Json(trend))
}

/// Checks all lines and returns the projected balances without changing stock or history.
#[utoipa::path(
    post, path = "/api/stock/movements/preview", tag = "stock",
    params(WorkshopQuery), request_body = StockBatch,
    responses(
        (status = OK, description = "The balances before and after each proposed change", body = StockPreview),
        (status = NOT_FOUND, description = "Unknown workshop or reference", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Missing workshop choice or invalid movement", body = ErrorResponse),
        (status = CONFLICT, description = "Current balances prevent the movement", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "Database unavailable", body = ErrorResponse),
    ),
)]
pub async fn preview_stock_movements(
    State(mut database): State<Database>,
    Query(query): Query<WorkshopQuery>,
    Json(batch): Json<StockBatch>,
) -> Result<Json<StockPreview>, ErrorResponse> {
    let preview = batch
        .apply(&mut database, query.environment_id, MovementMode::Preview)
        .await?;

    Ok(Json(preview))
}

/// Records all lines together, including opening counts and both sides of transfers, or leaves stock unchanged.
#[utoipa::path(
    post, path = "/api/stock/movements", tag = "stock",
    params(WorkshopQuery), request_body = StockBatch,
    responses(
        (status = CREATED, description = "The balances before and after each recorded change", body = StockPreview),
        (status = NOT_FOUND, description = "Unknown workshop or reference", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Missing workshop choice or invalid movement", body = ErrorResponse),
        (status = CONFLICT, description = "Current balances prevent the movement or concurrent update", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "Database unavailable", body = ErrorResponse),
    ),
)]
pub async fn record_stock_movements(
    State(mut database): State<Database>,
    Query(query): Query<WorkshopQuery>,
    Json(batch): Json<StockBatch>,
) -> Result<(StatusCode, Json<StockPreview>), ErrorResponse> {
    let result = batch
        .apply(&mut database, query.environment_id, MovementMode::Record)
        .await?;

    Ok((StatusCode::CREATED, Json(result)))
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
        (status = CONFLICT, description = "Count below the protected stock or concurrent update", body = ErrorResponse),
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
    async fn stock_overview_separates_alerts_from_thirty_day_purchases_and_idle_periods(pool: PgPool) {
        let app = TestApp::new(pool.clone());
        let workshop_id = workshop(&app, "Hill").await;
        let amber = filament(&app, "Amber").await;
        let mist = filament(&app, "Mist").await;
        let pearl = filament(&app, "Pearl").await;
        let supplier = app.create("/api/suppliers", &json!({"name":"Zircon"})).await;
        let url = "/api/stock/overview";
        let movements = "/api/stock/movements";
        let line = |id: &Value, quantity: &str| json!({"reference":{"kind":"filament","id":id},"unit":"gram","quantity":quantity});

        filament(&app, "Slate").await;

        for (price, size) in [("20", 1), ("19.99", 5), ("19.99", 2)] {
            app.create(
                &format!("/api/filaments/{amber}/offers"),
                &json!({
                    "supplier_id":supplier["id"], "lot_price":price, "spools_per_pack":size
                }),
            )
            .await;
        }

        app.create(
            movements,
            &json!({"operation":"count", "lines":[line(&amber, "4250"),line(&mist, "900"),line(&pearl, "300")]}),
        )
        .await;
        app.create(
            movements,
            &json!({"operation":"withdraw", "note":"Trial roll", "lines":[line(&amber, "3690"),line(&pearl, "100")]}),
        )
        .await;
        app.create(
            movements,
            &json!({"operation":"reserve", "lines":[line(&amber, "100"),line(&mist, "900")]}),
        )
        .await;

        sqlx::query(
            "UPDATE stock_movements SET occurred_at =
            ((current_timestamp AT TIME ZONE 'Europe/Paris')::date - 7 + time '23:59') AT TIME ZONE 'Europe/Paris'
            WHERE operation = 'withdraw'",
        )
        .execute(&pool)
        .await
        .unwrap();

        let (status, overview) = app.get(url).await;

        assert_eq!(status, StatusCode::OK, "{overview}");
        assert_eq!(overview["environment_id"], workshop_id);
        assert_eq!(overview["filaments"], 3);
        assert_eq!(overview["materials"], 0);
        assert_eq!(overview["uncounted"], 1);
        assert_eq!(overview["idle"]["total"], 1);
        assert_eq!(overview["heaviest"], "900");
        assert_eq!(overview["idle"]["records"][0]["item"]["id"], mist);

        let purchases = &overview["purchases"]["records"];

        assert_eq!(purchases[0]["withdrawals"], "0");
        assert_eq!(purchases[0]["shortfall"], Value::Null);
        assert_eq!(purchases[0]["purchase"], Value::Null);
        assert_eq!(purchases[1]["shortfall"], "0");
        assert_eq!(purchases[1]["purchase"], "0");
        assert_eq!(purchases[1]["after_receipt"], "200");

        let order = &purchases[2];

        assert_eq!(order["item"]["available"], "460");
        assert_eq!(order["withdrawals"], "3690");
        assert_eq!(order["shortfall"], "3230");
        assert_eq!(order["lots"], "1");
        assert_eq!(order["lot_size"], "5000");
        assert_eq!(order["spools"], "5");
        assert_eq!(order["spools_per_pack"], 5);
        assert_eq!(order["purchase"], "5000");
        assert_eq!(order["after_receipt"], "5460");

        let week = app
            .get(&format!("{url}?days=7&limit=1&idle_offset=1&sort=name"))
            .await
            .1;

        assert_eq!(week["idle"]["total"], 3);
        assert_eq!(week["idle"]["next"], 2);
        assert_eq!(week["heaviest"], "900");
        assert_eq!(week["idle"]["records"][0]["item"]["id"], amber);
        assert_eq!(week["purchases"]["records"][0], *order);
        assert_eq!(week["purchases"]["next"], 1);

        let last = app
            .get(&format!(
                "{url}?limit=1&purchase_offset=2&sort=available&descending=true"
            ))
            .await
            .1;

        assert_eq!(last["purchases"]["total"], 3);
        assert_eq!(last["purchases"]["records"][0]["item"]["id"], mist);
        assert_eq!(last["purchases"]["next"], Value::Null);
        assert_eq!(
            app.get(&format!("{url}?days=8")).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );

        let matches = app
            .get(&format!("{movements}?search=ROLL&operation=withdraw&sort=name&limit=1"))
            .await
            .1;

        assert_eq!(matches["total"], 2);
        assert_eq!(matches["records"][0]["reference"]["id"], amber);
        assert_eq!(
            app.get(&format!("{movements}?search=mist&operation=reserve")).await.1["total"],
            1
        );
        assert_eq!(
            app.get(&format!("{movements}?search=mist&operation=withdraw")).await.1["total"],
            0
        );

        let receipt = json!({"operation":"receipt", "lines":[line(&amber, order["purchase"].as_str().unwrap())]});

        app.create(movements, &receipt).await;
        assert_eq!(app.get(url).await.1["filaments"], 2);
        assert_eq!(
            app.get(&format!("/api/stock/filament/{amber}")).await.1["item"]["available"],
            "5460"
        );

        let annex = workshop(&app, "Annex").await;
        let other = app.get(&format!("{url}?environment_id={annex}")).await.1;

        assert_eq!(app.get(url).await.0, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(other["filaments"], 0);
        assert_eq!(other["uncounted"], 4);
        assert_eq!(other["idle"]["total"], 0);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn stock_overview_rounds_up_the_best_material_lot_and_distinguishes_a_missing_offer(pool: PgPool) {
        let app = TestApp::new(pool);
        let material = app
            .create("/api/materials", &json!({"name":"Cord", "unit":"metre"}))
            .await;
        let supplier = app.create("/api/suppliers", &json!({"name":"Glint"})).await;
        let path = format!("/api/materials/{}/offers", material["id"]);
        let url = "/api/stock/overview";
        let line = json!({"reference":{"kind":"material","id":material["id"]},"unit":"metre","quantity":"5.0001"});

        workshop(&app, "Hill").await;

        for operation in ["count", "withdraw"] {
            app.create("/api/stock/movements", &json!({"operation":operation,"lines":[line]}))
                .await;
        }

        let overview = app.get(url).await.1;
        let missing = &overview["purchases"]["records"][0];

        assert_eq!(overview["materials"], 1);
        assert_eq!(missing["shortfall"], "5.0001");
        assert_eq!(missing["lot_size"], Value::Null);
        assert_eq!(missing["purchase"], Value::Null);
        assert_eq!(missing["after_receipt"], Value::Null);

        for (price, size) in [("1", "1"), ("2", "2.5")] {
            app.create(
                &path,
                &json!({"supplier_id":supplier["id"], "lot_price":price, "quantity_per_lot":size}),
            )
            .await;
        }

        let order = &app.get(url).await.1["purchases"]["records"][0];

        assert_eq!(order["spools"], Value::Null);
        assert_eq!(order["lot_size"], "2.5");
        assert_eq!(order["lots"], "3");
        assert_eq!(order["purchase"], "7.5");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn stock_overview_suggests_whole_lots_that_can_be_received_in_whole_pieces(pool: PgPool) {
        let app = TestApp::new(pool);
        let material = app
            .create("/api/materials", &json!({"name":"Clip", "unit":"piece"}))
            .await;
        let supplier = app.create("/api/suppliers", &json!({"name":"Glint"})).await;
        let path = format!("/api/materials/{}/offers", material["id"]);
        let url = "/api/stock/movements";
        let mut line = json!({"reference":{"kind":"material","id":material["id"]},"unit":"piece","quantity":"1"});

        workshop(&app, "Hill").await;
        app.create(
            &path,
            &json!({"supplier_id":supplier["id"], "lot_price":"1", "quantity_per_lot":"2.5"}),
        )
        .await;

        for operation in ["count", "withdraw"] {
            app.create(url, &json!({"operation":operation,"lines":[line]})).await;
        }

        let order = &app.get("/api/stock/overview").await.1["purchases"]["records"][0];

        assert_eq!(order["lot_size"], "2.5");
        assert_eq!(order["lots"], "2");
        assert_eq!(order["purchase"], "5.0");

        line["quantity"] = order["purchase"].clone();

        let receipt = json!({"operation":"receipt","lines":[line]});
        let (status, preview) = app.json("POST", "/api/stock/movements/preview", &receipt).await;

        assert_eq!(status, StatusCode::OK, "{preview}");
        assert_eq!(preview["lines"][0]["after"]["available"], "5.0");
        assert_eq!(app.create(url, &receipt).await, preview);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn stock_trend_tracks_daily_physical_balances_and_cover_from_available_stock(pool: PgPool) {
        let app = TestApp::new(pool.clone());
        let id = filament(&app, "Mist").await;
        let url = format!("/api/stock/filament/{id}/trend");

        workshop(&app, "Hill").await;

        let (status, empty) = app.get(&url).await;

        assert_eq!(status, StatusCode::OK, "{empty}");
        assert_eq!(empty["days"].as_array().unwrap().len(), 30);
        assert!(
            empty["days"]
                .as_array()
                .unwrap()
                .iter()
                .all(|day| day["physical"].is_null())
        );
        assert_eq!(empty["cover_days"], Value::Null);
        assert_eq!(empty["last_withdrawal"], Value::Null);
        assert_eq!(app.get(&format!("{url}?days=31")).await.1["code"], "invalid_input");
        assert_eq!(
            app.get(&format!("{url}?filament_id={id}")).await.1["code"],
            "invalid_input"
        );
        assert_eq!(app.get("/api/stock/filament/0/trend").await.0, StatusCode::NOT_FOUND);

        for (operation, quantity) in [
            ("count", "1000"),
            ("receipt", "500"),
            ("withdraw", "300"),
            ("reserve", "200"),
        ] {
            let line = json!({"reference":{"kind":"filament","id":id},"unit":"gram","quantity":quantity});

            app.create("/api/stock/movements", &json!({"operation":operation,"lines":[line]}))
                .await;
        }

        sqlx::query(
            "UPDATE stock_movements SET occurred_at =
             ((current_timestamp AT TIME ZONE 'Europe/Paris')::date -
              CASE operation WHEN 'count' THEN 8 WHEN 'receipt' THEN 7 ELSE 6 END +
              CASE operation WHEN 'count' THEN time '23:59' ELSE time '00:01' END) AT TIME ZONE 'Europe/Paris'",
        )
        .execute(&pool)
        .await
        .unwrap();

        let trend = app.get(&url).await.1;
        let days = &trend["days"];

        assert_eq!(days[20]["physical"], Value::Null);
        assert_eq!(days[21]["physical"], "1000");
        assert_eq!(days[22]["physical"], "1500");
        assert_eq!(days[23]["physical"], "1200");
        assert_eq!(days[29]["physical"], "1200");
        assert_eq!(trend["unit"], "gram");
        assert_eq!(trend["receipts"], "500");
        assert_eq!(trend["withdrawals"], "300");
        assert_eq!(trend["cover_days"], "100");
        assert_eq!(trend["last_withdrawal"], days[23]["date"]);
        assert_eq!(trend["last_sale"], Value::Null);

        for length in [7, 90, 365] {
            let series = app.get(&format!("{url}?days={length}")).await.1;

            assert_eq!(series["days"].as_array().unwrap().len(), length);
            assert_eq!(series["days"][length - 1], days[29]);
            assert_eq!(series["receipts"], if length == 7 { "0" } else { "500" });
            assert_eq!(series["withdrawals"], "300");
        }

        sqlx::query("UPDATE stock_movements SET occurred_at = occurred_at - interval '30 days'")
            .execute(&pool)
            .await
            .unwrap();

        let inactive = app.get(&url).await.1;

        assert_eq!(inactive["days"][0]["physical"], "1200");
        assert_eq!(inactive["withdrawals"], "0");
        assert_eq!(inactive["cover_days"], Value::Null);
        assert!(inactive["last_withdrawal"].is_string());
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
        assert_eq!(list["groups"].as_array().unwrap().len(), 3);

        let catalogue = app.get(&format!("{pieces}?group_by_piece=true")).await.1;
        let groups = catalogue["groups"].as_array().unwrap();

        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0]["key"], format!("piece:{}", piece["id"]));
        assert_eq!(groups[0]["total"], 3);
        assert_eq!(groups[0]["available"], "9");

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
    async fn stock_trend_filters_quantities_but_preserves_the_last_withdrawal_when_units_change(pool: PgPool) {
        let app = TestApp::new(pool.clone());
        let material = app
            .create("/api/materials", &json!({"name":"Cord","unit":"metre"}))
            .await;
        let id = &material["id"];
        let catalogue = format!("/api/materials/{id}");
        let url = format!("/api/stock/material/{id}/trend?days=7");
        let reference = json!({"kind":"material","id":id});

        workshop(&app, "Hill").await;

        let record = async |operation: &str, quantity: &str, unit: &str, days_ago: i32| {
            let line = json!({"reference":reference,"unit":unit,"quantity":quantity});

            app.create("/api/stock/movements", &json!({"operation":operation,"lines":[line]}))
                .await;

            sqlx::query(
                "UPDATE stock_movements SET occurred_at =
                 ((current_timestamp AT TIME ZONE 'Europe/Paris')::date - $1::integer) AT TIME ZONE 'Europe/Paris'
                 WHERE id = (SELECT max(id) FROM stock_movements)",
            )
            .bind(days_ago)
            .execute(&pool)
            .await
            .unwrap();
        };
        let switch = async |unit: &str| {
            let changed = app.json("PATCH", &catalogue, &json!({"unit":unit})).await;

            assert_eq!(changed.0, StatusCode::OK, "{}", changed.1);
        };

        record("count", "0", "metre", 5).await;
        record("receipt", "10", "metre", 5).await;
        record("withdraw", "10", "metre", 4).await;
        switch("piece").await;

        let order = &app.get("/api/stock/overview").await.1["purchases"]["records"][0];

        assert_eq!(order["withdrawals"], "0");
        assert_eq!(order["shortfall"], Value::Null);

        let empty = app.get(&url).await.1;

        assert_eq!(empty["days"][5]["physical"], Value::Null);
        assert_eq!(empty["days"][6]["physical"], "0");
        assert_eq!(empty["last_withdrawal"], empty["days"][2]["date"]);

        record("receipt", "5", "piece", 3).await;

        let pieces = app.get(&url).await.1;

        assert_eq!(pieces["days"][1]["physical"], Value::Null);
        assert_eq!(pieces["days"][6]["physical"], "5");
        assert_eq!(pieces["receipts"], "5");
        assert_eq!(pieces["withdrawals"], "0");
        assert_eq!(pieces["cover_days"], Value::Null);
        assert_eq!(pieces["last_withdrawal"], pieces["days"][2]["date"]);

        record("withdraw", "5", "piece", 2).await;
        switch("metre").await;
        record("receipt", "2", "metre", 0).await;

        let metres = app.get(&url).await.1;
        let days = &metres["days"];

        assert_eq!(days[1]["physical"], "10");
        assert_eq!(days[2]["physical"], "0");
        assert_eq!(days[3]["physical"], Value::Null);
        assert_eq!(days[4]["physical"], Value::Null);
        assert_eq!(days[5]["physical"], Value::Null);
        assert_eq!(days[6]["physical"], "2");
        assert_eq!(metres["receipts"], "12");
        assert_eq!(metres["withdrawals"], "10");
        assert_eq!(metres["last_withdrawal"], days[4]["date"]);
        assert_eq!(metres["cover_days"], "1.4");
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

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn previews_and_commits_the_same_workshop_movements_atomically(pool: PgPool) {
        let app = TestApp::new(pool);
        let hill = workshop(&app, "Hill").await;
        let valley = workshop(&app, "Valley").await;
        let id = filament(&app, "Mist").await;
        let other = filament(&app, "Cloud").await;
        let target = format!("/api/stock/filament/{id}");
        let here = format!("{target}?environment_id={hill}");
        let there = format!("{target}?environment_id={valley}");
        let url = format!("/api/stock/movements?environment_id={hill}");
        let preview = format!("/api/stock/movements/preview?environment_id={hill}");
        let reference = json!({"kind":"filament","id":id,"filament_id":null});
        let line = |quantity: &str| json!({"reference":reference,"unit":"gram","quantity":quantity});

        for (operation, quantity, unit, physical, available) in [
            ("count", "500", "gram", "500", "500"),
            ("receipt", "1", "kilogram", "1500", "1500"),
            ("reserve", "300", "gram", "1500", "1200"),
            ("release", "100", "gram", "1500", "1300"),
            ("withdraw", "100", "gram", "1400", "1200"),
            ("transfer", "400", "gram", "1000", "800"),
        ] {
            let mut batch = json!({"operation":operation,"lines":[line(quantity)]});

            batch["lines"][0]["unit"] = json!(unit);

            if operation == "receipt" {
                batch["lines"][0]["lot_cost"] = json!("15.75");
                batch["note"] = json!("Dawn");
            }

            if operation == "transfer" {
                batch["destination_id"] = valley.clone();
                assert_eq!(app.json("POST", &url, &batch).await.1["code"], "stock_uncounted");
                batch["lines"][0]["opening_count"] = json!("50");
                batch["note"] = json!("Batch 9");
            }

            let before = app.get(&here).await.1;
            let response = app.json("POST", &preview, &batch).await;

            assert_eq!(response.0, StatusCode::OK, "{}", response.1);
            assert_eq!(response.1["lines"][0]["before"]["physical"], before["item"]["physical"]);
            assert_eq!(response.1["lines"][0]["after"]["physical"], physical);
            assert_eq!(response.1["lines"][0]["after"]["available"], available);
            assert_eq!(app.get(&here).await.1, before);

            if operation == "transfer" {
                assert_eq!(response.1["lines"][0]["destination_after"]["available"], "450");
                assert_eq!(app.get(&there).await.1["history"]["total"], 0);
            }

            assert_eq!(app.create(&url, &batch).await, response.1);

            let saved = app.get(&here).await.1;

            assert_eq!(saved["item"]["physical"], physical);
            assert_eq!(saved["item"]["available"], available);
            assert_eq!(saved["item"]["last_movement_id"], saved["history"]["records"][0]["id"]);
        }

        let source = app.get(&here).await.1;
        let destination = app.get(&there).await.1;
        let history = &source["history"]["records"];

        assert_eq!(source["history"]["total"], 6);
        assert_eq!(history[0]["change"], "-400");
        assert_eq!(history[0]["other_environment_name"], "Valley");
        assert_eq!(history[0]["note"], "Batch 9");
        assert_eq!(history[2]["change"], "0");
        assert_eq!(history[2]["quantity"], "100");
        assert_eq!(history[3]["change"], "0");
        assert_eq!(history[3]["quantity"], "300");
        assert_eq!(history[4]["lot_cost"], "15.75");
        assert_eq!(history[4]["note"], "Dawn");
        assert_eq!(history[4]["quantity"], "1000");
        assert_eq!(destination["history"]["total"], 2);
        assert_eq!(destination["history"]["records"][1]["operation"], "count");
        assert_eq!(destination["history"]["records"][1]["balance"], "50");
        assert_eq!(destination["history"]["records"][0]["other_environment_name"], "Hill");
        assert_eq!(destination["history"]["records"][0]["change"], "400");
        assert_eq!(destination["item"]["physical"], "450");

        let outbound = app.get(&format!("{target}/trend?environment_id={hill}")).await.1;
        let inbound = app.get(&format!("{target}/trend?environment_id={valley}")).await.1;

        assert_eq!(outbound["days"][29]["physical"], "1000");
        assert_eq!(outbound["receipts"], "1000");
        assert_eq!(outbound["withdrawals"], "100");
        assert_eq!(outbound["cover_days"], "240");
        assert_eq!(inbound["days"][29]["physical"], "450");
        assert_eq!(inbound["receipts"], "0");
        assert_eq!(inbound["withdrawals"], "0");

        let mut reset = line("0");

        reset["expected_movement_id"] = source["item"]["last_movement_id"].clone();

        let invalid = json!({"reference":{"kind":"filament","id":other},"quantity":"2","unit":"gram"});

        for (batch, code) in [
            (json!({"operation":"reset","lines":[reset]}), "stock_protected"),
            (
                json!({"operation":"reserve","lines":[line("801")]}),
                "stock_unavailable",
            ),
            (
                json!({"operation":"release","lines":[line("201")]}),
                "stock_not_reserved",
            ),
            (
                json!({"operation":"withdraw","lines":[line("1"), invalid]}),
                "stock_uncounted",
            ),
            (json!({"operation":"count","lines":[line("10")]}), "stock_protected"),
            (
                json!({"operation":"count","lines":[line("700"),line("900")]}),
                "invalid_input",
            ),
            (
                json!({"operation":"transfer","destination_id":hill,"lines":[line("1")]}),
                "invalid_input",
            ),
        ] {
            for path in [&url, &preview] {
                assert_eq!(app.json("POST", path, &batch).await.1["code"], code, "{batch}");
            }
        }

        let old_count = format!("{target}/counts?environment_id={hill}");

        assert_eq!(
            app.json("POST", &old_count, &json!({"quantity":"199","unit":"gram"}))
                .await
                .1["code"],
            "stock_protected"
        );
        assert_eq!(app.get(&here).await.1, source);
        assert_eq!(app.get(&there).await.1, destination);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn reservations_drive_purchase_alerts_and_invalidate_a_reset_even_after_release(pool: PgPool) {
        let app = TestApp::new(pool);
        let id = filament(&app, "Mist").await;

        let packaging = app
            .create(
                "/api/materials",
                &json!({"name":"Box","unit":"piece","kind":"packaging"}),
            )
            .await;

        let reference = format!("/api/stock/filament/{id}");
        let url = "/api/stock/movements";
        let colour = |q: &str| json!({"reference":{"kind":"filament","id":id},"unit":"gram","quantity":q});
        let boxes = json!({"reference":{"kind":"material","id":packaging["id"]},"unit":"piece","quantity":"1"});

        workshop(&app, "Hill").await;

        for kind in ["filament", "material"] {
            let group = &app.get(&format!("/api/stock/{kind}")).await.1["groups"][0];

            assert_eq!(group["available"], Value::Null);
            assert_eq!(group["reorder"], false);
        }

        let opening = json!({"operation":"count","uncounted_only":true,"lines":[colour("1100"),boxes]});

        app.create(url, &opening).await;
        assert_eq!(app.json("POST", url, &opening).await.1["code"], "stock_changed");

        let initial = app.get(&reference).await.1;
        let mut line = colour("0");

        line["expected_movement_id"] = initial["item"]["last_movement_id"].clone();

        for (operation, reorder, grams, units) in [("reserve", true, "1000", "0"), ("release", false, "1100", "1")] {
            app.create(url, &json!({"operation":operation,"lines":[colour("100"),boxes]}))
                .await;

            let overview = app.get("/api/stock/overview").await.1;

            assert_eq!(overview["filaments"], usize::from(reorder));
            assert_eq!(overview["materials"], usize::from(reorder));

            for (kind, available) in [("filament", grams), ("material", units)] {
                let group = &app.get(&format!("/api/stock/{kind}")).await.1["groups"][0];

                assert_eq!(group["available"], available);
                assert_eq!(group["reorder"], reorder);
                assert_eq!(group["items"][0]["reorder"], reorder);
            }
        }

        let fresh = app.get(&reference).await.1;
        let mut reset = json!({"operation":"reset","lines":[line]});

        assert_eq!(app.json("POST", url, &reset).await.1["code"], "stock_changed");
        assert_eq!(app.get(&reference).await.1, fresh);

        reset["lines"][0]["expected_movement_id"] = fresh["item"]["last_movement_id"].clone();
        app.create(url, &reset).await;

        let saved = app.get(&reference).await.1;

        assert_eq!(saved["item"]["physical"], "0");
        assert_eq!(saved["item"]["available"], "0");
        assert_eq!(saved["history"]["total"], 4);
        assert_eq!(saved["history"]["records"][0]["operation"], "reset");
        assert_eq!(saved["history"]["records"][0]["change"], "-1100");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn receiving_uncounted_stock_requires_a_valid_opening_and_keeps_every_decimal(pool: PgPool) {
        let app = TestApp::new(pool);
        let id = filament(&app, "Mist").await;

        let packaging = app
            .create(
                "/api/materials",
                &json!({"name":"Box","unit":"piece","kind":"packaging"}),
            )
            .await;

        let reference = format!("/api/stock/filament/{id}");
        let url = "/api/stock/movements";
        let boxes = json!({"kind":"material","id":packaging["id"]});
        let colour = json!({"kind":"filament","id":id});
        let max = "79228162514264337593543950335";
        let line = json!({"reference":colour,"unit":"gram","quantity":"0.001","opening_count":max});

        workshop(&app, "Hill").await;

        for invalid in [
            json!({"operation":"receipt","lines":[]}),
            json!({"operation":"receipt","lines":[{"reference":boxes,"quantity":"1","unit":"piece","opening_count":"1.5"}]}),
            json!({"operation":"receipt","lines":[{"reference":colour,"quantity":"0","unit":"gram","opening_count":"1"}]}),
            json!({"operation":"receipt","lines":[{"reference":colour,"quantity":"1","unit":"gram","opening_count":"1","lot_cost":"-1"}]}),
            json!({"operation":"count","lines":[{"reference":colour,"quantity":"1","unit":"gram","lot_cost":"1"}]}),
            json!({"operation":"count","lines":[{"reference":boxes,"quantity":"1.1","unit":"piece"}]}),
            json!({"operation":"count","lines":[line]}),
            json!({"operation":"transfer","lines":[line]}),
            json!({"operation":"reset","lines":[{"reference":colour,"quantity":"0","unit":"gram"}]}),
        ] {
            assert_eq!(
                app.json("POST", url, &invalid).await.1["code"],
                "invalid_input",
                "{invalid}"
            );
        }

        let missing = json!({"operation":"receipt","lines":[{"reference":colour,"quantity":"1","unit":"gram"}]});

        assert_eq!(app.json("POST", url, &missing).await.1["code"], "stock_uncounted");
        assert_eq!(app.get(url).await.1["total"], 0);

        let receipt = json!({"operation":"receipt","lines":[line]});

        app.create(url, &receipt).await;
        assert_eq!(app.json("POST", url, &receipt).await.1["code"], "stock_changed");

        let saved = app.get(&reference).await.1;

        assert_eq!(saved["item"]["available"], format!("{max}.001"));
        assert_eq!(saved["history"]["total"], 2);
        assert_eq!(saved["history"]["records"][0]["change"], "0.001");
        assert_eq!(saved["history"]["records"][0]["balance"], format!("{max}.001"));
        assert_eq!(saved["history"]["records"][1]["balance"], max);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_transfer_limits_the_total_note_on_both_sides_before_writing(pool: PgPool) {
        let app = TestApp::new(pool);
        let source = workshop(&app, "Hill").await;
        let destination = workshop(&app, "Valley").await;
        let first = filament(&app, "Mist").await;
        let second = filament(&app, "Haze").await;
        let line = |id: &Value| json!({"reference":{"kind":"filament","id":id},"unit":"gram","quantity":"1"});
        let lines = [line(&first), line(&second)];
        let url = format!("/api/stock/movements?environment_id={source}");
        let arrival = format!("/api/stock/movements?environment_id={destination}");

        for workshop in [&url, &arrival] {
            app.create(workshop, &json!({"operation":"count","lines":lines})).await;
        }

        let transfer = json!({
            "operation":"transfer","destination_id":destination,"lines":lines,
            "note":"é".repeat(256 * 1024 + 1)
        });

        let response = app.json("POST", &url, &transfer).await;

        assert_eq!(response.1["code"], "invalid_input");
        assert_eq!(app.get(&url).await.1["total"], 2);
        assert_eq!(app.get(&arrival).await.1["total"], 2);
    }
}
