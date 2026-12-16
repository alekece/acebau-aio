//! The items using the entries of the referentials.

#[cfg(feature = "serde")]
use serde::Serialize;

use crate::{
    Connection, Error, View,
    models::{ReferentialEntryId, ReferentialId},
};

/// An item using an entry, such as a material of a material category, or using a referential, such as a product
/// version's option of an attribute.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ReferentialEntryUse {
    /// The kind of item, such as `material`.
    pub item: String,
    /// The item's identifier among the items of its kind.
    pub item_id: i64,
    /// The item's name.
    pub name: String,
}

/// Which uses to find: every one, or only the items using an entry, the items using a referential, or both.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ReferentialEntryUseFilter {
    /// Only the items using this entry: the materials of a material category, the products of a category or a
    /// collection, the options using a value and the variants taking it, and so on.
    pub entry_id: Option<ReferentialEntryId>,
    /// Only the items using an entry of this referential, and the options of this attribute.
    pub referential_id: Option<ReferentialId>,
}

impl<C: Connection> View<ReferentialEntryUse> for C {
    type Filter = ReferentialEntryUseFilter;

    /// The items `filter` keeps, each once, by kind then name; none for an unknown entry or referential.
    async fn find(&mut self, filter: ReferentialEntryUseFilter) -> Result<Vec<ReferentialEntryUse>, Error> {
        let uses = sqlx::query_as(
            "SELECT DISTINCT item, item_id, name FROM referential_entry_uses \
             WHERE ($1::bigint IS NULL OR entry_id = $1) AND ($2::bigint IS NULL OR referential_id = $2) \
             ORDER BY item, name, item_id",
        )
        .bind(filter.entry_id)
        .bind(filter.referential_id)
        .fetch_all(self.executor())
        .await?;

        Ok(uses)
    }
}

#[cfg(test)]
mod tests {
    use acebau_unit::Price;
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database,
        models::{
            NewProductVariant, NewProductVersion, NewProductVersionOption, NewReferentialEntry, Product,
            ProductVariant, ProductVariantValue, ProductVersion, ProductVersionOption, Referential, ReferentialEntry,
        },
        testing::{assert_view_contract, name, product, referential},
        types::{NonNegative, Sku},
    };

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_view_contract(pool: PgPool) {
        let mut database = Database::from(pool);
        let desk = database.repository::<Product>().insert(&product("Desk")).await.unwrap();

        let version = database
            .repository::<ProductVersion>()
            .insert(&(
                desk.id,
                NewProductVersion {
                    price: Some(NonNegative::new(Price::new(50)).unwrap()),
                    ..Default::default()
                },
            ))
            .await
            .unwrap();

        let tint = database
            .repository::<Referential>()
            .insert(&referential("Teinte"))
            .await
            .unwrap();
        let mut tints = Vec::new();

        for label in ["Ambre", "Brume"] {
            let entry = database
                .repository::<ReferentialEntry>()
                .insert(&NewReferentialEntry {
                    referential_id: tint.id,
                    name: name(label),
                    code: None,
                    shade: None,
                })
                .await
                .unwrap();

            tints.push(entry.id);
        }

        let option = database
            .repository::<ProductVersionOption>()
            .insert(&(
                version.id,
                NewProductVersionOption {
                    referential_id: tint.id,
                    name: None,
                    value_ids: tints.clone(),
                },
            ))
            .await
            .unwrap();

        let variant = database
            .repository::<ProductVariant>()
            .insert(&(
                version.id,
                NewProductVariant {
                    values: vec![ProductVariantValue {
                        option_id: option.id,
                        value_id: tints[0],
                    }],
                    photo_file_id: None,
                    price: None,
                    length: None,
                    width: None,
                    height: None,
                    weight: None,
                    copy_recipe_from: None,
                    sku: Some(Sku::new("DESK-TI").unwrap()),
                },
            ))
            .await
            .unwrap();

        let item = |item: &str, item_id: i64, name: String| ReferentialEntryUse {
            item: item.to_owned(),
            item_id,
            name,
        };
        let desk_use = item("product", desk.id.0, "Lamp Ondra Desk".to_owned());
        let variant_use = item(
            "product_variant",
            variant.id.0,
            format!("Lamp Ondra Desk v1 · {}", variant.data.sku),
        );
        let option_use = item(
            "product_version_option",
            option.id.0,
            "Lamp Ondra Desk v1 · Teinte".to_owned(),
        );
        let filter = ReferentialEntryUseFilter {
            referential_id: Some(tint.id),
            ..Default::default()
        };

        assert_view_contract(
            &mut database,
            &[desk_use.clone(), variant_use.clone(), option_use.clone()],
            filter,
            &[variant_use, option_use.clone()],
        )
        .await;

        for (entry_id, expected) in [
            (ReferentialEntryId::new(*desk.data.collection_id), desk_use),
            (tints[1], option_use),
        ] {
            let filter = ReferentialEntryUseFilter {
                entry_id: Some(entry_id),
                ..Default::default()
            };

            assert_eq!(
                database.view::<ReferentialEntryUse>().find(filter).await.unwrap(),
                [expected]
            );
        }
    }
}
