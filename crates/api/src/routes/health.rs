use acebau_database::Database;
use axum::{extract::State, http::StatusCode};

use crate::response::ErrorResponse;

/// Reports whether the API can serve requests.
#[utoipa::path(
    get,
    path = "/api/health",
    tag = "health",
    responses(
        (status = NO_CONTENT, description = "The API can serve requests"),
        (status = SERVICE_UNAVAILABLE, description = "The API cannot serve requests for now", body = ErrorResponse),
    ),
)]
pub async fn health(State(database): State<Database>) -> Result<StatusCode, ErrorResponse> {
    database.ping().await?;

    Ok(StatusCode::NO_CONTENT)
}
