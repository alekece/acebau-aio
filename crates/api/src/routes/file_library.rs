//! The files stored in the library and their uses.

use acebau_database::{
    Connection, Database, IsolationLevel,
    models::{File, FileId},
    views::{FileListing, FileUse, FileUseFilter},
};
use axum::extract::State;

use crate::{json::Json, path::Path, response::ErrorResponse};

/// Lists the files with the number of records that hold each file, by name.
#[utoipa::path(
    get,
    path = "/api/files",
    tag = "files",
    responses(
        (status = OK, description = "The files and their use counts, by name", body = Vec<FileListing>),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_files(State(mut database): State<Database>) -> Result<Json<Vec<FileListing>>, ErrorResponse> {
    Ok(Json(database.view::<FileListing>().fetch_all().await?))
}

/// Lists the records that hold a file and what each record uses it as.
#[utoipa::path(
    get,
    path = "/api/files/{file_id}/uses",
    tag = "files",
    params(("file_id" = FileId, Path, description = "The file's identifier")),
    responses(
        (status = OK, description = "The purposes for which records hold the file", body = Vec<FileUse>),
        (status = NOT_FOUND, description = "No file has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_file_uses(
    State(mut database): State<Database>,
    Path(file_id): Path<FileId>,
) -> Result<Json<Vec<FileUse>>, ErrorResponse> {
    let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;

    transaction.repository::<File>().ensure_exists(file_id).await?;

    let filter = FileUseFilter { file_id: Some(file_id) };
    let uses = transaction.view::<FileUse>().find(filter).await?;

    transaction.commit().await?;

    Ok(Json(uses))
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::json;
    use sqlx::PgPool;

    use crate::testing::TestApp;

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn file_library_lists_files_and_their_uses(pool: PgPool) {
        let app = TestApp::new(pool);
        let model = app.upload_file("Base.3mf", b"3MF").await;
        let photo = app.upload_file("Photo.png", b"PNG").await;
        let unused = app.upload_file("Notes.txt", b"Notes").await;

        let (status, piece) = app
            .json(
                "POST",
                "/api/printed-pieces",
                &json!({ "reference": "BASE", "file_id": model }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{piece}");

        let (status, environment) = app
            .json(
                "POST",
                "/api/environments",
                &json!({ "name": "Workshop", "electricity_price": "0", "usage": "0.5", "labour_rate": "20" }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{environment}");

        let (status, product) = app
            .json(
                "POST",
                "/api/products",
                &json!({ "category": { "name": "Lamp" }, "collection": { "name": "Alpha" } }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{product}");

        let versions_uri = format!("/api/products/{}/versions", product["id"]);

        let (status, version) = app
            .json(
                "POST",
                &versions_uri,
                &json!({ "price": "120", "labour_time": "1800", "environment_id": environment["id"] }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{version}");

        let version_uri = format!("{versions_uri}/{}", version["id"]);

        let (status, version) = app
            .json("PATCH", &version_uri, &json!({ "model_file_id": model }))
            .await;

        assert_eq!(status, StatusCode::OK, "{version}");
        assert_eq!(version["model_file_id"], model);

        let (status, attachment) = app
            .json(
                "POST",
                &format!("{version_uri}/files"),
                &json!({ "file_id": model, "file_type": { "name": "Drawing" } }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{attachment}");

        let (status, variant) = app
            .json(
                "POST",
                &format!("{version_uri}/variants"),
                &json!({ "values": [], "photo_file_id": photo }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{variant}");

        let (status, files) = app.get("/api/files").await;

        assert_eq!(status, StatusCode::OK, "{files}");
        assert_eq!(files[0]["id"], model);
        assert_eq!(files[0]["name"], "Base.3mf");
        assert_eq!(files[0]["size"], "3");
        assert_eq!(files[0]["use_count"], 2, "one piece version and one product version");
        assert_eq!(files[1]["id"], unused);
        assert_eq!(files[1]["use_count"], 0);
        assert_eq!(files[2]["id"], photo);
        assert_eq!(files[2]["use_count"], 1);

        let (status, uses) = app.get(&format!("/api/files/{model}/uses")).await;

        assert_eq!(status, StatusCode::OK, "{uses}");
        assert_eq!(
            uses,
            json!([
                {
                    "kind": "printed_piece_model",
                    "printed_piece_id": piece["id"],
                    "printed_piece_version_id": piece["current_version"]["id"],
                },
                {
                    "kind": "product_attachment",
                    "product_id": product["id"],
                    "product_version_id": version["id"],
                },
                {
                    "kind": "product_model",
                    "product_id": product["id"],
                    "product_version_id": version["id"],
                },
            ]),
        );

        let (status, uses) = app.get(&format!("/api/files/{photo}/uses")).await;

        assert_eq!(status, StatusCode::OK, "{uses}");
        assert_eq!(
            uses,
            json!([{
                "kind": "variant_photo",
                "product_id": product["id"],
                "product_version_id": version["id"],
                "product_variant_id": variant["id"],
            }]),
        );
        assert_eq!(
            app.get(&format!("/api/files/{unused}/uses")).await,
            (StatusCode::OK, json!([]))
        );

        let (status, error) = app.get("/api/files/999/uses").await;

        assert_eq!(status, StatusCode::NOT_FOUND, "{error}");
        assert_eq!(error["code"], "not_found");
    }
}
