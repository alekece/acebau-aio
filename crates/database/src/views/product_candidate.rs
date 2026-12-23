//! Catalogue products identifiable on a printed invoice.

use acebau_financial::invoice::Line;

use crate::{Connection, Error, View, models::ProductId, types::Sku};

/// A product's full catalogue name and the SKUs of its variants across all versions.
#[derive(Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct ProductCandidate {
    product_id: ProductId,
    name: String,
    skus: Vec<Sku>,
}

impl ProductCandidate {
    /// Suggests a product only when the exact name or SKU identifies just one product.
    /// A printed SKU must match, even when the name is known.
    pub fn suggest(products: &[Self], line: &Line) -> Option<ProductId> {
        let mut matches = products.iter().filter(|product| {
            product.name == line.description || line.sku.as_deref().is_some_and(|sku| product.has_sku(sku))
        });

        let product = matches.next()?;

        if matches.next().is_some() || line.sku.as_deref().is_some_and(|sku| !product.has_sku(sku)) {
            return None;
        }

        Some(product.product_id)
    }

    fn has_sku(&self, sku: &str) -> bool {
        self.skus.iter().any(|candidate| candidate.as_str() == sku)
    }
}

impl<C: Connection> View<ProductCandidate> for C {
    type Filter = ();

    async fn find(&mut self, (): ()) -> Result<Vec<ProductCandidate>, Error> {
        Ok(sqlx::query_as(
            "SELECT p.id AS product_id, concat_ws(' ', category.name, collection.name, p.name) AS name,
                    ARRAY(SELECT DISTINCT variant.sku
                          FROM product_versions version
                          JOIN product_variants variant ON variant.product_version_id = version.id
                          WHERE version.product_id = p.id ORDER BY variant.sku) AS skus
             FROM products p
             JOIN referential_entries category ON category.id = p.category_id
             JOIN referential_entries collection ON collection.id = p.collection_id
             ORDER BY p.id",
        )
        .fetch_all(self.executor())
        .await?)
    }
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database,
        testing::{assert_view_contract, store_catalogue},
    };

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_view_contract(pool: PgPool) {
        let mut database = Database::from(pool);
        let catalogue = store_catalogue(&mut database).await;

        let products = [ProductCandidate {
            product_id: ProductId(catalogue.product),
            name: "Lamp Orbit Desk".into(),
            skus: vec![Sku::new("DESK-A").unwrap()],
        }];

        assert_view_contract(&mut database, &products, (), &products).await;
    }
}
