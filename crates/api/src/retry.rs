//! Requests sent again while their answer says that sending them again may succeed.

use std::time::Duration;

use axum::{body::Body, extract::Request, response::Response};
use tokio::time::Sleep;
use tower::{
    layer::util::Stack,
    retry::{
        Policy, RetryLayer,
        backoff::{Backoff as _, ExponentialBackoff, ExponentialBackoffMaker, MakeBackoff},
    },
    util::rng::HasherRng,
};

use crate::{
    buffered_body::{BufferBodyLayer, BufferedBody},
    response::ErrorCode,
};

/// How long to wait before each new attempt.
#[derive(Debug, Clone, Copy)]
pub struct Backoff {
    min: Duration,
    max: Duration,
}

impl Backoff {
    /// Waits exactly `delay` before each new attempt, with no random part.
    pub fn constant(delay: Duration) -> Self {
        Self { min: delay, max: delay }
    }

    /// Waits `first` before the second attempt, then twice as long before each further one, plus a random part of
    /// up to as long again.
    pub fn exponential(first: Duration) -> Self {
        Self {
            min: first,
            max: Duration::MAX,
        }
    }

    /// The waits before each new attempt, with a random part of their own.
    fn delays(self) -> Option<ExponentialBackoff> {
        let max = self.max.max(Duration::from_nanos(1));

        let mut maker = ExponentialBackoffMaker::new(self.min.min(max), max, 1.0, HasherRng::default()).ok()?;

        Some(maker.make_backoff())
    }
}

/// Sends a request again, after a wait its [`Backoff`] gives, while its response carries an [`ErrorCode`] that
/// [`ErrorCode::is_retryable`], up to a number of attempts; the client receives the last response. Only a request
/// whose body a [`BufferBodyLayer`] kept is sent again.
#[derive(Debug, Clone)]
pub struct RetryPolicy {
    attempts_left: usize,
    backoff: Backoff,
    delays: Option<ExponentialBackoff>,
}

impl RetryPolicy {
    /// Sends each request up to `attempts` times, and at least once, waiting as `backoff` says before each new attempt.
    pub fn new(attempts: usize, backoff: Backoff) -> Self {
        Self {
            attempts_left: attempts.saturating_sub(1),
            backoff,
            delays: None,
        }
    }

    /// The layer that keeps bodies as `buffer` says, then sends requests again as this policy says.
    pub fn layer(self, buffer: BufferBodyLayer) -> Stack<RetryLayer<Self>, BufferBodyLayer> {
        Stack::new(RetryLayer::new(self), buffer)
    }
}

impl<E> Policy<Request, Response, E> for RetryPolicy {
    type Future = Sleep;

    fn retry(&mut self, _request: &mut Request, result: &mut Result<Response, E>) -> Option<Sleep> {
        let retryable = result
            .as_ref()
            .ok()
            .and_then(|response| response.extensions().get::<ErrorCode>())
            .is_some_and(|code| code.is_retryable());

        if !retryable || self.attempts_left == 0 {
            return None;
        }

        self.attempts_left -= 1;

        let delays = match &mut self.delays {
            Some(delays) => delays,
            None => self.delays.insert(self.backoff.delays()?),
        };

        Some(delays.next_backoff())
    }

    fn clone_request(&mut self, request: &Request) -> Option<Request> {
        let BufferedBody(body) = request.extensions().get::<BufferedBody>()?;
        let mut clone = Request::new(Body::from(body.clone()));

        *clone.method_mut() = request.method().clone();
        *clone.uri_mut() = request.uri().clone();
        *clone.version_mut() = request.version();
        *clone.headers_mut() = request.headers().clone();
        *clone.extensions_mut() = request.extensions().clone();

        Some(clone)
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
        body::Bytes,
        extract::{DefaultBodyLimit, State},
        http::StatusCode,
        response::IntoResponse,
        routing::post,
    };
    use futures_util::stream;
    use tokio::time::Instant;
    use tower::ServiceExt;

    use super::*;
    use crate::response::ErrorResponse;

    const ATTEMPTS: usize = 3;

    /// What a test route answers to each attempt, and the bodies it received.
    #[derive(Clone, Default)]
    struct Attempts {
        answers: Arc<Mutex<Vec<ErrorResponse>>>,
        bodies: Arc<Mutex<Vec<Bytes>>>,
    }

    impl Attempts {
        /// A route answering `answers` in turn, then success, behind `layer`.
        fn router(&self, answers: Vec<ErrorResponse>, buffer: BufferBodyLayer) -> Router {
            *self.answers.lock().unwrap() = answers;

            Router::new()
                .route("/", post(answer))
                .layer(DefaultBodyLimit::disable())
                .layer(retry().layer(buffer))
                .with_state(self.clone())
        }

        fn bodies(&self) -> Vec<Bytes> {
            self.bodies.lock().unwrap().clone()
        }
    }

    fn retry() -> RetryPolicy {
        RetryPolicy::new(ATTEMPTS, Backoff::exponential(Duration::from_millis(1)))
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
        let router = attempts.router(vec![ErrorResponse::conflict_retry()], BufferBodyLayer::default());

        let (status, _) = send(router, chunked(["so", "cle"])).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(attempts.bodies(), ["socle", "socle"]);
    }

    #[tokio::test]
    async fn a_request_answered_retryable_at_every_attempt_answers_so_after_the_last() {
        let attempts = Attempts::default();
        let answers = (0..=ATTEMPTS).map(|_| ErrorResponse::conflict_retry()).collect();

        let (status, code) = send(attempts.router(answers, BufferBodyLayer::default()), Body::empty()).await;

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

            let (status, _) = send(attempts.router(answers, BufferBodyLayer::default()), Body::empty()).await;

            assert_eq!(status, expected);
            assert_eq!(attempts.bodies().len(), 1);
        }
    }

    #[tokio::test]
    async fn a_request_with_a_body_over_the_limit_is_sent_once_whole() {
        for body in [Body::from("socles"), chunked(["soc", "le", "s"])] {
            let attempts = Attempts::default();
            let router = attempts.router(vec![ErrorResponse::conflict_retry()], BufferBodyLayer::new(4));

            let (status, code) = send(router, body).await;

            assert_eq!((status, code), (StatusCode::CONFLICT, Some(ErrorCode::ConflictRetry)));
            assert_eq!(attempts.bodies(), ["socles"]);
        }
    }

    #[tokio::test]
    async fn a_request_over_an_inner_limit_is_sent_once_whole() {
        let attempts = Attempts::default();
        let answers = vec![ErrorResponse::conflict_retry()];

        let router = attempts
            .router(answers, BufferBodyLayer::new(4))
            .layer(BufferBodyLayer::default());

        let (status, _) = send(router, Body::from("socles")).await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(attempts.bodies(), ["socles"]);
    }

    #[tokio::test]
    async fn constant_waits_stay_the_same_and_exponential_ones_double() {
        let waits = |backoff: Backoff| {
            let mut policy = RetryPolicy::new(4, backoff);
            let mut request = Request::new(Body::empty());

            (0..3)
                .map(|_| {
                    let mut result = Ok::<_, Infallible>(ErrorResponse::conflict_retry().into_response());
                    let before = Instant::now();

                    policy.retry(&mut request, &mut result).unwrap().deadline() - before
                })
                .collect::<Vec<_>>()
        };

        let delay = Duration::from_secs(40);
        let tolerance = Duration::from_secs(1);

        for (wait, base) in waits(Backoff::constant(delay)).into_iter().zip([delay; 3]) {
            assert!((base..base + tolerance).contains(&wait), "{wait:?}");
        }

        for (wait, base) in waits(Backoff::exponential(delay))
            .into_iter()
            .zip([delay, delay * 2, delay * 4])
        {
            assert!((base..base * 2 + tolerance).contains(&wait), "{wait:?}");
        }
    }
}
