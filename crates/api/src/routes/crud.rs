//! Generic handlers for plain-record CRUD routes.
//!
//! Routes with filters, joined reads or calculated responses keep their own handlers and use
//! [`Repository`] directly.

use acebau_database::{Database, Entity, Page, ReadOnlyRepository, Record, Repository, Validated};
use axum::{extract::State, http::StatusCode};
use serde::{Serialize, de::DeserializeOwned};

use crate::{
    json::Json,
    path::Path,
    query::{PageQuery, Query},
    response::ErrorResponse,
};

/// Lists every record, or a page of them with how many there are, in the repository's natural order.
pub async fn list<E>(
    State(mut database): State<Database>,
    Query(query): Query<PageQuery>,
) -> Result<Json<Page<E>>, ErrorResponse>
where
    E: Entity + Send + Serialize,
    E::Id: Serialize + Send,
    Database: Repository<E>,
{
    let page = match query {
        PageQuery::All => {
            let records = ReadOnlyRepository::<E>::fetch_all(&mut database).await?;

            Page {
                total: records.len(),
                records,
            }
        }
        PageQuery::Page { limit, offset } => ReadOnlyRepository::<E>::fetch_scan(&mut database, offset, limit).await?,
    };

    Ok(Json(page))
}

/// Creates a record.
pub async fn create<E>(
    State(mut database): State<Database>,
    Json(entity): Json<Validated<E>>,
) -> Result<(StatusCode, Json<Record<E>>), ErrorResponse>
where
    E: Entity + Send + Serialize,
    E::Id: Send,
    Database: Repository<E>,
{
    let record = Repository::<E>::insert(&mut database, &entity).await?;

    Ok((StatusCode::CREATED, Json(record)))
}

/// Reads a record.
pub async fn get<E>(
    State(mut database): State<Database>,
    Path(id): Path<E::Id>,
) -> Result<Json<Record<E>>, ErrorResponse>
where
    E: Entity + Send + Serialize,
    E::Id: DeserializeOwned + Send,
    Database: Repository<E>,
{
    Ok(Json(ReadOnlyRepository::<E>::fetch_by_id(&mut database, id).await?))
}

/// Changes the fields the body holds and keeps the others.
pub async fn update<E>(
    State(mut database): State<Database>,
    Path(id): Path<E::Id>,
    Json(patch): Json<E::Patch>,
) -> Result<Json<Record<E>>, ErrorResponse>
where
    E: Entity + Send + Serialize,
    E::Id: DeserializeOwned + Send,
    E::Patch: DeserializeOwned + Send,
    Database: Repository<E>,
{
    Ok(Json(Repository::<E>::update(&mut database, id, patch).await?))
}

/// Deletes a record for good.
pub async fn delete<E>(State(mut database): State<Database>, Path(id): Path<E::Id>) -> Result<StatusCode, ErrorResponse>
where
    E: Entity,
    E::Id: DeserializeOwned + Send,
    Database: Repository<E>,
{
    Repository::<E>::delete(&mut database, id).await?;

    Ok(StatusCode::NO_CONTENT)
}
