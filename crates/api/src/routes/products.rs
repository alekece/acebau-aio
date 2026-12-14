//! The products the brand sells, their versions and the versions' files and options.

use acebau_database::{
    Connection, Database, IsolationLevel, Page, PageQuery, Record,
    models::{
        FileId, NewProduct, NewProductVersion, NewProductVersionFile, NewProductVersionOption, Product, ProductId,
        ProductPatch, ProductVersion, ProductVersionFile, ProductVersionFileFilter, ProductVersionFilePatch,
        ProductVersionFilter, ProductVersionId, ProductVersionOption, ProductVersionOptionFilter,
        ProductVersionOptionId, ProductVersionOptionPatch, ProductVersionPatch,
    },
};
use axum::{extract::State, http::StatusCode};

use crate::{files::Files, json::Json, path::Path, query::Query, response::ErrorResponse, routes::crud};

type ProductRecord = Record<Product>;
type ProductPage = Page<Record<Product>>;
type ProductVersionRecord = Record<ProductVersion>;
type ProductVersionFileRecord = Record<ProductVersionFile>;
type ProductVersionOptionRecord = Record<ProductVersionOption>;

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

/// Deletes a product for good, with its versions, their files and their 3D models.
#[utoipa::path(
    delete,
    path = "/api/products/{id}",
    tag = "products",
    params(("id" = ProductId, Path, description = "The product's identifier")),
    responses(
        (status = NO_CONTENT, description = "The product, its versions, their files and their 3D models are deleted"),
        (status = NOT_FOUND, description = "No product has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_product(
    State(mut database): State<Database>,
    State(files): State<Files>,
    Path(id): Path<ProductId>,
) -> Result<StatusCode, ErrorResponse> {
    let removed_file_keys = database
        .repository::<Product>()
        .delete_with_removed_file_keys(id)
        .await?;

    files.discard_unkept(&removed_file_keys).await;

    Ok(StatusCode::NO_CONTENT)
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
    let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;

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
/// no description and a reseller divider of 2.2. With `copy_files`, it starts with copies of the files and the 3D model
/// of the version on sale, sharing their content, which either version can replace without changing the other. With
/// `copy_options`, it starts with copies of the options of the version on sale, with their values.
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

/// Changes the fields the body holds and keeps the others; `null` clears the description or removes the 3D model. A
/// 3D model the version gives up is deleted unless something else holds it. An empty JSON object changes nothing and
/// answers the version as it is.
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
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, the 3D model is not a 3MF, STEP or STL file, or it does not exist (`unknown_reference`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_product_version(
    State(mut database): State<Database>,
    State(files): State<Files>,
    Path((product_id, id)): Path<(ProductId, ProductVersionId)>,
    Json(patch): Json<ProductVersionPatch>,
) -> Result<Json<ProductVersionRecord>, ErrorResponse> {
    let (record, removed_file_keys) = database
        .repository::<ProductVersion>()
        .update_of(product_id, id, patch)
        .await?;

    files.discard_unkept(&removed_file_keys).await;

    Ok(Json(record))
}

/// Lists the files of a product version, by name.
#[utoipa::path(
    get,
    path = "/api/products/{id}/versions/{version_id}/files",
    tag = "products",
    params(
        ("id" = ProductId, Path, description = "The product's identifier"),
        ("version_id" = ProductVersionId, Path, description = "The version's identifier"),
    ),
    responses(
        (status = OK, description = "The version's files by name", body = Vec<ProductVersionFileRecord>),
        (status = NOT_FOUND, description = "No version of this product has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_product_version_files(
    State(mut database): State<Database>,
    Path((product_id, version_id)): Path<(ProductId, ProductVersionId)>,
) -> Result<Json<Vec<ProductVersionFileRecord>>, ErrorResponse> {
    let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;

    transaction
        .repository::<ProductVersion>()
        .fetch_of(product_id, version_id)
        .await?;

    let files = transaction
        .repository::<ProductVersionFile>()
        .find(ProductVersionFileFilter::from_product_version(version_id))
        .await?;

    transaction.commit().await?;

    Ok(Json(files))
}

/// Adds a received file to a product version with its type; a type given by a name the file types lack is added to
/// them.
#[utoipa::path(
    post,
    path = "/api/products/{id}/versions/{version_id}/files",
    tag = "products",
    params(
        ("id" = ProductId, Path, description = "The product's identifier"),
        ("version_id" = ProductVersionId, Path, description = "The version's identifier"),
    ),
    request_body = NewProductVersionFile,
    responses(
        (status = CREATED, description = "The added file", body = ProductVersionFileRecord),
        (status = NOT_FOUND, description = "No version of this product has this identifier", body = ErrorResponse),
        (status = CONFLICT, description = "The file already belongs to a version's list (`name_taken`)", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, or the file does not exist or the type is no file type (`unknown_reference`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn add_product_version_file(
    State(mut database): State<Database>,
    Path((product_id, version_id)): Path<(ProductId, ProductVersionId)>,
    Json(new): Json<NewProductVersionFile>,
) -> Result<(StatusCode, Json<ProductVersionFileRecord>), ErrorResponse> {
    let mut transaction = database.begin().await?;

    transaction
        .repository::<ProductVersion>()
        .fetch_of(product_id, version_id)
        .await?;

    let record = transaction
        .repository::<ProductVersionFile>()
        .insert(&(version_id, new))
        .await?;

    transaction.commit().await?;

    Ok((StatusCode::CREATED, Json(record)))
}

/// Changes the type of a product version's file; a type given by a name the file types lack is added to them.
#[utoipa::path(
    patch,
    path = "/api/products/{id}/versions/{version_id}/files/{file_id}",
    tag = "products",
    params(
        ("id" = ProductId, Path, description = "The product's identifier"),
        ("version_id" = ProductVersionId, Path, description = "The version's identifier"),
        ("file_id" = FileId, Path, description = "The identifier of the version's file"),
    ),
    request_body = ProductVersionFilePatch,
    responses(
        (status = OK, description = "The file as saved", body = ProductVersionFileRecord),
        (status = NOT_FOUND, description = "No version of this product has this identifier, or the version has no such file", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, or the type is no file type (`unknown_reference`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_product_version_file(
    State(mut database): State<Database>,
    Path((product_id, version_id, id)): Path<(ProductId, ProductVersionId, FileId)>,
    Json(patch): Json<ProductVersionFilePatch>,
) -> Result<Json<ProductVersionFileRecord>, ErrorResponse> {
    let record = database
        .repository::<ProductVersionFile>()
        .update_of(product_id, version_id, id, patch)
        .await?;

    Ok(Json(record))
}

/// Removes a file from a product version for good, and deletes it unless something else holds it.
#[utoipa::path(
    delete,
    path = "/api/products/{id}/versions/{version_id}/files/{file_id}",
    tag = "products",
    params(
        ("id" = ProductId, Path, description = "The product's identifier"),
        ("version_id" = ProductVersionId, Path, description = "The version's identifier"),
        ("file_id" = FileId, Path, description = "The identifier of the version's file"),
    ),
    responses(
        (status = NO_CONTENT, description = "The file is removed"),
        (status = NOT_FOUND, description = "No version of this product has this identifier, or the version has no such file", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_product_version_file(
    State(mut database): State<Database>,
    State(files): State<Files>,
    Path((product_id, version_id, id)): Path<(ProductId, ProductVersionId, FileId)>,
) -> Result<StatusCode, ErrorResponse> {
    let removed_file_keys = database
        .repository::<ProductVersionFile>()
        .delete_of(product_id, version_id, id)
        .await?;

    files.discard_unkept(&removed_file_keys).await;

    Ok(StatusCode::NO_CONTENT)
}

/// Lists the options of a product version, those without an attribute first, then from the first added.
#[utoipa::path(
    get,
    path = "/api/products/{id}/versions/{version_id}/options",
    tag = "products",
    params(
        ("id" = ProductId, Path, description = "The product's identifier"),
        ("version_id" = ProductVersionId, Path, description = "The version's identifier"),
    ),
    responses(
        (status = OK, description = "The version's options, those without an attribute first", body = Vec<ProductVersionOptionRecord>),
        (status = NOT_FOUND, description = "No version of this product has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_product_version_options(
    State(mut database): State<Database>,
    Path((product_id, version_id)): Path<(ProductId, ProductVersionId)>,
) -> Result<Json<Vec<ProductVersionOptionRecord>>, ErrorResponse> {
    let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;

    transaction
        .repository::<ProductVersion>()
        .fetch_of(product_id, version_id)
        .await?;

    let options = transaction
        .repository::<ProductVersionOption>()
        .find(ProductVersionOptionFilter::from_product_version(version_id))
        .await?;

    transaction.commit().await?;

    Ok(Json(options))
}

/// Adds an option to a product version: an attribute, under its name or a name of its own, with the values it uses.
#[utoipa::path(
    post,
    path = "/api/products/{id}/versions/{version_id}/options",
    tag = "products",
    params(
        ("id" = ProductId, Path, description = "The product's identifier"),
        ("version_id" = ProductVersionId, Path, description = "The version's identifier"),
    ),
    request_body = NewProductVersionOption,
    responses(
        (status = CREATED, description = "The added option", body = ProductVersionOptionRecord),
        (status = NOT_FOUND, description = "No version of this product has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, the attribute is built in, a value is none of the attribute's or is repeated, or the attribute does not exist (`unknown_reference`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn add_product_version_option(
    State(mut database): State<Database>,
    Path((product_id, version_id)): Path<(ProductId, ProductVersionId)>,
    Json(new): Json<NewProductVersionOption>,
) -> Result<(StatusCode, Json<ProductVersionOptionRecord>), ErrorResponse> {
    let mut transaction = database.begin().await?;

    transaction
        .repository::<ProductVersion>()
        .fetch_of(product_id, version_id)
        .await?;

    let record = transaction
        .repository::<ProductVersionOption>()
        .insert(&(version_id, new))
        .await?;

    transaction.commit().await?;

    Ok((StatusCode::CREATED, Json(record)))
}

/// Changes the fields the body holds and keeps the others; `null` gives the option back its attribute's name.
/// Choosing another attribute without values leaves the option without values.
#[utoipa::path(
    patch,
    path = "/api/products/{id}/versions/{version_id}/options/{option_id}",
    tag = "products",
    params(
        ("id" = ProductId, Path, description = "The product's identifier"),
        ("version_id" = ProductVersionId, Path, description = "The version's identifier"),
        ("option_id" = ProductVersionOptionId, Path, description = "The option's identifier"),
    ),
    request_body = ProductVersionOptionPatch,
    responses(
        (status = OK, description = "The option as saved", body = ProductVersionOptionRecord),
        (status = NOT_FOUND, description = "No version of this product has this identifier, or the version has no such option", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, the option would have neither an attribute nor a name, the attribute is built in, a value is none of the attribute's or is repeated, or the attribute does not exist (`unknown_reference`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_product_version_option(
    State(mut database): State<Database>,
    Path((product_id, version_id, id)): Path<(ProductId, ProductVersionId, ProductVersionOptionId)>,
    Json(patch): Json<ProductVersionOptionPatch>,
) -> Result<Json<ProductVersionOptionRecord>, ErrorResponse> {
    let record = database
        .repository::<ProductVersionOption>()
        .update_of(product_id, version_id, id, patch)
        .await?;

    Ok(Json(record))
}

/// Deletes an option of a product version for good.
#[utoipa::path(
    delete,
    path = "/api/products/{id}/versions/{version_id}/options/{option_id}",
    tag = "products",
    params(
        ("id" = ProductId, Path, description = "The product's identifier"),
        ("version_id" = ProductVersionId, Path, description = "The version's identifier"),
        ("option_id" = ProductVersionOptionId, Path, description = "The option's identifier"),
    ),
    responses(
        (status = NO_CONTENT, description = "The option is deleted"),
        (status = NOT_FOUND, description = "No version of this product has this identifier, or the version has no such option", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_product_version_option(
    State(mut database): State<Database>,
    Path((product_id, version_id, id)): Path<(ProductId, ProductVersionId, ProductVersionOptionId)>,
) -> Result<StatusCode, ErrorResponse> {
    database
        .repository::<ProductVersionOption>()
        .delete_of(product_id, version_id, id)
        .await?;

    Ok(StatusCode::NO_CONTENT)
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

    /// The start of a 3MF file, which is a ZIP archive.
    const MODEL: &[u8] = b"PK\x03\x04\x14\x00\x00\x00\x08\x003D/3dmodel.model";

    /// Uploads a file named `name` holding `content`, checking it is received, and returns its identifier.
    async fn upload(app: &TestApp, name: &str, content: &[u8]) -> Value {
        let (status, file) = app.upload("POST", "/api/files", name, content).await;

        assert_eq!(status, StatusCode::CREATED, "{file}");

        file["id"].clone()
    }

    /// The content of the file `file_id`, checking it downloads.
    async fn content(app: &TestApp, file_id: &Value) -> Vec<u8> {
        let (status, _, content) = app.download(&format!("/api/files/{file_id}/content")).await;

        assert_eq!(status, StatusCode::OK);

        content
    }

    /// « Lampe Ondra » with its first version, holding a 3MF model and a notice: the product's URI, the version's and
    /// the version's file.
    async fn lampe_ondra_with_files(app: &TestApp) -> (String, String, Value) {
        let product = create(
            app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Ondra" } }),
        )
        .await;
        let product_uri = format!("/api/products/{}", product["id"]);
        let (status, v1) = app
            .json("POST", &format!("{product_uri}/versions"), &json!({ "price": "120" }))
            .await;

        assert_eq!(status, StatusCode::CREATED, "{v1}");

        let v1_uri = format!("{product_uri}/versions/{}", v1["id"]);
        let model = upload(app, "Lampe Ondra.3mf", MODEL).await;
        let (status, v1) = app.json("PATCH", &v1_uri, &json!({ "model_file_id": model })).await;

        assert_eq!(status, StatusCode::OK, "{v1}");
        assert_eq!(v1["model_file_id"], model);

        let notice = upload(app, "Notice Ondra.pdf", b"%PDF notice").await;
        let (status, file) = app
            .json(
                "POST",
                &format!("{v1_uri}/files"),
                &json!({ "file_id": notice, "file_type": { "name": "Notice" } }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{file}");
        assert_eq!(file["id"], notice);

        (product_uri, v1_uri, file)
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_new_version_keeps_copies_of_the_files_and_the_model_of_the_one_on_sale(pool: PgPool) {
        let app = TestApp::new(pool);
        let (product_uri, v1_uri, notice) = lampe_ondra_with_files(&app).await;
        let (_, v1) = app.get(&v1_uri).await;

        assert_eq!(entries(&app, "file_type").await, [json!(["Notice", null, 1])]);

        let (status, v2) = app
            .json(
                "POST",
                &format!("{product_uri}/versions"),
                &json!({ "copy_files": true }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{v2}");
        assert_ne!(v2["model_file_id"], v1["model_file_id"], "the model is a copy");
        assert_eq!(
            content(&app, &v2["model_file_id"]).await,
            MODEL,
            "the copied model downloads unchanged"
        );

        let (status, v2_files) = app.get(&format!("{product_uri}/versions/{}/files", v2["id"])).await;
        let copied_notice = &v2_files[0];

        assert_eq!(status, StatusCode::OK, "{v2_files}");
        assert_eq!(v2_files.as_array().unwrap().len(), 1);
        assert_eq!(copied_notice["file_type_id"], notice["file_type_id"]);
        assert_ne!(copied_notice["id"], notice["id"], "the notice is a copy");
        assert_eq!(content(&app, &copied_notice["id"]).await, b"%PDF notice");
        assert_eq!(
            entries(&app, "file_type").await,
            [json!(["Notice", null, 2])],
            "the copied notice counts one more use of its type"
        );

        let (status, _) = app
            .upload(
                "PUT",
                &format!("/api/files/{}/content", copied_notice["id"]),
                "Notice Ondra v2.pdf",
                b"%PDF notice v2",
            )
            .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            content(&app, &notice["id"]).await,
            b"%PDF notice",
            "replacing a copy leaves the version it came from unchanged"
        );

        let (status, v3) = app.json("POST", &format!("{product_uri}/versions"), &json!({})).await;
        let (_, v3_files) = app.get(&format!("{product_uri}/versions/{}/files", v3["id"])).await;

        assert_eq!(status, StatusCode::CREATED, "{v3}");
        assert_eq!(
            v3["model_file_id"],
            Value::Null,
            "a version starts without files by default"
        );
        assert_eq!(v3_files, json!([]));
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_model_is_a_3d_model_and_files_are_reached_through_their_own_version(pool: PgPool) {
        let app = TestApp::new(pool);
        let (_, v1_uri, notice) = lampe_ondra_with_files(&app).await;
        let (_, v1) = app.get(&v1_uri).await;
        let notice_uri = format!("{v1_uri}/files/{}", notice["id"]);
        let model_id = v1["model_file_id"].clone();
        let model_uri = format!("/api/files/{model_id}/content");

        let (status, error) = app.upload("PUT", &model_uri, "Lampe Ondra.pdf", b"%PDF").await;

        assert_eq!(
            status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "a model cannot be renamed to a PDF: {error}"
        );
        assert_eq!(content(&app, &model_id).await, MODEL, "the model is unchanged");

        let (status, replaced) = app.upload("PUT", &model_uri, "Lampe Ondra.stl", b"solid").await;

        assert_eq!(status, StatusCode::OK, "{replaced}");
        assert_eq!(content(&app, &model_id).await, b"solid");

        let (status, error) = app
            .json("PATCH", &v1_uri, &json!({ "model_file_id": notice["id"] }))
            .await;

        assert_eq!(
            status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "a PDF is no 3D model: {error}"
        );

        let (status, error) = app.json("PATCH", &v1_uri, &json!({ "model_file_id": 999_999 })).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "unknown_reference", "{error}");

        let other = create(
            &app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Lumen" } }),
        )
        .await;
        let elsewhere = format!(
            "/api/products/{}/versions/{}/files/{}",
            other["id"], v1["id"], notice["id"]
        );

        assert_eq!(
            app.json("PATCH", &elsewhere, &json!({ "file_type": { "name": "Visuel" } }))
                .await
                .0,
            StatusCode::NOT_FOUND,
            "a file is reached only through its own product's version"
        );

        let (status, retyped) = app
            .json("PATCH", &notice_uri, &json!({ "file_type": { "name": "Visuel" } }))
            .await;

        assert_eq!(status, StatusCode::OK, "{retyped}");
        assert_eq!(
            entries(&app, "file_type").await,
            [json!(["Notice", null, 0]), json!(["Visuel", null, 1])],
            "a new type name grows the file types"
        );

        let file_types = app.referential("file_type").await;
        let (status, uses) = app
            .get(&format!("{file_types}/entries/{}/uses", retyped["file_type_id"]))
            .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            uses,
            json!([{ "item": "product_version_file", "item_id": notice["id"], "name": "Notice Ondra.pdf" }])
        );

        let (status, _) = app
            .delete(&format!("{file_types}/entries/{}", retyped["file_type_id"]))
            .await;
        let (_, files) = app.get(&format!("{v1_uri}/files")).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(
            files[0]["file_type_id"],
            Value::Null,
            "a deleted type empties its files' type"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_file_belongs_to_one_version_only(pool: PgPool) {
        let app = TestApp::new(pool);
        let (product_uri, v1_uri, notice) = lampe_ondra_with_files(&app).await;
        let (status, v2) = app.json("POST", &format!("{product_uri}/versions"), &json!({})).await;

        assert_eq!(status, StatusCode::CREATED, "{v2}");

        let same_version = app
            .json(
                "POST",
                &format!("{v1_uri}/files"),
                &json!({ "file_id": notice["id"], "file_type": { "name": "Notice" } }),
            )
            .await;
        let other_version = app
            .json(
                "POST",
                &format!("{product_uri}/versions/{}/files", v2["id"]),
                &json!({ "file_id": notice["id"], "file_type": { "name": "Notice" } }),
            )
            .await;

        for (status, error) in [same_version, other_version] {
            assert_eq!(status, StatusCode::CONFLICT, "{error}");
            assert_eq!(error["code"], "name_taken", "{error}");
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn removing_a_file_a_model_or_a_product_deletes_the_files(pool: PgPool) {
        let app = TestApp::new(pool);
        let (product_uri, v1_uri, notice) = lampe_ondra_with_files(&app).await;
        let notice_uri = format!("{v1_uri}/files/{}", notice["id"]);
        let (_, v1) = app.get(&v1_uri).await;

        let (status, _) = app.delete(&notice_uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(
            app.get(&format!("/api/files/{}", notice["id"])).await.0,
            StatusCode::NOT_FOUND,
            "a removed file is deleted"
        );

        let (status, without_model) = app.json("PATCH", &v1_uri, &json!({ "model_file_id": null })).await;

        assert_eq!(status, StatusCode::OK, "{without_model}");
        assert_eq!(
            app.get(&format!("/api/files/{}", v1["model_file_id"])).await.0,
            StatusCode::NOT_FOUND,
            "a removed model is deleted"
        );

        let model = upload(&app, "Lampe Ondra.step", b"ISO-10303-21;").await;
        let (status, _) = app.json("PATCH", &v1_uri, &json!({ "model_file_id": model })).await;

        assert_eq!(status, StatusCode::OK, "a STEP file is a 3D model");

        let (status, _) = app.delete(&product_uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(
            app.get(&format!("/api/files/{model}")).await.0,
            StatusCode::NOT_FOUND,
            "deleting a product deletes its versions' models"
        );
        assert_eq!(
            std::fs::read_dir(app.storage_dir()).unwrap().count(),
            0,
            "with their contents"
        );
    }

    /// Creates the attribute `name` of shape `shape` with the values `values`: its URI, its identifier and the values.
    async fn attribute(app: &TestApp, name: &str, shape: &str, values: &[&str]) -> (String, Value, Vec<Value>) {
        let (status, attribute) = app
            .json("POST", "/api/referentials", &json!({ "name": name, "shape": shape }))
            .await;

        assert_eq!(status, StatusCode::CREATED, "{attribute}");

        let uri = format!("/api/referentials/{}", attribute["id"]);
        let mut entries = Vec::new();

        for value in values {
            let (status, entry) = app
                .json("POST", &format!("{uri}/entries"), &json!({ "name": value }))
                .await;

            assert_eq!(status, StatusCode::CREATED, "{entry}");
            entries.push(entry);
        }

        (uri, attribute["id"].clone(), entries)
    }

    /// Creates the product `product` with a first version: the URI of its versions and of that version.
    async fn with_version(app: &TestApp, product: Value) -> (String, String) {
        let product = create(app, product).await;
        let versions_uri = format!("/api/products/{}/versions", product["id"]);
        let (status, version) = app.json("POST", &versions_uri, &json!({ "price": "120" })).await;

        assert_eq!(status, StatusCode::CREATED, "{version}");

        let version_uri = format!("{versions_uri}/{}", version["id"]);

        (versions_uri, version_uri)
    }

    /// Adds the option `new` to the version at `version_uri`, checking it is added, and returns it.
    async fn add_option(app: &TestApp, version_uri: &str, new: Value) -> Value {
        let (status, option) = app.json("POST", &format!("{version_uri}/options"), &new).await;

        assert_eq!(status, StatusCode::CREATED, "{option}");

        option
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn options_use_attributes_under_their_own_names_and_outlive_a_deleted_attribute(pool: PgPool) {
        let app = TestApp::new(pool);
        let (taille_uri, taille, sizes) = attribute(&app, "Taille", "code", &["M", "L"]).await;
        let (couleur_uri, couleur, colours) = attribute(&app, "Couleur", "colour", &["Café", "Blé", "Lin"]).await;
        let [cafe, ble, lin] = [&colours[0], &colours[1], &colours[2]];
        let (_, lampe) = with_version(
            &app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Ondra" } }),
        )
        .await;
        let (_, applique) = with_version(
            &app,
            json!({ "category": { "name": "Applique" }, "collection": { "name": "Ondra" } }),
        )
        .await;

        let size = add_option(
            &app,
            &lampe,
            json!({ "referential_id": taille, "value_ids": [sizes[0]["id"], sizes[1]["id"]] }),
        )
        .await;
        let socle = add_option(
            &app,
            &lampe,
            json!({ "referential_id": couleur, "name": "Couleur du socle", "value_ids": [lin["id"], cafe["id"]] }),
        )
        .await;
        let abat_jour = add_option(
            &app,
            &lampe,
            json!({ "referential_id": couleur, "name": "Couleur de l'abat-jour", "value_ids": [ble["id"]] }),
        )
        .await;
        let applique_couleur = add_option(
            &app,
            &applique,
            json!({ "referential_id": couleur, "value_ids": [cafe["id"]] }),
        )
        .await;

        assert_eq!(
            (&size["name"], &size["referential_id"]),
            (&Value::Null, &taille),
            "an option takes its attribute's name"
        );
        assert_eq!(
            socle["value_ids"],
            json!([cafe["id"], lin["id"]]),
            "values follow the attribute's order"
        );
        assert_eq!(abat_jour["referential_id"], socle["referential_id"]);

        let cafe_uri = format!("{couleur_uri}/entries/{}", cafe["id"]);
        let (_, read_cafe) = app.get(&cafe_uri).await;
        let (status, cafe_uses) = app.get(&format!("{cafe_uri}/uses")).await;

        assert_eq!(status, StatusCode::OK, "{cafe_uses}");
        assert_eq!((&read_cafe["code"], &read_cafe["uses"]), (&json!("CA"), &json!(2)));
        assert_eq!(
            cafe_uses,
            json!([
                { "item": "product_version_option", "item_id": applique_couleur["id"], "name": "Applique Ondra v1 · Couleur" },
                { "item": "product_version_option", "item_id": socle["id"], "name": "Lampe Ondra v1 · Couleur du socle" },
            ]),
            "both products use Café"
        );

        let (status, _) = app.json("PATCH", &taille_uri, &json!({ "name": "Dimension" })).await;
        let (_, taille_uses) = app.get(&format!("{taille_uri}/uses")).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            taille_uses,
            json!([{ "item": "product_version_option", "item_id": size["id"], "name": "Lampe Ondra v1 · Dimension" }]),
            "renaming an attribute renames it in products"
        );

        let (status, _) = app.delete(&taille_uri).await;
        let (_, options) = app.get(&format!("{lampe}/options")).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(
            options[0],
            json!({
                "id": size["id"],
                "product_version_id": size["product_version_id"],
                "referential_id": null,
                "name": "Dimension",
                "value_ids": [],
            }),
            "the option stays first, under its name, without its attribute or its deleted values"
        );

        let (status, rechosen) = app
            .json(
                "PATCH",
                &format!("{lampe}/options/{}", size["id"]),
                &json!({ "referential_id": couleur, "value_ids": [lin["id"]] }),
            )
            .await;

        assert_eq!(status, StatusCode::OK, "{rechosen}");
        assert_eq!(rechosen["value_ids"], json!([lin["id"]]));
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn options_keep_to_their_attribute_and_their_own_version(pool: PgPool) {
        let app = TestApp::new(pool);
        let (_, couleur, colours) = attribute(&app, "Couleur", "colour", &["Café"]).await;
        let (_, taille, sizes) = attribute(&app, "Taille", "code", &["M"]).await;
        let (_, lampe) = with_version(
            &app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Ondra" } }),
        )
        .await;
        let (_, collections) = app.get(&app.referential("collection").await).await;
        let collections = &collections["id"];

        for (new, code) in [
            (json!({ "referential_id": collections }), "invalid_input"),
            (
                json!({ "referential_id": couleur, "value_ids": [sizes[0]["id"]] }),
                "invalid_input",
            ),
            (
                json!({ "referential_id": couleur, "value_ids": [colours[0]["id"], colours[0]["id"]] }),
                "invalid_input",
            ),
            (json!({ "referential_id": 999_999 }), "unknown_reference"),
            (
                json!({ "referential_id": 999_999, "value_ids": [colours[0]["id"]] }),
                "unknown_reference",
            ),
        ] {
            let (status, error) = app.json("POST", &format!("{lampe}/options"), &new).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{new}");
            assert_eq!(error["code"], code, "{new}: {error}");
        }

        let option = add_option(
            &app,
            &lampe,
            json!({ "referential_id": taille, "value_ids": [sizes[0]["id"]] }),
        )
        .await;
        let option_uri = format!("{lampe}/options/{}", option["id"]);
        let (status, recoloured) = app
            .json("PATCH", &option_uri, &json!({ "referential_id": couleur }))
            .await;

        assert_eq!(status, StatusCode::OK, "{recoloured}");
        assert_eq!(
            recoloured["value_ids"],
            json!([]),
            "another attribute starts without values"
        );

        let (_, other) = with_version(
            &app,
            json!({ "category": { "name": "Applique" }, "collection": { "name": "Ondra" } }),
        )
        .await;
        let elsewhere = format!("{other}/options/{}", option["id"]);

        assert_eq!(
            app.json("PATCH", &elsewhere, &json!({ "name": "Teinte" })).await.0,
            StatusCode::NOT_FOUND
        );
        assert_eq!(app.delete(&elsewhere).await.0, StatusCode::NOT_FOUND);

        let (status, _) = app.delete(&option_uri).await;
        let (_, options) = app.get(&format!("{lampe}/options")).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(options, json!([]));
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_new_version_can_start_from_the_options_of_the_one_on_sale(pool: PgPool) {
        let app = TestApp::new(pool);
        let (_, couleur, colours) = attribute(&app, "Couleur", "colour", &["Café", "Blé"]).await;
        let (versions_uri, v1) = with_version(
            &app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Ondra" } }),
        )
        .await;
        let socle = add_option(
            &app,
            &v1,
            json!({ "referential_id": couleur, "name": "Couleur du socle", "value_ids": [colours[1]["id"]] }),
        )
        .await;

        let (status, v2) = app.json("POST", &versions_uri, &json!({ "copy_options": true })).await;
        let (_, copied) = app.get(&format!("{versions_uri}/{}/options", v2["id"])).await;

        assert_eq!(status, StatusCode::CREATED, "{v2}");
        assert_eq!(copied.as_array().unwrap().len(), 1);
        assert_ne!(copied[0]["id"], socle["id"]);
        assert_eq!(
            (
                &copied[0]["referential_id"],
                &copied[0]["name"],
                &copied[0]["value_ids"]
            ),
            (&socle["referential_id"], &socle["name"], &socle["value_ids"]),
            "the copy keeps the attribute, the name and the values"
        );

        let (_, v3) = app.json("POST", &versions_uri, &json!({})).await;
        let (_, none) = app.get(&format!("{versions_uri}/{}/options", v3["id"])).await;

        assert_eq!(none, json!([]), "a version starts without options by default");
    }
}
