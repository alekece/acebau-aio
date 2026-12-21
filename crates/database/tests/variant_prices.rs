use acebau_database::MIGRATOR;
use rust_decimal::Decimal;
use sqlx::{Error, FromRow, PgPool, QueryBuilder, query_as, query_scalar, raw_sql};

#[derive(Debug, PartialEq, FromRow)]
struct Figures {
    id: i64,
    archived: bool,
    // Text also distinguishes an explicit price from an equal default with a different scale.
    price: String,
    reseller_price: Decimal,
    direct_margin: Option<Decimal>,
    reseller_margin: Option<Decimal>,
}

async fn figures(pool: &PgPool, price: &'static str) -> Result<Vec<Figures>, Error> {
    QueryBuilder::new("WITH prices AS (SELECT variant.id, variant.archived, ")
        .push(price)
        .push(
            " AS price, version.reseller_divider, version.labour_time * environment.labour_rate / 3600 AS cost
             FROM product_variants variant
             JOIN product_versions version ON version.id = variant.product_version_id
             JOIN environments environment ON environment.id = version.environment_id
         ), sales AS (SELECT *, price / reseller_divider AS reseller_price FROM prices)
         SELECT id, archived, price::text, reseller_price,
                (price - cost) / NULLIF(price, 0) AS direct_margin,
                (reseller_price - cost) / NULLIF(reseller_price, 0) AS reseller_margin
         FROM sales ORDER BY id",
        )
        .build_query_as()
        .fetch_all(pool)
        .await
}

#[sqlx::test(migrations = false)]
async fn variant_prices_survive_the_upgrade(pool: PgPool) {
    MIGRATOR.run_to(21, &pool).await.unwrap();
    raw_sql(
        "INSERT INTO environments (name, electricity_price, usage, labour_rate) VALUES ('Workshop', 0, 1, 18);
         INSERT INTO referential_entries (referential_id, shape, builtin, position, name, code)
         SELECT id, shape, builtin, 1, builtin::text, 'A' FROM referentials
         WHERE builtin IN ('product_category', 'collection');
         INSERT INTO products (category_id, collection_id)
         SELECT category.id, collection.id FROM referential_entries category, referential_entries collection
         WHERE category.builtin = 'product_category' AND collection.builtin = 'collection';
         INSERT INTO product_versions (product_id, number, price, reseller_divider, labour_time, environment_id)
         VALUES (1, 1, 50.123456789, 2, 3600, 1), (1, 2, 0, 3, 3600, 1), (1, 3, 75, 2, 3600, 1);
         INSERT INTO product_variants (product_version_id, sku, price, archived)
         VALUES (1, 'INHERITED', NULL, false), (1, 'OVERRIDE', 42, false), (1, 'EQUAL', 50.1234567890, false),
                (1, 'ZERO', 0, false), (1, 'ARCHIVED', NULL, true), (2, 'FREE', NULL, false),
                (2, 'ARCHIVED-OVERRIDE', 32, true);",
    )
    .execute(&pool)
    .await
    .unwrap();

    let before = figures(&pool, "COALESCE(variant.price, version.price)").await.unwrap();

    let defaults: Vec<(i64, Decimal)> = query_as("SELECT id, price FROM product_versions ORDER BY id")
        .fetch_all(&pool)
        .await
        .unwrap();

    raw_sql(include_str!("../sql/0022_variant_prices.sql"))
        .execute(&pool)
        .await
        .unwrap();

    assert_eq!(figures(&pool, "variant.price").await.unwrap(), before);

    let retained: Vec<(i64, Decimal)> = query_as("SELECT id, legacy_price FROM product_versions ORDER BY id")
        .fetch_all(&pool)
        .await
        .unwrap();

    assert_eq!(retained, defaults);

    let new_default: Option<Decimal> = query_scalar(
        "INSERT INTO product_versions (product_id, number, reseller_divider, labour_time, environment_id)
         VALUES (1, 4, 2, 0, 1) RETURNING legacy_price",
    )
    .fetch_one(&pool)
    .await
    .unwrap();

    assert_eq!(new_default, None);
}
