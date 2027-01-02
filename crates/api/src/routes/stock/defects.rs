//! Defects on finished units in one workshop.

use std::num::NonZeroUsize;

use acebau_database::{
    Connection, Database,
    models::{
        EnvironmentId, ProductId, ProductVariantId,
        stock::{
            DefectAction, DefectEdit, DefectOrder, DefectPage, NewStockDefect, StockDefect, StockDefectFilter,
            StockDefectId, StockDefectPage, StockDefectPatch, StockDetail,
        },
    },
};
use axum::{extract::State, http::StatusCode};
use serde::Deserialize;

use super::WorkshopQuery;
use crate::{json::Json, path::Path, query::Query, response::ErrorResponse};

#[derive(Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
#[serde(deny_unknown_fields)]
pub struct DefectsQuery {
    /// Required unless the workshop is the only one.
    environment_id: Option<EnvironmentId>,
    product_id: Option<ProductId>,
    variant_id: Option<ProductVariantId>,
    /// The most defects to return, capped at 20. Defaults to 20.
    #[param(value_type = Option<usize>, minimum = 1)]
    limit: Option<NonZeroUsize>,
    /// How many defects to skip. Defaults to zero.
    offset: Option<usize>,
    /// Order over the whole selection. By default the first reported defect comes first.
    #[param(inline, nullable = false)]
    sort: Option<DefectOrder>,
    /// Reverse the selected sort order.
    descending: Option<bool>,
}

/// Lists the affected units still present, optionally for a single product or variant.
#[utoipa::path(
    get, path = "/api/stock/defects", tag = "stock", params(DefectsQuery),
    responses(
        (status = OK, description = "The defects with current discounts and prices", body = StockDefectPage),
        (status = NOT_FOUND, description = "Unknown workshop", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Missing workshop choice or invalid query", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "Database unavailable", body = ErrorResponse),
    ),
)]
pub async fn list_stock_defects(
    State(mut database): State<Database>,
    Query(query): Query<DefectsQuery>,
) -> Result<Json<StockDefectPage>, ErrorResponse> {
    let page = DefectPage {
        offset: query.offset.unwrap_or_default(),
        limit: query.limit,
        sort: query.sort,
        descending: query.descending.unwrap_or_default(),
    };

    let filter = StockDefectFilter {
        environment_id: query.environment_id,
        product_id: query.product_id,
        variant_id: query.variant_id,
        page: Some(page),
    };

    Ok(Json(database.repository::<StockDefect>().defects(filter).await?))
}

/// Sets one available unit aside with a description and severity.
#[utoipa::path(
    post, path = "/api/stock/defects", tag = "stock", params(WorkshopQuery), request_body = NewStockDefect,
    responses(
        (status = CREATED, description = "The variant with its new defect", body = StockDetail),
        (status = NOT_FOUND, description = "Unknown workshop or variant", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Missing workshop choice or invalid defect", body = ErrorResponse),
        (status = CONFLICT, description = "Uncounted stock, no available unit or concurrent update", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "Database unavailable", body = ErrorResponse),
    ),
)]
pub async fn report_stock_defect(
    State(mut database): State<Database>,
    Query(query): Query<WorkshopQuery>,
    Json(new): Json<NewStockDefect>,
) -> Result<(StatusCode, Json<StockDetail>), ErrorResponse> {
    let detail = database
        .repository::<StockDefect>()
        .apply(query.environment_id, DefectAction::Report(new))
        .await?;

    Ok((StatusCode::CREATED, Json(detail)))
}

/// Changes a defect’s description or severity without moving stock.
#[utoipa::path(
    patch, path = "/api/stock/defects/{id}", tag = "stock",
    params(("id" = StockDefectId, Path, description = "The active defect"), WorkshopQuery), request_body = StockDefectPatch,
    responses(
        (status = OK, description = "The variant with its updated balance and history", body = StockDetail),
        (status = NOT_FOUND, description = "Unknown workshop or active defect", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Missing workshop choice or invalid input", body = ErrorResponse),
        (status = CONFLICT, description = "Concurrent update", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "Database unavailable", body = ErrorResponse),
    ),
)]
pub async fn update_stock_defect(
    State(mut database): State<Database>,
    Path(id): Path<StockDefectId>,
    Query(query): Query<WorkshopQuery>,
    Json(patch): Json<StockDefectPatch>,
) -> Result<Json<StockDetail>, ErrorResponse> {
    let detail = database
        .repository::<StockDefect>()
        .apply(
            query.environment_id,
            DefectAction::Change(id, DefectEdit::Update(patch)),
        )
        .await?;

    Ok(Json(detail))
}

/// Removes a confirmed defect, returning one unit to normal availability.
#[utoipa::path(
    delete, path = "/api/stock/defects/{id}", tag = "stock",
    params(("id" = StockDefectId, Path, description = "The active defect"), WorkshopQuery),
    responses(
        (status = OK, description = "The variant with its updated balance and history", body = StockDetail),
        (status = NOT_FOUND, description = "Unknown workshop or active defect", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Missing workshop choice or invalid input", body = ErrorResponse),
        (status = CONFLICT, description = "Concurrent update", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "Database unavailable", body = ErrorResponse),
    ),
)]
pub async fn remove_stock_defect(
    State(mut database): State<Database>,
    Path(id): Path<StockDefectId>,
    Query(query): Query<WorkshopQuery>,
) -> Result<Json<StockDetail>, ErrorResponse> {
    let detail = database
        .repository::<StockDefect>()
        .apply(query.environment_id, DefectAction::Change(id, DefectEdit::Remove))
        .await?;

    Ok(Json(detail))
}

/// Records the confirmed sale of a defective unit, taking it out of stock without an order or financial entry.
#[utoipa::path(
    post, path = "/api/stock/defects/{id}/sale", tag = "stock",
    params(("id" = StockDefectId, Path, description = "The active defect"), WorkshopQuery),
    responses(
        (status = OK, description = "The variant with its updated balance and history", body = StockDetail),
        (status = NOT_FOUND, description = "Unknown workshop or active defect", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Missing workshop choice or invalid input", body = ErrorResponse),
        (status = CONFLICT, description = "Concurrent update", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "Database unavailable", body = ErrorResponse),
    ),
)]
pub async fn sell_defective_unit(
    State(mut database): State<Database>,
    Path(id): Path<StockDefectId>,
    Query(query): Query<WorkshopQuery>,
) -> Result<Json<StockDetail>, ErrorResponse> {
    let detail = database
        .repository::<StockDefect>()
        .apply(query.environment_id, DefectAction::Change(id, DefectEdit::Sell))
        .await?;

    Ok(Json(detail))
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::testing::TestApp;

    const DEFECTS: &str = "/api/stock/defects";
    const MOVEMENTS: &str = "/api/stock/movements";

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn defect_descriptions_and_pages_are_bounded_on_every_read_and_write(pool: PgPool) {
        let app = TestApp::new(pool);
        let (_, [_, _, created]) = app.create_variant("Cloud").await;
        let detail = format!("/api/stock/product_variant/{}", created["id"]);
        let report =
            |description: &str| json!({"variant_id":created["id"], "description":description, "severity":"minor"});
        let too_long = "x".repeat(1025);

        app.create(&format!("{detail}/counts"), &json!({"quantity":"21","unit":"piece"}))
            .await;
        assert_eq!(
            app.json("POST", DEFECTS, &report(&too_long)).await.1["code"],
            "invalid_input"
        );

        let saved = app.create(DEFECTS, &report(&"é".repeat(1024))).await;
        let id = &saved["history"]["records"][0]["defect_id"];
        let defect = format!("{DEFECTS}/{id}");

        assert_eq!(
            app.json("PATCH", &defect, &json!({"description":too_long})).await.1["code"],
            "invalid_input"
        );
        assert_eq!(app.get(&detail).await.1, saved);

        for index in 1..=20 {
            let saved = app.create(DEFECTS, &report(&format!("Mark {index:02}"))).await;

            assert!(saved["defects"]["records"].as_array().unwrap().len() <= 20);
        }

        let first = app.get(&format!("{DEFECTS}?limit=999")).await.1;

        assert_eq!(first["total"], 21);
        assert_eq!(first["next"], 20);
        assert_eq!(first["records"].as_array().unwrap().len(), 20);
        assert_eq!(app.get(&detail).await.1["defects"], first);

        let last = app.get(&format!("{DEFECTS}?offset=20")).await.1;

        assert_eq!(last["records"].as_array().unwrap().len(), 1);
        assert_eq!(last["records"][0]["description"], "Mark 20");
        assert!(last.get("next").is_none());

        let patch = json!({"description":"Mark 00", "severity":"major"});
        let edited = app.json("PATCH", &defect, &patch).await.1;

        assert_eq!(edited["defects"]["next"], 20);

        for (sort, expected) in [
            ("description", "Mark 20"),
            ("severity", "Mark 00"),
            ("discount", "Mark 00"),
        ] {
            let sorted = app
                .get(&format!("{DEFECTS}?limit=1&sort={sort}&descending=true"))
                .await
                .1;

            assert_eq!(sorted["records"][0]["description"], expected);
            assert_eq!(sorted["next"], 1);
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn defective_units_follow_the_current_discount_and_price_until_released_or_sold(pool: PgPool) {
        let app = TestApp::new(pool.clone());
        let (variant, [product, _, created]) = app.create_variant("Cloud").await;
        let id = &created["id"];
        let detail = format!("/api/stock/product_variant/{id}");
        let report = |description: &str| json!({"variant_id":id,"description":description,"severity":"moderate"});
        let line = json!({"reference":{"kind":"product_variant","id":id},"unit":"piece","quantity":"1"});

        app.json("PATCH", &variant, &json!({"price":"60"})).await;
        app.create(&format!("{detail}/counts"), &json!({"quantity":"4","unit":"piece"}))
            .await;
        app.create(MOVEMENTS, &json!({"operation":"reserve","lines":[line]}))
            .await;
        app.create(DEFECTS, &report("Chip")).await;

        let saved = app.create(DEFECTS, &report("Scratch")).await;
        let defects = &saved["defects"]["records"];
        let first = &defects[0]["id"];
        let second = &defects[1]["id"];

        assert_ne!(first, second);
        assert_eq!(saved["item"]["available"], "1");
        assert_eq!(saved["item"]["defects"], 2);
        assert_eq!(defects[0]["discounted_price"], "48");
        assert_eq!(defects[1]["name"], "Lamp Orbit Cloud");
        assert_eq!(app.get(&detail).await.1, saved);

        let group = &app.get("/api/stock/product_variant").await.1["groups"][0];

        assert_eq!(group["defects"], 2);
        assert_eq!(app.get("/api/stock/overview").await.1["defects"], 2);
        assert_eq!(group["available"], "1");
        assert_eq!(
            app.get(&format!("{DEFECTS}?product_id={}", product["id"])).await.1["records"],
            *defects
        );
        assert_eq!(
            app.get(&format!("{DEFECTS}?variant_id={id}")).await.1["records"],
            *defects
        );
        assert_eq!(
            app.get(&format!("{DEFECTS}?product_id=0")).await.1,
            json!({"records":[],"total":0})
        );
        assert_eq!(
            app.get(&format!("{DEFECTS}?variant_id=0")).await.1,
            json!({"records":[],"total":0})
        );

        app.json("PATCH", "/api/settings", &json!({"moderate_defect_discount":25}))
            .await;

        for (price, expected) in [("60", "45"), ("80", "60")] {
            app.json("PATCH", &variant, &json!({"price":price})).await;

            let fresh = app.get(DEFECTS).await.1;

            assert_eq!(fresh["records"][0]["discounted_price"], expected);
            assert_eq!(fresh["records"][1]["discounted_price"], expected);
            assert_eq!(fresh["records"][1]["discount"], 25);
            assert_eq!(app.get(&detail).await.1["defects"], fresh);
        }

        let mut reset = line;

        reset["quantity"] = json!("0");
        reset["expected_movement_id"] = saved["item"]["last_movement_id"].clone();

        let blocked = app
            .json("POST", MOVEMENTS, &json!({"operation":"reset","lines":[reset]}))
            .await;

        assert_eq!(blocked.1["code"], "stock_protected");

        let removed = app.delete(&format!("{DEFECTS}/{first}")).await;

        assert_eq!(removed.0, StatusCode::OK, "{}", removed.1);
        assert_eq!(removed.1["item"]["physical"], "4");
        assert_eq!(removed.1["item"]["available"], "2");
        assert_eq!(removed.1["defects"]["records"][0]["id"], *second);

        let sale = format!("{DEFECTS}/{second}/sale");
        let (status, sold) = app.json("POST", &sale, &Value::Null).await;

        assert_eq!(status, StatusCode::OK, "{sold}");
        assert_eq!(sold["item"]["physical"], "3");
        assert_eq!(sold["item"]["reserved"], "1");
        assert_eq!(sold["item"]["available"], "2");
        assert_eq!(sold["item"]["defects"], 0);
        assert_eq!(sold["defects"], json!({"records":[],"total":0}));
        assert_eq!(app.json("POST", &sale, &Value::Null).await.0, StatusCode::NOT_FOUND);
        assert_eq!(app.get(&detail).await.1, sold);

        let trend = app.get(&format!("{detail}/trend")).await.1;

        assert_eq!(trend["days"][29]["physical"], "3");
        assert_eq!(trend["withdrawals"], "1");
        assert_eq!(trend["cover_days"], Value::Null);
        assert_eq!(trend["last_sale"], trend["days"][29]["date"]);

        let history = &sold["history"]["records"];

        assert_eq!(history[0]["operation"], "sale");
        assert_eq!(history[0]["defect_id"], *second);
        assert_eq!(history[0]["change"], "-1");
        assert_eq!(history[0]["note"], "Scratch");
        assert_eq!(history[1]["operation"], "defect_removed");
        assert_eq!(history[1]["defect_id"], *first);
        assert_eq!(history[1]["change"], "0");
        assert_eq!(history[2]["operation"], "defect_reported");
        assert_eq!(history[2]["defect_id"], *second);
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM sales")
                .fetch_one(&pool)
                .await
                .unwrap(),
            0
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn all_severities_match_settings_before_and_after_the_first_save(pool: PgPool) {
        let app = TestApp::new(pool);
        let (variant, [_, _, created]) = app.create_variant("Pearl").await;
        let counts = format!("/api/stock/product_variant/{}/counts", created["id"]);

        app.json("PATCH", &variant, &json!({"price":"100"})).await;
        app.create(&counts, &json!({"quantity":"3","unit":"piece"})).await;

        for severity in ["minor", "moderate", "major"] {
            let report = json!({"variant_id":created["id"], "description":"Chip", "severity":severity});

            app.create(DEFECTS, &report).await;
        }

        let discounts = json!({"minor_defect_discount":0, "moderate_defect_discount":25, "major_defect_discount":100});

        for patch in [None, Some(discounts)] {
            if let Some(patch) = patch {
                assert_eq!(app.json("PATCH", "/api/settings", &patch).await.0, StatusCode::OK);
            }

            let settings = app.get("/api/settings").await.1;
            let defects = &app.get(DEFECTS).await.1["records"];

            assert_eq!(defects.as_array().unwrap().len(), 3);

            for defect in defects.as_array().unwrap() {
                let severity = defect["severity"].as_str().unwrap();
                let discount = &settings[format!("{severity}_defect_discount")];

                assert_eq!(defect["discount"], *discount);
                assert_eq!(
                    defect["discounted_price"],
                    (100 - discount.as_i64().unwrap()).to_string()
                );
            }
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn defect_edits_keep_each_snapshot_and_exact_prices_including_zero_and_missing(pool: PgPool) {
        let app = TestApp::new(pool);
        let (variant, [_, _, created]) = app.create_variant("Haze").await;
        let id = &created["id"];
        let detail = format!("/api/stock/product_variant/{id}");
        let report = json!({"variant_id":id,"description":"Mark","severity":"minor"});

        assert_eq!(app.json("POST", DEFECTS, &report).await.1["code"], "stock_uncounted");
        app.create(&format!("{detail}/counts"), &json!({"quantity":"1","unit":"piece"}))
            .await;

        for invalid in [
            json!({"variant_id":id,"severity":"minor"}),
            json!({"variant_id":id,"description":"Mark"}),
            json!({"variant_id":id,"severity":"minor","description":"  "}),
            json!({"variant_id":id,"severity":"other","description":"Mark"}),
        ] {
            assert_eq!(app.json("POST", DEFECTS, &invalid).await.1["code"], "invalid_input");
        }

        let saved = app.create(DEFECTS, &report).await;
        let defect = format!("{DEFECTS}/{}", saved["defects"]["records"][0]["id"]);

        assert_eq!(saved["defects"]["records"][0]["discounted_price"], Value::Null);
        assert_eq!(saved["defects"]["records"][0]["discount"], 10);

        let reset = json!({"operation":"reset","lines":[{
            "reference":{"kind":"product_variant","id":id},"unit":"piece","quantity":"0",
            "expected_movement_id":saved["item"]["last_movement_id"]
        }]});

        assert_eq!(app.json("POST", MOVEMENTS, &reset).await.1["code"], "stock_protected");

        for unchanged in [json!({}), json!({"severity":"minor","description":" Mark "})] {
            assert_eq!(app.json("PATCH", &defect, &unchanged).await.1, saved);
        }

        for invalid in [
            json!({"description":" "}),
            json!({"severity":null}),
            json!({"variant_id":id}),
        ] {
            assert_eq!(app.json("PATCH", &defect, &invalid).await.1["code"], "invalid_input");
        }

        assert_eq!(app.get(&detail).await.1, saved);

        for (price, expected) in [
            ("0", "0"),
            ("0.0000000000000000000000000001", "0.00000000000000000000000000009"),
        ] {
            app.json("PATCH", &variant, &json!({"price":price})).await;
            assert_eq!(app.get(DEFECTS).await.1["records"][0]["discounted_price"], expected);
        }

        app.json("PATCH", &defect, &json!({"description":"Split edge"})).await;

        let changed = app.json("PATCH", &defect, &json!({"severity":"major"})).await.1;
        let history = &changed["history"]["records"];

        assert_eq!(changed["defects"]["records"][0]["discount"], 30);
        assert_eq!(changed["defects"]["records"][0]["description"], "Split edge");
        assert_eq!(changed["item"]["available"], "0");
        assert_eq!(history[0]["operation"], "defect_updated");
        assert_eq!(history[0]["severity"], "major");
        assert_eq!(history[1]["note"], "Split edge");
        assert_eq!(history[1]["severity"], "minor");
        assert_eq!(history[2]["note"], "Mark");
        assert_eq!(app.delete(&variant).await.0, StatusCode::NO_CONTENT);
        assert_eq!(app.get(DEFECTS).await.1, json!({"records":[],"total":0}));
        assert_eq!(app.get(MOVEMENTS).await.1, changed["history"]);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn every_movement_protects_defects_and_reservations_in_their_own_workshop(pool: PgPool) {
        let app = TestApp::new(pool);
        let (_, [_, _, created]) = app.create_variant("Rain").await;
        let id = &created["id"];
        let detail = format!("/api/stock/product_variant/{id}");
        let counts = format!("{detail}/counts");
        let report = json!({"variant_id":id,"description":"Spot","severity":"major"});
        let line = json!({"reference":{"kind":"product_variant","id":id},"unit":"piece","quantity":"1"});

        app.create(&counts, &json!({"quantity":"2","unit":"piece"})).await;
        app.create(MOVEMENTS, &json!({"operation":"reserve","lines":[line]}))
            .await;

        let saved = app.create(DEFECTS, &report).await;
        let source = &saved["environment_id"];

        let target = app
            .create(
                "/api/environments",
                &json!({"name":"Lake","electricity_price":"0.2","usage":"0.5","labour_rate":"20"}),
            )
            .await;

        let destination = &target["id"];
        let here = format!("?environment_id={source}");
        let there = format!("?environment_id={destination}");
        let defect = format!("{DEFECTS}/{}", saved["defects"]["records"][0]["id"]);

        assert_eq!(app.get(DEFECTS).await.1["code"], "invalid_input");
        assert_eq!(
            app.get(&format!("{DEFECTS}{there}")).await.1,
            json!({"records":[],"total":0})
        );
        assert_eq!(app.delete(&format!("{defect}{there}")).await.0, StatusCode::NOT_FOUND);
        assert_eq!(
            app.json("POST", &format!("{DEFECTS}{here}"), &report).await.1["code"],
            "stock_unavailable"
        );
        assert_eq!(
            app.json(
                "POST",
                &format!("{counts}{here}"),
                &json!({"quantity":"1","unit":"piece"})
            )
            .await
            .1["code"],
            "stock_protected"
        );

        for (batch, code) in [
            (json!({"operation":"count","lines":[line]}), "stock_protected"),
            (json!({"operation":"withdraw","lines":[line]}), "stock_unavailable"),
            (json!({"operation":"reserve","lines":[line]}), "stock_unavailable"),
            (
                json!({"operation":"transfer","destination_id":destination,"lines":[line]}),
                "stock_unavailable",
            ),
            (json!({"operation":"sale","lines":[line]}), "invalid_input"),
            (json!({"operation":"defect_removed","lines":[line]}), "invalid_input"),
        ] {
            for path in [MOVEMENTS, "/api/stock/movements/preview"] {
                assert_eq!(
                    app.json("POST", &format!("{path}{here}"), &batch).await.1["code"],
                    code,
                    "{batch}"
                );
            }
        }

        assert_eq!(app.get(&format!("{detail}{here}")).await.1, saved);
        assert_eq!(app.get(&format!("{detail}{there}")).await.1["history"]["total"], 0);
    }
}
