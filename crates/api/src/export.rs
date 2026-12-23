//! Language and capacity for exports.

use std::{num::NonZeroU16, sync::Arc};

use axum::{
    extract::{FromRef, FromRequestParts},
    http::request::Parts,
};
use serde::Deserialize;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use utoipa::{IntoParams, ToSchema};

use crate::response::ErrorResponse;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, ToSchema)]
pub enum ExportLanguage {
    #[default]
    #[serde(rename = "en")]
    English,
    #[serde(rename = "fr")]
    French,
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ExportOptions {
    /// Language of the file name and labels. Defaults to English. Recorded values keep their original wording.
    #[serde(default)]
    #[param(inline, required = false)]
    pub language: ExportLanguage,
}

#[derive(Clone)]
pub struct ExportSlots {
    books: Arc<Semaphore>,
    evidence: Arc<Semaphore>,
}

/// A book export waits until there is room to prepare it.
pub struct BookSlot {
    _permit: OwnedSemaphorePermit,
}

/// A request for supporting documents fails if all downloads are busy.
pub struct EvidenceSlot {
    _permit: OwnedSemaphorePermit,
}

impl ExportLanguage {
    pub fn text(self, english: &'static str, french: &'static str) -> &'static str {
        match self {
            Self::English => english,
            Self::French => french,
        }
    }
}

impl ExportSlots {
    pub fn new(books: NonZeroU16, evidence: NonZeroU16) -> Self {
        Self {
            books: Arc::new(Semaphore::new(books.get().into())),
            evidence: Arc::new(Semaphore::new(evidence.get().into())),
        }
    }
}

impl<S: Sync> FromRequestParts<S> for BookSlot
where
    ExportSlots: FromRef<S>,
{
    type Rejection = ErrorResponse;

    async fn from_request_parts(_: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let permit = ExportSlots::from_ref(state)
            .books
            .acquire_owned()
            .await
            .map_err(|_| ErrorResponse::unavailable())?;

        Ok(Self { _permit: permit })
    }
}

impl<S: Sync> FromRequestParts<S> for EvidenceSlot
where
    ExportSlots: FromRef<S>,
{
    type Rejection = ErrorResponse;

    async fn from_request_parts(_: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let permit = ExportSlots::from_ref(state)
            .evidence
            .try_acquire_owned()
            .map_err(|_| ErrorResponse::unavailable())?;

        Ok(Self { _permit: permit })
    }
}

#[cfg(test)]
mod tests {
    use axum::{
        http::{Request, StatusCode},
        response::IntoResponse,
    };
    use futures_util::FutureExt;

    use super::*;

    #[tokio::test]
    async fn limits_are_independent_by_api_and_export_kind() {
        let slots = ExportSlots::new(NonZeroU16::MIN, NonZeroU16::new(2).unwrap());
        let other = ExportSlots::new(NonZeroU16::MIN, NonZeroU16::MIN);
        let (mut parts, _) = Request::new(()).into_parts();
        let book = BookSlot::from_request_parts(&mut parts, &slots).await.unwrap();
        let first = EvidenceSlot::from_request_parts(&mut parts, &slots).await.unwrap();
        let _second = EvidenceSlot::from_request_parts(&mut parts, &slots).await.unwrap();

        assert!(
            BookSlot::from_request_parts(&mut parts, &slots.clone())
                .now_or_never()
                .is_none()
        );

        let Err(error) = EvidenceSlot::from_request_parts(&mut parts, &slots.clone()).await else {
            panic!("a third archive must be rejected");
        };

        assert_eq!(error.into_response().status(), StatusCode::SERVICE_UNAVAILABLE);
        assert!(BookSlot::from_request_parts(&mut parts, &other).await.is_ok());
        assert!(EvidenceSlot::from_request_parts(&mut parts, &other).await.is_ok());

        drop(book);
        drop(first);

        assert!(BookSlot::from_request_parts(&mut parts, &slots).await.is_ok());
        assert!(EvidenceSlot::from_request_parts(&mut parts, &slots).await.is_ok());
    }
}
