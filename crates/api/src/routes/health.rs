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

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::Value;
    use sqlx::PgPool;

    use crate::testing::TestApp;

    #[sqlx::test]
    async fn health_is_ok_when_the_database_answers(pool: PgPool) {
        let app = TestApp::new(pool);

        let (status, body) = app.get("/api/health").await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(body, Value::Null);
    }

    #[sqlx::test]
    async fn health_is_unavailable_when_the_database_does_not_answer(pool: PgPool) {
        pool.close().await;

        let app = TestApp::new(pool);

        let (status, body) = app.get("/api/health").await;

        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(body["code"], "unavailable");
    }
}
