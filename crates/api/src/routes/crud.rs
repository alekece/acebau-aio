//! Generic handlers for plain-record CRUD routes.

use acebau_database::{
    Connection, Database, DeletionImpact, Entity, Impact, Page, PageQuery, ReadOnlyRepository, Record, Repository,
    Transaction, View,
};
use axum::{extract::State, http::StatusCode};
use serde::{Serialize, de::DeserializeOwned};

use crate::{json::Json, path::Path, query::Query, response::ErrorResponse};

/// Lists every record, or a page of them with how many there are, in the repository's natural order.
pub async fn list<E>(
    State(mut database): State<Database>,
    Query(query): Query<PageQuery>,
) -> Result<Json<Page<Record<E>>>, ErrorResponse>
where
    E: Entity + Send + Serialize,
    E::Id: Serialize + Send,
    Database: Repository<E>,
    for<'t> Transaction<'t>: ReadOnlyRepository<E>,
{
    Ok(Json(database.repository::<E>().fetch_page(query).await?))
}

/// Lists every value of a view, in its natural order.
pub async fn view<T>(State(mut database): State<Database>) -> Result<Json<Vec<T>>, ErrorResponse>
where
    T: Serialize,
    Database: View<T>,
{
    Ok(Json(database.view::<T>().fetch_all().await?))
}

/// Creates a record.
pub async fn create<E>(
    State(mut database): State<Database>,
    Json(new): Json<E::New>,
) -> Result<(StatusCode, Json<Record<E>>), ErrorResponse>
where
    E: Entity + Send + Serialize,
    E::Id: Send,
    E::New: DeserializeOwned + Send + Sync,
    Database: Repository<E>,
{
    let record = database.repository::<E>().insert(&new).await?;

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
    Ok(Json(database.repository::<E>().fetch_by_id(id).await?))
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
    Ok(Json(database.repository::<E>().update(id, patch).await?))
}

/// Lists what deleting a record touches.
pub async fn impact<E>(
    State(mut database): State<Database>,
    Path(id): Path<E::Id>,
) -> Result<Json<Vec<Impact>>, ErrorResponse>
where
    E: Entity,
    E::Id: DeserializeOwned + Send,
    Database: DeletionImpact<E>,
{
    Ok(Json(database.repository::<E>().fetch_impact(id).await?))
}

/// Deletes a record for good.
pub async fn delete<E>(State(mut database): State<Database>, Path(id): Path<E::Id>) -> Result<StatusCode, ErrorResponse>
where
    E: Entity,
    E::Id: DeserializeOwned + Send,
    Database: Repository<E>,
{
    database.repository::<E>().delete(id).await?;

    Ok(StatusCode::NO_CONTENT)
}
