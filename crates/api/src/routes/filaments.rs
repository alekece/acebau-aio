//! The filaments pieces are printed in.

use acebau_database::{
    Database, Page, PageQuery, Record, Validated,
    models::{Filament, FilamentChoices, FilamentId, FilamentPatch, FilamentRepository},
};
use axum::{extract::State, http::StatusCode};

use crate::{json::Json, path::Path, query::Query, response::ErrorResponse, routes::crud};

type FilamentRecord = Record<Filament>;
type FilamentPage = Page<Record<Filament>>;

/// Lists every filament, or a page of them with how many there are, ordered by brand, type and colour.
#[utoipa::path(
    get,
    path = "/api/filaments",
    tag = "filaments",
    params(PageQuery),
    responses(
        (status = OK, description = "The filaments or a page of them, ordered by brand, type and colour, with how many there are", body = FilamentPage),
        (status = UNPROCESSABLE_ENTITY, description = "A query parameter is malformed, or an offset comes without a limit", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_filaments(
    database: State<Database>,
    query: Query<PageQuery>,
) -> Result<Json<FilamentPage>, ErrorResponse> {
    crud::list::<Filament>(database, query).await
}

/// Creates a filament.
#[utoipa::path(
    post,
    path = "/api/filaments",
    tag = "filaments",
    request_body = Filament,
    responses(
        (status = CREATED, description = "The created filament", body = FilamentRecord),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule, such as a shade not written #rrggbb", body = ErrorResponse),
        (status = CONFLICT, description = "Another filament has this brand, type and colour (`name_taken`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_filament(
    database: State<Database>,
    entity: Json<Validated<Filament>>,
) -> Result<(StatusCode, Json<FilamentRecord>), ErrorResponse> {
    crud::create::<Filament>(database, entity).await
}

/// Gives the brands, types and colours filaments already use, each colour with its shade, for a field to pick from.
#[utoipa::path(
    get,
    path = "/api/filaments/choices",
    tag = "filaments",
    responses(
        (status = OK, description = "The brands, types and colours used, each in alphabetical order", body = FilamentChoices),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_filament_choices(
    State(mut database): State<Database>,
) -> Result<Json<FilamentChoices>, ErrorResponse> {
    Ok(Json(database.choices().await?))
}

/// Reads a filament.
#[utoipa::path(
    get,
    path = "/api/filaments/{id}",
    tag = "filaments",
    params(("id" = FilamentId, Path, description = "The filament's identifier")),
    responses(
        (status = OK, description = "The filament", body = FilamentRecord),
        (status = NOT_FOUND, description = "No filament has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_filament(
    database: State<Database>,
    id: Path<FilamentId>,
) -> Result<Json<FilamentRecord>, ErrorResponse> {
    crud::get::<Filament>(database, id).await
}

/// Changes the fields the body holds and keeps the others; `null` clears an optional field. An empty JSON object
/// changes nothing and answers the filament as it is.
#[utoipa::path(
    patch,
    path = "/api/filaments/{id}",
    tag = "filaments",
    params(("id" = FilamentId, Path, description = "The filament's identifier")),
    request_body = FilamentPatch,
    responses(
        (status = OK, description = "The filament as saved", body = FilamentRecord),
        (status = NOT_FOUND, description = "No filament has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule, such as a shade not written #rrggbb", body = ErrorResponse),
        (status = CONFLICT, description = "Another filament has this brand, type and colour (`name_taken`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_filament(
    database: State<Database>,
    id: Path<FilamentId>,
    patch: Json<FilamentPatch>,
) -> Result<Json<FilamentRecord>, ErrorResponse> {
    crud::update::<Filament>(database, id, patch).await
}

/// Deletes a filament for good.
#[utoipa::path(
    delete,
    path = "/api/filaments/{id}",
    tag = "filaments",
    params(("id" = FilamentId, Path, description = "The filament's identifier")),
    responses(
        (status = NO_CONTENT, description = "The filament is deleted with its offers and their price history"),
        (status = NOT_FOUND, description = "No filament has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_filament(database: State<Database>, id: Path<FilamentId>) -> Result<StatusCode, ErrorResponse> {
    crud::delete::<Filament>(database, id).await
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::testing::TestApp;

    /// Creates `filament`, checking it is created, and returns it.
    async fn create(app: &TestApp, filament: Value) -> Value {
        let (status, created) = app.json("POST", "/api/filaments", &filament).await;

        assert_eq!(status, StatusCode::CREATED, "{created}");

        created
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn filaments_are_created_listed_read_updated_and_deleted(pool: PgPool) {
        let app = TestApp::new(pool);
        let cafe = json!({ "brand": " Elegoo ", "type": "PLA Matte", "colour": "Café", "shade": "#6F4E37" });
        let created = create(&app, cafe).await;

        assert_eq!(created["brand"], "Elegoo");
        assert_eq!(created["type"], "PLA Matte");
        assert_eq!(created["colour"], "Café");
        assert_eq!(created["shade"], "#6f4e37");
        assert_eq!(created["note"], Value::Null);

        create(
            &app,
            json!({ "brand": "Bambu Lab", "type": "PLA Basic", "colour": "Blanc", "shade": "#ffffff" }),
        )
        .await;

        let (status, list) = app.get("/api/filaments").await;
        let brands: Vec<_> = list["records"]
            .as_array()
            .unwrap()
            .iter()
            .map(|record| record["brand"].clone())
            .collect();

        assert_eq!(status, StatusCode::OK);
        assert_eq!(brands, ["Bambu Lab", "Elegoo"]);

        let uri = format!("/api/filaments/{}", created["id"]);
        let (status, updated) = app
            .json("PATCH", &uri, &json!({ "shade": "#5c4033", "note": "Bobine carton" }))
            .await;

        assert_eq!(status, StatusCode::OK, "{updated}");
        assert_eq!(updated["colour"], "Café", "fields left out keep their value");
        assert_eq!(updated["shade"], "#5c4033");
        assert_eq!(updated["note"], "Bobine carton");

        let (status, read) = app.get(&uri).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(read, updated);

        let (status, body) = app.delete(&uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(body, Value::Null);

        for (status, error) in [
            app.get(&uri).await,
            app.json("PATCH", &uri, &json!({})).await,
            app.delete(&uri).await,
        ] {
            assert_eq!(status, StatusCode::NOT_FOUND);
            assert_eq!(error["code"], "not_found");
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn the_choices_give_the_brands_types_and_colours_used_each_colour_with_its_shade(pool: PgPool) {
        let app = TestApp::new(pool);
        let (status, choices) = app.get("/api/filaments/choices").await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(choices, json!({ "brands": [], "types": [], "colours": [] }));

        for (brand, r#type, colour, shade) in [
            ("Elegoo", "PLA Matte", "Café", "#6f4e37"),
            ("Elegoo", "PLA Matte", "Blanc", "#ffffff"),
            ("Bambu Lab", "PLA Matte", "Blanc", "#ffffff"),
            ("Bambu Lab", "PETG", "Blanc", "#f5f5f5"),
        ] {
            create(
                &app,
                json!({ "brand": brand, "type": r#type, "colour": colour, "shade": shade }),
            )
            .await;
        }

        let (status, choices) = app.get("/api/filaments/choices").await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            choices,
            json!({
                "brands": ["Bambu Lab", "Elegoo"],
                "types": ["PETG", "PLA Matte"],
                "colours": [
                    { "name": "Blanc", "shade": "#f5f5f5" },
                    { "name": "Blanc", "shade": "#ffffff" },
                    { "name": "Café", "shade": "#6f4e37" },
                ],
            })
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn invalid_filaments_are_rejected(pool: PgPool) {
        let app = TestApp::new(pool);

        for body in [
            json!({ "brand": "Elegoo", "type": "PLA Matte", "colour": "Café" }),
            json!({ "brand": " ", "type": "PLA Matte", "colour": "Café", "shade": "#6f4e37" }),
            json!({ "brand": "Elegoo", "colour": "Café", "shade": "#6f4e37" }),
            json!({ "brand": "Elegoo", "type": "PLA Matte", "colour": "Café", "shade": "café" }),
            json!({ "brand": "Elegoo", "type": "PLA Matte", "colour": "Café", "shade": "#6f4e3" }),
            json!({ "brand": "Elegoo", "type": "PLA Matte", "colour": "Café", "shade": "#6f4e37", "note": "" }),
        ] {
            let (status, error) = app.json("POST", "/api/filaments", &body).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
            assert_eq!(error["code"], "invalid_input", "{body}");
        }

        let cafe = json!({ "brand": "Elegoo", "type": "PLA Matte", "colour": "Café", "shade": "#6f4e37" });
        let created = create(&app, cafe.clone()).await;
        let (status, error) = app.json("POST", "/api/filaments", &cafe).await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "name_taken");

        let uri = format!("/api/filaments/{}", created["id"]);

        for patch in [
            json!({ "shade": null }),
            json!({ "type": " " }),
            json!({ "shade": "#fff" }),
        ] {
            let (status, error) = app.json("PATCH", &uri, &patch).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{patch}");
            assert_eq!(error["code"], "invalid_input", "{patch}");
        }
    }
}
