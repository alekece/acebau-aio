//! What the SKUs of product versions' variants are made from.

use crate::{
    Connection, Error, View,
    models::{ProductVariantValue, ProductVersionId, ReferentialEntryId},
    types::{Code, SkuPattern},
};

/// What the SKUs of a product version's variants are made from: the settings' pattern, and the codes the pattern takes
/// from the version's product and from a variant's values.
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
    /// The codes of the filter's values, in their order, those without a code left out.
    pub values: Vec<Code>,
}

/// Which versions' specs to find, every version's or only a version's, and the values whose codes they carry.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SkuSpecFilter {
    /// Only the spec of the version with this identifier.
    pub product_version: Option<ProductVersionId>,
    /// The values whose codes the specs carry, in this order; none by default.
    pub values: Vec<ReferentialEntryId>,
}

/// A version with its product's codes and the codes of the filter's values.
type SkuSpecRow = (
    ProductVersionId,
    Option<SkuPattern>,
    Option<Code>,
    Option<Code>,
    Option<Code>,
    Vec<Code>,
);

impl SkuSpecFilter {
    /// The spec of the version `product_version_id` for a variant with `values`, in their order.
    pub fn from_variant(product_version_id: ProductVersionId, values: &[ProductVariantValue]) -> Self {
        Self {
            product_version: Some(product_version_id),
            values: values.iter().map(|value| value.value_id).collect(),
        }
    }
}

impl<C: Connection> View<SkuSpec> for C {
    type Filter = SkuSpecFilter;

    /// The specs of the versions `filter` keeps, by version; none for an unknown version.
    async fn find(&mut self, filter: SkuSpecFilter) -> Result<Vec<SkuSpec>, Error> {
        let rows: Vec<SkuSpecRow> = sqlx::query_as(
            "SELECT product_versions.id, settings.sku_pattern, collections.code, categories.code, products.code, \
             ARRAY( \
                 SELECT entries.code \
                 FROM unnest($2::bigint[]) WITH ORDINALITY AS given (entry_id, position) \
                 JOIN referential_entries AS entries ON entries.id = given.entry_id \
                 WHERE entries.code IS NOT NULL \
                 ORDER BY given.position \
             ) \
             FROM product_versions \
             JOIN products ON products.id = product_versions.product_id \
             JOIN referential_entries AS collections ON collections.id = products.collection_id \
             JOIN referential_entries AS categories ON categories.id = products.category_id \
             LEFT JOIN settings ON true \
             WHERE $1::bigint IS NULL OR product_versions.id = $1 \
             ORDER BY product_versions.id",
        )
        .bind(filter.product_version)
        .bind(&filter.values)
        .fetch_all(self.executor())
        .await?;

        let specs = rows
            .into_iter()
            .map(
                |(product_version_id, pattern, collection, category, name, values)| SkuSpec {
                    product_version_id,
                    pattern: pattern.unwrap_or_default(),
                    collection,
                    category,
                    name,
                    values,
                },
            )
            .collect();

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
            NewProduct, NewProductVersion, NewReferentialEntry, Product, ProductVersion, Referential, ReferentialEntry,
            ReferentialId, ReferentialShape, Settings, SettingsPatch,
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

    async fn insert_entry(
        database: &mut Database,
        referential_id: ReferentialId,
        label: &str,
        entry_code: Option<&str>,
    ) -> ReferentialEntryId {
        database
            .repository::<ReferentialEntry>()
            .insert(&NewReferentialEntry {
                referential_id,
                name: name(label),
                code: entry_code.map(code),
                shade: None,
            })
            .await
            .unwrap()
            .id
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
            values: Vec::new(),
        };
        let unnamed_spec = SkuSpec {
            product_version_id: unnamed_version.id,
            name: None,
            ..desk_spec.clone()
        };

        assert!(desk_spec.collection.is_some() && desk_spec.category.is_some() && desk_spec.name.is_some());
        assert_view_contract(
            &mut database,
            &[desk_spec, unnamed_spec.clone()],
            SkuSpecFilter {
                product_version: Some(unnamed_version.id),
                values: Vec::new(),
            },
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

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn carries_the_codes_of_the_values_in_their_order_without_those_lacking_one(pool: PgPool) {
        let mut database = Database::from(pool);
        let desk = database.repository::<Product>().insert(&product("Desk")).await.unwrap();

        let desk_version = database
            .repository::<ProductVersion>()
            .insert(&(desk.id, version()))
            .await
            .unwrap();

        let tint = database
            .repository::<Referential>()
            .insert(&referential("Teinte"))
            .await
            .unwrap();

        let plain = database
            .repository::<Referential>()
            .fetch_all()
            .await
            .unwrap()
            .into_iter()
            .find(|referential| referential.shape == ReferentialShape::Plain)
            .unwrap();

        let amber = insert_entry(&mut database, tint.id, "Ambre", Some("AM")).await;
        let mist = insert_entry(&mut database, tint.id, "Brume", Some("BR")).await;
        let wood = insert_entry(&mut database, plain.id, "Bois", None).await;

        let specs = database
            .view::<SkuSpec>()
            .find(SkuSpecFilter {
                product_version: Some(desk_version.id),
                values: vec![mist, wood, amber],
            })
            .await
            .unwrap();

        assert_eq!(specs.len(), 1);
        assert_eq!(specs[0].values, [code("BR"), code("AM")]);
    }
}
