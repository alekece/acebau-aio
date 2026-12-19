//! Requests that a page of another origin sends through the user's browser.

use axum::{
    extract::FromRequestParts,
    http::{HeaderName, HeaderValue, request::Parts},
};

use crate::response::ErrorResponse;

/// The header in which a browser tells how the origin that sent a request relates to the API's origin.
const SEC_FETCH_SITE: HeaderName = HeaderName::from_static("sec-fetch-site");

/// A request that is not a change of data sent by a page of another origin. Extracting it refuses, from the
/// request's head alone, a request that changes data when its browser says a page of another origin sent it:
/// `Sec-Fetch-Site` is `cross-site` or `same-site`. A request without that header, such as from the CLI, passes.
pub struct CrossOriginGuard;

impl<S: Sync> FromRequestParts<S> for CrossOriginGuard {
    type Rejection = ErrorResponse;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let cross_origin = matches!(
            parts.headers.get(SEC_FETCH_SITE).map(HeaderValue::as_bytes),
            Some(b"cross-site" | b"same-site")
        );

        if cross_origin && !parts.method.is_safe() {
            return Err(ErrorResponse::cross_origin_request());
        }

        Ok(Self)
    }
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
    };

    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use http_body_util::BodyExt;
    use sqlx::PgPool;

    use super::*;
    use crate::testing::TestApp;

    /// An upload of a file to `/api/files` whose browser says how its sender relates to the API's origin.
    fn upload_from(site: Option<&'static str>) -> Request<Body> {
        let mut request = TestApp::upload_request("POST", "/api/files", "socle.3mf", b"socle");

        if let Some(site) = site {
            request
                .headers_mut()
                .insert(SEC_FETCH_SITE, HeaderValue::from_static(site));
        }

        request
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn uploads_sent_by_another_origin_are_refused_and_store_nothing(pool: PgPool) {
        let app = TestApp::new(pool);

        for site in ["cross-site", "same-site"] {
            let polls = Arc::new(AtomicUsize::new(0));
            let body_polls = Arc::clone(&polls);
            let mut request = upload_from(Some(site));

            *request.body_mut() = Body::new(Body::from("socle").inspect_frame(move |_| {
                body_polls.fetch_add(1, Ordering::Relaxed);
            }));

            let (status, _, body) = app.send_json(request).await;

            assert_eq!(status, StatusCode::FORBIDDEN, "{site}");
            assert_eq!(body["code"], "cross_origin_request", "{site}");
            assert_eq!(polls.load(Ordering::Relaxed), 0, "{site}");
        }

        let (status, _) = app.get("/api/files/1").await;

        assert_eq!(status, StatusCode::NOT_FOUND, "no file is recorded");
        assert_eq!(fs::read_dir(app.storage_dir()).unwrap().count(), 0);

        for site in [Some("same-origin"), None] {
            let (status, _, body) = app.send_json(upload_from(site)).await;

            assert_eq!(status, StatusCode::CREATED, "{site:?}: {body}");
        }

        assert_eq!(fs::read_dir(app.storage_dir()).unwrap().count(), 2);

        let request = Request::get("/api/files/1")
            .header(SEC_FETCH_SITE, "cross-site")
            .body(Body::empty())
            .unwrap();

        let (status, ..) = app.send(request).await;

        assert_eq!(status, StatusCode::OK, "reading is never refused");
    }
}
