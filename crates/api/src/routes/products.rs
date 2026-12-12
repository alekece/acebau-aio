//! The products the brand sells.

use acebau_database::{
    Database, Page, PageQuery, Record,
    models::{NewProduct, Product, ProductId, ProductPatch},
};
use axum::{extract::State, http::StatusCode};

use crate::{json::Json, path::Path, query::Query, response::ErrorResponse, routes::crud};

type ProductRecord = Record<Product>;
type ProductPage = Page<Record<Product>>;

/// Lists every product, or a page of them with how many there are, ordered by category, collection then name.
#[utoipa::path(
    get,
    path = "/api/products",
    tag = "products",
    params(PageQuery),
    responses(
        (status = OK, description = "The products or a page of them, ordered by category, collection then name, with how many there are", body = ProductPage),
        (status = UNPROCESSABLE_ENTITY, description = "A query parameter is malformed, or an offset comes without a limit", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_products(
    database: State<Database>,
    query: Query<PageQuery>,
) -> Result<Json<ProductPage>, ErrorResponse> {
    crud::list::<Product>(database, query).await
}

/// Creates a product. Its category and its collection are entries of the product categories and of the collections,
/// given by their identifier, or by their name, which the referential gains with the product when it lacks it. Its
/// name gets a code: its first three letters in capitals, numbered from 2 when another product already has them.
#[utoipa::path(
    post,
    path = "/api/products",
    tag = "products",
    request_body = NewProduct,
    responses(
        (status = CREATED, description = "The created product", body = ProductRecord),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, such as a name with no letter to make a code from, or the category is no product category or the collection no collection (`unknown_reference`)", body = ErrorResponse),
        (status = CONFLICT, description = "Another product has this category, collection and name", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_product(
    database: State<Database>,
    new: Json<NewProduct>,
) -> Result<(StatusCode, Json<ProductRecord>), ErrorResponse> {
    crud::create::<Product>(database, new).await
}

/// Reads a product.
#[utoipa::path(
    get,
    path = "/api/products/{id}",
    tag = "products",
    params(("id" = ProductId, Path, description = "The product's identifier")),
    responses(
        (status = OK, description = "The product", body = ProductRecord),
        (status = NOT_FOUND, description = "No product has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_product(database: State<Database>, id: Path<ProductId>) -> Result<Json<ProductRecord>, ErrorResponse> {
    crud::get::<Product>(database, id).await
}

/// Changes the fields the body holds and keeps the others; `null` clears the name and its code. A category or a
/// collection given by a name its referential lacks joins it with the change. A renamed product keeps its code, and a
/// product given its first name gets one. An empty JSON object changes nothing and answers the product as it is.
#[utoipa::path(
    patch,
    path = "/api/products/{id}",
    tag = "products",
    params(("id" = ProductId, Path, description = "The product's identifier")),
    request_body = ProductPatch,
    responses(
        (status = OK, description = "The product as saved", body = ProductRecord),
        (status = NOT_FOUND, description = "No product has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, such as a name with no letter to make a code from, or the category is no product category or the collection no collection (`unknown_reference`)", body = ErrorResponse),
        (status = CONFLICT, description = "Another product has this category, collection and name", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_product(
    database: State<Database>,
    id: Path<ProductId>,
    patch: Json<ProductPatch>,
) -> Result<Json<ProductRecord>, ErrorResponse> {
    crud::update::<Product>(database, id, patch).await
}

/// Deletes a product for good.
#[utoipa::path(
    delete,
    path = "/api/products/{id}",
    tag = "products",
    params(("id" = ProductId, Path, description = "The product's identifier")),
    responses(
        (status = NO_CONTENT, description = "The product is deleted"),
        (status = NOT_FOUND, description = "No product has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_product(database: State<Database>, id: Path<ProductId>) -> Result<StatusCode, ErrorResponse> {
    crud::delete::<Product>(database, id).await
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::testing::TestApp;

    /// The entries of the built-in referential `builtin`, each with its code and its number of uses, in order.
    async fn entries(app: &TestApp, builtin: &str) -> Vec<Value> {
        let referential = app.referential(builtin).await;
        let (status, list) = app.get(&format!("{referential}/entries")).await;

        assert_eq!(status, StatusCode::OK, "{list}");

        list.as_array()
            .unwrap()
            .iter()
            .map(|entry| json!([entry["name"], entry["code"], entry["uses"]]))
            .collect()
    }

    /// Creates `product`, checking it is created, and returns it.
    async fn create(app: &TestApp, product: Value) -> Value {
        let (status, created) = app.json("POST", "/api/products", &product).await;

        assert_eq!(status, StatusCode::CREATED, "{created}");

        created
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn products_grow_the_referentials_and_code_their_names(pool: PgPool) {
        let app = TestApp::new(pool);
        let mira = create(
            &app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Ondra" }, "name": "Mira" }),
        )
        .await;

        assert_eq!(mira["name"], "Mira");
        assert_eq!(mira["code"], "MIR");
        assert_eq!(entries(&app, "collection").await, [json!(["Ondra", "OND", 1])]);
        assert_eq!(entries(&app, "product_category").await, [json!(["Lampe", "LAM", 1])]);

        let mirage = create(
            &app,
            json!({ "category": { "id": mira["category_id"] }, "collection": { "name": "Ondra" }, "name": "Mirage" }),
        )
        .await;

        assert_eq!(mirage["code"], "MIR2", "a code another product has is numbered");
        assert_eq!(
            mirage["collection_id"], mira["collection_id"],
            "a known name takes its entry"
        );

        let unnamed = create(
            &app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Lumen" } }),
        )
        .await;

        assert_eq!((&unnamed["name"], &unnamed["code"]), (&Value::Null, &Value::Null));

        let uri = format!("/api/products/{}", mira["id"]);
        let (status, renamed) = app.json("PATCH", &uri, &json!({ "name": "Mirabelle" })).await;

        assert_eq!(status, StatusCode::OK, "{renamed}");
        assert_eq!(renamed["code"], "MIR", "a renamed product keeps its code");

        let (status, cleared) = app.json("PATCH", &uri, &json!({ "name": null })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!((&cleared["name"], &cleared["code"]), (&Value::Null, &Value::Null));

        let (status, named) = app.json("PATCH", &uri, &json!({ "name": "Miroir" })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(named["code"], "MIR", "a freed code is given again");

        let (status, list) = app.get("/api/products").await;
        let codes: Vec<_> = list["records"]
            .as_array()
            .unwrap()
            .iter()
            .map(|record| record["code"].clone())
            .collect();

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            codes,
            [json!(null), json!("MIR2"), json!("MIR")],
            "products are ordered by category, collection then name"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_category_and_a_collection_hold_one_product_without_a_name(pool: PgPool) {
        let app = TestApp::new(pool);
        let ondra = json!({ "category": { "name": "Lampe" }, "collection": { "name": "Ondra" } });

        create(&app, ondra.clone()).await;

        let (status, error) = app.json("POST", "/api/products", &ondra).await;

        assert_eq!(status, StatusCode::CONFLICT, "{error}");

        let named = json!({ "category": { "name": "Lampe" }, "collection": { "name": "Ondra" }, "name": "Mira" });

        create(&app, named.clone()).await;

        let (status, _) = app.json("POST", "/api/products", &named).await;

        assert_eq!(status, StatusCode::CONFLICT, "a name is unique too");

        let other = create(
            &app,
            json!({ "category": { "name": "Applique" }, "collection": { "name": "Ondra" } }),
        )
        .await;

        assert_ne!(other["category_id"], Value::Null, "another category may have it");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn products_count_in_the_uses_of_their_entries_and_follow_their_renames_and_deletion(pool: PgPool) {
        let app = TestApp::new(pool);
        let mira = create(
            &app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Ondra" }, "name": "Mira" }),
        )
        .await;
        let collection_uri = format!(
            "{}/entries/{}",
            app.referential("collection").await,
            mira["collection_id"]
        );
        let category_uri = format!(
            "{}/entries/{}",
            app.referential("product_category").await,
            mira["category_id"]
        );

        let (status, renamed) = app.json("PATCH", &collection_uri, &json!({ "name": "Ondine" })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(renamed["uses"], 1, "a rename keeps the uses");

        for uri in [&collection_uri, &category_uri] {
            let (status, uses) = app.get(&format!("{uri}/uses")).await;

            assert_eq!(status, StatusCode::OK);
            assert_eq!(
                uses,
                json!([{ "item": "product", "item_id": mira["id"], "name": "Lampe Ondine Mira" }])
            );
        }

        let product_uri = format!("/api/products/{}", mira["id"]);
        let (status, moved) = app
            .json("PATCH", &product_uri, &json!({ "collection": { "name": "Lumen" } }))
            .await;

        assert_eq!(status, StatusCode::OK);
        assert_ne!(moved["collection_id"], mira["collection_id"]);
        assert_eq!(
            entries(&app, "collection").await,
            [json!(["Ondine", "OND", 0]), json!(["Lumen", "LUM", 1])]
        );

        let (status, _) = app.delete(&category_uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);

        let (_, read) = app.get(&product_uri).await;

        assert_eq!(read["category_id"], Value::Null, "deleting an entry empties it");

        let (status, body) = app.delete(&product_uri).await;

        assert_eq!((status, body), (StatusCode::NO_CONTENT, Value::Null));
        assert_eq!(entries(&app, "collection").await[1], json!(["Lumen", "LUM", 0]));

        for (status, error) in [
            app.get(&product_uri).await,
            app.json("PATCH", &product_uri, &json!({})).await,
            app.delete(&product_uri).await,
        ] {
            assert_eq!(status, StatusCode::NOT_FOUND);
            assert_eq!(error["code"], "not_found");
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn invalid_products_are_rejected(pool: PgPool) {
        let app = TestApp::new(pool);
        let material_category = {
            let referential = app.referential("material_category").await;
            let (_, entry) = app
                .json("POST", &format!("{referential}/entries"), &json!({ "name": "Bois" }))
                .await;

            entry
        };

        for body in [
            json!({ "collection": { "name": "Ondra" } }),
            json!({ "category": { "name": "Lampe" } }),
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Ondra" }, "name": " " }),
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Ondra" }, "name": "42" }),
            json!({ "category": { "name": "Lampe" }, "collection": null }),
        ] {
            let (status, error) = app.json("POST", "/api/products", &body).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
            assert_eq!(error["code"], "invalid_input", "{body}");
        }

        let body = json!({ "category": { "id": material_category["id"] }, "collection": { "name": "Ondra" } });
        let (status, error) = app.json("POST", "/api/products", &body).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "unknown_reference");

        let (_, list) = app.get("/api/products").await;

        assert_eq!(list["total"], 0, "a refused product is not stored");

        let product = create(
            &app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Ondra" } }),
        )
        .await;
        let uri = format!("/api/products/{}", product["id"]);

        for patch in [
            json!({ "category": null }),
            json!({ "collection": null }),
            json!({ "name": "!" }),
        ] {
            let (status, error) = app.json("PATCH", &uri, &patch).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{patch}");
            assert_eq!(error["code"], "invalid_input", "{patch}");
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn deleting_entries_empties_products_even_when_they_become_alike(pool: PgPool) {
        let app = TestApp::new(pool);
        let lampe = create(
            &app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Ondra" } }),
        )
        .await;
        let applique = create(
            &app,
            json!({ "category": { "name": "Applique" }, "collection": { "name": "Ondra" } }),
        )
        .await;
        let categories = app.referential("product_category").await;

        for product in [&lampe, &applique] {
            let (status, _) = app
                .delete(&format!("{categories}/entries/{}", product["category_id"]))
                .await;

            assert_eq!(status, StatusCode::NO_CONTENT, "an entry in use can be deleted");
        }

        let (_, list) = app.get("/api/products").await;

        assert_eq!(list["total"], 2, "the products stay, without their category");
    }
}
