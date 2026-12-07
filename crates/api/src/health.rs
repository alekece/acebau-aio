use acebau_database::Database;
use axum::{Json, extract::State, http::StatusCode};
use serde::Serialize;
use utoipa::ToSchema;

/// Whether the API can serve requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum HealthStatus {
    /// The API and its database answer.
    Ok,
    /// The database does not answer.
    Unavailable,
}

/// Health report of the API.
#[derive(Debug, Serialize, ToSchema)]
pub struct Health {
    pub status: HealthStatus,
}

/// Reports whether the API and its database answer.
#[utoipa::path(
    get,
    path = "/api/health",
    tag = "health",
    responses(
        (status = OK, description = "The API and its database answer", body = Health),
        (status = SERVICE_UNAVAILABLE, description = "The database does not answer", body = Health),
    ),
)]
pub async fn health(State(database): State<Database>) -> (StatusCode, Json<Health>) {
    match database.ping().await {
        Ok(()) => (
            StatusCode::OK,
            Json(Health {
                status: HealthStatus::Ok,
            }),
        ),
        Err(error) => {
            tracing::warn!(error = %error, "database health check failed");

            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(Health {
                    status: HealthStatus::Unavailable,
                }),
            )
        }
    }
}
