//! Requests sent again when the database undid them to break a deadlock.

use std::{
    convert::Infallible,
    task::{Context, Poll},
    time::Duration,
};

use axum::{
    body::{Body, Bytes},
    extract::Request,
    response::{IntoResponse, Response},
};
use futures_util::{StreamExt, future::BoxFuture, stream};
use http_body_util::BodyExt;
use tokio::time::{self, Sleep};
use tower::{
    Layer, Service, ServiceBuilder, ServiceExt,
    retry::Policy,
    util::rng::{HasherRng, Rng},
};

use crate::response::{ErrorCode, ErrorResponse};

/// How many times a request is sent before its client receives the answer asking to retry it.
const ATTEMPTS: usize = 3;

/// The largest body a request is sent again with: 2 MiB, what the routes that read their whole body accept.
const REPLAYABLE_BODY_SIZE: usize = 2 * 1024 * 1024;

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

/// A request body, read whole when it is small enough to be sent again.
enum ReadBody {
    /// The whole body, of at most 2 MiB.
    Replayable(Bytes),
    /// A larger body, as it is sent.
    Streamed(Body),
}

impl ReadBody {
    /// Reads `body` until its end or until it exceeds 2 MiB. Fails when the body cannot be read.
    async fn read(mut body: Body) -> Result<Self, axum::Error> {
        let mut read = Vec::new();

        while let Some(frame) = body.frame().await.transpose()? {
            let Ok(data) = frame.into_data() else {
                continue;
            };

            read.extend_from_slice(&data);

            if read.len() > REPLAYABLE_BODY_SIZE {
                let read = stream::once(async { Ok(Bytes::from(read)) });

                return Ok(Self::Streamed(Body::from_stream(read.chain(body.into_data_stream()))));
            }
        }

        Ok(Self::Replayable(Bytes::from(read)))
    }
}

/// Answers each request, sent up to three times while the database undoes it to break a deadlock; the client
/// receives [`ErrorCode::ConflictRetry`] only when every attempt was undone. A request whose body exceeds 2 MiB is
/// sent once, and one whose body cannot be read answers [`ErrorCode::InvalidInput`].
#[derive(Debug, Clone, Copy, Default)]
pub struct DeadlockRetryLayer;

impl<S> Layer<S> for DeadlockRetryLayer {
    type Service = DeadlockRetryService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        DeadlockRetryService { inner }
    }
}

/// The service [`DeadlockRetryLayer`] wraps around `S`.
#[derive(Debug, Clone)]
pub struct DeadlockRetryService<S> {
    inner: S,
}

impl<S> Service<Request> for DeadlockRetryService<S>
where
    S: Service<Request, Response = Response, Error = Infallible> + Clone + Send + 'static,
    S::Future: Send,
{
    type Response = Response;
    type Error = Infallible;
    type Future = BoxFuture<'static, Result<Response, Infallible>>;

    fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, request: Request) -> Self::Future {
        let inner = self.inner.clone();

        Box::pin(async move {
            let (parts, body) = request.into_parts();

            match ReadBody::read(body).await {
                Ok(ReadBody::Replayable(body)) => {
                    ServiceBuilder::new()
                        .retry(DeadlockRetry::default())
                        .map_request(|request: Request<Bytes>| request.map(Body::from))
                        .service(inner)
                        .oneshot(Request::from_parts(parts, body))
                        .await
                }
                Ok(ReadBody::Streamed(body)) => inner.oneshot(Request::from_parts(parts, body)).await,
                Err(_) => Ok(ErrorResponse::invalid_input()
                    .with_context("the request body could not be read")
                    .into_response()),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use axum::{
        Router,
        extract::{DefaultBodyLimit, State},
        http::StatusCode,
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
                .layer(DeadlockRetryLayer)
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

    /// A body sent in `chunks`, without announcing its size.
    fn chunked<const N: usize>(chunks: [impl Into<Bytes> + Send + 'static; N]) -> Body {
        Body::from_stream(stream::iter(chunks.map(|chunk| Ok::<_, Infallible>(chunk.into()))))
    }

    async fn send(router: Router, body: Body) -> (StatusCode, Option<ErrorCode>) {
        let response = router.oneshot(Request::post("/").body(body).unwrap()).await.unwrap();

        (response.status(), response.extensions().get().copied())
    }

    #[tokio::test]
    async fn a_request_undone_once_succeeds_with_the_same_body() {
        let attempts = Attempts::default();
        let router = attempts.router(vec![ErrorResponse::conflict_retry()]);

        let (status, _) = send(router, chunked(["so", "cle"])).await;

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
    async fn a_request_with_a_larger_body_is_sent_once_whole() {
        let attempts = Attempts::default();
        let router = attempts.router(vec![ErrorResponse::conflict_retry()]);
        let chunk = vec![0; REPLAYABLE_BODY_SIZE / 2 + 1];

        let (status, code) = send(router, chunked([chunk.clone(), chunk.clone(), chunk])).await;

        assert_eq!((status, code), (StatusCode::CONFLICT, Some(ErrorCode::ConflictRetry)));
        assert_eq!(
            attempts.bodies().iter().map(Bytes::len).collect::<Vec<_>>(),
            [3 * (REPLAYABLE_BODY_SIZE / 2 + 1)]
        );
    }
}
