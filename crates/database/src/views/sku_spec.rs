//! What the SKUs of product versions' variants are made from.

use std::collections::HashSet;

use crate::{
    Connection, Error, View,
    models::{ProductVariantId, ProductVariantValue, ProductVersionId},
    types::{Code, Sku, SkuPattern},
};

/// What the SKUs of a product version's variants are made from: the settings' pattern, the codes the pattern takes
/// from the version's product and from a variant's values, and, when asked, what the version's other variants take.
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
    /// What the version's variants, but the filter's excluded one, take; none unless the filter asks for it.
    pub others: Option<OtherVariants>,
}

/// What the other variants of a product version take.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct OtherVariants {
    /// Their SKUs.
    pub skus: HashSet<Sku>,
    /// Whether one of them has exactly the filter's values.
    pub values_taken: bool,
}

/// Which versions' specs to find, every version's or only a version's, for which variant's values.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SkuSpecFilter {
    /// Only the spec of the version with this identifier.
    pub product_version: Option<ProductVersionId>,
    /// The values of a variant, whose codes the specs carry in this order; none by default.
    pub values: Vec<ProductVariantValue>,
    /// Whether the specs also tell what the version's other variants take.
    pub embed_others: bool,
    /// The variant whose SKU and values the specs leave out of those the version's variants take.
    pub excluded_variant: Option<ProductVariantId>,
}

/// A version with its product's codes, the codes of the filter's values and what its other variants take.
#[derive(sqlx::FromRow)]
struct SkuSpecRow {
    product_version_id: ProductVersionId,
    sku_pattern: Option<SkuPattern>,
    collection: Option<Code>,
    category: Option<Code>,
    name: Option<Code>,
    values: Vec<Code>,
    skus: Option<Vec<Sku>>,
    values_taken: Option<bool>,
}

impl SkuSpecFilter {
    /// The spec of the version `product_version_id`.
    pub fn from_product_version(product_version_id: ProductVersionId) -> Self {
        Self {
            product_version: Some(product_version_id),
            ..Self::default()
        }
    }

    /// This filter, for a variant with `values`, whose codes the specs carry in their order.
    pub fn for_values(mut self, values: &[ProductVariantValue]) -> Self {
        self.values = values.to_vec();
        self
    }

    /// This filter, asking the specs to also tell what the version's other variants take.
    pub const fn embed_others(mut self) -> Self {
        self.embed_others = true;
        self
    }

    /// This filter, leaving the variant `variant_id`, if any, out of what the version's variants take.
    pub const fn excluding(mut self, variant_id: Option<ProductVariantId>) -> Self {
        self.excluded_variant = variant_id;
        self
    }
}

impl<C: Connection> View<SkuSpec> for C {
    type Filter = SkuSpecFilter;

    /// The specs of the versions `filter` keeps, by version; none for an unknown version.
    async fn find(&mut self, filter: SkuSpecFilter) -> Result<Vec<SkuSpec>, Error> {
        let (option_ids, entry_ids): (Vec<_>, Vec<_>) = filter
            .values
            .iter()
            .map(|value| (value.option_id, value.value_id))
            .unzip();

        let rows: Vec<SkuSpecRow> = sqlx::query_as(
            "WITH given AS ( \
                 SELECT * FROM unnest($2::bigint[], $3::bigint[]) \
                     WITH ORDINALITY AS given (option_id, entry_id, position) \
             ), \
             others AS ( \
                 SELECT * FROM product_variants WHERE id IS DISTINCT FROM $4::bigint \
             ) \
             SELECT product_versions.id AS product_version_id, settings.sku_pattern, collections.code AS collection, \
                 categories.code AS category, products.code AS name, \
                 ARRAY( \
                     SELECT entries.code \
                     FROM given \
                     JOIN referential_entries AS entries ON entries.id = given.entry_id \
                     WHERE entries.code IS NOT NULL \
                     ORDER BY given.position \
                 ) AS \"values\", \
                 CASE WHEN $5 THEN \
                     ARRAY(SELECT others.sku FROM others WHERE others.product_version_id = product_versions.id) \
                 END AS skus, \
                 CASE WHEN $5 THEN EXISTS ( \
                     SELECT FROM others \
                     WHERE others.product_version_id = product_versions.id \
                     AND NOT EXISTS ( \
                         ( \
                             SELECT option_id, entry_id FROM product_variant_values WHERE variant_id = others.id \
                             EXCEPT \
                             SELECT option_id, entry_id FROM given \
                         ) \
                         UNION ALL \
                         ( \
                             SELECT option_id, entry_id FROM given \
                             EXCEPT \
                             SELECT option_id, entry_id FROM product_variant_values WHERE variant_id = others.id \
                         ) \
                     ) \
                 ) END AS values_taken \
             FROM product_versions \
             JOIN products ON products.id = product_versions.product_id \
             JOIN referential_entries AS collections ON collections.id = products.collection_id \
             JOIN referential_entries AS categories ON categories.id = products.category_id \
             LEFT JOIN settings ON true \
             WHERE $1::bigint IS NULL OR product_versions.id = $1 \
             ORDER BY product_versions.id",
        )
        .bind(filter.product_version)
        .bind(option_ids)
        .bind(entry_ids)
        .bind(filter.excluded_variant)
        .bind(filter.embed_others)
        .fetch_all(self.executor())
        .await?;

        let specs = rows
            .into_iter()
            .map(|row| SkuSpec {
                product_version_id: row.product_version_id,
                pattern: row.sku_pattern.unwrap_or_default(),
                collection: row.collection,
                category: row.category,
                name: row.name,
                values: row.values,
                others: row
                    .skus
                    .zip(row.values_taken)
                    .map(|(skus, values_taken)| OtherVariants {
                        skus: skus.into_iter().collect(),
                        values_taken,
                    }),
            })
            .collect();

        Ok(specs)
    }
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database,
        models::{
            NewProduct, NewProductVariant, NewProductVersionOption, NewReferentialEntry, Product, ProductVariant,
            ProductVersion, ProductVersionOption, Referential, ReferentialEntry, ReferentialEntryId, ReferentialId,
            ReferentialShape, Settings, SettingsPatch,
        },
        testing::{assert_view_contract, first_version, name, product, referential, store_environment},
    };

    fn code(text: &str) -> Code {
        Code::new(text).unwrap()
    }

    fn sku(text: &str) -> Sku {
        Sku::new(text).unwrap()
    }

    async fn insert_entry(
        database: &mut Database,
        referential_id: ReferentialId,
        label: &str,
        entry_code: Option<&str>,
    ) -> ReferentialEntryId {
        database
            .repository::<ReferentialEntry>()
            .insert(&(
                referential_id,
                NewReferentialEntry {
                    name: name(label),
                    code: entry_code.map(code),
                    shade: None,
                },
            ))
            .await
            .unwrap()
            .id
    }

    /// A desk's version with an option of tints using Ambre, coded `AM`, and Brume, coded `BR`, and these values.
    async fn store_desk(database: &mut Database) -> (ProductVersionId, ProductVariantValue, ProductVariantValue) {
        let desk = database.repository::<Product>().insert(&product("Desk")).await.unwrap();
        let workshop = store_environment(database, "Workshop").await;

        let desk_version = database
            .repository::<ProductVersion>()
            .insert(&(desk.id, first_version(workshop)))
            .await
            .unwrap();

        let tint = database
            .repository::<Referential>()
            .insert(&referential("Teinte"))
            .await
            .unwrap();

        let amber = insert_entry(database, tint.id, "Ambre", Some("AM")).await;
        let mist = insert_entry(database, tint.id, "Brume", Some("BR")).await;

        let option = database
            .repository::<ProductVersionOption>()
            .insert(&(
                desk_version.id,
                NewProductVersionOption {
                    referential_id: tint.id,
                    name: None,
                    value_ids: vec![amber, mist],
                },
            ))
            .await
            .unwrap();

        let value = |value_id| ProductVariantValue {
            option_id: option.id,
            value_id,
        };

        (desk_version.id, value(amber), value(mist))
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_view_contract(pool: PgPool) {
        let mut database = Database::from(pool);
        let workshop = store_environment(&mut database, "Workshop").await;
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
            .insert(&(desk.id, first_version(workshop)))
            .await
            .unwrap();

        let unnamed_version = database
            .repository::<ProductVersion>()
            .insert(&(unnamed.id, first_version(workshop)))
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
            others: None,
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

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn carries_the_codes_of_the_values_in_their_order_without_those_lacking_one(pool: PgPool) {
        let mut database = Database::from(pool);
        let (desk_version_id, amber, mist) = store_desk(&mut database).await;

        let plain = database
            .repository::<Referential>()
            .fetch_all()
            .await
            .unwrap()
            .into_iter()
            .find(|referential| referential.shape == ReferentialShape::Plain)
            .unwrap();

        let wood = ProductVariantValue {
            value_id: insert_entry(&mut database, plain.id, "Bois", None).await,
            ..amber
        };

        let spec = database
            .view::<SkuSpec>()
            .find(SkuSpecFilter::from_product_version(desk_version_id).for_values(&[mist, wood, amber]))
            .await
            .unwrap()
            .pop()
            .unwrap();

        assert_eq!(spec.values, [code("BR"), code("AM")]);
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn tells_what_the_other_variants_take(pool: PgPool) {
        let mut database = Database::from(pool);
        let (desk_version_id, amber, mist) = store_desk(&mut database).await;
        let mut variant_ids = Vec::new();

        for (value, variant_sku) in [(amber, "DESK-AM"), (mist, "DESK-BR")] {
            let variant = database
                .repository::<ProductVariant>()
                .insert(&(
                    desk_version_id,
                    NewProductVariant {
                        values: vec![value],
                        photo_file_id: None,
                        public_price: Default::default(),
                        length: None,
                        width: None,
                        height: None,
                        weight: None,
                        copy_recipe_from: None,
                        sku: Some(sku(variant_sku)),
                    },
                ))
                .await
                .unwrap();

            variant_ids.push(variant.id);
        }

        let mut find = async |values: &[ProductVariantValue], excluded_variant| {
            database
                .view::<SkuSpec>()
                .find(
                    SkuSpecFilter::from_product_version(desk_version_id)
                        .for_values(values)
                        .excluding(excluded_variant)
                        .embed_others(),
                )
                .await
                .unwrap()
                .pop()
                .unwrap()
        };

        assert_eq!(
            find(&[amber], None).await.others,
            Some(OtherVariants {
                skus: HashSet::from([sku("DESK-AM"), sku("DESK-BR")]),
                values_taken: true,
            })
        );
        assert_eq!(
            find(&[amber], Some(variant_ids[0])).await.others,
            Some(OtherVariants {
                skus: HashSet::from([sku("DESK-BR")]),
                values_taken: false,
            })
        );
        assert!(find(&[mist], Some(variant_ids[0])).await.others.unwrap().values_taken);

        let spec = database
            .view::<SkuSpec>()
            .find(SkuSpecFilter::from_product_version(desk_version_id).for_values(&[amber]))
            .await
            .unwrap()
            .pop()
            .unwrap();

        assert_eq!(spec.others, None);
    }
}
