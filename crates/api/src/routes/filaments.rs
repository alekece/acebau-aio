//! The filaments pieces are printed in.

use acebau_database::{
    Database, Page, PageQuery, Record,
    models::{Filament, FilamentId, FilamentPatch, NewFilament},
    views::{FilamentBrand, FilamentColour},
};
use axum::{extract::State, http::StatusCode};

use crate::{json::Json, path::Path, query::Query, response::ErrorResponse, routes::crud};

type FilamentRecord = Record<Filament>;
type FilamentPage = Page<Record<Filament>>;

/// Lists every filament, or a page of them with how many there are, ordered by brand, kind and colour.
#[utoipa::path(
    get,
    path = "/api/filaments",
    tag = "filaments",
    params(PageQuery),
    responses(
        (status = OK, description = "The filaments or a page of them, ordered by brand, kind and colour, with how many there are", body = FilamentPage),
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
    request_body = NewFilament,
    responses(
        (status = CREATED, description = "The created filament", body = FilamentRecord),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule, such as a shade not written #rrggbb, or the kind is no filament kind (`unknown_reference`)", body = ErrorResponse),
        (status = CONFLICT, description = "Another filament has this brand, kind and colour (`name_taken`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_filament(
    database: State<Database>,
    new: Json<NewFilament>,
) -> Result<(StatusCode, Json<FilamentRecord>), ErrorResponse> {
    crud::create::<Filament>(database, new).await
}

/// Lists the brands filaments already use, for a field to pick from.
#[utoipa::path(
    get,
    path = "/api/filaments/brands",
    tag = "filaments",
    responses(
        (status = OK, description = "The brands used, in alphabetical order", body = Vec<FilamentBrand>),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_filament_brands(database: State<Database>) -> Result<Json<Vec<FilamentBrand>>, ErrorResponse> {
    crud::view::<FilamentBrand>(database).await
}

/// Lists the colour names filaments already use, each with every shade it shows, for a field to pick from.
#[utoipa::path(
    get,
    path = "/api/filaments/colours",
    tag = "filaments",
    responses(
        (status = OK, description = "The colour names used with their shades, in alphabetical order", body = Vec<FilamentColour>),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_filament_colours(database: State<Database>) -> Result<Json<Vec<FilamentColour>>, ErrorResponse> {
    crud::view::<FilamentColour>(database).await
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
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule, such as a shade not written #rrggbb, or the kind is no filament kind (`unknown_reference`)", body = ErrorResponse),
        (status = CONFLICT, description = "Another filament has this brand, kind and colour (`name_taken`)", body = ErrorResponse),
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

    /// The identifier of the filament kind `name`.
    async fn filament_kind(app: &TestApp, name: &str) -> Value {
        let referential = app.referential("filament_kind").await;
        let (status, kinds) = app.get(&format!("{referential}/entries")).await;

        assert_eq!(status, StatusCode::OK);

        kinds
            .as_array()
            .unwrap()
            .iter()
            .find(|kind| kind["name"] == name)
            .map(|kind| kind["id"].clone())
            .unwrap_or_else(|| panic!("no filament kind {name}"))
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn filaments_are_created_listed_read_updated_and_deleted(pool: PgPool) {
        let app = TestApp::new(pool);
        let pla_matte = filament_kind(&app, "PLA Matte").await;
        let cafe =
            json!({ "brand": " Elegoo ", "kind": { "name": "PLA Matte" }, "colour": "Café", "shade": "#6F4E37" });
        let created = create(&app, cafe).await;

        assert_eq!(created["brand"], "Elegoo");
        assert_eq!(
            created["kind_id"], pla_matte,
            "a kind given by name is found among the filament kinds"
        );
        assert_eq!(created["colour"], "Café");
        assert_eq!(created["shade"], "#6f4e37");
        assert_eq!(created["note"], Value::Null);

        create(
            &app,
            json!({ "brand": "Bambu Lab", "kind": { "id": pla_matte }, "colour": "Blanc", "shade": "#ffffff" }),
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
            .json(
                "PATCH",
                &uri,
                &json!({ "kind": { "name": "PLA Galaxy" }, "shade": "#5c4033", "note": "Bobine carton" }),
            )
            .await;

        assert_eq!(status, StatusCode::OK, "{updated}");
        assert_eq!(updated["colour"], "Café", "fields left out keep their value");
        assert_eq!(
            updated["kind_id"],
            filament_kind(&app, "PLA Galaxy").await,
            "a new kind joins the filament kinds"
        );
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
    async fn a_filament_kind_lists_its_filaments_and_its_deletion_empties_their_kind(pool: PgPool) {
        let app = TestApp::new(pool);
        let petg = filament_kind(&app, "PETG").await;
        let created = create(
            &app,
            json!({ "brand": "Elegoo", "kind": { "id": petg }, "colour": "Café", "shade": "#6f4e37" }),
        )
        .await;
        let kind_uri = format!("{}/entries/{petg}", app.referential("filament_kind").await);
        let (status, uses) = app.get(&format!("{kind_uri}/uses")).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            uses,
            json!([{ "item": "filament", "item_id": created["id"], "name": "Elegoo Café" }])
        );

        assert_eq!(app.delete(&kind_uri).await.0, StatusCode::NO_CONTENT);

        let (_, read) = app.get(&format!("/api/filaments/{}", created["id"])).await;

        assert_eq!(read["kind_id"], Value::Null);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn the_brands_and_colours_used_are_listed_each_colour_with_its_shades(pool: PgPool) {
        let app = TestApp::new(pool);

        for uri in ["/api/filaments/brands", "/api/filaments/colours"] {
            let (status, used) = app.get(uri).await;

            assert_eq!(status, StatusCode::OK);
            assert_eq!(used, json!([]), "{uri}");
        }

        for (brand, kind, colour, shade) in [
            ("Elegoo", "PLA Matte", "Café", "#6f4e37"),
            ("Elegoo", "PLA Matte", "Blanc", "#ffffff"),
            ("Bambu Lab", "PLA Matte", "Blanc", "#ffffff"),
            ("Bambu Lab", "PETG", "Blanc", "#f5f5f5"),
        ] {
            create(
                &app,
                json!({ "brand": brand, "kind": { "name": kind }, "colour": colour, "shade": shade }),
            )
            .await;
        }

        let (status, brands) = app.get("/api/filaments/brands").await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(brands, json!([{ "name": "Bambu Lab" }, { "name": "Elegoo" }]));

        let (status, colours) = app.get("/api/filaments/colours").await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            colours,
            json!([
                { "name": "Blanc", "shade": "#f5f5f5" },
                { "name": "Blanc", "shade": "#ffffff" },
                { "name": "Café", "shade": "#6f4e37" },
            ])
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn invalid_filaments_are_rejected(pool: PgPool) {
        let app = TestApp::new(pool);
        let pla = json!({ "name": "PLA" });

        for body in [
            json!({ "brand": "Elegoo", "kind": pla, "colour": "Café" }),
            json!({ "brand": " ", "kind": pla, "colour": "Café", "shade": "#6f4e37" }),
            json!({ "brand": "Elegoo", "colour": "Café", "shade": "#6f4e37" }),
            json!({ "brand": "Elegoo", "kind": "PLA", "colour": "Café", "shade": "#6f4e37" }),
            json!({ "brand": "Elegoo", "kind": pla, "colour": "Café", "shade": "café" }),
            json!({ "brand": "Elegoo", "kind": pla, "colour": "Café", "shade": "#6f4e3" }),
            json!({ "brand": "Elegoo", "kind": pla, "colour": "Café", "shade": "#6f4e37", "note": "" }),
        ] {
            let (status, error) = app.json("POST", "/api/filaments", &body).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
            assert_eq!(error["code"], "invalid_input", "{body}");
        }

        let material_categories = app.referential("material_category").await;
        let (_, wood) = app
            .json(
                "POST",
                &format!("{material_categories}/entries"),
                &json!({ "name": "Bois" }),
            )
            .await;
        let (status, error) = app
            .json(
                "POST",
                "/api/filaments",
                &json!({ "brand": "Elegoo", "kind": { "id": wood["id"] }, "colour": "Café", "shade": "#6f4e37" }),
            )
            .await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "unknown_reference", "a kind must be a filament kind");

        let cafe = json!({ "brand": "Elegoo", "kind": pla, "colour": "Café", "shade": "#6f4e37" });
        let created = create(&app, cafe.clone()).await;
        let (status, error) = app.json("POST", "/api/filaments", &cafe).await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "name_taken");

        let uri = format!("/api/filaments/{}", created["id"]);

        for patch in [
            json!({ "shade": null }),
            json!({ "kind": null }),
            json!({ "brand": " " }),
            json!({ "shade": "#fff" }),
        ] {
            let (status, error) = app.json("PATCH", &uri, &patch).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{patch}");
            assert_eq!(error["code"], "invalid_input", "{patch}");
        }
    }
}
