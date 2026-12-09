//! Generic handlers for plain-record CRUD routes.
//!
//! Routes with filters, joined reads or calculated responses keep their own handlers and use
//! [`Repository`] directly.

use acebau_database::{Database, Record, Repository};
use axum::{extract::State, http::StatusCode};
use serde::{Serialize, de::DeserializeOwned};

use crate::{json::Json, path::Path, response::ErrorResponse};

/// Lists every record, in the repository's natural order.
pub async fn list<T>(State(database): State<Database>) -> Result<Json<Vec<T>>, ErrorResponse>
where
    T: Record + Send + Serialize,
    Database: Repository<T>,
{
    Ok(Json(Repository::<T>::fetch_all(&database).await?))
}

/// Creates a record.
pub async fn create<T>(
    State(database): State<Database>,
    Json(new): Json<T::New>,
) -> Result<(StatusCode, Json<T>), ErrorResponse>
where
    T: Record + Send + Serialize,
    T::New: DeserializeOwned + Send,
    Database: Repository<T>,
{
    Ok((
        StatusCode::CREATED,
        Json(Repository::<T>::insert(&database, &new).await?),
    ))
}

/// Reads a record.
pub async fn get<T>(State(database): State<Database>, Path(id): Path<T::Id>) -> Result<Json<T>, ErrorResponse>
where
    T: Record + Send + Serialize,
    T::Id: DeserializeOwned + Send,
    Database: Repository<T>,
{
    Ok(Json(Repository::<T>::fetch_by_id(&database, id).await?))
}

/// Changes the fields the body holds and keeps the others.
pub async fn update<T>(
    State(database): State<Database>,
    Path(id): Path<T::Id>,
    Json(changeset): Json<T::Changeset>,
) -> Result<Json<T>, ErrorResponse>
where
    T: Record + Send + Serialize,
    T::Id: DeserializeOwned + Send,
    T::Changeset: DeserializeOwned + Send,
    Database: Repository<T>,
{
    Ok(Json(Repository::<T>::update(&database, id, &changeset).await?))
}

/// Deletes a record for good.
pub async fn delete<T>(State(database): State<Database>, Path(id): Path<T::Id>) -> Result<StatusCode, ErrorResponse>
where
    T: Record,
    T::Id: DeserializeOwned + Send,
    Database: Repository<T>,
{
    Repository::<T>::delete(&database, id).await?;

    Ok(StatusCode::NO_CONTENT)
}
