//! Requests sent again while their answer says that sending them again may succeed.

use std::{
    task::{Context, Poll},
    time::Duration,
};

use axum::{
    body::{Body, Bytes, HttpBody},
    extract::Request,
    response::{IntoResponse, Response},
};
use backon::{BackoffBuilder, ConstantBuilder, ExponentialBuilder};
use futures_util::{StreamExt, future::BoxFuture, stream};
use http_body_util::BodyExt;
use tower::{Layer, Service, ServiceExt};

use crate::response::{ErrorCode, ErrorResponse};

/// The largest body [`RetryLayer`] keeps to send again unless told otherwise: 2 MiB, Axum's default body limit.
const DEFAULT_MAX_BODY_SIZE: usize = 2 * 1024 * 1024;

/// How long to wait before each new attempt, plus a random part of up to as long again.
#[derive(Debug, Clone, Copy)]
pub struct Backoff(Delays);

#[derive(Debug, Clone, Copy)]
enum Delays {
    Constant(ConstantBuilder),
    Exponential(ExponentialBuilder),
}

impl Backoff {
    /// Waits `delay` before each new attempt.
    pub fn constant(delay: Duration) -> Self {
        Self(Delays::Constant(ConstantBuilder::new().with_delay(delay).with_jitter()))
    }

    /// Waits `first` before the second attempt, then twice as long before each further one.
    pub fn exponential(first: Duration) -> Self {
        Self(Delays::Exponential(
            ExponentialBuilder::new()
                .with_min_delay(first)
                .without_max_delay()
                .with_jitter(),
        ))
    }

    /// The waits before `retries` new attempts.
    fn delays(self, retries: usize) -> Box<dyn Iterator<Item = Duration> + Send> {
        match self.0 {
            Delays::Constant(builder) => Box::new(builder.with_max_times(retries).build()),
            Delays::Exponential(builder) => Box::new(builder.with_max_times(retries).build()),
        }
    }
}

/// A request body, read whole when it is small enough to be sent again.
enum ReadBody {
    /// The whole body.
    Whole(Bytes),
    /// A larger body, as it is sent.
    Streamed(Body),
}

impl ReadBody {
    /// Reads `body` until its end, or leaves it streamed once it exceeds `max_size` bytes. Fails when the body
    /// cannot be read.
    async fn read(mut body: Body, max_size: usize) -> Result<Self, axum::Error> {
        if body.size_hint().lower() > max_size as u64 {
            return Ok(Self::Streamed(body));
        }

        let mut read = Vec::new();

        while let Some(frame) = body.frame().await.transpose()? {
            let Ok(data) = frame.into_data() else {
                continue;
            };

            read.extend_from_slice(&data);

            if read.len() > max_size {
                let read = stream::once(async { Ok(Bytes::from(read)) });

                return Ok(Self::Streamed(Body::from_stream(read.chain(body.into_data_stream()))));
            }
        }

        Ok(Self::Whole(Bytes::from(read)))
    }
}

/// Sends a request again, after a wait its [`Backoff`] gives, while its response carries an [`ErrorCode`] that
/// [`ErrorCode::is_retryable`], up to a number of attempts; the client receives the last response.
///
/// The body is kept to be sent again up to a maximum size, 2 MiB unless [`RetryLayer::max_body_size`] says
/// otherwise. A request whose body is larger, as its `Content-Length` announces or as reading it reveals, is sent
/// once with its whole body. A request whose body cannot be read answers [`ErrorCode::InvalidInput`].
#[derive(Debug, Clone, Copy)]
pub struct RetryLayer {
    attempts: usize,
    backoff: Backoff,
    max_body_size: usize,
}

impl RetryLayer {
    /// Sends each request up to `attempts` times, waiting as `backoff` says before each new attempt.
    pub fn new(attempts: usize, backoff: Backoff) -> Self {
        Self {
            attempts,
            backoff,
            max_body_size: DEFAULT_MAX_BODY_SIZE,
        }
    }

    /// Keeps bodies of up to `bytes` to be sent again.
    pub fn max_body_size(self, bytes: usize) -> Self {
        Self {
            max_body_size: bytes,
            ..self
        }
    }
}

impl<S> Layer<S> for RetryLayer {
    type Service = Retry<S>;

    fn layer(&self, inner: S) -> Self::Service {
        Retry { inner, layer: *self }
    }
}

/// The service [`RetryLayer`] wraps around `S`.
#[derive(Debug, Clone)]
pub struct Retry<S> {
    inner: S,
    layer: RetryLayer,
}

impl<S> Service<Request> for Retry<S>
where
    S: Service<Request, Response = Response> + Clone + Send + 'static,
    S::Error: Send,
    S::Future: Send,
{
    type Response = Response;
    type Error = S::Error;
    type Future = BoxFuture<'static, Result<Response, S::Error>>;

    fn poll_ready(&mut self, _cx: &mut Context<'_>) -> Poll<Result<(), S::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, request: Request) -> Self::Future {
        let inner = self.inner.clone();
        let layer = self.layer;

        Box::pin(async move {
            let (parts, body) = request.into_parts();

            let body = match ReadBody::read(body, layer.max_body_size).await {
                Ok(ReadBody::Whole(body)) => body,
                Ok(ReadBody::Streamed(body)) => return inner.oneshot(Request::from_parts(parts, body)).await,
                Err(_) => {
                    return Ok(ErrorResponse::invalid_input()
                        .with_context("the request body could not be read")
                        .into_response());
                }
            };

            let mut delays = layer.backoff.delays(layer.attempts.saturating_sub(1));

            loop {
                let request = Request::from_parts(parts.clone(), Body::from(body.clone()));
                let response = inner.clone().oneshot(request).await?;

                let retryable = response
                    .extensions()
                    .get::<ErrorCode>()
                    .is_some_and(|code| code.is_retryable());

                let Some(delay) = delays.next().filter(|_| retryable) else {
                    return Ok(response);
                };

                tokio::time::sleep(delay).await;
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use std::{
        convert::Infallible,
        sync::{Arc, Mutex},
    };

    use axum::{
        Router,
        extract::{DefaultBodyLimit, State},
        http::StatusCode,
        routing::post,
    };

    use super::*;

    const ATTEMPTS: usize = 3;

    /// What a test route answers to each attempt, and the bodies it received.
    #[derive(Clone, Default)]
    struct Attempts {
        answers: Arc<Mutex<Vec<ErrorResponse>>>,
        bodies: Arc<Mutex<Vec<Bytes>>>,
    }

    impl Attempts {
        /// A route answering `answers` in turn, then success, behind `layer`.
        fn router(&self, answers: Vec<ErrorResponse>, layer: RetryLayer) -> Router {
            *self.answers.lock().unwrap() = answers;

            Router::new()
                .route("/", post(answer))
                .layer(DefaultBodyLimit::disable())
                .layer(layer)
                .with_state(self.clone())
        }

        fn bodies(&self) -> Vec<Bytes> {
            self.bodies.lock().unwrap().clone()
        }
    }

    fn retry() -> RetryLayer {
        RetryLayer::new(ATTEMPTS, Backoff::constant(Duration::from_millis(1)))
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
    fn chunked<const N: usize>(chunks: [&'static str; N]) -> Body {
        Body::from_stream(stream::iter(chunks.map(Ok::<_, Infallible>)))
    }

    async fn send(router: Router, body: Body) -> (StatusCode, Option<ErrorCode>) {
        let response = router.oneshot(Request::post("/").body(body).unwrap()).await.unwrap();

        (response.status(), response.extensions().get().copied())
    }

    #[tokio::test]
    async fn a_request_answered_retryable_once_succeeds_with_the_same_body() {
        let attempts = Attempts::default();
        let router = attempts.router(vec![ErrorResponse::conflict_retry()], retry());

        let (status, _) = send(router, chunked(["so", "cle"])).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(attempts.bodies(), ["socle", "socle"]);
    }

    #[tokio::test]
    async fn a_request_answered_retryable_at_every_attempt_answers_so_after_the_last() {
        let attempts = Attempts::default();
        let answers = (0..=ATTEMPTS).map(|_| ErrorResponse::conflict_retry()).collect();

        let (status, code) = send(attempts.router(answers, retry()), Body::empty()).await;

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

            let (status, _) = send(attempts.router(answers, retry()), Body::empty()).await;

            assert_eq!(status, expected);
            assert_eq!(attempts.bodies().len(), 1);
        }
    }

    #[tokio::test]
    async fn a_request_with_a_body_over_the_limit_is_sent_once_whole() {
        for body in [Body::from("socles"), chunked(["soc", "le", "s"])] {
            let attempts = Attempts::default();
            let router = attempts.router(vec![ErrorResponse::conflict_retry()], retry().max_body_size(4));

            let (status, code) = send(router, body).await;

            assert_eq!((status, code), (StatusCode::CONFLICT, Some(ErrorCode::ConflictRetry)));
            assert_eq!(attempts.bodies(), ["socles"]);
        }
    }

    #[test]
    fn constant_waits_stay_the_same_and_exponential_ones_double() {
        let delay = Duration::from_secs(40);
        let constant: Vec<_> = Backoff::constant(delay).delays(3).collect();
        let exponential: Vec<_> = Backoff::exponential(delay).delays(3).collect();

        assert_eq!(constant.len(), 3);
        assert!(
            constant.iter().all(|wait| (delay..=delay * 2).contains(wait)),
            "{constant:?}"
        );
        assert_eq!(exponential.len(), 3);

        for (wait, base) in exponential.iter().zip([delay, delay * 2, delay * 4]) {
            assert!((base..=base * 2).contains(wait), "{exponential:?}");
        }
    }
}
