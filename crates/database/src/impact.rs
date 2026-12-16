//! What deleting a stored value touches.

use std::collections::HashMap;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{Encode, Postgres, Type};

use crate::{Connection, Entity, Error, Executor, IsolationLevel, ReadOnlyRepository, Transaction};

/// The kind of an item a deletion touches, or of an item one belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "snake_case"))]
pub enum ItemKind {
    Filament,
    Machine,
    Material,
    Offer,
    PrintProfile,
    PrintedPiece,
    PrintedPieceVersion,
    Product,
    ProductVariant,
    ProductVersion,
    RecipeLine,
}

/// The field through which an item refers to the item to delete.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "snake_case"))]
pub enum ReferenceField {
    EnvironmentId,
    FilamentId,
    MachineModelId,
    MaterialId,
    SupplierId,
}

/// An item another item belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Parent {
    pub kind: ItemKind,
    /// Its identifier among the items of its kind.
    pub id: i64,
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
    /// The items it belongs to, outermost first; none for an item that stands on its own.
    pub parents: Vec<Parent>,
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
    /// The items it belongs to, outermost first; none for an item that stands on its own.
    pub parents: Vec<Parent>,
}

/// A row of an impact query: an item the deletion touches, or one deleted with the item `taker_kind` and `taker_id`
/// name, with its parents as two lists of the same length.
#[derive(sqlx::FromRow)]
struct ImpactRow {
    #[sqlx(default)]
    taker_kind: Option<ItemKind>,
    #[sqlx(default)]
    taker_id: Option<i64>,
    kind: ItemKind,
    id: i64,
    label: String,
    parent_kinds: Vec<ItemKind>,
    parent_ids: Vec<i64>,
    field: Option<ReferenceField>,
}

impl Impact {
    /// The impacts the query `sql` lists for the record `id` of `E`, which it binds as `$1`, read with the record's
    /// existence in one repeatable-read snapshot. The query answers the columns of [`ImpactRow`], the taker's only
    /// when it lists taken items, in the order of the impacts. Fails as [`crate::Repository::deletion_impact`] does.
    pub(crate) async fn read<E, C>(connection: &mut C, id: E::Id, sql: &'static str) -> Result<Vec<Self>, Error>
    where
        E: Entity,
        E::Id: for<'q> Encode<'q, Postgres> + Type<Postgres> + Copy + Send,
        C: Connection,
        for<'a> Transaction<'a>: ReadOnlyRepository<E>,
    {
        let mut transaction = connection.begin_with(IsolationLevel::RepeatableRead).await?;

        transaction.repository::<E>().ensure_exists(id).await?;

        let rows = sqlx::query_as(sql).bind(id).fetch_all(transaction.executor()).await?;

        transaction.commit().await?;

        Ok(Self::from_rows(rows))
    }

    /// The impacts `rows` list, each with the items it takes along, in the order of the rows.
    fn from_rows(rows: Vec<ImpactRow>) -> Vec<Self> {
        let (touched, taken): (Vec<_>, Vec<_>) = rows.into_iter().partition(|row| row.taker_id.is_none());

        let mut impacts: Vec<Self> = touched
            .into_iter()
            .map(|row| Self {
                parents: row.parents(),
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
                    parents: row.parents(),
                    kind: row.kind,
                    id: row.id,
                    label: row.label,
                });
            }
        }

        impacts
    }
}

impl ImpactRow {
    /// The items its item belongs to, outermost first.
    fn parents(&self) -> Vec<Parent> {
        self.parent_kinds
            .iter()
            .zip(&self.parent_ids)
            .map(|(&kind, &id)| Parent { kind, id })
            .collect()
    }
}
