//! The settings shared by every screen and the MCP server, which the calculations read.

use acebau_database::{
    Connection, Database,
    models::{Settings, SettingsPatch},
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

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::testing::TestApp;

    /// Creates the record `body` at `uri`, checking it is created, and returns it.
    async fn create(app: &TestApp, uri: &str, body: &Value) -> Value {
        let (status, created) = app.json("POST", uri, body).await;

        assert_eq!(status, StatusCode::CREATED, "{created}");

        created
    }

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
                "direct_target_margin": "0.7",
                "reseller_target_margin": "0.45",
                "lifetime_warning": "0.8",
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
        let model_id = create(&app, "/api/machine-models", &model).await["id"].clone();
        let place_id = create(&app, "/api/environments", &place).await["id"].clone();

        let machine = json!({
            "nickname": "Bambi",
            "machine_model_id": model_id,
            "environment_id": place_id,
            "purchase_price": "0",
            "nozzle_diameter": "400",
            "printed_time": "0",
        });

        let uri = format!("/api/machines/{}", create(&app, "/api/machines", &machine).await["id"]);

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
            "direct_target_margin": "1",
            "reseller_target_margin": "0",
            "lifetime_warning": "1",
        });

        let (status, settings) = app.json("PATCH", "/api/settings", &ends).await;

        assert_eq!(status, StatusCode::OK, "{settings}");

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
            json!({ "direct_target_margin": "1.01" }),
            json!({ "reseller_target_margin": "-0.01" }),
            json!({ "lifetime_warning": "0" }),
            json!({ "lifetime_warning": "1.01" }),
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
}
