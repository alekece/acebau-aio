//! The settings shared by every screen and the MCP server, which the calculations read.

use acebau_database::{
    Connection, Database,
    models::{BusinessSettings, BusinessSettingsPatch, Settings, SettingsPatch},
};
use axum::extract::State;

use crate::{json::Json, response::ErrorResponse};

/// Reads the settings, each with its default until it is set.
#[utoipa::path(
    get,
    path = "/api/settings",
    tag = "settings",
    responses(
        (status = OK, description = "The settings", body = Settings),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_settings(State(mut database): State<Database>) -> Result<Json<Settings>, ErrorResponse> {
    Ok(Json(database.singleton::<Settings>().fetch().await?))
}

/// Changes the settings the body holds and keeps the others; the next calculations use them. An empty JSON object
/// changes nothing and answers the settings as they are.
#[utoipa::path(
    patch,
    path = "/api/settings",
    tag = "settings",
    request_body = SettingsPatch,
    responses(
        (status = OK, description = "The settings as saved", body = Settings),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, names an unknown setting, or a value breaks its rule", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_settings(
    State(mut database): State<Database>,
    Json(patch): Json<SettingsPatch>,
) -> Result<Json<Settings>, ErrorResponse> {
    Ok(Json(database.singleton::<Settings>().update(patch).await?))
}

/// Reads the business dates and the fiscal categories of named activities.
#[utoipa::path(
    get, path = "/api/settings/business", tag = "settings",
    responses(
        (status = OK, description = "The business settings", body = BusinessSettings),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_business_settings(
    State(mut database): State<Database>,
) -> Result<Json<BusinessSettings>, ErrorResponse> {
    Ok(Json(database.singleton::<BusinessSettings>().fetch().await?))
}

/// Changes only the supplied business settings and named activities.
#[utoipa::path(
    patch, path = "/api/settings/business", tag = "settings", request_body = BusinessSettingsPatch,
    responses(
        (status = OK, description = "The business settings as saved", body = BusinessSettings),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid settings or a repeated activity", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_business_settings(
    State(mut database): State<Database>,
    Json(patch): Json<BusinessSettingsPatch>,
) -> Result<Json<BusinessSettings>, ErrorResponse> {
    Ok(Json(database.singleton::<BusinessSettings>().update(patch).await?))
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::testing::TestApp;

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn settings_start_from_their_defaults(pool: PgPool) {
        let app = TestApp::new(pool);

        let (status, settings) = app.get("/api/settings").await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            settings,
            json!({
                "sku_pattern": "{collection}-{category}-{name}-{options}",
                "shown_cost": "best_quality",
                "loss_rate": "0.05",
                "overhead_rate": "0.3",
                "vat_rate": "0.2",
                "direct_target_margin": "0.7",
                "reseller_target_margin": "0.45",
                "lifetime_warning": "0.8",
                "minor_defect_discount": 10,
                "moderate_defect_discount": 20,
                "major_defect_discount": 30,
                "list_rows_per_page": 15,
                "table_rows_per_page": 10,
                "length_unit": "cm",
                "mass_unit": "g",
                "power_unit": "W",
                "duration_unit": "min",
            })
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_changed_overhead_rate_applies_to_the_next_hourly_cost(pool: PgPool) {
        let app = TestApp::new(pool);

        let model =
            json!({ "brand": "Brand", "name": "A", "power_consumption": "1000", "average_lifetime": "3600000" });

        let place = json!({ "name": "A", "electricity_price": "0.5", "usage": "0.35", "labour_rate": "20" });
        let model_id = app.create("/api/machine-models", &model).await["id"].clone();
        let place_id = app.create("/api/environments", &place).await["id"].clone();

        let machine = json!({
            "nickname": "Basil",
            "machine_model_id": model_id,
            "environment_id": place_id,
            "purchase_price": "0",
            "nozzle_diameter": "400",
            "printed_time": "0",
        });

        let uri = format!("/api/machines/{}", app.create("/api/machines", &machine).await["id"]);

        // 1 kW at 0.5 €/kWh, increased by the overhead rate.
        assert_eq!(app.get(&uri).await.1["hourly_cost"], "0.65");

        let (status, settings) = app
            .json("PATCH", "/api/settings", &json!({ "overhead_rate": "0.5" }))
            .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(settings["overhead_rate"], "0.5");
        assert_eq!(settings["loss_rate"], "0.05", "settings left out keep their value");
        assert_eq!(app.get("/api/settings").await.1, settings);
        assert_eq!(app.get(&uri).await.1["hourly_cost"], "0.75");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn settings_accept_the_ends_of_their_bounds(pool: PgPool) {
        let app = TestApp::new(pool);

        let ends = json!({
            "loss_rate": "0",
            "overhead_rate": "0",
            "vat_rate": "1",
            "direct_target_margin": "1",
            "reseller_target_margin": "0",
            "lifetime_warning": "1",
            "minor_defect_discount": 0,
            "moderate_defect_discount": 25,
            "major_defect_discount": 100,
        });

        let (status, settings) = app.json("PATCH", "/api/settings", &ends).await;

        assert_eq!(status, StatusCode::OK, "{settings}");

        assert_eq!(app.get("/api/settings").await.1, settings);

        for (name, value) in ends.as_object().unwrap() {
            assert_eq!(&settings[name], value, "{name}");
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn invalid_settings_are_rejected_and_change_nothing(pool: PgPool) {
        let app = TestApp::new(pool);
        let (_, defaults) = app.get("/api/settings").await;

        for patch in [
            json!({ "overhead_rate": "-0.1" }),
            json!({ "loss_rate": 0.1 }),
            json!({ "vat_rate": "1.01" }),
            json!({ "vat_rate": "-0.01" }),
            json!({ "direct_target_margin": "1.01" }),
            json!({ "reseller_target_margin": "-0.01" }),
            json!({ "lifetime_warning": "0" }),
            json!({ "lifetime_warning": "1.01" }),
            json!({ "minor_defect_discount": -1 }),
            json!({ "moderate_defect_discount": 25.5 }),
            json!({ "major_defect_discount": 101 }),
            json!({ "major_defect_discount": null }),
            json!({ "list_rows_per_page": 0 }),
            json!({ "shown_cost": "cheapest" }),
            json!({ "length_unit": "km" }),
            json!({ "mass_unit": null }),
            json!({ "sku_pattern": " " }),
            json!({ "sku_pattern": "{name}-{size}" }),
            json!({ "sku_pattern": "{name" }),
            json!({ "overhead": "1.5" }),
        ] {
            let (status, error) = app.json("PATCH", "/api/settings", &patch).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{patch}");
            assert_eq!(error["code"], "invalid_input", "{patch}");
        }

        assert_eq!(app.get("/api/settings").await.1, defaults);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn business_settings_distinguish_unknown_vat_from_exemption_and_a_start_date(pool: PgPool) {
        let app = TestApp::new(pool);
        let uri = "/api/settings/business";
        let unknown = json!({"business_start":null,"vat_liability":null,"activities":[]});

        let mut empty = unknown.clone();
        empty["activity_usage"] = json!([]);
        assert_eq!(app.get(uri).await, (StatusCode::OK, empty.clone()));

        let exempt = json!({"business_start":"2024-01-03","vat_liability":"exempt","activities":[]});

        let mut expected = exempt.clone();
        expected["activity_usage"] = json!([]);
        assert_eq!(
            app.json("PATCH", uri, &exempt).await,
            (StatusCode::OK, expected.clone())
        );
        assert_eq!(app.get(uri).await.1, expected);

        let start = json!({"vat_liability":{"from":"2025-03-15"}});
        let (status, saved) = app.json("PATCH", uri, &start).await;

        assert_eq!(status, StatusCode::OK, "{saved}");
        assert_eq!(saved["business_start"], "2024-01-03");
        assert_eq!(saved["vat_liability"], start["vat_liability"]);
        assert_eq!(app.get(uri).await.1, saved);

        for patch in [
            json!({"business_start":"2024-02-30"}),
            json!({"vat_liability":{"from":null}}),
            json!({"vat_liability":{"from":"2025-03-15","exempt":true}}),
            json!({"activities":[{"activity":" ","category":"bic_goods"}]}),
            json!({"activities":[{"activity":"Orbit","category":"other"}]}),
            json!({"activities":[{"activity":"Orbit"}]}),
        ] {
            let (status, error) = app.json("PATCH", uri, &patch).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{patch}");
            assert_eq!(error["code"], "invalid_input");
        }

        assert_eq!(app.get(uri).await.1, saved);
        assert_eq!(app.json("PATCH", uri, &unknown).await.0, StatusCode::OK);
        assert_eq!(app.get(uri).await.1, empty);
        let trade = json!({"trade_name":"Maison Lune"});
        assert_eq!(app.json("PATCH", uri, &trade).await.0, StatusCode::OK);
        assert_eq!(app.json("PATCH", uri, &start).await.1["trade_name"], "Maison Lune");
        assert_eq!(
            app.json("PATCH", uri, &json!({"trade_name":null})).await.0,
            StatusCode::OK
        );
        assert!(app.get(uri).await.1["trade_name"].is_null());
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn business_settings_keep_unassigned_activities_and_preserve_filed_turnover(pool: PgPool) {
        let app = TestApp::new(pool);
        let uri = "/api/settings/business";
        let pricing = app.json("PATCH", "/api/settings", &json!({"vat_rate":"0.17"})).await.1;

        let (variant, _) = app.create_variant("Desk").await;

        assert_eq!(
            app.json("PATCH", &variant, &json!({"price":"120"})).await.0,
            StatusCode::OK
        );

        for activity in ["Printing", "Design", "Printing", "Training"] {
            let receipt = json!({
                "collection_date":"2025-04-04","customer":"Lodge","origin":"Store","nature":"Work",
                "activity":activity,"payment_method":"Card","net":"100","vat":"20","gross":"120"
            });

            app.create("/api/receipts", &receipt).await;
        }

        let patch = json!({"business_start":"2025-04-04","activities":[
            {"activity":"Printing","category":"bic_services"},
            {"activity":"Design","category":"bic_services"}
        ]});
        let (status, saved) = app.json("PATCH", uri, &patch).await;

        assert_eq!(status, StatusCode::OK, "{saved}");
        assert_eq!(
            saved["activities"],
            json!([
                {"activity":"Design","category":"bic_services"},
                {"activity":"Printing","category":"bic_services"},
                {"activity":"Training","category":null}
            ])
        );
        assert_eq!(app.get(uri).await.1, saved);

        let (_, returns) = app
            .json("POST", "/api/declarations", &json!({"period":"2025-04-01"}))
            .await;

        let declaration = format!("/api/declarations/{}", returns["declarations"][0]["id"]);
        let filing = json!({"filing_date":"2025-05-10","amount":"45","figures":[{"field":"Services","amount":"300"}]});

        app.file_return(&declaration, &filing).await;

        let filed = app.get(&declaration).await.1;
        let change = json!({"activities":[
            {"activity":"Printing","category":"bic_goods"},
            {"activity":"Training","category":"bnc_services"},
            {"activity":"Design","category":null}
        ]});
        let (status, changed) = app.json("PATCH", uri, &change).await;

        assert_eq!(status, StatusCode::OK, "{changed}");
        assert_eq!(
            changed["activities"],
            json!([
                {"activity":"Design","category":null},
                {"activity":"Printing","category":"bic_goods"},
                {"activity":"Training","category":"bnc_services"}
            ])
        );

        let conflict = json!({"business_start":"2024-01-03","activities":[
            {"activity":"Printing","category":"bic_services"},
            {"activity":" Printing ","category":"bnc_services"}
        ]});
        let (status, error) = app.json("PATCH", uri, &conflict).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "invalid_input");
        assert_eq!(app.get(uri).await.1, changed);

        let revised = app.get(&declaration).await.1;

        assert_eq!(filed["sources_changed"], false);
        assert_eq!(filed["filed"], filed["current"]);
        assert_eq!(revised["declaration"], filed["declaration"]);
        assert_eq!(revised["filed"], filed["filed"]);
        assert_eq!(revised["current"]["receipts"], filed["current"]["receipts"]);
        assert_eq!(revised["current"]["purchases"], filed["current"]["purchases"]);
        assert_eq!(revised["sources_changed"], true);
        assert_eq!(revised["filed"]["urssaf"][0]["category"], "bic_services");
        assert_eq!(revised["filed"]["urssaf"][0]["net"], "300");
        assert_eq!(revised["current"]["urssaf"][0]["category"], "bic_goods");
        assert_eq!(revised["current"]["urssaf"][0]["net"], "200");
        assert_eq!(revised["current"]["urssaf"][1]["category"], "bnc_services");
        assert_eq!(revised["current"]["urssaf"][2]["category"], Value::Null);
        assert_eq!(app.get("/api/settings").await.1, pricing);
        assert_eq!(app.get(&variant).await.1["price"], "120");
    }
}
