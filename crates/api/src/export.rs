//! Capacity shared by exports.

use std::{num::NonZeroU16, sync::Arc};

use axum::{
    extract::{FromRef, FromRequestParts},
    http::request::Parts,
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::response::ErrorResponse;

/// The capacity shared by all exports from one API.
#[derive(Clone)]
pub struct ExportSlots(Arc<Semaphore>);

/// A reservation for one export. Requests fail when all places are taken.
pub struct ExportSlot {
    _permit: OwnedSemaphorePermit,
}

impl ExportSlots {
    pub fn new(limit: NonZeroU16) -> Self {
        Self(Arc::new(Semaphore::new(limit.get().into())))
    }
}

impl<S: Sync> FromRequestParts<S> for ExportSlot
where
    ExportSlots: FromRef<S>,
{
    type Rejection = ErrorResponse;

    async fn from_request_parts(_: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let ExportSlots(slots) = ExportSlots::from_ref(state);
        let permit = slots.try_acquire_owned().map_err(|_| ErrorResponse::unavailable())?;

        Ok(Self { _permit: permit })
    }
}

#[cfg(test)]
mod tests {
    use axum::http::Request;

    use super::*;

    #[tokio::test]
    async fn each_finished_export_releases_one_place() {
        let slots = ExportSlots::new(NonZeroU16::new(2).unwrap());
        let (mut parts, _) = Request::new(()).into_parts();
        let first = ExportSlot::from_request_parts(&mut parts, &slots).await.unwrap();
        let _second = ExportSlot::from_request_parts(&mut parts, &slots).await.unwrap();

        assert!(ExportSlot::from_request_parts(&mut parts, &slots).await.is_err());

        drop(first);

        let _next = ExportSlot::from_request_parts(&mut parts, &slots).await.unwrap();

        assert!(ExportSlot::from_request_parts(&mut parts, &slots).await.is_err());
    }
}
