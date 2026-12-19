//! Requests sent again when the database undid them to break a deadlock.

use std::{convert::Infallible, time::Duration};

use axum::{
    body::{Body, Bytes, HttpBody},
    extract::Request,
    middleware::Next,
    response::{IntoResponse, Response},
};
use http_body_util::BodyExt;
use tokio::time::{self, Sleep};
use tower::{
    ServiceBuilder, ServiceExt,
    retry::Policy,
    util::rng::{HasherRng, Rng},
};

use crate::response::{ErrorCode, ErrorResponse};

/// How many times a request is sent before its client receives the answer asking to retry it.
const ATTEMPTS: usize = 3;

/// The largest body a request is sent again with: 2 MiB, what the routes that read their whole body accept.
const REPLAYABLE_BODY_SIZE: u64 = 2 * 1024 * 1024;

/// The shortest wait before sending a request again; each wait lasts up to twice as long.
const SHORTEST_DELAY: Duration = Duration::from_millis(10);

/// Sends a request again, after a short random wait, while its response is [`ErrorCode::ConflictRetry`] and it has
/// had fewer than three attempts.
#[derive(Debug, Clone)]
struct DeadlockRetry {
    attempts_left: usize,
    rng: HasherRng,
}

impl Default for DeadlockRetry {
    fn default() -> Self {
        Self {
            attempts_left: ATTEMPTS - 1,
            rng: HasherRng::default(),
        }
    }
}

impl Policy<Request<Bytes>, Response, Infallible> for DeadlockRetry {
    type Future = Sleep;

    fn retry(&mut self, _request: &mut Request<Bytes>, result: &mut Result<Response, Infallible>) -> Option<Sleep> {
        let asks_retry = result
            .as_ref()
            .is_ok_and(|response| response.extensions().get() == Some(&ErrorCode::ConflictRetry));

        if !asks_retry || self.attempts_left == 0 {
            return None;
        }

        self.attempts_left -= 1;

        Some(time::sleep(SHORTEST_DELAY.mul_f64(1.0 + self.rng.next_f64())))
    }

    fn clone_request(&mut self, request: &Request<Bytes>) -> Option<Request<Bytes>> {
        Some(request.clone())
    }
}

/// Answers `request`, sent up to three times while the database undoes it to break a deadlock; the client receives
/// [`ErrorCode::ConflictRetry`] only when every attempt was undone. A request whose body may exceed 2 MiB, or has no
/// announced size, is sent once.
pub async fn retry_deadlocks(request: Request, next: Next) -> Response {
    let replayable = request
        .body()
        .size_hint()
        .upper()
        .is_some_and(|size| size <= REPLAYABLE_BODY_SIZE);

    if !replayable {
        return next.run(request).await;
    }

    let (parts, body) = request.into_parts();

    let Ok(body) = body.collect().await else {
        return ErrorResponse::invalid_input()
            .with_context("the request body could not be read")
            .into_response();
    };

    let Ok(response) = ServiceBuilder::new()
        .retry(DeadlockRetry::default())
        .map_request(|request: Request<Bytes>| request.map(Body::from))
        .service(next)
        .oneshot(Request::from_parts(parts, body.to_bytes()))
        .await;

    response
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use axum::{
        Router,
        extract::{DefaultBodyLimit, State},
        http::StatusCode,
        middleware,
        routing::post,
    };

    use super::*;

    /// What a test route answers to each attempt, and the bodies it received.
    #[derive(Clone, Default)]
    struct Attempts {
        answers: Arc<Mutex<Vec<ErrorResponse>>>,
        bodies: Arc<Mutex<Vec<Bytes>>>,
    }

    impl Attempts {
        /// A route answering `answers` in turn, then success, behind the retry.
        fn router(&self, answers: Vec<ErrorResponse>) -> Router {
            *self.answers.lock().unwrap() = answers;

            Router::new()
                .route("/", post(answer))
                .layer(DefaultBodyLimit::disable())
                .layer(middleware::from_fn(retry_deadlocks))
                .with_state(self.clone())
        }

        fn bodies(&self) -> Vec<Bytes> {
            self.bodies.lock().unwrap().clone()
        }
    }

    async fn answer(State(attempts): State<Attempts>, body: Bytes) -> Response {
        attempts.bodies.lock().unwrap().push(body);

        let mut answers = attempts.answers.lock().unwrap();

        if answers.is_empty() {
            return StatusCode::NO_CONTENT.into_response();
        }

        answers.remove(0).into_response()
    }

    async fn send(router: Router, body: Body) -> (StatusCode, Option<ErrorCode>) {
        let response = router.oneshot(Request::post("/").body(body).unwrap()).await.unwrap();

        (response.status(), response.extensions().get().copied())
    }

    #[tokio::test]
    async fn a_request_undone_once_succeeds_with_the_same_body() {
        let attempts = Attempts::default();
        let router = attempts.router(vec![ErrorResponse::conflict_retry()]);

        let (status, _) = send(router, Body::from("socle")).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(attempts.bodies(), ["socle", "socle"]);
    }

    #[tokio::test]
    async fn a_request_undone_at_every_attempt_asks_to_retry_after_three() {
        let attempts = Attempts::default();
        let router = attempts.router((0..ATTEMPTS + 1).map(|_| ErrorResponse::conflict_retry()).collect());

        let (status, code) = send(router, Body::empty()).await;

        assert_eq!((status, code), (StatusCode::CONFLICT, Some(ErrorCode::ConflictRetry)));
        assert_eq!(attempts.bodies().len(), ATTEMPTS);
    }

    #[tokio::test]
    async fn other_answers_are_sent_once() {
        for (answers, expected) in [
            (vec![ErrorResponse::name_taken()], StatusCode::CONFLICT),
            (vec![], StatusCode::NO_CONTENT),
        ] {
            let attempts = Attempts::default();

            let (status, _) = send(attempts.router(answers), Body::empty()).await;

            assert_eq!(status, expected);
            assert_eq!(attempts.bodies().len(), 1);
        }
    }

    #[tokio::test]
    async fn a_request_with_a_larger_body_is_sent_once() {
        let attempts = Attempts::default();
        let router = attempts.router(vec![ErrorResponse::conflict_retry()]);
        let body = vec![0; REPLAYABLE_BODY_SIZE as usize + 1];

        let (status, code) = send(router, Body::from(body)).await;

        assert_eq!((status, code), (StatusCode::CONFLICT, Some(ErrorCode::ConflictRetry)));
        assert_eq!(attempts.bodies().len(), 1);
    }
}
