//! The products the brand sells and their versions.

use acebau_database::{
    Connection, Database, Page, PageQuery, Record,
    models::{
        NewProduct, NewProductVersion, Product, ProductId, ProductPatch, ProductVersion, ProductVersionFilter,
        ProductVersionId, ProductVersionPatch,
    },
};
use axum::{extract::State, http::StatusCode};

use crate::{json::Json, path::Path, query::Query, response::ErrorResponse, routes::crud};

type ProductRecord = Record<Product>;
type ProductPage = Page<Record<Product>>;
type ProductVersionRecord = Record<ProductVersion>;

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
/// product given its first name gets one. `current_version_id` chooses, among the product's versions, the one on
/// sale. An empty JSON object changes nothing and answers the product as it is.
#[utoipa::path(
    patch,
    path = "/api/products/{id}",
    tag = "products",
    params(("id" = ProductId, Path, description = "The product's identifier")),
    request_body = ProductPatch,
    responses(
        (status = OK, description = "The product as saved", body = ProductRecord),
        (status = NOT_FOUND, description = "No product has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, such as a name with no letter to make a code from, or the category is no product category, the collection no collection or the current version none of the product's (`unknown_reference`)", body = ErrorResponse),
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

/// Lists the versions of a product by number.
#[utoipa::path(
    get,
    path = "/api/products/{id}/versions",
    tag = "products",
    params(("id" = ProductId, Path, description = "The product's identifier")),
    responses(
        (status = OK, description = "The product's versions by number", body = Vec<ProductVersionRecord>),
        (status = NOT_FOUND, description = "No product has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_product_versions(
    State(mut database): State<Database>,
    Path(product_id): Path<ProductId>,
) -> Result<Json<Vec<ProductVersionRecord>>, ErrorResponse> {
    let mut transaction = database.begin().await?;

    transaction.repository::<Product>().ensure_exists(product_id).await?;

    let versions = transaction
        .repository::<ProductVersion>()
        .find(ProductVersionFilter::from_product(product_id))
        .await?;

    transaction.commit().await?;

    Ok(Json(versions))
}

/// Adds a version to a product, numbered after its highest one, which becomes the product's current version, the one
/// on sale. A field the body leaves out takes the value of the version on sale until then, or for the first version,
/// no description and a reseller divider of 2.2.
#[utoipa::path(
    post,
    path = "/api/products/{id}/versions",
    tag = "products",
    params(("id" = ProductId, Path, description = "The product's identifier")),
    request_body = NewProductVersion,
    responses(
        (status = CREATED, description = "The created version", body = ProductVersionRecord),
        (status = NOT_FOUND, description = "No product has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, or the product's first version comes without a price", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_product_version(
    State(mut database): State<Database>,
    Path(product_id): Path<ProductId>,
    Json(new): Json<NewProductVersion>,
) -> Result<(StatusCode, Json<ProductVersionRecord>), ErrorResponse> {
    let record = database
        .repository::<ProductVersion>()
        .insert(&(product_id, new))
        .await?;

    Ok((StatusCode::CREATED, Json(record)))
}

/// Reads a version of a product.
#[utoipa::path(
    get,
    path = "/api/products/{id}/versions/{version_id}",
    tag = "products",
    params(
        ("id" = ProductId, Path, description = "The product's identifier"),
        ("version_id" = ProductVersionId, Path, description = "The version's identifier"),
    ),
    responses(
        (status = OK, description = "The version", body = ProductVersionRecord),
        (status = NOT_FOUND, description = "No version of this product has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_product_version(
    State(mut database): State<Database>,
    Path((product_id, id)): Path<(ProductId, ProductVersionId)>,
) -> Result<Json<ProductVersionRecord>, ErrorResponse> {
    let record = database.repository::<ProductVersion>().fetch_of(product_id, id).await?;

    Ok(Json(record))
}

/// Changes the fields the body holds and keeps the others; `null` clears the description. An empty JSON object
/// changes nothing and answers the version as it is.
#[utoipa::path(
    patch,
    path = "/api/products/{id}/versions/{version_id}",
    tag = "products",
    params(
        ("id" = ProductId, Path, description = "The product's identifier"),
        ("version_id" = ProductVersionId, Path, description = "The version's identifier"),
    ),
    request_body = ProductVersionPatch,
    responses(
        (status = OK, description = "The version as saved", body = ProductVersionRecord),
        (status = NOT_FOUND, description = "No version of this product has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_product_version(
    State(mut database): State<Database>,
    Path((product_id, id)): Path<(ProductId, ProductVersionId)>,
    Json(patch): Json<ProductVersionPatch>,
) -> Result<Json<ProductVersionRecord>, ErrorResponse> {
    let mut transaction = database.begin().await?;

    transaction
        .repository::<ProductVersion>()
        .fetch_of(product_id, id)
        .await?;

    let record = transaction.repository::<ProductVersion>().update(id, patch).await?;

    transaction.commit().await?;

    Ok(Json(record))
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
    async fn a_new_version_starts_from_the_one_on_sale_and_goes_on_sale_until_another_is_chosen(pool: PgPool) {
        let app = TestApp::new(pool);
        let ondra = create(
            &app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Ondra" } }),
        )
        .await;
        let product_uri = format!("/api/products/{}", ondra["id"]);
        let versions_uri = format!("{product_uri}/versions");

        assert_eq!(
            ondra["current_version_id"],
            Value::Null,
            "a product starts without a version"
        );

        let (status, error) = app.json("POST", &versions_uri, &json!({})).await;

        assert_eq!(
            status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "a first version needs a price"
        );
        assert_eq!(error["code"], "invalid_input");

        let (status, v1) = app
            .json(
                "POST",
                &versions_uri,
                &json!({ "price": "157.50", "description": "Abat-jour en lin" }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{v1}");
        assert_eq!(
            (&v1["number"], &v1["price"], &v1["reseller_divider"]),
            (&json!(1), &json!("157.50"), &json!("2.2"))
        );

        let (_, product) = app.get(&product_uri).await;

        assert_eq!(product["current_version_id"], v1["id"], "a first version is on sale");

        let (status, v2) = app
            .json("POST", &versions_uri, &json!({ "reseller_divider": "2.5" }))
            .await;

        assert_eq!(status, StatusCode::CREATED, "{v2}");
        assert_eq!(
            (&v2["number"], &v2["price"], &v2["description"]),
            (&json!(2), &json!("157.50"), &json!("Abat-jour en lin")),
            "a new version starts from the one on sale"
        );

        let (_, product) = app.get(&product_uri).await;

        assert_eq!(product["current_version_id"], v2["id"], "a new version goes on sale");

        let (status, v3) = app
            .json("POST", &versions_uri, &json!({ "price": "180", "description": null }))
            .await;

        assert_eq!(status, StatusCode::CREATED, "{v3}");
        assert_eq!(
            (&v3["price"], &v3["reseller_divider"], &v3["description"]),
            (&json!("180"), &json!("2.5"), &Value::Null)
        );

        let (status, chosen) = app
            .json("PATCH", &product_uri, &json!({ "current_version_id": v1["id"] }))
            .await;

        assert_eq!(status, StatusCode::OK, "{chosen}");
        assert_eq!(
            chosen["current_version_id"], v1["id"],
            "choosing a version puts it on sale"
        );

        let (status, list) = app.get(&versions_uri).await;
        let numbers: Vec<_> = list
            .as_array()
            .unwrap()
            .iter()
            .map(|version| version["number"].clone())
            .collect();

        assert_eq!(status, StatusCode::OK);
        assert_eq!(numbers, [json!(1), json!(2), json!(3)]);

        let v1_uri = format!("{versions_uri}/{}", v1["id"]);
        let (status, changed) = app.json("PATCH", &v1_uri, &json!({ "price": "160" })).await;

        assert_eq!(status, StatusCode::OK, "{changed}");
        assert_eq!(changed["price"], "160");
        assert_eq!(
            changed["description"], "Abat-jour en lin",
            "fields left out keep their value"
        );

        let (status, v4) = app.json("POST", &versions_uri, &json!({})).await;

        assert_eq!(status, StatusCode::CREATED, "{v4}");
        assert_eq!(
            (&v4["number"], &v4["price"], &v4["reseller_divider"]),
            (&json!(4), &json!("160"), &json!("2.2")),
            "after going back to v1, a new version starts from v1, not from the highest one"
        );

        let other = create(
            &app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Lumen" } }),
        )
        .await;
        let other_uri = format!("/api/products/{}", other["id"]);
        let (status, error) = app
            .json("PATCH", &other_uri, &json!({ "current_version_id": v1["id"] }))
            .await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
        assert_eq!(
            error["code"], "unknown_reference",
            "the version on sale is one of the product's own"
        );

        for uri in [
            format!("{other_uri}/versions/{}", v1["id"]),
            format!("{other_uri}/versions/{}", v1["id"]),
        ] {
            let (status, _) = app.get(&uri).await;

            assert_eq!(
                status,
                StatusCode::NOT_FOUND,
                "a version is found only under its product"
            );
        }

        let (status, _) = app.get("/api/products/0/versions").await;

        assert_eq!(status, StatusCode::NOT_FOUND, "an unknown product has no versions");

        let (status, _) = app.delete(&product_uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);

        for (status, error) in [app.get(&versions_uri).await, app.get(&v1_uri).await] {
            assert_eq!(status, StatusCode::NOT_FOUND, "deleting a product deletes its versions");
            assert_eq!(error["code"], "not_found");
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
