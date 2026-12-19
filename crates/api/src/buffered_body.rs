//! Request bodies kept in memory so that a request can be sent again.

use std::task::{Context, Poll};

use axum::{
    body::{Body, Bytes, HttpBody},
    extract::Request,
    response::{IntoResponse, Response},
};
use futures_util::{StreamExt, future::BoxFuture, stream};
use http_body_util::BodyExt;
use tower::{Layer, Service, ServiceExt};

use crate::response::ErrorResponse;

/// The largest body [`BufferBodyLayer`] keeps unless told otherwise: 2 MiB, Axum's default body limit.
const DEFAULT_MAX_BODY_SIZE: usize = 2 * 1024 * 1024;

/// The whole body of a request, kept in its extensions by [`BufferBodyLayer`].
#[derive(Debug, Clone)]
pub struct BufferedBody(pub Bytes);

/// Reads each request's body and keeps it in the request's extensions as a [`BufferedBody`], in place of any kept by
/// an outer layer, up to a maximum size, 2 MiB by default. A request whose body is larger, as its `Content-Length` announces or as reading it reveals, is
/// passed on with its whole body, streamed, and no copy. A request whose body cannot be read answers
/// [`ErrorCode::InvalidInput`](crate::response::ErrorCode::InvalidInput).
#[derive(Debug, Clone, Copy)]
pub struct BufferBodyLayer {
    max_body_size: usize,
}

impl BufferBodyLayer {
    /// Keeps bodies of up to `max_body_size` bytes.
    pub fn new(max_body_size: usize) -> Self {
        Self { max_body_size }
    }
}

impl Default for BufferBodyLayer {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_BODY_SIZE)
    }
}

impl<S> Layer<S> for BufferBodyLayer {
    type Service = BufferBody<S>;

    fn layer(&self, inner: S) -> Self::Service {
        BufferBody {
            inner,
            max_body_size: self.max_body_size,
        }
    }
}

/// The service [`BufferBodyLayer`] wraps around `S`.
#[derive(Debug, Clone)]
pub struct BufferBody<S> {
    inner: S,
    max_body_size: usize,
}

impl<S> Service<Request> for BufferBody<S>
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
        let max_body_size = self.max_body_size;

        Box::pin(async move {
            let (mut parts, mut body) = request.into_parts();

            parts.extensions.remove::<BufferedBody>();

            if body.size_hint().lower() > max_body_size as u64 {
                return inner.oneshot(Request::from_parts(parts, body)).await;
            }

            let mut read = Vec::new();

            while let Some(frame) = body.frame().await {
                let Ok(frame) = frame else {
                    return Ok(ErrorResponse::invalid_input()
                        .with_context("the request body could not be read")
                        .into_response());
                };

                let Ok(data) = frame.into_data() else {
                    continue;
                };

                if read.len() + data.len() > max_body_size {
                    let read = stream::iter([Ok(Bytes::from(read)), Ok(data)]);
                    let body = Body::from_stream(read.chain(body.into_data_stream()));

                    return inner.oneshot(Request::from_parts(parts, body)).await;
                }

                read.extend_from_slice(&data);
            }

            let read = Bytes::from(read);

            parts.extensions.insert(BufferedBody(read.clone()));

            inner.oneshot(Request::from_parts(parts, Body::from(read))).await
        })
    }
}
