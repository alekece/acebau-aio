//! Generic handlers for CRUD routes.

use acebau_database::{
    Connection, Database, DeletionImpact, Entity, Expandable, Expanded, Page, PageQuery, ReadOnlyRepository, Record,
    Repository, Transaction, View,
};
use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::{json::Json, path::Path, query::Query, response::ErrorResponse};

/// What takes the place of a record being deleted.
#[derive(Debug, Deserialize)]
pub struct Replacement<I> {
    /// Another record of the same kind, which every item referring to the deleted one takes instead.
    pub replacement_id: Option<I>,
}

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

/// Lists every expanded record, or a page of them with how many there are, in the repository's natural order.
pub async fn list_expanded<E, R>(
    State(mut database): State<Database>,
    Query(query): Query<PageQuery>,
) -> Result<Json<Page<R>>, ErrorResponse>
where
    E: Expandable + Send,
    E::Id: Send,
    E::Metadata: Send,
    R: From<Record<Expanded<E>>> + Serialize,
    Database: Repository<E> + ReadOnlyRepository<Expanded<E>>,
    for<'t> Transaction<'t>: ReadOnlyRepository<Expanded<E>>,
{
    let page = database.repository::<E>().expand().fetch_page(query).await?;

    Ok(Json(page.map(R::from)))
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

/// Creates a record and reads it expanded.
pub async fn create_expanded<E, R>(
    State(mut database): State<Database>,
    Json(new): Json<E::New>,
) -> Result<(StatusCode, Json<R>), ErrorResponse>
where
    E: Expandable + Send,
    E::Id: Send,
    E::New: DeserializeOwned + Send + Sync,
    R: From<Record<Expanded<E>>> + Serialize,
    Database: Repository<E> + ReadOnlyRepository<Expanded<E>>,
    for<'t> Transaction<'t>: Repository<E> + ReadOnlyRepository<Expanded<E>>,
{
    let record = database.repository::<E>().expand().insert(&new).await?;

    Ok((StatusCode::CREATED, Json(record.into())))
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

/// Reads an expanded record.
pub async fn get_expanded<E, R>(
    State(mut database): State<Database>,
    Path(id): Path<E::Id>,
) -> Result<Json<R>, ErrorResponse>
where
    E: Expandable + Send,
    E::Id: DeserializeOwned + Send,
    R: From<Record<Expanded<E>>> + Serialize,
    Database: Repository<E> + ReadOnlyRepository<Expanded<E>>,
{
    let record = database.repository::<E>().expand().fetch_by_id(id).await?;

    Ok(Json(record.into()))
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
    for<'t> Transaction<'t>: Repository<E>,
    Database: Repository<E>,
{
    Ok(Json(database.repository::<E>().patch(id, patch).await?))
}

/// Changes the fields the body holds, keeps the others, and reads the record expanded.
pub async fn update_expanded<E, R>(
    State(mut database): State<Database>,
    Path(id): Path<E::Id>,
    Json(patch): Json<E::Patch>,
) -> Result<Json<R>, ErrorResponse>
where
    E: Expandable + Send,
    E::Id: DeserializeOwned + Send,
    E::Patch: DeserializeOwned + Send,
    R: From<Record<Expanded<E>>> + Serialize,
    Database: Repository<E> + ReadOnlyRepository<Expanded<E>>,
    for<'t> Transaction<'t>: Repository<E> + ReadOnlyRepository<Expanded<E>>,
{
    let record = database.repository::<E>().expand().patch(id, patch).await?;

    Ok(Json(record.into()))
}

/// Lists what deleting a record touches.
pub async fn deletion_impact<E>(
    State(mut database): State<Database>,
    Path(id): Path<E::Id>,
) -> Result<Json<Vec<DeletionImpact>>, ErrorResponse>
where
    E: Entity,
    E::Id: DeserializeOwned + Send,
    Database: Repository<E>,
{
    Ok(Json(database.repository::<E>().deletion_impact(id).await?))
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

/// Deletes a record for good, after giving the items referring to it the replacement, when the query names one.
pub async fn delete_or_replace<E>(
    State(mut database): State<Database>,
    Path(id): Path<E::Id>,
    Query(query): Query<Replacement<E::Id>>,
) -> Result<StatusCode, ErrorResponse>
where
    E: Entity,
    E::Id: DeserializeOwned + Copy + PartialEq + Send,
    Database: Repository<E>,
    for<'t> Transaction<'t>: Repository<E>,
{
    match query.replacement_id {
        Some(replacement_id) => database.repository::<E>().replace(id, replacement_id).await?,
        None => database.repository::<E>().delete(id).await?,
    }

    Ok(StatusCode::NO_CONTENT)
}
