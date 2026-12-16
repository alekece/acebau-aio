//! What the SKUs of product versions' variants are made from.

use std::collections::HashMap;

use crate::{
    Connection, Error, View,
    models::{ProductVersionId, ReferentialEntryId},
    types::{Code, SkuPattern},
};

/// What the SKUs of a product version's variants are made from: the settings' pattern, and the codes the pattern takes
/// from the version's product and from the values its options use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkuSpec {
    pub product_version_id: ProductVersionId,
    /// The settings' SKU pattern, or the default one until the settings are stored.
    pub pattern: SkuPattern,
    /// The code of the product's collection, none when it has none.
    pub collection: Option<Code>,
    /// The code of the product's category, none when it has none.
    pub category: Option<Code>,
    /// The code of the product's own name, none when it has none.
    pub name: Option<Code>,
    /// The code of each value the version's options use, for those that have one.
    pub value_codes: HashMap<ReferentialEntryId, Code>,
}

/// Which versions' specs to find: every version's, or only a version's.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SkuSpecFilter {
    /// Only the spec of the version with this identifier.
    pub product_version: Option<ProductVersionId>,
}

/// A version with its product's codes and one of the values its options use, if any.
type SkuSpecRow = (
    ProductVersionId,
    Option<SkuPattern>,
    Option<Code>,
    Option<Code>,
    Option<Code>,
    Option<ReferentialEntryId>,
    Option<Code>,
);

impl SkuSpecFilter {
    /// The spec of the version `product_version_id`.
    pub fn from_product_version(product_version_id: ProductVersionId) -> Self {
        Self {
            product_version: Some(product_version_id),
        }
    }
}

impl<C: Connection> View<SkuSpec> for C {
    type Filter = SkuSpecFilter;

    /// The specs of the versions `filter` keeps, by version; none for an unknown version.
    async fn find(&mut self, filter: SkuSpecFilter) -> Result<Vec<SkuSpec>, Error> {
        let rows: Vec<SkuSpecRow> = sqlx::query_as(
            "SELECT product_versions.id, settings.sku_pattern, collections.code, categories.code, products.code, \
             entries.id, entries.code \
             FROM product_versions \
             JOIN products ON products.id = product_versions.product_id \
             JOIN referential_entries AS collections ON collections.id = products.collection_id \
             JOIN referential_entries AS categories ON categories.id = products.category_id \
             LEFT JOIN settings ON true \
             LEFT JOIN product_version_options AS options ON options.product_version_id = product_versions.id \
             LEFT JOIN product_version_option_values AS option_values ON option_values.option_id = options.id \
             LEFT JOIN referential_entries AS entries ON entries.id = option_values.entry_id \
             WHERE $1::bigint IS NULL OR product_versions.id = $1 \
             ORDER BY product_versions.id",
        )
        .bind(filter.product_version)
        .fetch_all(self.executor())
        .await?;

        let mut specs: Vec<SkuSpec> = Vec::new();

        for (product_version_id, pattern, collection, category, name, value_id, value_code) in rows {
            if specs
                .last()
                .is_none_or(|spec| spec.product_version_id != product_version_id)
            {
                specs.push(SkuSpec {
                    product_version_id,
                    pattern: pattern.unwrap_or_default(),
                    collection,
                    category,
                    name,
                    value_codes: HashMap::new(),
                });
            }

            if let (Some(spec), Some(value_id), Some(code)) = (specs.last_mut(), value_id, value_code) {
                spec.value_codes.insert(value_id, code);
            }
        }

        Ok(specs)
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
            NewProduct, NewProductVersion, NewProductVersionOption, NewReferentialEntry, Product, ProductVersion,
            ProductVersionOption, Referential, ReferentialEntry, Settings, SettingsPatch,
        },
        testing::{assert_view_contract, name, product, referential},
        types::NonNegative,
    };

    fn code(text: &str) -> Code {
        Code::new(text).unwrap()
    }

    fn version() -> NewProductVersion {
        NewProductVersion {
            price: Some(NonNegative::new(Price::new(50)).unwrap()),
            ..NewProductVersion::default()
        }
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_view_contract(pool: PgPool) {
        let mut database = Database::from(pool);
        let desk = database.repository::<Product>().insert(&product("Desk")).await.unwrap();

        let unnamed = database
            .repository::<Product>()
            .insert(&NewProduct {
                name: None,
                ..product("Desk")
            })
            .await
            .unwrap();

        let desk_version = database
            .repository::<ProductVersion>()
            .insert(&(desk.id, version()))
            .await
            .unwrap();

        let unnamed_version = database
            .repository::<ProductVersion>()
            .insert(&(unnamed.id, version()))
            .await
            .unwrap();

        let tint = database
            .repository::<Referential>()
            .insert(&referential("Teinte"))
            .await
            .unwrap();
        let mut tints = Vec::new();

        for (label, tint_code) in [("Ambre", "AM"), ("Brume", "BR")] {
            let entry = database
                .repository::<ReferentialEntry>()
                .insert(&NewReferentialEntry {
                    referential_id: tint.id,
                    name: name(label),
                    code: Some(code(tint_code)),
                    shade: None,
                })
                .await
                .unwrap();

            tints.push(entry.id);
        }

        database
            .repository::<ProductVersionOption>()
            .insert(&(
                desk_version.id,
                NewProductVersionOption {
                    referential_id: tint.id,
                    name: None,
                    value_ids: tints.clone(),
                },
            ))
            .await
            .unwrap();

        let collection = database
            .repository::<ReferentialEntry>()
            .fetch_by_id(ReferentialEntryId::new(*desk.collection_id))
            .await
            .unwrap();

        let category = database
            .repository::<ReferentialEntry>()
            .fetch_by_id(ReferentialEntryId::new(*desk.category_id))
            .await
            .unwrap();

        let desk_spec = SkuSpec {
            product_version_id: desk_version.id,
            pattern: SkuPattern::default(),
            collection: collection.shape.code().cloned(),
            category: category.shape.code().cloned(),
            name: desk.code.clone(),
            value_codes: HashMap::from([(tints[0], code("AM")), (tints[1], code("BR"))]),
        };
        let unnamed_spec = SkuSpec {
            product_version_id: unnamed_version.id,
            name: None,
            value_codes: HashMap::new(),
            ..desk_spec.clone()
        };

        assert!(desk_spec.collection.is_some() && desk_spec.category.is_some() && desk_spec.name.is_some());
        assert_view_contract(
            &mut database,
            &[desk_spec, unnamed_spec.clone()],
            SkuSpecFilter::from_product_version(unnamed_version.id),
            &[unnamed_spec],
        )
        .await;

        let pattern = SkuPattern::new("{category}-{options}").unwrap();

        database
            .singleton::<Settings>()
            .update(SettingsPatch {
                sku_pattern: Some(pattern.clone()),
                ..SettingsPatch::default()
            })
            .await
            .unwrap();

        let specs = database.view::<SkuSpec>().fetch_all().await.unwrap();

        assert!(specs.iter().all(|spec| spec.pattern == pattern));
    }
}
