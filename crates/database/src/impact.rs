//! What deleting a stored value touches.

use std::{collections::HashMap, future::Future};

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{Encode, Postgres, Type};

use crate::{Connection, Entity, Error, Executor, IsolationLevel, ReadOnlyRepository, Transaction};

/// The kind of an item a deletion touches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "snake_case"))]
pub enum ItemKind {
    Machine,
    Product,
    ProductVariant,
    ProductVersion,
}

/// The field through which an item refers to the item to delete.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "snake_case"))]
pub enum ReferenceField {
    EnvironmentId,
}

/// An item a deletion touches, deleted with the item to delete.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Impact {
    pub kind: ItemKind,
    /// Its identifier among the items of its kind.
    pub id: i64,
    /// What names it to a person, such as its name.
    pub label: String,
    /// The field through which it refers to the item to delete, when it refers to it rather than belonging to it: it
    /// is kept when this field takes another value before the deletion.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub field: Option<ReferenceField>,
    /// The items deleted with it, by kind then label.
    pub takes: Vec<TakenItem>,
}

/// An item deleted with an item a deletion touches.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct TakenItem {
    pub kind: ItemKind,
    /// Its identifier among the items of its kind.
    pub id: i64,
    /// What names it to a person, such as its name.
    pub label: String,
}

/// A row of an impact query: an item the deletion touches, or one deleted with the item `taker_kind` and `taker_id`
/// name.
#[derive(sqlx::FromRow)]
struct ImpactRow {
    taker_kind: Option<ItemKind>,
    taker_id: Option<i64>,
    kind: ItemKind,
    id: i64,
    label: String,
    field: Option<ReferenceField>,
}

/// What deleting the values of type `E` touches.
pub trait DeletionImpact<E: Entity> {
    /// The items deleting the value `id` deletes with it, each with what it takes along, by kind then label. Fails
    /// with [`Error::NotFound`] when it does not exist, and with [`Error::IsolationLevel`] inside a transaction
    /// weaker than repeatable read.
    fn fetch_impact(&mut self, id: E::Id) -> impl Future<Output = Result<Vec<Impact>, Error>> + Send;
}

impl Impact {
    /// The impacts the rows of `query` give, once `id` is checked to exist in the same snapshot. `query` binds `id`
    /// as `$1` and answers [`ImpactRow`]s by kind then label.
    pub(crate) async fn fetch<E, C>(connection: &mut C, id: E::Id, query: &'static str) -> Result<Vec<Self>, Error>
    where
        E: Entity,
        E::Id: Copy + Send + for<'q> Encode<'q, Postgres> + Type<Postgres>,
        C: Connection,
        for<'t> Transaction<'t>: ReadOnlyRepository<E>,
    {
        let mut transaction = connection.begin_with(IsolationLevel::RepeatableRead).await?;

        transaction.repository::<E>().ensure_exists(id).await?;

        let rows: Vec<ImpactRow> = sqlx::query_as(query).bind(id).fetch_all(transaction.executor()).await?;

        transaction.commit().await?;

        Ok(Self::from_rows(rows))
    }

    /// The impacts `rows` list, each with the items it takes along, in the order of the rows.
    fn from_rows(rows: Vec<ImpactRow>) -> Vec<Self> {
        let (touched, taken): (Vec<_>, Vec<_>) = rows.into_iter().partition(|row| row.taker_id.is_none());

        let mut impacts: Vec<Self> = touched
            .into_iter()
            .map(|row| Self {
                kind: row.kind,
                id: row.id,
                label: row.label,
                field: row.field,
                takes: Vec::new(),
            })
            .collect();

        let positions: HashMap<_, _> = impacts
            .iter()
            .enumerate()
            .map(|(position, impact)| ((impact.kind, impact.id), position))
            .collect();

        for row in taken {
            let taker = row.taker_kind.zip(row.taker_id);

            if let Some(&position) = taker.and_then(|taker| positions.get(&taker)) {
                impacts[position].takes.push(TakenItem {
                    kind: row.kind,
                    id: row.id,
                    label: row.label,
                });
            }
        }

        impacts
    }
}
