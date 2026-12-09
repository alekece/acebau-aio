//! Generic handlers for plain-record CRUD routes.
//!
//! Routes with filters, joined reads or calculated responses keep their own handlers and use
//! [`Repository`] directly.

use acebau_database::{
    Database, Repository,
    models::{Entity, Record},
};
use axum::{extract::State, http::StatusCode};
use serde::{Serialize, de::DeserializeOwned};

use crate::{json::Json, path::Path, response::ErrorResponse};

/// Lists every record, in the repository's natural order.
pub async fn list<E>(State(database): State<Database>) -> Result<Json<Vec<Record<E>>>, ErrorResponse>
where
    E: Entity + Send + Serialize,
    E::Id: Send,
    Database: Repository<E>,
{
    Ok(Json(Repository::<E>::fetch_all(&database).await?))
}

/// Creates a record.
pub async fn create<E>(
    State(database): State<Database>,
    Json(entity): Json<E>,
) -> Result<(StatusCode, Json<Record<E>>), ErrorResponse>
where
    E: Entity + DeserializeOwned + Send + Serialize,
    E::Id: Send,
    Database: Repository<E>,
{
    let entity = entity.validate().map_err(|_| ErrorResponse::invalid_input())?;
    let record = Repository::<E>::insert(&database, &entity).await?;

    Ok((StatusCode::CREATED, Json(record)))
}

/// Reads a record.
pub async fn get<E>(State(database): State<Database>, Path(id): Path<E::Id>) -> Result<Json<Record<E>>, ErrorResponse>
where
    E: Entity + Send + Serialize,
    E::Id: DeserializeOwned + Send,
    Database: Repository<E>,
{
    Ok(Json(Repository::<E>::fetch_by_id(&database, id).await?))
}

/// Changes the fields the body holds and keeps the others.
pub async fn update<E>(
    State(database): State<Database>,
    Path(id): Path<E::Id>,
    Json(patch): Json<E::Patch>,
) -> Result<Json<Record<E>>, ErrorResponse>
where
    E: Entity + Send + Serialize,
    E::Id: DeserializeOwned + Send,
    E::Patch: DeserializeOwned + Send,
    Database: Repository<E>,
{
    Ok(Json(Repository::<E>::update(&database, id, patch).await?))
}

/// Deletes a record for good.
pub async fn delete<E>(State(database): State<Database>, Path(id): Path<E::Id>) -> Result<StatusCode, ErrorResponse>
where
    E: Entity,
    E::Id: DeserializeOwned + Send,
    Database: Repository<E>,
{
    Repository::<E>::delete(&database, id).await?;

    Ok(StatusCode::NO_CONTENT)
}
