//! What deleting a stored value touches.

use std::collections::HashMap;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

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
pub(crate) struct ImpactRow {
    taker_kind: Option<ItemKind>,
    taker_id: Option<i64>,
    kind: ItemKind,
    id: i64,
    label: String,
    field: Option<ReferenceField>,
}

impl Impact {
    /// The impacts `rows` list, each with the items it takes along, in the order of the rows.
    pub(crate) fn from_rows(rows: Vec<ImpactRow>) -> Vec<Self> {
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
