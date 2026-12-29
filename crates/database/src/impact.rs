//! What deleting a stored value touches.

use std::collections::HashMap;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Row, postgres::PgRow};

use crate::Error;

/// The common table expression `impact_items`, to put in a query's `WITH` clause: the items a deletion can touch or
/// take along, each with its kind, identifier and label, and its parents as two lists of the same length.
pub(crate) const IMPACT_ITEMS_SQL: &str = concat!(
    "impact_items AS NOT MATERIALIZED (",
    include_str!("../sql/impact_items.sql"),
    ")"
);

/// The kind of an item a deletion touches, or of an item one belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "snake_case"))]
pub enum ItemKind {
    Invoice,
    Purchase,
    Receipt,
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
    ProductVersionFile,
    ProductVersionOption,
    RecipeLine,
    Referential,
    ReferentialEntry,
}

/// The field through which an item refers to the item to delete.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "snake_case"))]
pub enum ReferenceField {
    PaymentMethod,
    SalesChannel,
    CategoryId,
    CollectionId,
    EnvironmentId,
    FileTypeId,
    FilamentId,
    KindId,
    MachineModelId,
    MaterialId,
    PrintedPieceVersionId,
    SupplierId,
    /// The value a variant takes for an option.
    ValueId,
    /// The values an option picks.
    ValueIds,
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

/// What a deletion does to an item it touches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "snake_case")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "snake_case"))]
pub enum Effect {
    /// The item is deleted with the item to delete, with what it takes along.
    Deleted,
    /// The item is kept, and its field referring to the item to delete is emptied, or loses it when it lists several.
    Cleared,
    /// The item is kept and its field must take a replacement: the deletion is refused without one.
    ReplacementRequired,
}

/// An item, named to a person and placed under the items it belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct Item {
    pub kind: ItemKind,
    /// Its identifier among the items of its kind.
    pub id: i64,
    /// What names it to a person, such as its name.
    pub label: String,
    /// The items it belongs to, outermost first; none for an item that stands on its own.
    pub parents: Vec<Parent>,
}

/// An item a deletion touches.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct DeletionImpact {
    pub kind: ItemKind,
    /// Its identifier among the items of its kind.
    pub id: i64,
    /// What names it to a person, such as its name.
    pub label: String,
    /// What the deletion does to it.
    pub effect: Effect,
    /// The field through which it refers to the item to delete, when it refers to it rather than being part of it: a
    /// replacement given to the deletion takes the item to delete's place in this field, and the item is kept.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    #[cfg_attr(feature = "utoipa", schema(nullable = false))]
    pub field: Option<ReferenceField>,
    /// The items it belongs to, outermost first; none for an item that stands on its own.
    pub parents: Vec<Parent>,
    /// The items deleted with it, by kind then label.
    pub takes: Vec<Item>,
}

/// A row of a query reading items: their kind, identifier and label, and their parents as two lists of the same
/// length.
#[derive(sqlx::FromRow)]
pub(crate) struct ItemRow {
    kind: ItemKind,
    id: i64,
    label: String,
    parent_kinds: Vec<ItemKind>,
    parent_ids: Vec<i64>,
}

/// A row of an impact query: an item the deletion touches, or one deleted with the item `taker_kind` and `taker_id`
/// name.
#[derive(sqlx::FromRow)]
pub(crate) struct ImpactRow {
    #[sqlx(default)]
    taker_kind: Option<ItemKind>,
    #[sqlx(default)]
    taker_id: Option<i64>,
    #[sqlx(flatten)]
    item: ItemRow,
    effect: Effect,
    field: Option<ReferenceField>,
}

impl DeletionImpact {
    /// The impacts joined to a child: no rows means the child was not found, and a null item means it touches nothing.
    pub(crate) fn from_child_rows(rows: Vec<PgRow>) -> Result<Vec<Self>, Error> {
        let first = rows.first().ok_or(Error::NotFound)?;

        if first.try_get::<Option<ItemKind>, _>("kind")?.is_none() {
            return Ok(Vec::new());
        }

        let impacts = rows.iter().map(ImpactRow::from_row).collect::<Result<_, _>>()?;

        Ok(Self::from_rows(impacts))
    }

    /// The impacts `rows` list, each with the items it takes along, in the order of the rows.
    pub(crate) fn from_rows(rows: Vec<ImpactRow>) -> Vec<Self> {
        let (touched, taken): (Vec<_>, Vec<_>) = rows.into_iter().partition(|row| row.taker_id.is_none());

        let mut impacts: Vec<Self> = touched
            .into_iter()
            .map(|row| {
                let item = Item::from(row.item);

                Self {
                    kind: item.kind,
                    id: item.id,
                    label: item.label,
                    effect: row.effect,
                    field: row.field,
                    parents: item.parents,
                    takes: Vec::new(),
                }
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
                impacts[position].takes.push(row.item.into());
            }
        }

        impacts
    }
}

impl From<ItemRow> for Item {
    fn from(row: ItemRow) -> Self {
        let parents = row
            .parent_kinds
            .into_iter()
            .zip(row.parent_ids)
            .map(|(kind, id)| Parent { kind, id })
            .collect();

        Self {
            kind: row.kind,
            id: row.id,
            label: row.label,
            parents,
        }
    }
}
