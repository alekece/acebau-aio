//! The products the brand sells, their versions, the versions' files, options and variants, and the variants'
//! recipes, what they cost to make and the margins they leave.

use acebau_database::{
    Connection, Database, DeletionImpact, Error, IsolationLevel, Page, PageQuery, Record,
    models::{
        Collections, Filament, FileField, FileId, FileTypes, Material, NewProduct, NewProductVariant,
        NewProductVersion, NewProductVersionFile, NewProductVersionOption, NewRecipeLine, PriceInput,
        PrintedPieceVersion, Product, ProductCategories, ProductId, ProductPatch, ProductVariant, ProductVariantCopy,
        ProductVariantError, ProductVariantFilter, ProductVariantId, ProductVariantPatch, ProductVariantValue,
        ProductVersion, ProductVersionFile, ProductVersionFileFilter, ProductVersionFilePatch, ProductVersionFilter,
        ProductVersionId, ProductVersionOption, ProductVersionOptionFilter, ProductVersionOptionId,
        ProductVersionOptionPatch, ProductVersionOptionsExt, ProductVersionPatch, PublicPrice, RecipeElement,
        RecipeLine, RecipeLineFilter, RecipeLineId, RecipeLinePatch, ReferentialEntry, ReferentialEntryRef,
        ReferentialEntryRefSchema, SkuPreview,
    },
    types::{NonBlank, SkuBuilder, SkuPattern},
    views::{
        ProductVariantCost, ProductVariantCostFilter, ProductVariantFigures, ProductVariantFiguresFilter,
        ProductVersionFigures, ProductVersionFiguresFilter, RecipeCostPreview, SkuSpec, SkuSpecFilter, SuggestedPrice,
    },
};
use axum::{extract::State, http::StatusCode};
use serde::Deserialize;
use utoipa::ToSchema;

use crate::{
    file::FileLibrary,
    json::Json,
    path::Path,
    query::{Query, Replacement},
    response::ErrorResponse,
};

type ProductRecord = Record<Product>;
type ProductPage = Page<Record<Product>>;
type ProductVersionRecord = Record<ProductVersion>;
type ProductVersionOptionRecord = Record<ProductVersionOption>;
type ProductVariantRecord = Record<ProductVariant>;
type RecipeLineRecord = Record<RecipeLine>;

/// A library file identified within a product version, with its purpose on that version.
#[derive(serde::Serialize, ToSchema)]
pub struct ProductVersionFileRecord {
    id: FileId,
    product_version_id: ProductVersionId,
    #[schema(value_type = Option<acebau_database::models::ReferentialEntryId>)]
    file_type_id: Option<acebau_database::models::ReferentialEntryId<FileTypes>>,
}

impl From<Record<ProductVersionFile>> for ProductVersionFileRecord {
    fn from(file: Record<ProductVersionFile>) -> Self {
        Self {
            id: file.file_id,
            product_version_id: file.product_version_id,
            file_type_id: file.file_type_id,
        }
    }
}

/// A variant request with at most one public price, including or excluding VAT.
#[derive(Deserialize, ToSchema)]
pub struct WithPrice<T> {
    #[serde(flatten)]
    fields: T,
    #[serde(flatten)]
    input: PriceInput,
}

/// The variant whose recipe to copy. Omit for an empty recipe.
#[derive(Deserialize, ToSchema)]
pub struct StartingRecipe {
    copy_recipe_from: Option<ProductVariantId>,
}

/// The values of a variant whose SKU to preview, the pattern to make it from, and the variant to leave out of the
/// checks.
#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize, ToSchema)]
pub struct SkuPreviewRequest {
    /// The variant's values, at most one of each option of the version that uses values.
    pub values: Vec<ProductVariantValue>,
    /// The pattern to make the SKU from instead of the settings' one.
    #[serde(default)]
    pub pattern: Option<SkuPattern>,
    /// A variant of the version whose values and SKU the checks leave out, such as the one these values are for.
    #[serde(default)]
    pub excluded_variant_id: Option<ProductVariantId>,
}

/// The fields of a product to change; a field left out keeps its value, and `null` clears the name with its code.
#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize, ToSchema)]
#[schema(as = ProductPatch)]
pub struct ProductPatchRequest {
    /// Its category, as [`NewProduct::category`] gives it.
    #[serde(default, deserialize_with = "serde_with::rust::unwrap_or_skip::deserialize")]
    #[schema(nullable = false, value_type = Option<ReferentialEntryRefSchema>)]
    pub category: Option<ReferentialEntryRef<ProductCategories>>,
    /// Its collection, as [`NewProduct::collection`] gives it.
    #[serde(default, deserialize_with = "serde_with::rust::unwrap_or_skip::deserialize")]
    #[schema(nullable = false, value_type = Option<ReferentialEntryRefSchema>)]
    pub collection: Option<ReferentialEntryRef<Collections>>,
    /// Its own name. A renamed product keeps its code; a product given its first name gets one.
    #[serde(default, with = "serde_with::rust::double_option")]
    #[schema(nullable = true)]
    pub name: Option<Option<NonBlank>>,
    /// One of the product's versions, which becomes current.
    #[serde(default, deserialize_with = "serde_with::rust::unwrap_or_skip::deserialize")]
    #[schema(nullable = false)]
    pub current_version_id: Option<ProductVersionId>,
}

/// The fields of a product version's file to change; a field left out keeps its value.
#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize, ToSchema)]
#[schema(as = ProductVersionFilePatch)]
pub struct ProductVersionFilePatchRequest {
    /// Another library file to link in place of this one, keeping its purpose.
    #[serde(default, deserialize_with = "serde_with::rust::unwrap_or_skip::deserialize")]
    #[schema(nullable = false)]
    pub file_id: Option<FileId>,
    /// Its attachment classification, as [`NewProductVersionFile::file_type`] gives it.
    #[serde(default, deserialize_with = "serde_with::rust::unwrap_or_skip::deserialize")]
    #[schema(nullable = false, value_type = Option<ReferentialEntryRefSchema>)]
    pub file_type: Option<ReferentialEntryRef<FileTypes>>,
}

/// Converts a proposed public price at the current VAT rate without saving it.
/// Give either `price` excluding VAT or `price_including_vat`. A cleared price has neither amount.
#[utoipa::path(
    post,
    path = "/api/products/price-preview",
    tag = "products",
    request_body = PriceInput,
    responses(
        (status = OK, description = "Both public prices", body = PublicPrice),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, both prices were given or the amount is out of range", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn preview_product_price(
    State(mut database): State<Database>,
    Json(input): Json<PriceInput>,
) -> Result<Json<PublicPrice>, ErrorResponse> {
    let price = input.resolve(&mut database).await?;

    Ok(Json(price.unwrap_or_default()))
}

/// Suggests a public price excluding VAT for a starting recipe without saving a variant.
/// Supply one proposed public price to see its difference from the suggestion.
#[utoipa::path(
    post, path = "/api/products/{product_id}/versions/{product_version_id}/suggested-price-preview", tag = "products",
    params(("product_id" = ProductId, Path, description = "The product's identifier"), ("product_version_id" = ProductVersionId, Path, description = "The version's identifier")),
    request_body = WithPrice<StartingRecipe>,
    responses(
        (status = OK, description = "The suggested price or why it is unavailable", body = SuggestedPrice),
        (status = NOT_FOUND, description = "Unknown version for this product or unknown recipe source", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid recipe source identifier or public price", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    )
)]
pub async fn preview_suggested_price(
    State(mut database): State<Database>,
    Path((product_id, version_id)): Path<(ProductId, ProductVersionId)>,
    Json(WithPrice { fields, input }): Json<WithPrice<StartingRecipe>>,
) -> Result<Json<SuggestedPrice>, ErrorResponse> {
    let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;

    let version = transaction
        .repository::<ProductVersion>()
        .child(product_id)
        .expand()
        .fetch_by_id(version_id)
        .await?;

    let price = input.resolve(&mut transaction).await?.unwrap_or_default();

    let suggestion = transaction
        .view::<ProductVariantCost>()
        .preview_suggested_price(&version, fields.copy_recipe_from, price)
        .await?;

    transaction.commit().await?;

    Ok(Json(suggestion))
}

/// Prices a proposed recipe element in the version's environment without saving it.
#[utoipa::path(
    post, path = "/api/products/{product_id}/versions/{product_version_id}/recipe-cost-preview", tag = "products",
    params(("product_id" = ProductId, Path, description = "The product's identifier"), ("product_version_id" = ProductVersionId, Path, description = "The version's identifier")),
    request_body = RecipeElement,
    responses(
        (status = OK, description = "What the element costs or why it has no cost", body = RecipeCostPreview),
        (status = NOT_FOUND, description = "The version does not belong to this product or a referenced element does not exist", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The recipe element is malformed or its quantity is not positive", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    )
)]
pub async fn preview_recipe_cost(
    State(mut database): State<Database>,
    Path((product_id, version_id)): Path<(ProductId, ProductVersionId)>,
    Json(element): Json<RecipeElement>,
) -> Result<Json<RecipeCostPreview>, ErrorResponse> {
    let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;

    let version = transaction
        .repository::<ProductVersion>()
        .child(product_id)
        .fetch_by_id(version_id)
        .await?;

    match element {
        RecipeElement::Material { material_id, .. } => {
            transaction.repository::<Material>().ensure_exists(material_id).await?
        }
        RecipeElement::PrintedPiece {
            printed_piece_id,
            printed_piece_version_id,
            filament_id,
            ..
        } => {
            transaction
                .repository::<PrintedPieceVersion>()
                .child(printed_piece_id)
                .fetch_by_id(printed_piece_version_id)
                .await?;
            transaction.repository::<Filament>().ensure_exists(filament_id).await?;
        }
    }

    let preview = transaction
        .view::<ProductVariantCost>()
        .preview(element, version.environment_id)
        .await?;

    transaction.commit().await?;

    Ok(Json(preview))
}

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
    State(mut database): State<Database>,
    Query(query): Query<PageQuery>,
) -> Result<Json<ProductPage>, ErrorResponse> {
    Ok(Json(database.repository::<Product>().fetch_page(query).await?))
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
    State(mut database): State<Database>,
    Json(new): Json<NewProduct>,
) -> Result<(StatusCode, Json<ProductRecord>), ErrorResponse> {
    let record = database.repository::<Product>().insert(&new).await?;

    Ok((StatusCode::CREATED, Json(record)))
}

/// Reads a product.
#[utoipa::path(
    get,
    path = "/api/products/{product_id}",
    tag = "products",
    params(("product_id" = ProductId, Path, description = "The product's identifier")),
    responses(
        (status = OK, description = "The product", body = ProductRecord),
        (status = NOT_FOUND, description = "No product has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_product(
    State(mut database): State<Database>,
    Path(product_id): Path<ProductId>,
) -> Result<Json<ProductRecord>, ErrorResponse> {
    Ok(Json(database.repository::<Product>().fetch_by_id(product_id).await?))
}

/// Changes the fields the body holds and keeps the others; `null` clears the name and its code. A category or a
/// collection given by a name its referential lacks joins it with the change. A renamed product keeps its code, and a
/// product given its first name gets one. `current_version_id` chooses, among the product's versions, its current
/// one. An empty JSON object changes nothing and answers the product as it is.
#[utoipa::path(
    patch,
    path = "/api/products/{product_id}",
    tag = "products",
    params(("product_id" = ProductId, Path, description = "The product's identifier")),
    request_body = ProductPatchRequest,
    responses(
        (status = OK, description = "The product as saved", body = ProductRecord),
        (status = NOT_FOUND, description = "No product has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, such as a name with no letter to make a code from, or the category is no product category, the collection no collection or the current version none of the product's (`unknown_reference`)", body = ErrorResponse),
        (status = CONFLICT, description = "Another product has this category, collection and name", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_product(
    State(mut database): State<Database>,
    Path(product_id): Path<ProductId>,
    Json(patch): Json<ProductPatchRequest>,
) -> Result<Json<ProductRecord>, ErrorResponse> {
    let mut transaction = database.begin().await?;

    transaction.repository::<Product>().ensure_exists(product_id).await?;

    let category_id = match patch.category {
        Some(term) => Some(transaction.repository::<ReferentialEntry>().resolve(&term).await?),
        None => None,
    };

    let collection_id = match patch.collection {
        Some(term) => Some(transaction.repository::<ReferentialEntry>().resolve(&term).await?),
        None => None,
    };

    let patch = ProductPatch {
        category_id,
        collection_id,
        name: patch.name,
        current_version_id: patch.current_version_id,
    };

    let record = transaction.repository::<Product>().patch(product_id, patch).await?;

    transaction.commit().await?;

    Ok(Json(record))
}

/// Lists what deleting a product deletes with it: its versions, which are part of it, each taking its variants.
#[utoipa::path(
    get,
    path = "/api/products/{product_id}/deletion-impact",
    tag = "products",
    params(("product_id" = ProductId, Path, description = "The product's identifier")),
    responses(
        (status = OK, description = "What deleting the product deletes with it, by kind then label", body = Vec<DeletionImpact>),
        (status = NOT_FOUND, description = "No product has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_product_deletion_impact(
    State(mut database): State<Database>,
    Path(product_id): Path<ProductId>,
) -> Result<Json<Vec<DeletionImpact>>, ErrorResponse> {
    let impacts = database.repository::<Product>().deletion_impact(product_id).await?;

    Ok(Json(impacts))
}

/// Deletes a product for good, with its versions and their variants and recipes.
#[utoipa::path(
    delete,
    path = "/api/products/{product_id}",
    tag = "products",
    params(("product_id" = ProductId, Path, description = "The product's identifier")),
    responses(
        (status = NO_CONTENT, description = "The product, its versions and their variants and recipes are deleted"),
        (status = NOT_FOUND, description = "No product has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_product(
    State(mut database): State<Database>,
    Path(product_id): Path<ProductId>,
) -> Result<StatusCode, ErrorResponse> {
    database.repository::<Product>().delete(product_id).await?;

    Ok(StatusCode::NO_CONTENT)
}

/// Lists the versions of a product by number.
#[utoipa::path(
    get,
    path = "/api/products/{product_id}/versions",
    tag = "products",
    params(("product_id" = ProductId, Path, description = "The product's identifier")),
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

/// Adds a version to a product, numbered one more than the last number the product gave, which becomes its current
/// version. A field the body leaves out takes the value of the current version until then, or for the first version,
/// no description, a reseller divider of 2.2 and, when there is exactly one environment, that one. With `copy_files`,
/// it links the same files and assembled model as the current version. With `copy_options`, it starts with copies of the options of the
/// current version, with their values. With `copy_variants`, it starts with copies of the variants of the current
/// version, which keep their SKUs and their recipes, along with copies of its options whose values they take, and their
/// links to the same photos.
#[utoipa::path(
    post,
    path = "/api/products/{product_id}/versions",
    tag = "products",
    params(("product_id" = ProductId, Path, description = "The product's identifier")),
    request_body = NewProductVersion,
    responses(
        (status = CREATED, description = "The created version", body = ProductVersionRecord),
        (status = NOT_FOUND, description = "No product has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, the first version lacks a required field, the environment does not exist, or an inherited file has missing content (`unknown_reference`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_product_version(
    State(mut database): State<Database>,
    State(file_library): State<FileLibrary>,
    Path(product_id): Path<ProductId>,
    Json(new): Json<NewProductVersion>,
) -> Result<(StatusCode, Json<ProductVersionRecord>), ErrorResponse> {
    let mut transaction = database.begin().await?;
    let input = (product_id, new);

    let record = transaction.repository::<ProductVersion>().insert(&input).await?;

    file_library
        .check_version_copy(&mut transaction, &record, &input.1)
        .await?;
    transaction.commit().await?;

    Ok((StatusCode::CREATED, Json(record)))
}

/// Reads a version of a product.
#[utoipa::path(
    get,
    path = "/api/products/{product_id}/versions/{product_version_id}",
    tag = "products",
    params(
        ("product_id" = ProductId, Path, description = "The product's identifier"),
        ("product_version_id" = ProductVersionId, Path, description = "The version's identifier"),
    ),
    responses(
        (status = OK, description = "The version", body = ProductVersionRecord),
        (status = NOT_FOUND, description = "No version of this product has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_product_version(
    State(mut database): State<Database>,
    Path((product_id, product_version_id)): Path<(ProductId, ProductVersionId)>,
) -> Result<Json<ProductVersionRecord>, ErrorResponse> {
    let record = database
        .repository::<ProductVersion>()
        .child(product_id)
        .fetch_by_id(product_version_id)
        .await?;

    Ok(Json(record))
}

/// Changes the fields the body holds and keeps the others; `null` clears the description or removes the 3D model. An
/// empty JSON object changes nothing and answers the version as it is.
#[utoipa::path(
    patch,
    path = "/api/products/{product_id}/versions/{product_version_id}",
    tag = "products",
    params(
        ("product_id" = ProductId, Path, description = "The product's identifier"),
        ("product_version_id" = ProductVersionId, Path, description = "The version's identifier"),
    ),
    request_body = ProductVersionPatch,
    responses(
        (status = OK, description = "The version as saved", body = ProductVersionRecord),
        (status = NOT_FOUND, description = "No version of this product has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, the 3D model is not a 3MF, STEP or STL file, or it or the environment does not exist (`unknown_reference`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_product_version(
    State(mut database): State<Database>,
    State(file_library): State<FileLibrary>,
    Path((product_id, product_version_id)): Path<(ProductId, ProductVersionId)>,
    Json(patch): Json<ProductVersionPatch>,
) -> Result<Json<ProductVersionRecord>, ErrorResponse> {
    let mut transaction = database.begin().await?;

    file_library
        .check_selection(
            &mut transaction,
            patch.model_file_id.flatten(),
            FileField::AssembledModel,
        )
        .await?;

    let record = transaction
        .repository::<ProductVersion>()
        .child(product_id)
        .patch(product_version_id, patch)
        .await?;

    transaction.commit().await?;

    Ok(Json(record))
}

/// Lists what deleting a version of a product deletes with it: its variants, which are part of it, and its product
/// when it is the product's last version.
#[utoipa::path(
    get,
    path = "/api/products/{product_id}/versions/{product_version_id}/deletion-impact",
    tag = "products",
    params(
        ("product_id" = ProductId, Path, description = "The product's identifier"),
        ("product_version_id" = ProductVersionId, Path, description = "The version's identifier"),
    ),
    responses(
        (status = OK, description = "What deleting the version deletes with it, by kind then label", body = Vec<DeletionImpact>),
        (status = NOT_FOUND, description = "No version of this product has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_product_version_deletion_impact(
    State(mut database): State<Database>,
    Path((product_id, product_version_id)): Path<(ProductId, ProductVersionId)>,
) -> Result<Json<Vec<DeletionImpact>>, ErrorResponse> {
    let impacts = database
        .repository::<ProductVersion>()
        .child(product_id)
        .deletion_impact(product_version_id)
        .await?;

    Ok(Json(impacts))
}

/// Deletes a version of a product for good, with its variants and their recipes. Deleting the current version names
/// another version of the product, which becomes current; deleting the last version deletes the product.
#[utoipa::path(
    delete,
    path = "/api/products/{product_id}/versions/{product_version_id}",
    tag = "products",
    params(
        ("product_id" = ProductId, Path, description = "The product's identifier"),
        ("product_version_id" = ProductVersionId, Path, description = "The version's identifier"),
        ("replacement_id" = Option<ProductVersionId>, Query, description = "Another version of the product, which becomes current when the deleted one is; required to delete the current version while others remain"),
    ),
    responses(
        (status = NO_CONTENT, description = "The version and its variants are deleted, the replacement made current when the version was, and the product deleted too when it was its last version"),
        (status = NOT_FOUND, description = "No version of this product has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The query is malformed, the replacement is not another version of the product (`unknown_reference`), or the version is current and other versions remain but no replacement is given (`replacement_required`); nothing changes", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_product_version(
    State(mut database): State<Database>,
    Path((product_id, product_version_id)): Path<(ProductId, ProductVersionId)>,
    Query(query): Query<Replacement<ProductVersionId>>,
) -> Result<StatusCode, ErrorResponse> {
    let versions = database.repository::<ProductVersion>().child(product_id);

    match query.replacement_id {
        Some(replacement_id) => versions.replace(product_version_id, replacement_id).await?,
        None => versions.delete(product_version_id).await?,
    }

    Ok(StatusCode::NO_CONTENT)
}

/// Lists the figures of each product's current version. Products without a version are omitted.
#[utoipa::path(
    get,
    path = "/api/products/current-version-figures",
    tag = "products",
    responses(
        (status = OK, description = "The figures of current versions, in product order", body = Vec<ProductVersionFigures>),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_current_product_version_figures(
    State(mut database): State<Database>,
) -> Result<Json<Vec<ProductVersionFigures>>, ErrorResponse> {
    Ok(Json(
        database
            .view::<ProductVersionFigures>()
            .find(ProductVersionFiguresFilter::current())
            .await?,
    ))
}

/// Tells what the variants of a product version sell for and the margins they leave, excluding VAT: each variant's
/// figures, as a variant's figures tell them, and the lowest and the highest of each figure among the active variants
/// that have it, saying when a variant's cost among them is a minimum. Also tells what their labour costs: the
/// version's labour time at the labour rate of its environment.
#[utoipa::path(
    get,
    path = "/api/products/{product_id}/versions/{product_version_id}/figures",
    tag = "products",
    params(
        ("product_id" = ProductId, Path, description = "The product's identifier"),
        ("product_version_id" = ProductVersionId, Path, description = "The version's identifier"),
    ),
    responses(
        (status = OK, description = "What the version's variants sell for, the margins they leave and what their labour costs", body = ProductVersionFigures),
        (status = NOT_FOUND, description = "No version of this product has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_product_version_figures(
    State(mut database): State<Database>,
    Path((product_id, product_version_id)): Path<(ProductId, ProductVersionId)>,
) -> Result<Json<ProductVersionFigures>, ErrorResponse> {
    let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;

    transaction
        .repository::<ProductVersion>()
        .child(product_id)
        .fetch_by_id(product_version_id)
        .await?;

    let version_figures = transaction
        .view::<ProductVersionFigures>()
        .find(ProductVersionFiguresFilter::from_product_version(product_version_id))
        .await?
        .pop()
        .ok_or(Error::NotFound)?;

    transaction.commit().await?;

    Ok(Json(version_figures))
}

/// Lists the files of a product version, by name.
#[utoipa::path(
    get,
    path = "/api/products/{product_id}/versions/{product_version_id}/files",
    tag = "products",
    params(
        ("product_id" = ProductId, Path, description = "The product's identifier"),
        ("product_version_id" = ProductVersionId, Path, description = "The version's identifier"),
    ),
    responses(
        (status = OK, description = "The version's files by name", body = Vec<ProductVersionFileRecord>),
        (status = NOT_FOUND, description = "No version of this product has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_product_version_files(
    State(mut database): State<Database>,
    Path((product_id, product_version_id)): Path<(ProductId, ProductVersionId)>,
) -> Result<Json<Vec<ProductVersionFileRecord>>, ErrorResponse> {
    let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;

    transaction
        .repository::<ProductVersion>()
        .child(product_id)
        .fetch_by_id(product_version_id)
        .await?;

    let files = transaction
        .repository::<ProductVersionFile>()
        .find(ProductVersionFileFilter::from_product_version(product_version_id))
        .await?;

    transaction.commit().await?;

    Ok(Json(files.into_iter().map(Into::into).collect()))
}

/// Adds a received file to a product version with its type; a type given by a name the file types lack is added to
/// them.
#[utoipa::path(
    post,
    path = "/api/products/{product_id}/versions/{product_version_id}/files",
    tag = "products",
    params(
        ("product_id" = ProductId, Path, description = "The product's identifier"),
        ("product_version_id" = ProductVersionId, Path, description = "The version's identifier"),
    ),
    request_body = NewProductVersionFile,
    responses(
        (status = CREATED, description = "The added file", body = ProductVersionFileRecord),
        (status = NOT_FOUND, description = "No version of this product has this identifier", body = ErrorResponse),
        (status = CONFLICT, description = "The file already belongs to this version's list (`name_taken`)", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, or the file does not exist or the type is no file type (`unknown_reference`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn add_product_version_file(
    State(mut database): State<Database>,
    State(file_library): State<FileLibrary>,
    Path((product_id, product_version_id)): Path<(ProductId, ProductVersionId)>,
    Json(new): Json<NewProductVersionFile>,
) -> Result<(StatusCode, Json<ProductVersionFileRecord>), ErrorResponse> {
    let mut transaction = database.begin().await?;

    file_library
        .check_selection(&mut transaction, Some(new.file_id), FileField::Attachment)
        .await?;

    transaction
        .repository::<ProductVersion>()
        .child(product_id)
        .lock(product_version_id)
        .await?;

    let record = transaction
        .repository::<ProductVersionFile>()
        .insert(&(product_version_id, new))
        .await?;

    transaction.commit().await?;

    Ok((StatusCode::CREATED, Json(record.into())))
}

/// Changes the file or purpose of a product version's attachment.
#[utoipa::path(
    patch,
    path = "/api/products/{product_id}/versions/{product_version_id}/files/{file_id}",
    tag = "products",
    params(
        ("product_id" = ProductId, Path, description = "The product's identifier"),
        ("product_version_id" = ProductVersionId, Path, description = "The version's identifier"),
        ("file_id" = FileId, Path, description = "The identifier of the version's file"),
    ),
    request_body = ProductVersionFilePatchRequest,
    responses(
        (status = OK, description = "The file as saved", body = ProductVersionFileRecord),
        (status = NOT_FOUND, description = "No version of this product has this identifier, or the version has no such file", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, or the type is no file type (`unknown_reference`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_product_version_file(
    State(mut database): State<Database>,
    State(file_library): State<FileLibrary>,
    Path((product_id, product_version_id, file_id)): Path<(ProductId, ProductVersionId, FileId)>,
    Json(patch): Json<ProductVersionFilePatchRequest>,
) -> Result<Json<ProductVersionFileRecord>, ErrorResponse> {
    let mut transaction = database.begin().await?;

    file_library
        .check_selection(&mut transaction, patch.file_id, FileField::Attachment)
        .await?;

    transaction
        .repository::<ProductVersion>()
        .child(product_id)
        .lock(product_version_id)
        .await?;

    let attachment = transaction
        .repository::<ProductVersionFile>()
        .attachment(product_version_id, file_id)
        .await?;

    let file_type_id = match patch.file_type {
        Some(term) => Some(transaction.repository::<ReferentialEntry>().resolve(&term).await?),
        None => None,
    };

    let patch = ProductVersionFilePatch {
        file_id: patch.file_id,
        file_type_id,
    };

    let record = transaction
        .repository::<ProductVersionFile>()
        .patch(attachment, patch)
        .await?;

    transaction.commit().await?;

    Ok(Json(record.into()))
}

/// Removes a file from a product version for good.
#[utoipa::path(
    delete,
    path = "/api/products/{product_id}/versions/{product_version_id}/files/{file_id}",
    tag = "products",
    params(
        ("product_id" = ProductId, Path, description = "The product's identifier"),
        ("product_version_id" = ProductVersionId, Path, description = "The version's identifier"),
        ("file_id" = FileId, Path, description = "The identifier of the version's file"),
    ),
    responses(
        (status = NO_CONTENT, description = "The file is detached from the version"),
        (status = NOT_FOUND, description = "No version of this product has this identifier, or the version has no such file", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_product_version_file(
    State(mut database): State<Database>,
    Path((product_id, product_version_id, file_id)): Path<(ProductId, ProductVersionId, FileId)>,
) -> Result<StatusCode, ErrorResponse> {
    let mut transaction = database.begin().await?;

    transaction
        .repository::<ProductVersion>()
        .child(product_id)
        .lock(product_version_id)
        .await?;

    let attachment = transaction
        .repository::<ProductVersionFile>()
        .attachment(product_version_id, file_id)
        .await?;

    transaction
        .repository::<ProductVersionFile>()
        .child(product_version_id)
        .delete(attachment)
        .await?;
    transaction.commit().await?;

    Ok(StatusCode::NO_CONTENT)
}

/// Lists the options of a product version, from the first added.
#[utoipa::path(
    get,
    path = "/api/products/{product_id}/versions/{product_version_id}/options",
    tag = "products",
    params(
        ("product_id" = ProductId, Path, description = "The product's identifier"),
        ("product_version_id" = ProductVersionId, Path, description = "The version's identifier"),
    ),
    responses(
        (status = OK, description = "The version's options, from the first added", body = Vec<ProductVersionOptionRecord>),
        (status = NOT_FOUND, description = "No version of this product has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_product_version_options(
    State(mut database): State<Database>,
    Path((product_id, product_version_id)): Path<(ProductId, ProductVersionId)>,
) -> Result<Json<Vec<ProductVersionOptionRecord>>, ErrorResponse> {
    let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;

    transaction
        .repository::<ProductVersion>()
        .child(product_id)
        .fetch_by_id(product_version_id)
        .await?;

    let options = transaction
        .repository::<ProductVersionOption>()
        .find(ProductVersionOptionFilter::from_product_version(product_version_id))
        .await?;

    transaction.commit().await?;

    Ok(Json(options))
}

/// Adds an option to a product version: an attribute, under its name or a name of its own, with the values it uses.
#[utoipa::path(
    post,
    path = "/api/products/{product_id}/versions/{product_version_id}/options",
    tag = "products",
    params(
        ("product_id" = ProductId, Path, description = "The product's identifier"),
        ("product_version_id" = ProductVersionId, Path, description = "The version's identifier"),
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
    Path((product_id, product_version_id)): Path<(ProductId, ProductVersionId)>,
    Json(new): Json<NewProductVersionOption>,
) -> Result<(StatusCode, Json<ProductVersionOptionRecord>), ErrorResponse> {
    let mut transaction = database.begin().await?;

    transaction
        .repository::<ProductVersion>()
        .child(product_id)
        .lock(product_version_id)
        .await?;

    let record = transaction
        .repository::<ProductVersionOption>()
        .insert(&(product_version_id, new))
        .await?;

    transaction.commit().await?;

    Ok((StatusCode::CREATED, Json(record)))
}

/// Changes the fields the body holds and keeps the others; `null` gives the option back its attribute's name.
/// Choosing another attribute without values leaves the option without values. The variants taking a value the option
/// stops using are deleted; listing the version's variants with that option and value tells which beforehand.
#[utoipa::path(
    patch,
    path = "/api/products/{product_id}/versions/{product_version_id}/options/{product_version_option_id}",
    tag = "products",
    params(
        ("product_id" = ProductId, Path, description = "The product's identifier"),
        ("product_version_id" = ProductVersionId, Path, description = "The version's identifier"),
        ("product_version_option_id" = ProductVersionOptionId, Path, description = "The option's identifier"),
    ),
    request_body = ProductVersionOptionPatch,
    responses(
        (status = OK, description = "The option as saved", body = ProductVersionOptionRecord),
        (status = NOT_FOUND, description = "No version of this product has this identifier, or the version has no such option", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, the attribute is built in, a value is none of the attribute's or is repeated, or the attribute does not exist (`unknown_reference`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_product_version_option(
    State(mut database): State<Database>,
    Path((product_id, product_version_id, product_version_option_id)): Path<(
        ProductId,
        ProductVersionId,
        ProductVersionOptionId,
    )>,
    Json(patch): Json<ProductVersionOptionPatch>,
) -> Result<Json<ProductVersionOptionRecord>, ErrorResponse> {
    let mut transaction = database.begin().await?;

    transaction
        .repository::<ProductVersion>()
        .child(product_id)
        .lock(product_version_id)
        .await?;

    let record = transaction
        .repository::<ProductVersionOption>()
        .child(product_version_id)
        .patch(product_version_option_id, patch)
        .await?;

    transaction.commit().await?;

    Ok(Json(record))
}

/// Deletes an option of a product version for good, with the variants taking one of its values; listing the version's
/// variants with that option tells which beforehand.
#[utoipa::path(
    delete,
    path = "/api/products/{product_id}/versions/{product_version_id}/options/{product_version_option_id}",
    tag = "products",
    params(
        ("product_id" = ProductId, Path, description = "The product's identifier"),
        ("product_version_id" = ProductVersionId, Path, description = "The version's identifier"),
        ("product_version_option_id" = ProductVersionOptionId, Path, description = "The option's identifier"),
    ),
    responses(
        (status = NO_CONTENT, description = "The option and the variants taking one of its values are deleted"),
        (status = NOT_FOUND, description = "No version of this product has this identifier, or the version has no such option", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_product_version_option(
    State(mut database): State<Database>,
    Path((product_id, product_version_id, product_version_option_id)): Path<(
        ProductId,
        ProductVersionId,
        ProductVersionOptionId,
    )>,
) -> Result<StatusCode, ErrorResponse> {
    let mut transaction = database.begin().await?;

    transaction
        .repository::<ProductVersion>()
        .child(product_id)
        .lock(product_version_id)
        .await?;
    transaction
        .repository::<ProductVersionOption>()
        .child(product_version_id)
        .delete(product_version_option_id)
        .await?;
    transaction.commit().await?;

    Ok(StatusCode::NO_CONTENT)
}

/// Lists the variants of a product version, the active ones then the archived ones, each by SKU, only those taking a
/// value of an option or a value when asked, such as for a confirmation before removing the option or unpicking the
/// value.
#[utoipa::path(
    get,
    path = "/api/products/{product_id}/versions/{product_version_id}/variants",
    tag = "products",
    params(
        ("product_id" = ProductId, Path, description = "The product's identifier"),
        ("product_version_id" = ProductVersionId, Path, description = "The version's identifier"),
        ProductVariantFilter,
    ),
    responses(
        (status = OK, description = "The version's variants, active then archived, by SKU, those the query keeps", body = Vec<ProductVariantRecord>),
        (status = NOT_FOUND, description = "No version of this product has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "A query parameter is malformed", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_product_variants(
    State(mut database): State<Database>,
    Path((product_id, product_version_id)): Path<(ProductId, ProductVersionId)>,
    Query(filter): Query<ProductVariantFilter>,
) -> Result<Json<Vec<ProductVariantRecord>>, ErrorResponse> {
    let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;

    transaction
        .repository::<ProductVersion>()
        .child(product_id)
        .fetch_by_id(product_version_id)
        .await?;

    let variants = transaction
        .repository::<ProductVariant>()
        .find(filter.with_product_version(product_version_id))
        .await?;

    transaction.commit().await?;

    Ok(Json(variants))
}

/// Adds a variant to a product version: one value of each option of the version that uses values, among those the
/// option uses. It gets the SKU of the settings' pattern, each part replaced by the code of the product's collection,
/// category and name and `{options}` by the codes of its values in the order of the options, joined by dashes; an
/// empty part is left out with its separator. When another variant of the version already has that SKU, it is
/// followed by the smallest number from 2 that keeps it unique, such as `-2`.
/// With `copy_recipe_from`, its recipe starts as copies of that variant's lines.
#[utoipa::path(
    post,
    path = "/api/products/{product_id}/versions/{product_version_id}/variants",
    tag = "products",
    params(
        ("product_id" = ProductId, Path, description = "The product's identifier"),
        ("product_version_id" = ProductVersionId, Path, description = "The version's identifier"),
    ),
    request_body = WithPrice<NewProductVariant>,
    responses(
        (status = CREATED, description = "The added variant", body = ProductVariantRecord),
        (status = NOT_FOUND, description = "No version of this product has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, the values are not one of each option of the version that uses values, among those it uses, or make no SKU, or the photo or the variant to copy the recipe from does not exist (`unknown_reference`)", body = ErrorResponse),
        (status = CONFLICT, description = "Another variant of the version takes these values (`variant_taken`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn add_product_variant(
    State(mut database): State<Database>,
    State(file_library): State<FileLibrary>,
    Path((product_id, product_version_id)): Path<(ProductId, ProductVersionId)>,
    Json(WithPrice { fields: mut new, input }): Json<WithPrice<NewProductVariant>>,
) -> Result<(StatusCode, Json<ProductVariantRecord>), ErrorResponse> {
    let mut transaction = database.begin().await?;
    new.public_price = input.resolve(&mut transaction).await?.unwrap_or_default();

    file_library
        .check_selection(&mut transaction, new.photo_file_id, FileField::Photo)
        .await?;

    transaction
        .repository::<ProductVersion>()
        .child(product_id)
        .lock(product_version_id)
        .await?;

    let options = transaction
        .repository::<ProductVersionOption>()
        .find(ProductVersionOptionFilter::from_product_version(product_version_id))
        .await?;

    let values = options
        .sort_values(&new.values)
        .map_err(Error::from)?
        .ok_or(Error::from(ProductVariantError::InvalidValues))?;

    let spec = transaction
        .view::<SkuSpec>()
        .find(
            SkuSpecFilter::from_product_version(product_version_id)
                .for_values(&values)
                .embed_others(),
        )
        .await?
        .pop()
        .ok_or(Error::NotFound)?;

    let others = spec.others.unwrap_or_default();

    let sku = SkuBuilder::new(&spec.pattern)
        .collection(spec.collection)
        .category(spec.category)
        .name(spec.name)
        .values(spec.values)
        .numbered(&others.skus)
        .build()
        .ok_or(Error::from(ProductVariantError::NoSku))?;

    let new = NewProductVariant { sku: Some(sku), ..new };

    let record = transaction
        .repository::<ProductVariant>()
        .insert(&(product_version_id, new))
        .await?;

    transaction.commit().await?;

    Ok((StatusCode::CREATED, Json(record)))
}

/// Tells the SKU values make for a variant of a product version, from the settings' pattern or the `pattern` given,
/// leaving out of the checks the variant `excluded_variant_id` gives: the SKU when no other variant of the version has
/// it, which adding the variant or regenerating its SKU gives; the SKU adding the variant would get, numbered, when
/// another variant has the SKU the values make; the SKU they make when another variant takes these values; or none when
/// an option of the version lacks its value or the pattern makes a blank SKU. Nothing is stored.
#[utoipa::path(
    post,
    path = "/api/products/{product_id}/versions/{product_version_id}/variants/sku",
    tag = "products",
    params(
        ("product_id" = ProductId, Path, description = "The product's identifier"),
        ("product_version_id" = ProductVersionId, Path, description = "The version's identifier"),
    ),
    request_body = SkuPreviewRequest,
    responses(
        (status = OK, description = "The SKU the values make, and whether the variant could have it", body = SkuPreview),
        (status = NOT_FOUND, description = "No version of this product has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, the pattern is blank or names an unknown part in braces, a value is not among those its option uses, or two values are of the same option", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn preview_product_variant_sku(
    State(mut database): State<Database>,
    Path((product_id, product_version_id)): Path<(ProductId, ProductVersionId)>,
    Json(request): Json<SkuPreviewRequest>,
) -> Result<Json<SkuPreview>, ErrorResponse> {
    let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;

    transaction
        .repository::<ProductVersion>()
        .child(product_id)
        .fetch_by_id(product_version_id)
        .await?;

    let options = transaction
        .repository::<ProductVersionOption>()
        .find(ProductVersionOptionFilter::from_product_version(product_version_id))
        .await?;

    let Some(values) = options.sort_values(&request.values).map_err(Error::from)? else {
        return Ok(Json(SkuPreview::None));
    };

    let spec = transaction
        .view::<SkuSpec>()
        .find(
            SkuSpecFilter::from_product_version(product_version_id)
                .for_values(&values)
                .excluding(request.excluded_variant_id)
                .embed_others(),
        )
        .await?
        .pop()
        .ok_or(Error::NotFound)?;

    let pattern = request.pattern.unwrap_or(spec.pattern);

    transaction.commit().await?;

    let others = spec.others.unwrap_or_default();

    let builder = SkuBuilder::new(&pattern)
        .collection(spec.collection)
        .category(spec.category)
        .name(spec.name)
        .values(spec.values);

    Ok(Json(SkuPreview::new(
        builder.build(),
        builder.numbered(&others.skus).build(),
        others.values_taken,
    )))
}

/// Adds to a product version a copy of one of its variants with values of its own, which gets the SKU they make, as a
/// new variant does. The copy takes its source's price unless either public price is given, and links the same photo
/// and keeps the packed dimensions and weight unless `copy_characteristics` is `false`, and copies of
/// its recipe lines unless `copy_recipe` is `false`.
#[utoipa::path(
    post,
    path = "/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/copies",
    tag = "products",
    params(
        ("product_id" = ProductId, Path, description = "The product's identifier"),
        ("product_version_id" = ProductVersionId, Path, description = "The version's identifier"),
        ("product_variant_id" = ProductVariantId, Path, description = "The identifier of the variant to copy"),
    ),
    request_body = WithPrice<ProductVariantCopy>,
    responses(
        (status = CREATED, description = "The added copy", body = ProductVariantRecord),
        (status = NOT_FOUND, description = "No version of this product has this identifier, or the version has no such variant", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, or the values are not one of each option of the version that uses values, among those it uses, or make no SKU", body = ErrorResponse),
        (status = CONFLICT, description = "Another variant of the version takes these values (`variant_taken`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn copy_product_variant(
    State(mut database): State<Database>,
    State(file_library): State<FileLibrary>,
    Path((product_id, product_version_id, product_variant_id)): Path<(ProductId, ProductVersionId, ProductVariantId)>,
    Json(WithPrice {
        fields: mut copy,
        input,
    }): Json<WithPrice<ProductVariantCopy>>,
) -> Result<(StatusCode, Json<ProductVariantRecord>), ErrorResponse> {
    let mut transaction = database.begin().await?;
    copy.public_price = input.resolve(&mut transaction).await?;

    transaction
        .repository::<ProductVersion>()
        .child(product_id)
        .lock(product_version_id)
        .await?;

    transaction
        .repository::<ProductVariant>()
        .child(product_version_id)
        .lock(product_variant_id)
        .await?;

    let options = transaction
        .repository::<ProductVersionOption>()
        .find(ProductVersionOptionFilter::from_product_version(product_version_id))
        .await?;

    let values = options
        .sort_values(&copy.values)
        .map_err(Error::from)?
        .ok_or(Error::from(ProductVariantError::InvalidValues))?;

    let spec = transaction
        .view::<SkuSpec>()
        .find(
            SkuSpecFilter::from_product_version(product_version_id)
                .for_values(&values)
                .embed_others(),
        )
        .await?
        .pop()
        .ok_or(Error::NotFound)?;

    let others = spec.others.unwrap_or_default();

    let sku = SkuBuilder::new(&spec.pattern)
        .collection(spec.collection)
        .category(spec.category)
        .name(spec.name)
        .values(spec.values)
        .numbered(&others.skus)
        .build()
        .ok_or(Error::from(ProductVariantError::NoSku))?;

    let copy = ProductVariantCopy { sku: Some(sku), ..copy };

    let record = transaction
        .repository::<ProductVariant>()
        .copy(product_variant_id, copy)
        .await?;

    file_library
        .check_selection(&mut transaction, record.photo_file_id, FileField::Photo)
        .await?;
    transaction.commit().await?;

    Ok((StatusCode::CREATED, Json(record)))
}

/// Reads a variant of a product version.
#[utoipa::path(
    get,
    path = "/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}",
    tag = "products",
    params(
        ("product_id" = ProductId, Path, description = "The product's identifier"),
        ("product_version_id" = ProductVersionId, Path, description = "The version's identifier"),
        ("product_variant_id" = ProductVariantId, Path, description = "The variant's identifier"),
    ),
    responses(
        (status = OK, description = "The variant", body = ProductVariantRecord),
        (status = NOT_FOUND, description = "No version of this product has this identifier, or the version has no such variant", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_product_variant(
    State(mut database): State<Database>,
    Path((product_id, product_version_id, product_variant_id)): Path<(ProductId, ProductVersionId, ProductVariantId)>,
) -> Result<Json<ProductVariantRecord>, ErrorResponse> {
    let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;

    transaction
        .repository::<ProductVersion>()
        .child(product_id)
        .fetch_by_id(product_version_id)
        .await?;

    let record = transaction
        .repository::<ProductVariant>()
        .child(product_version_id)
        .fetch_by_id(product_variant_id)
        .await?;

    transaction.commit().await?;

    Ok(Json(record))
}

/// Changes the fields the body holds and keeps the others; `null` removes the photo or clears the price
/// or a packed dimension. `values` gives all the variant's values, as when adding it, and `archived`
/// archives or restores it. The variant keeps its SKU. An empty JSON object changes nothing and answers the variant
/// as it is.
#[utoipa::path(
    patch,
    path = "/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}",
    tag = "products",
    params(
        ("product_id" = ProductId, Path, description = "The product's identifier"),
        ("product_version_id" = ProductVersionId, Path, description = "The version's identifier"),
        ("product_variant_id" = ProductVariantId, Path, description = "The variant's identifier"),
    ),
    request_body = WithPrice<ProductVariantPatch>,
    responses(
        (status = OK, description = "The variant as saved", body = ProductVariantRecord),
        (status = NOT_FOUND, description = "No version of this product has this identifier, or the version has no such variant", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, the values are not one of each option of the version that uses values, among those it uses, or the photo does not exist (`unknown_reference`)", body = ErrorResponse),
        (status = CONFLICT, description = "Another variant of the version takes these values (`variant_taken`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_product_variant(
    State(mut database): State<Database>,
    State(file_library): State<FileLibrary>,
    Path((product_id, product_version_id, product_variant_id)): Path<(ProductId, ProductVersionId, ProductVariantId)>,
    Json(WithPrice {
        fields: mut patch,
        input,
    }): Json<WithPrice<ProductVariantPatch>>,
) -> Result<Json<ProductVariantRecord>, ErrorResponse> {
    let mut transaction = database.begin().await?;
    patch.public_price = input.resolve(&mut transaction).await?;

    file_library
        .check_selection(&mut transaction, patch.photo_file_id.flatten(), FileField::Photo)
        .await?;

    transaction
        .repository::<ProductVersion>()
        .child(product_id)
        .lock(product_version_id)
        .await?;

    let record = transaction
        .repository::<ProductVariant>()
        .child(product_version_id)
        .patch(product_variant_id, patch)
        .await?;

    transaction.commit().await?;

    Ok(Json(record))
}

/// Deletes a variant of a product version for good, with its recipe.
#[utoipa::path(
    delete,
    path = "/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}",
    tag = "products",
    params(
        ("product_id" = ProductId, Path, description = "The product's identifier"),
        ("product_version_id" = ProductVersionId, Path, description = "The version's identifier"),
        ("product_variant_id" = ProductVariantId, Path, description = "The variant's identifier"),
    ),
    responses(
        (status = NO_CONTENT, description = "The variant and its recipe are deleted"),
        (status = NOT_FOUND, description = "No version of this product has this identifier, or the version has no such variant", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_product_variant(
    State(mut database): State<Database>,
    Path((product_id, product_version_id, product_variant_id)): Path<(ProductId, ProductVersionId, ProductVariantId)>,
) -> Result<StatusCode, ErrorResponse> {
    let mut transaction = database.begin().await?;

    transaction
        .repository::<ProductVersion>()
        .child(product_id)
        .lock(product_version_id)
        .await?;
    transaction
        .repository::<ProductVariant>()
        .child(product_version_id)
        .delete(product_variant_id)
        .await?;
    transaction.commit().await?;

    Ok(StatusCode::NO_CONTENT)
}

/// Regenerates a variant's SKU: gives it the SKU the settings' pattern makes from its values now, when no other variant
/// of the version has it. A variant already having it stays as it is.
#[utoipa::path(
    put,
    path = "/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/sku",
    tag = "products",
    params(
        ("product_id" = ProductId, Path, description = "The product's identifier"),
        ("product_version_id" = ProductVersionId, Path, description = "The version's identifier"),
        ("product_variant_id" = ProductVariantId, Path, description = "The variant's identifier"),
    ),
    responses(
        (status = OK, description = "The variant with its regenerated SKU", body = ProductVariantRecord),
        (status = NOT_FOUND, description = "No version of this product has this identifier, or the version has no such variant", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The variant's values make no SKU, since an option of the version lacks its value", body = ErrorResponse),
        (status = CONFLICT, description = "Another variant of the version has the SKU the values make (`sku_taken`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn regenerate_product_variant_sku(
    State(mut database): State<Database>,
    Path((product_id, product_version_id, product_variant_id)): Path<(ProductId, ProductVersionId, ProductVariantId)>,
) -> Result<Json<ProductVariantRecord>, ErrorResponse> {
    let mut transaction = database.begin().await?;

    transaction
        .repository::<ProductVersion>()
        .child(product_id)
        .lock(product_version_id)
        .await?;

    let variant = transaction
        .repository::<ProductVariant>()
        .child(product_version_id)
        .lock(product_variant_id)
        .await?;

    let options = transaction
        .repository::<ProductVersionOption>()
        .find(ProductVersionOptionFilter::from_product_version(product_version_id))
        .await?;

    let values = options
        .sort_values(&variant.values)
        .map_err(Error::from)?
        .ok_or(Error::from(ProductVariantError::NoSku))?;

    let spec = transaction
        .view::<SkuSpec>()
        .find(SkuSpecFilter::from_product_version(product_version_id).for_values(&values))
        .await?
        .pop()
        .ok_or(Error::NotFound)?;

    let sku = SkuBuilder::new(&spec.pattern)
        .collection(spec.collection)
        .category(spec.category)
        .name(spec.name)
        .values(spec.values)
        .build()
        .ok_or(Error::from(ProductVariantError::NoSku))?;

    let patch = ProductVariantPatch {
        sku: Some(sku),
        ..Default::default()
    };

    let record = transaction
        .repository::<ProductVariant>()
        .child(product_version_id)
        .patch(product_variant_id, patch)
        .await?;

    transaction.commit().await?;

    Ok(Json(record))
}

/// Tells what a variant costs to make, excluding VAT: each line of its recipe, or why it has no cost, its labour, and
/// the sum of the lines that have a cost and the labour, a minimum when a line has none. Each printed piece is costed
/// on its own, on every available machine of the version's environment
/// with a profile for its model and nozzle diameter: at best price on the profile and machine that print it for least, at best quality on its best
/// rated profiles, then for least. A printed piece costs its filament's mass, increased by the settings' loss rate,
/// at its best offer's price, plus its printing time at the machine's hourly cost; a material its quantity at its best
/// offer's price; the labour its version's labour time at the labour rate of the version's environment. Costs are
/// exact, carried to ten decimal places only once added up.
#[utoipa::path(
    get,
    path = "/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/cost",
    tag = "products",
    params(
        ("product_id" = ProductId, Path, description = "The product's identifier"),
        ("product_version_id" = ProductVersionId, Path, description = "The version's identifier"),
        ("product_variant_id" = ProductVariantId, Path, description = "The variant's identifier"),
    ),
    responses(
        (status = OK, description = "What the variant costs to make", body = ProductVariantCost),
        (status = NOT_FOUND, description = "No version of this product has this identifier, or the version has no such variant", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_product_variant_cost(
    State(mut database): State<Database>,
    Path((product_id, product_version_id, product_variant_id)): Path<(ProductId, ProductVersionId, ProductVariantId)>,
) -> Result<Json<ProductVariantCost>, ErrorResponse> {
    let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;

    transaction
        .repository::<ProductVersion>()
        .child(product_id)
        .fetch_by_id(product_version_id)
        .await?;

    transaction
        .repository::<ProductVariant>()
        .child(product_version_id)
        .fetch_by_id(product_variant_id)
        .await?;

    let variant_cost = transaction
        .view::<ProductVariantCost>()
        .find(ProductVariantCostFilter::from_product_variant(product_variant_id))
        .await?
        .pop()
        .ok_or(Error::NotFound)?;

    transaction.commit().await?;

    Ok(Json(variant_cost))
}

/// Tells what a variant sells for and the margins it leaves: both public prices, its reseller price excluding VAT, the
/// manufacturing cost the settings show split between printing, materials, packaging and labour, and its margins for
/// direct sales and resellers, each its price less the cost over its price, saying when it is under the settings'
/// target margin. When a line of its recipe has no cost, the cost leaves it out and is a minimum, and the margins are
/// maximums.
#[utoipa::path(
    get,
    path = "/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/figures",
    tag = "products",
    params(
        ("product_id" = ProductId, Path, description = "The product's identifier"),
        ("product_version_id" = ProductVersionId, Path, description = "The version's identifier"),
        ("product_variant_id" = ProductVariantId, Path, description = "The variant's identifier"),
    ),
    responses(
        (status = OK, description = "What the variant sells for and the margins it leaves", body = ProductVariantFigures),
        (status = NOT_FOUND, description = "No version of this product has this identifier, or the version has no such variant", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_product_variant_figures(
    State(mut database): State<Database>,
    Path((product_id, product_version_id, product_variant_id)): Path<(ProductId, ProductVersionId, ProductVariantId)>,
) -> Result<Json<ProductVariantFigures>, ErrorResponse> {
    let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;

    transaction
        .repository::<ProductVersion>()
        .child(product_id)
        .fetch_by_id(product_version_id)
        .await?;

    transaction
        .repository::<ProductVariant>()
        .child(product_version_id)
        .fetch_by_id(product_variant_id)
        .await?;

    let variant_figures = transaction
        .view::<ProductVariantFigures>()
        .find(ProductVariantFiguresFilter::from_product_variant(product_variant_id))
        .await?
        .pop()
        .ok_or(Error::NotFound)?;

    transaction.commit().await?;

    Ok(Json(variant_figures))
}

/// Lists the lines of a variant's recipe: its printed pieces, then its other materials, then its packaging, the
/// materials of the packaging kind, each group in the order its lines were added.
#[utoipa::path(
    get,
    path = "/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/recipe-lines",
    tag = "products",
    params(
        ("product_id" = ProductId, Path, description = "The product's identifier"),
        ("product_version_id" = ProductVersionId, Path, description = "The version's identifier"),
        ("product_variant_id" = ProductVariantId, Path, description = "The variant's identifier"),
    ),
    responses(
        (status = OK, description = "The variant's recipe lines, by group", body = Vec<RecipeLineRecord>),
        (status = NOT_FOUND, description = "No version of this product has this identifier, or the version has no such variant", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_recipe_lines(
    State(mut database): State<Database>,
    Path((product_id, product_version_id, product_variant_id)): Path<(ProductId, ProductVersionId, ProductVariantId)>,
) -> Result<Json<Vec<RecipeLineRecord>>, ErrorResponse> {
    let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;

    transaction
        .repository::<ProductVersion>()
        .child(product_id)
        .fetch_by_id(product_version_id)
        .await?;

    transaction
        .repository::<ProductVariant>()
        .child(product_version_id)
        .fetch_by_id(product_variant_id)
        .await?;

    let lines = transaction
        .repository::<RecipeLine>()
        .find(RecipeLineFilter::from_product_variant(product_variant_id))
        .await?;

    transaction.commit().await?;

    Ok(Json(lines))
}

/// Adds a line to a variant's recipe: a printed piece, used in one of its versions, its current one when left out,
/// printed in a filament, with how many of it the variant takes, or a material with its quantity in the material's
/// unit.
#[utoipa::path(
    post,
    path = "/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/recipe-lines",
    tag = "products",
    params(
        ("product_id" = ProductId, Path, description = "The product's identifier"),
        ("product_version_id" = ProductVersionId, Path, description = "The version's identifier"),
        ("product_variant_id" = ProductVariantId, Path, description = "The variant's identifier"),
    ),
    request_body = NewRecipeLine,
    responses(
        (status = CREATED, description = "The added recipe line", body = RecipeLineRecord),
        (status = NOT_FOUND, description = "No version of this product has this identifier, or the version has no such variant", body = ErrorResponse),
        (status = CONFLICT, description = "Another line of the variant has this material, or this piece version and filament (`recipe_element_taken`)", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule, or the piece, the filament or the material does not exist or the version is not one of the piece's (`unknown_reference`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn add_recipe_line(
    State(mut database): State<Database>,
    Path((product_id, product_version_id, product_variant_id)): Path<(ProductId, ProductVersionId, ProductVariantId)>,
    Json(new): Json<NewRecipeLine>,
) -> Result<(StatusCode, Json<RecipeLineRecord>), ErrorResponse> {
    let mut transaction = database.begin().await?;

    transaction
        .repository::<ProductVersion>()
        .child(product_id)
        .lock(product_version_id)
        .await?;

    transaction
        .repository::<ProductVariant>()
        .child(product_version_id)
        .lock(product_variant_id)
        .await?;

    let record = transaction
        .repository::<RecipeLine>()
        .insert(&(product_variant_id, new))
        .await?;

    transaction.commit().await?;

    Ok((StatusCode::CREATED, Json(record)))
}

/// Changes the fields the body holds and keeps the others: the version, the filament and the count of a printed
/// piece, or the quantity of a material. A partial edit names the kind of the line, and omitted fields keep their
/// values. A replacement supplies a complete element and keeps the line's identifier.
#[utoipa::path(
    patch,
    path = "/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/recipe-lines/{recipe_line_id}",
    tag = "products",
    params(
        ("product_id" = ProductId, Path, description = "The product's identifier"),
        ("product_version_id" = ProductVersionId, Path, description = "The version's identifier"),
        ("product_variant_id" = ProductVariantId, Path, description = "The variant's identifier"),
        ("recipe_line_id" = RecipeLineId, Path, description = "The recipe line's identifier"),
    ),
    request_body = RecipeLinePatch,
    responses(
        (status = OK, description = "The recipe line as saved", body = RecipeLineRecord),
        (status = NOT_FOUND, description = "No version of this product has this identifier, the version has no such variant, or the variant no such recipe line", body = ErrorResponse),
        (status = CONFLICT, description = "Another line of the variant has this material or this piece version and filament (`recipe_element_taken`)", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule, a partial edit is of the other kind than the line (`recipe_line_kind_mismatch`), or the piece, version, filament or material reference is invalid (`unknown_reference`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_recipe_line(
    State(mut database): State<Database>,
    Path((product_id, product_version_id, product_variant_id, recipe_line_id)): Path<(
        ProductId,
        ProductVersionId,
        ProductVariantId,
        RecipeLineId,
    )>,
    Json(patch): Json<RecipeLinePatch>,
) -> Result<Json<RecipeLineRecord>, ErrorResponse> {
    let mut transaction = database.begin().await?;

    transaction
        .repository::<ProductVersion>()
        .child(product_id)
        .lock(product_version_id)
        .await?;

    transaction
        .repository::<ProductVariant>()
        .child(product_version_id)
        .lock(product_variant_id)
        .await?;

    let record = transaction
        .repository::<RecipeLine>()
        .child(product_variant_id)
        .patch(recipe_line_id, patch)
        .await?;

    transaction.commit().await?;

    Ok(Json(record))
}

/// Deletes a line of a variant's recipe for good.
#[utoipa::path(
    delete,
    path = "/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/recipe-lines/{recipe_line_id}",
    tag = "products",
    params(
        ("product_id" = ProductId, Path, description = "The product's identifier"),
        ("product_version_id" = ProductVersionId, Path, description = "The version's identifier"),
        ("product_variant_id" = ProductVariantId, Path, description = "The variant's identifier"),
        ("recipe_line_id" = RecipeLineId, Path, description = "The recipe line's identifier"),
    ),
    responses(
        (status = NO_CONTENT, description = "The recipe line is deleted"),
        (status = NOT_FOUND, description = "No version of this product has this identifier, the version has no such variant, or the variant no such recipe line", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_recipe_line(
    State(mut database): State<Database>,
    Path((product_id, product_version_id, product_variant_id, recipe_line_id)): Path<(
        ProductId,
        ProductVersionId,
        ProductVariantId,
        RecipeLineId,
    )>,
) -> Result<StatusCode, ErrorResponse> {
    let mut transaction = database.begin().await?;

    transaction
        .repository::<ProductVersion>()
        .child(product_id)
        .lock(product_version_id)
        .await?;

    transaction
        .repository::<ProductVariant>()
        .child(product_version_id)
        .lock(product_variant_id)
        .await?;
    transaction
        .repository::<RecipeLine>()
        .child(product_variant_id)
        .delete(recipe_line_id)
        .await?;
    transaction.commit().await?;

    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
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
        app.create("/api/products", &product).await
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn products_grow_the_referentials_and_code_their_names(pool: PgPool) {
        let app = TestApp::new(pool);

        let mono = create(
            &app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Orbit" }, "name": "Mono" }),
        )
        .await;

        assert_eq!(mono["name"], "Mono");
        assert_eq!(mono["code"], "MON");
        assert_eq!(entries(&app, "collection").await, [json!(["Orbit", "ORB", 1])]);
        assert_eq!(entries(&app, "product_category").await, [json!(["Lampe", "LAM", 1])]);

        let monolith = create(
            &app,
            json!({ "category": { "id": mono["category_id"] }, "collection": { "name": "Orbit" }, "name": "Monolith" }),
        )
        .await;

        assert_eq!(monolith["code"], "MON2", "a code another product has is numbered");
        assert_eq!(
            monolith["collection_id"], mono["collection_id"],
            "a known name takes its entry"
        );

        let unnamed = create(
            &app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Lumen" } }),
        )
        .await;

        assert_eq!((&unnamed["name"], &unnamed["code"]), (&Value::Null, &Value::Null));

        let uri = format!("/api/products/{}", mono["id"]);
        let (status, renamed) = app.json("PATCH", &uri, &json!({ "name": "Mirabelle" })).await;

        assert_eq!(status, StatusCode::OK, "{renamed}");
        assert_eq!(renamed["code"], "MON", "a renamed product keeps its code");

        let (status, cleared) = app.json("PATCH", &uri, &json!({ "name": null })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!((&cleared["name"], &cleared["code"]), (&Value::Null, &Value::Null));

        let (status, named) = app.json("PATCH", &uri, &json!({ "name": "Monotone" })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(named["code"], "MON", "a freed code is given again");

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
            [json!(null), json!("MON2"), json!("MON")],
            "products are ordered by category, collection then name"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_category_and_a_collection_hold_one_product_without_a_name(pool: PgPool) {
        let app = TestApp::new(pool);
        let orbit = json!({ "category": { "name": "Lampe" }, "collection": { "name": "Orbit" } });

        create(&app, orbit.clone()).await;

        let (status, error) = app.json("POST", "/api/products", &orbit).await;

        assert_eq!(status, StatusCode::CONFLICT, "{error}");

        let named = json!({ "category": { "name": "Lampe" }, "collection": { "name": "Orbit" }, "name": "Mono" });

        create(&app, named.clone()).await;

        let (status, _) = app.json("POST", "/api/products", &named).await;

        assert_eq!(status, StatusCode::CONFLICT, "a name is unique too");

        let other = create(
            &app,
            json!({ "category": { "name": "Applique" }, "collection": { "name": "Orbit" } }),
        )
        .await;

        assert_ne!(other["category_id"], Value::Null, "another category may have it");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn products_count_in_the_uses_of_their_entries_and_follow_their_renames_and_deletion(pool: PgPool) {
        let app = TestApp::new(pool);

        let mono = create(
            &app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Orbit" }, "name": "Mono" }),
        )
        .await;

        let collection_uri = format!(
            "{}/entries/{}",
            app.referential("collection").await,
            mono["collection_id"]
        );

        let category_uri = format!(
            "{}/entries/{}",
            app.referential("product_category").await,
            mono["category_id"]
        );

        let (status, renamed) = app.json("PATCH", &collection_uri, &json!({ "name": "Orbital" })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(renamed["uses"], 1, "a rename keeps the uses");

        for uri in [&collection_uri, &category_uri] {
            assert_eq!(
                app.touched(uri).await,
                [("product".to_owned(), mono["id"].as_i64().unwrap())]
            );
        }

        let product_uri = format!("/api/products/{}", mono["id"]);

        let (status, moved) = app
            .json("PATCH", &product_uri, &json!({ "collection": { "name": "Lumen" } }))
            .await;

        assert_eq!(status, StatusCode::OK);
        assert_ne!(moved["collection_id"], mono["collection_id"]);
        assert_eq!(
            entries(&app, "collection").await,
            [json!(["Orbital", "ORB", 0]), json!(["Lumen", "LUM", 1])]
        );

        for replacement in [&mono["collection_id"], &mono["category_id"]] {
            let (status, error) = app
                .delete(&format!("{category_uri}?replacement_id={replacement}"))
                .await;

            assert_eq!(
                (status, error["code"].as_str()),
                (StatusCode::UNPROCESSABLE_ENTITY, Some("unknown_reference")),
                "a replacement is another entry of the same vocabulary"
            );
        }

        assert_eq!(app.get(&product_uri).await.1["category_id"], mono["category_id"]);

        let (status, applique) = app
            .json(
                "POST",
                &format!("{}/entries", app.referential("product_category").await),
                &json!({ "name": "Applique" }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED);

        let (status, _) = app
            .delete(&format!("{category_uri}?replacement_id={}", applique["id"]))
            .await;

        assert_eq!(status, StatusCode::NO_CONTENT);

        let (_, read) = app.get(&product_uri).await;

        assert_eq!(
            read["category_id"], applique["id"],
            "deleting an entry moves it to the replacement"
        );
        assert_eq!(app.get(&category_uri).await.0, StatusCode::NOT_FOUND);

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
            json!({ "collection": { "name": "Orbit" } }),
            json!({ "category": { "name": "Lampe" } }),
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Orbit" }, "name": " " }),
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Orbit" }, "name": "42" }),
            json!({ "category": { "name": "Lampe" }, "collection": null }),
        ] {
            let (status, error) = app.json("POST", "/api/products", &body).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
            assert_eq!(error["code"], "invalid_input", "{body}");
        }

        let body = json!({ "category": { "id": material_category["id"] }, "collection": { "name": "Orbit" } });
        let (status, error) = app.json("POST", "/api/products", &body).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "unknown_reference");

        let (_, list) = app.get("/api/products").await;

        assert_eq!(list["total"], 0, "a refused product is not stored");

        let product = create(
            &app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Orbit" } }),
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

        let (status, error) = app
            .json("PATCH", &uri, &json!({ "category": { "id": material_category["id"] } }))
            .await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
        assert_eq!(error["code"], "unknown_reference");
        assert_eq!(
            app.get(&uri).await.1["category_id"],
            product["category_id"],
            "a refused category leaves the product's"
        );

        let (status, moved) = app
            .json("PATCH", &uri, &json!({ "category": { "name": "Applique" } }))
            .await;

        assert_eq!(status, StatusCode::OK, "{moved}");
        assert_eq!(
            entries(&app, "product_category").await,
            [json!(["Lampe", "LAM", 0]), json!(["Applique", "APP", 1])],
            "the product leaves its category for the new one"
        );
        assert_eq!(
            moved["collection_id"], product["collection_id"],
            "fields left out keep their value"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_new_version_starts_from_the_current_one_and_becomes_current(pool: PgPool) {
        let app = TestApp::new(pool);

        let orbit = create(
            &app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Orbit" } }),
        )
        .await;

        let product_uri = format!("/api/products/{}", orbit["id"]);
        let versions_uri = format!("{product_uri}/versions");

        assert_eq!(
            (&orbit["current_version_id"], &orbit["last_version_number"]),
            (&Value::Null, &Value::Null),
            "a product starts without a version"
        );

        let first = json!({ "labour_time": "600", "description": "Abat-jour en lin" });

        for (body, reason) in [
            (json!({}), "a first version needs a labour time"),
            (first.clone(), "a first version needs an environment"),
        ] {
            let (status, error) = app.json("POST", &versions_uri, &body).await;

            assert_eq!(
                (status, &error["code"]),
                (StatusCode::UNPROCESSABLE_ENTITY, &json!("invalid_input")),
                "{reason}"
            );
        }

        let workshop = json!({ "name": "Workshop", "electricity_price": "0", "usage": "0.5", "labour_rate": "20" });
        let (status, workshop) = app.json("POST", "/api/environments", &workshop).await;

        assert_eq!(status, StatusCode::CREATED, "{workshop}");

        let (status, v1) = app.json("POST", &versions_uri, &first).await;

        assert_eq!(status, StatusCode::CREATED, "{v1}");
        assert_eq!(
            (&v1["number"], &v1["reseller_divider"], &v1["labour_time"]),
            (&json!(1), &json!("2.2"), &json!("600"))
        );
        assert_eq!(
            v1["environment_id"], workshop["id"],
            "a first version takes the only environment"
        );

        let (_, product) = app.get(&product_uri).await;

        assert_eq!(product["current_version_id"], v1["id"], "a first version is current");
        assert_eq!(product["last_version_number"], 1);

        let (status, v2) = app
            .json("POST", &versions_uri, &json!({ "reseller_divider": "2.5" }))
            .await;

        assert_eq!(status, StatusCode::CREATED, "{v2}");
        assert_eq!(
            (&v2["number"], &v2["description"], &v2["labour_time"]),
            (&json!(2), &json!("Abat-jour en lin"), &json!("600")),
            "a new version starts from the current one"
        );

        let (_, product) = app.get(&product_uri).await;

        assert_eq!(product["current_version_id"], v2["id"], "a new version becomes current");

        for cleared in ["labour_time", "environment_id"] {
            let (status, error) = app.json("POST", &versions_uri, &json!({ cleared: null })).await;

            assert_eq!(
                (status, &error["code"]),
                (StatusCode::UNPROCESSABLE_ENTITY, &json!("invalid_input")),
                "a version always has a {cleared}"
            );
        }

        let (status, v3) = app
            .json(
                "POST",
                &versions_uri,
                &json!({ "labour_time": "900", "description": null }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{v3}");
        assert_eq!(
            (&v3["reseller_divider"], &v3["description"], &v3["labour_time"]),
            (&json!("2.5"), &Value::Null, &json!("900"))
        );

        let (status, chosen) = app
            .json("PATCH", &product_uri, &json!({ "current_version_id": v1["id"] }))
            .await;

        assert_eq!(status, StatusCode::OK, "{chosen}");
        assert_eq!(
            chosen["current_version_id"], v1["id"],
            "any version can be chosen as current"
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
        let (status, changed) = app.json("PATCH", &v1_uri, &json!({ "reseller_divider": "2.4" })).await;

        assert_eq!(status, StatusCode::OK, "{changed}");
        assert_eq!(changed["reseller_divider"], "2.4");
        assert!(changed.get("price").is_none());
        assert_eq!(changed["labour_time"], "600");
        assert_eq!(
            changed["description"], "Abat-jour en lin",
            "fields left out keep their value"
        );

        for cleared in ["labour_time", "environment_id"] {
            let (status, error) = app.json("PATCH", &v1_uri, &json!({ cleared: null })).await;

            assert_eq!(
                (status, &error["code"]),
                (StatusCode::UNPROCESSABLE_ENTITY, &json!("invalid_input")),
                "a version keeps a {cleared}"
            );
        }

        let (status, v4) = app.json("POST", &versions_uri, &json!({})).await;

        assert_eq!(status, StatusCode::CREATED, "{v4}");
        assert_eq!(
            (&v4["number"], &v4["reseller_divider"], &v4["labour_time"]),
            (&json!(4), &json!("2.4"), &json!("600")),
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
            "the current version is one of the product's own"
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
    async fn a_replacement_making_two_products_alike_is_refused_and_changes_nothing(pool: PgPool) {
        let app = TestApp::new(pool);

        let lampe = create(
            &app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Nimbo" } }),
        )
        .await;

        let applique = create(
            &app,
            json!({ "category": { "name": "Applique" }, "collection": { "name": "Nimbo" } }),
        )
        .await;

        let lampe_uri = format!(
            "{}/entries/{}",
            app.referential("product_category").await,
            lampe["category_id"]
        );

        let (status, error) = app
            .delete(&format!("{lampe_uri}?replacement_id={}", applique["category_id"]))
            .await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "replacement_duplicates");
        assert_eq!(error["items"][0]["id"], lampe["id"], "{error}");
        assert_eq!(
            app.get(&lampe_uri).await.1["uses"],
            1,
            "the category stays with its product"
        );
        assert_eq!(
            app.get(&format!("/api/products/{}", lampe["id"])).await.1,
            lampe,
            "the product keeps its category"
        );
    }

    /// The start of a 3MF file, which is a ZIP archive.
    const MODEL: &[u8] = b"PK\x03\x04\x14\x00\x00\x00\x08\x003D/3dmodel.model";

    /// The content of the file `file_id`, checking it downloads.
    async fn content(app: &TestApp, file_id: &Value) -> Vec<u8> {
        let (status, _, content) = app
            .send(
                Request::get(format!("/api/files/{file_id}/content"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await;

        assert_eq!(status, StatusCode::OK);

        content
    }

    /// The body of a product's first version with half an hour of labour, made in the first environment,
    /// a workshop at 20 € an hour of labour created when there is none.
    async fn first_version(app: &TestApp) -> Value {
        let (_, environments) = app.get("/api/environments").await;

        let environment_id = match environments["records"].as_array().unwrap().first() {
            Some(environment) => environment["id"].clone(),
            None => {
                let workshop =
                    json!({ "name": "Workshop", "electricity_price": "0", "usage": "0.5", "labour_rate": "20" });
                let (status, workshop) = app.json("POST", "/api/environments", &workshop).await;

                assert_eq!(status, StatusCode::CREATED, "{workshop}");

                workshop["id"].clone()
            }
        };

        json!({ "labour_time": "1800", "environment_id": environment_id })
    }

    /// « Lampe Orbit » with its first version, holding a 3MF model and a notice: the product's URI, the version's and
    /// the version's file.
    async fn lampe_orbit_with_files(app: &TestApp) -> (String, String, Value) {
        let product = create(
            app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Orbit" } }),
        )
        .await;

        let product_uri = format!("/api/products/{}", product["id"]);

        let (status, v1) = app
            .json("POST", &format!("{product_uri}/versions"), &first_version(app).await)
            .await;

        assert_eq!(status, StatusCode::CREATED, "{v1}");

        let v1_uri = format!("{product_uri}/versions/{}", v1["id"]);
        let model = app.upload_file("Lampe Orbit.3mf", MODEL).await;
        let (status, v1) = app.json("PATCH", &v1_uri, &json!({ "model_file_id": model })).await;

        assert_eq!(status, StatusCode::OK, "{v1}");
        assert_eq!(v1["model_file_id"], model);

        let notice = app.upload_file("Notice Orbit.pdf", b"%PDF notice").await;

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
    async fn a_missing_photo_blocks_only_a_version_copy_that_inherits_it(pool: PgPool) {
        let app = TestApp::new(pool.clone());
        let (product_uri, version_uri, _) = lampe_orbit_with_files(&app).await;
        let photo = app.upload_file("photo.png", b"PNG").await;

        add_variant(&app, &version_uri, json!({"values": [], "photo_file_id": photo})).await;

        let key: String = sqlx::query_scalar("SELECT storage_key FROM files WHERE id = $1")
            .bind(photo.as_i64().unwrap())
            .fetch_one(&pool)
            .await
            .unwrap();

        std::fs::remove_file(app.storage_dir().join(key)).unwrap();

        let versions_uri = format!("{product_uri}/versions");
        let (status, error) = app.json("POST", &versions_uri, &json!({"copy_variants": true})).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
        assert_eq!(error["code"], "unknown_reference");

        let (status, copy) = app.json("POST", &versions_uri, &json!({"copy_files": true})).await;

        assert_eq!(status, StatusCode::CREATED, "{copy}");
        assert_eq!(copy["number"], 2);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_new_version_keeps_copies_of_the_files_and_the_model_of_the_current_one(pool: PgPool) {
        let app = TestApp::new(pool);
        let (product_uri, v1_uri, notice) = lampe_orbit_with_files(&app).await;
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
        assert_eq!(v2["model_file_id"], v1["model_file_id"], "the model is shared");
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
        assert_eq!(copied_notice["id"], notice["id"], "the notice is shared");
        assert_eq!(content(&app, &copied_notice["id"]).await, b"%PDF notice");
        assert_eq!(
            entries(&app, "file_type").await,
            [json!(["Notice", null, 2])],
            "the copied notice counts one more use of its type"
        );

        let replacement = app.upload_file("Notice Orbit v2.pdf", b"%PDF notice v2").await;

        let (status, attachment) = app
            .json(
                "PATCH",
                &format!("{product_uri}/versions/{}/files/{}", v2["id"], notice["id"]),
                &json!({"file_id": replacement}),
            )
            .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(attachment["id"], replacement);
        assert_eq!(attachment["file_type_id"], notice["file_type_id"]);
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
        let (_, v1_uri, notice) = lampe_orbit_with_files(&app).await;
        let (_, v1) = app.get(&v1_uri).await;
        let notice_uri = format!("{v1_uri}/files/{}", notice["id"]);
        let model_id = v1["model_file_id"].clone();
        let model_uri = format!("/api/files/{model_id}");

        let (status, renamed) = app.json("PATCH", &model_uri, &json!({"name":"Lampe Orbit.pdf"})).await;

        assert_eq!(status, StatusCode::OK, "{renamed}");
        assert_eq!(
            renamed["extension"], "3mf",
            "renaming a model does not change its format"
        );
        assert_eq!(content(&app, &model_id).await, MODEL, "the model is unchanged");

        let (status, replaced) = app.json("PATCH", &model_uri, &json!({"name":"Lampe Orbit.stl"})).await;

        assert_eq!(status, StatusCode::OK, "{replaced}");
        assert_eq!(content(&app, &model_id).await, MODEL);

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

        let (status, error) = app.delete(&elsewhere).await;

        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(error["code"], "not_found", "{error}");

        let (_, files) = app.get(&format!("{v1_uri}/files")).await;

        assert_eq!(
            files[0]["id"], notice["id"],
            "a file is removed only through its own product's version"
        );

        let (status, untyped) = app.json("PATCH", &notice_uri, &json!({})).await;

        assert_eq!(status, StatusCode::OK, "{untyped}");
        assert_eq!(
            untyped["file_type_id"], notice["file_type_id"],
            "a patch without a type keeps it"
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

        let impacts = app
            .touched(&format!("{file_types}/entries/{}", retyped["file_type_id"]))
            .await;

        assert_eq!(impacts.len(), 1);
        assert_eq!(impacts[0].0, "product_version_file");

        let (status, _) = app
            .delete(&format!(
                "{file_types}/entries/{}?replacement_id={}",
                retyped["file_type_id"], notice["file_type_id"]
            ))
            .await;

        let (_, files) = app.get(&format!("{v1_uri}/files")).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(
            files[0]["file_type_id"], notice["file_type_id"],
            "a deleted type moves its files to the replacement"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_file_can_be_attached_once_to_each_version(pool: PgPool) {
        let app = TestApp::new(pool);
        let (product_uri, v1_uri, notice) = lampe_orbit_with_files(&app).await;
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

        assert_eq!(same_version.0, StatusCode::CONFLICT, "{}", same_version.1);
        assert_eq!(same_version.1["code"], "name_taken");
        assert_eq!(other_version.0, StatusCode::CREATED, "{}", other_version.1);
        assert_eq!(other_version.1["id"], notice["id"]);

        let (status, v3) = app.json("POST", &format!("{product_uri}/versions"), &json!({})).await;

        assert_eq!(status, StatusCode::CREATED, "{v3}");

        let (status, unclassified) = app
            .json(
                "POST",
                &format!("{product_uri}/versions/{}/files", v3["id"]),
                &json!({ "file_id": notice["id"] }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{unclassified}");
        assert_eq!(unclassified["id"], notice["id"]);
        assert_eq!(unclassified["file_type_id"], Value::Null);
        assert_eq!(entries(&app, "file_type").await, [json!(["Notice", null, 2])]);

        let file_types = app.referential("file_type").await;

        let impacts = app
            .touched(&format!("{file_types}/entries/{}", notice["file_type_id"]))
            .await;

        assert_eq!(impacts.len(), 2);
        assert_ne!(
            impacts[0], impacts[1],
            "the two attachment links have distinct identities"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn removing_a_file_a_model_or_a_product_keeps_the_files(pool: PgPool) {
        let app = TestApp::new(pool);
        let (product_uri, v1_uri, notice) = lampe_orbit_with_files(&app).await;
        let notice_uri = format!("{v1_uri}/files/{}", notice["id"]);
        let (_, v1) = app.get(&v1_uri).await;

        let (status, _) = app.delete(&notice_uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(
            app.get(&format!("/api/files/{}", notice["id"])).await.0,
            StatusCode::OK,
            "a detached file remains available"
        );

        let (status, without_model) = app.json("PATCH", &v1_uri, &json!({ "model_file_id": null })).await;

        assert_eq!(status, StatusCode::OK, "{without_model}");
        assert_eq!(
            app.get(&format!("/api/files/{}", v1["model_file_id"])).await.0,
            StatusCode::OK,
            "a detached model remains available"
        );

        let model = app.upload_file("Lampe Orbit.step", b"ISO-10303-21;").await;
        let (status, _) = app.json("PATCH", &v1_uri, &json!({ "model_file_id": model })).await;

        assert_eq!(status, StatusCode::OK, "a STEP file is a 3D model");

        let (status, _) = app.delete(&product_uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(
            app.get(&format!("/api/files/{model}")).await.0,
            StatusCode::OK,
            "deleting a product keeps its versions' models"
        );
        assert_eq!(
            std::fs::read_dir(app.storage_dir()).unwrap().count(),
            3,
            "with their contents"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn deleting_a_version_or_its_environment_keeps_the_files_copied_into_another_version(pool: PgPool) {
        let app = TestApp::new(pool);

        let (status, workshop_north) = app
            .json(
                "POST",
                "/api/environments",
                &json!({ "name": "Workshop North", "electricity_price": "0", "usage": "0.5", "labour_rate": "20" }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{workshop_north}");

        let (status, workshop_south) = app
            .json(
                "POST",
                "/api/environments",
                &json!({ "name": "Workshop South", "electricity_price": "0", "usage": "0.5", "labour_rate": "20" }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{workshop_south}");

        let product = create(
            &app,
            json!({ "category": { "name": "Lamp" }, "collection": { "name": "Alpha" } }),
        )
        .await;

        let versions_uri = format!("/api/products/{}/versions", product["id"]);

        let (status, v1) = app
            .json(
                "POST",
                &versions_uri,
                &json!({ "labour_time": "1800", "environment_id": workshop_north["id"] }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{v1}");

        let v1_uri = format!("{versions_uri}/{}", v1["id"]);
        let model = app.upload_file("Lamp Alpha.3mf", MODEL).await;
        let (status, _) = app.json("PATCH", &v1_uri, &json!({ "model_file_id": model })).await;

        assert_eq!(status, StatusCode::OK);

        let manual = app.upload_file("Guide Alpha.pdf", b"%PDF guide").await;

        let (status, _) = app
            .json(
                "POST",
                &format!("{v1_uri}/files"),
                &json!({ "file_id": manual, "file_type": { "name": "Guide" } }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED);

        let photo = app.upload_file("Lamp Alpha.png", b"PNG photo").await;
        let _ = add_variant(&app, &v1_uri, json!({ "values": [], "photo_file_id": photo })).await;

        let (status, v2) = app
            .json(
                "POST",
                &versions_uri,
                &json!({ "copy_files": true, "copy_variants": true }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{v2}");

        let v2_uri = format!("{versions_uri}/{}", v2["id"]);
        let (_, v2_files) = app.get(&format!("{v2_uri}/files")).await;
        let (_, v2_variants) = app.get(&format!("{v2_uri}/variants")).await;

        let (status, _) = app.delete(&v1_uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(app.get(&v1_uri).await.0, StatusCode::NOT_FOUND);
        assert_eq!(
            content(&app, &v2["model_file_id"]).await,
            MODEL,
            "the copied model still downloads after deleting version 1"
        );
        assert_eq!(
            content(&app, &v2_files[0]["id"]).await,
            b"%PDF guide",
            "the copied file still downloads after deleting version 1"
        );
        assert_eq!(
            content(&app, &v2_variants[0]["photo_file_id"]).await,
            b"PNG photo",
            "the copied variant photo still downloads after deleting version 1"
        );

        let (status, v3) = app
            .json(
                "POST",
                &versions_uri,
                &json!({
                    "copy_files": true,
                    "copy_variants": true,
                    "environment_id": workshop_south["id"],
                }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{v3}");

        let v3_uri = format!("{versions_uri}/{}", v3["id"]);
        let (_, v3_files) = app.get(&format!("{v3_uri}/files")).await;
        let (_, v3_variants) = app.get(&format!("{v3_uri}/variants")).await;

        let (status, _) = app.delete(&format!("/api/environments/{}", workshop_north["id"])).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(app.get(&v2_uri).await.0, StatusCode::NOT_FOUND);
        assert_eq!(
            content(&app, &v3["model_file_id"]).await,
            MODEL,
            "the copied model still downloads after deleting the source environment"
        );
        assert_eq!(
            content(&app, &v3_files[0]["id"]).await,
            b"%PDF guide",
            "the copied file still downloads after deleting the source environment"
        );
        assert_eq!(
            content(&app, &v3_variants[0]["photo_file_id"]).await,
            b"PNG photo",
            "the copied variant photo still downloads after deleting the source environment"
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
        let (status, version) = app.json("POST", &versions_uri, &first_version(app).await).await;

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
    async fn options_use_attributes_under_their_own_names_and_go_with_a_deleted_attribute(pool: PgPool) {
        let app = TestApp::new(pool);
        let (taille_uri, taille, sizes) = attribute(&app, "Taille", "code", &["M", "L"]).await;
        let (couleur_uri, couleur, colours) = attribute(&app, "Couleur", "colour", &["Café", "Blé", "Lin"]).await;
        let [cafe, ble, lin] = [&colours[0], &colours[1], &colours[2]];

        let (_, lampe) = with_version(
            &app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Orbit" } }),
        )
        .await;

        let (_, applique) = with_version(
            &app,
            json!({ "category": { "name": "Applique" }, "collection": { "name": "Orbit" } }),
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
        assert_eq!((&read_cafe["code"], &read_cafe["uses"]), (&json!("CA"), &json!(2)));
        assert_eq!(
            app.touched(&cafe_uri).await,
            [
                (
                    "product_version_option".to_owned(),
                    applique_couleur["id"].as_i64().unwrap()
                ),
                ("product_version_option".to_owned(), socle["id"].as_i64().unwrap()),
            ],
            "both products use Café"
        );

        let (status, _) = app.json("PATCH", &taille_uri, &json!({ "name": "Dimension" })).await;

        let (m_cafe_ble, _) = add_variant(
            &app,
            &lampe,
            json!({ "values": [value(&size, &sizes[0]), value(&socle, cafe), value(&abat_jour, ble)] }),
        )
        .await;

        let (_, impact) = app.get(&format!("{taille_uri}/deletion-impact")).await;

        let size_impact = impact
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["kind"] == "product_version_option")
            .unwrap();

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            (
                &size_impact["id"],
                &size_impact["label"],
                &size_impact["takes"][0]["id"]
            ),
            (&size["id"], &json!("Lampe Orbit v1 · Dimension"), &m_cafe_ble["id"]),
            "renaming an attribute renames it in products, and deleting it deletes its options with the variants taking its values"
        );

        let (status, _) = app.delete(&taille_uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(
            app.get(&format!("{lampe}/options")).await.1,
            json!([socle, abat_jour]),
            "deleting an attribute deletes the options using it"
        );
        assert_eq!(
            app.get(&format!("{lampe}/variants")).await.1,
            json!([]),
            "and their variants"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn options_keep_to_their_attribute_and_their_own_version(pool: PgPool) {
        let app = TestApp::new(pool);
        let (_, couleur, colours) = attribute(&app, "Couleur", "colour", &["Café"]).await;
        let (_, taille, sizes) = attribute(&app, "Taille", "code", &["M"]).await;

        let (_, lampe) = with_version(
            &app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Orbit" } }),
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
            json!({ "category": { "name": "Applique" }, "collection": { "name": "Orbit" } }),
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
    async fn a_new_version_can_start_from_the_options_of_the_current_one(pool: PgPool) {
        let app = TestApp::new(pool);
        let (_, couleur, colours) = attribute(&app, "Couleur", "colour", &["Café", "Blé"]).await;

        let (versions_uri, v1) = with_version(
            &app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Orbit" } }),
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

    /// A variant value: the value `value` of the option `option`.
    fn value(option: &Value, value: &Value) -> Value {
        json!({ "option_id": option["id"], "value_id": value["id"] })
    }

    /// Adds the variant `new` to the version at `version_uri`, checking it is added, and returns it with its URI.
    async fn add_variant(app: &TestApp, version_uri: &str, new: Value) -> (Value, String) {
        let (status, variant) = app.json("POST", &format!("{version_uri}/variants"), &new).await;

        assert_eq!(status, StatusCode::CREATED, "{variant}");

        let uri = format!("{version_uri}/variants/{}", variant["id"]);

        (variant, uri)
    }

    /// What previewing the SKU of the variant at `variant_uri` of the version at `version_uri` answers, from its
    /// values and the pattern `pattern` or else the settings' one, leaving the variant out.
    async fn sku_preview(
        app: &TestApp,
        version_uri: &str,
        variant_uri: &str,
        pattern: Option<&str>,
    ) -> (StatusCode, Value) {
        let (_, variant) = app.get(variant_uri).await;

        let request = json!({ "values": variant["values"], "pattern": pattern, "excluded_variant_id": variant["id"] });

        app.json("POST", &format!("{version_uri}/variants/sku"), &request).await
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn variants_keep_their_sku_unique_within_their_version_until_regenerated(pool: PgPool) {
        let app = TestApp::new(pool);
        let (_, taille, sizes) = attribute(&app, "Taille", "code", &["L"]).await;
        let (_, couleur, colours) = attribute(&app, "Couleur", "colour", &["Café", "Blé", "Lin"]).await;
        let colour_ids: Vec<_> = colours.iter().map(|colour| colour["id"].clone()).collect();

        let (versions_uri, v1) = with_version(
            &app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Orbit" } }),
        )
        .await;

        add_option(
            &app,
            &v1,
            json!({ "referential_id": taille, "value_ids": [sizes[0]["id"]] }),
        )
        .await;
        add_option(&app, &v1, json!({ "referential_id": couleur, "value_ids": colour_ids })).await;

        let (_, v2) = app.json("POST", &versions_uri, &json!({ "copy_options": true })).await;
        let v2 = format!("{versions_uri}/{}", v2["id"]);
        let (_, v1_options) = app.get(&format!("{v1}/options")).await;
        let (_, v2_options) = app.get(&format!("{v2}/options")).await;
        let [size, colour] = [&v2_options[0], &v2_options[1]];
        let [cafe, ble, lin] = [&colours[0], &colours[1], &colours[2]];

        let (l_cafe, l_cafe_uri) = add_variant(
            &app,
            &v2,
            json!({ "values": [value(colour, cafe), value(size, &sizes[0])] }),
        )
        .await;

        let (l_ble, l_ble_uri) = add_variant(
            &app,
            &v2,
            json!({ "values": [value(size, &sizes[0]), value(colour, ble)] }),
        )
        .await;

        assert_eq!(
            (&l_cafe["sku"], &l_ble["sku"]),
            (&json!("ORB-LAM-L-CA"), &json!("ORB-LAM-L-BL")),
            "a SKU joins the codes of the collection, the category and the values, leaving out the missing name"
        );
        assert_eq!(
            l_cafe["values"],
            json!([value(size, &sizes[0]), value(colour, cafe)]),
            "values follow the options"
        );

        let (status, error) = app
            .json(
                "POST",
                &format!("{v2}/variants"),
                &json!({ "values": [value(size, &sizes[0]), value(colour, ble)] }),
            )
            .await;

        assert_eq!(status, StatusCode::CONFLICT, "{error}");
        assert_eq!(
            error["code"], "variant_taken",
            "two variants of a version cannot share their values"
        );

        let (v1_l_cafe, _) = add_variant(
            &app,
            &v1,
            json!({ "values": [value(&v1_options[0], &sizes[0]), value(&v1_options[1], cafe)] }),
        )
        .await;

        assert_eq!(
            v1_l_cafe["sku"], "ORB-LAM-L-CA",
            "a SKU is unique within its version only"
        );

        let (status, error) = app
            .json(
                "PATCH",
                &l_cafe_uri,
                &json!({ "values": [value(size, &sizes[0]), value(colour, ble)] }),
            )
            .await;

        assert_eq!(status, StatusCode::CONFLICT, "{error}");
        assert_eq!(
            error["code"], "variant_taken",
            "a variant cannot take the values of another"
        );

        let (status, same) = app
            .json(
                "PATCH",
                &l_cafe_uri,
                &json!({ "values": [value(size, &sizes[0]), value(colour, cafe)] }),
            )
            .await;

        assert_eq!(status, StatusCode::OK, "{same}");
        assert_eq!(
            same["sku"], "ORB-LAM-L-CA",
            "resending its own values keeps the variant as it is"
        );

        for (uri, colour_value) in [(&l_cafe_uri, lin), (&l_ble_uri, cafe)] {
            let (status, changed) = app
                .json(
                    "PATCH",
                    uri,
                    &json!({ "values": [value(size, &sizes[0]), value(colour, colour_value)] }),
                )
                .await;

            assert_eq!(status, StatusCode::OK, "{changed}");
            assert_eq!(changed["values"][1], value(colour, colour_value));
        }

        let (_, l_lin) = app.get(&l_cafe_uri).await;
        let (_, l_cafe) = app.get(&l_ble_uri).await;

        assert_eq!(
            (&l_lin["sku"], &l_cafe["sku"]),
            (&json!("ORB-LAM-L-CA"), &json!("ORB-LAM-L-BL")),
            "changing the values keeps the SKU"
        );
        assert_eq!(
            sku_preview(&app, &v2, &l_cafe_uri, None).await.1,
            json!({ "status": "free", "sku": "ORB-LAM-L-LI" })
        );
        assert_eq!(
            sku_preview(&app, &v2, &l_ble_uri, None).await.1,
            json!({ "status": "numbered", "sku": "ORB-LAM-L-CA-2" }),
            "another variant has the SKU its values make"
        );

        let (status, unchanged) = app.json("PATCH", &l_ble_uri, &json!({ "sku": "ORB-X" })).await;

        assert_eq!(status, StatusCode::OK, "{unchanged}");
        assert_eq!(unchanged["sku"], "ORB-LAM-L-BL", "a client cannot set a SKU");

        let (status, error) = app.json("PUT", &format!("{l_ble_uri}/sku"), &json!({})).await;

        assert_eq!(status, StatusCode::CONFLICT, "{error}");
        assert_eq!(error["code"], "sku_taken", "regenerating needs the SKU to be free");

        let (status, regenerated) = app.json("PUT", &format!("{l_cafe_uri}/sku"), &json!({})).await;

        assert_eq!(status, StatusCode::OK, "{regenerated}");
        assert_eq!(regenerated["sku"], "ORB-LAM-L-LI");
        assert_eq!(
            sku_preview(&app, &v2, &l_cafe_uri, None).await.1,
            json!({ "status": "free", "sku": "ORB-LAM-L-LI" }),
            "the values make the SKU the variant has"
        );
        assert_eq!(
            sku_preview(&app, &v2, &l_ble_uri, None).await.1,
            json!({ "status": "free", "sku": "ORB-LAM-L-CA" }),
            "a regenerated SKU frees the previous one"
        );
        assert_eq!(
            sku_preview(&app, &v2, &l_cafe_uri, Some("{name}")).await.1,
            json!({ "status": "none" }),
            "a pattern making a blank SKU makes none"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn new_variants_take_the_sku_of_the_settings_pattern_numbered_when_taken(pool: PgPool) {
        let app = TestApp::new(pool);
        let (_, taille, sizes) = attribute(&app, "Taille", "code", &["M", "L"]).await;
        let (_, couleur, colours) = attribute(&app, "Couleur", "colour", &["Café", "Lin"]).await;

        let (_, version) = with_version(
            &app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Valoria" }, "name": "Nova" }),
        )
        .await;

        let size = add_option(
            &app,
            &version,
            json!({ "referential_id": taille, "value_ids": [sizes[0]["id"], sizes[1]["id"]] }),
        )
        .await;

        let colour = add_option(
            &app,
            &version,
            json!({ "referential_id": couleur, "value_ids": [colours[0]["id"], colours[1]["id"]] }),
        )
        .await;

        let values = |size_value: &Value, colour_value: &Value| json!({ "values": [value(&size, size_value), value(&colour, colour_value)] });

        let (m_cafe, m_cafe_uri) = add_variant(&app, &version, values(&sizes[0], &colours[0])).await;

        assert_eq!(m_cafe["sku"], "VAL-LAM-NOV-M-CA");

        let (status, preview) = sku_preview(&app, &version, &m_cafe_uri, Some("AC/{category}/{options}")).await;

        assert_eq!(status, StatusCode::OK, "{preview}");
        assert_eq!(
            preview,
            json!({ "status": "free", "sku": "AC/LAM/M-CA" }),
            "a pattern shows the SKU it would make"
        );
        assert_eq!(
            sku_preview(&app, &version, &m_cafe_uri, Some("{size}")).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );

        let (status, settings) = app
            .json(
                "PATCH",
                "/api/settings",
                &json!({ "sku_pattern": "AC/{category}/{options}" }),
            )
            .await;

        assert_eq!(status, StatusCode::OK, "{settings}");

        let (l_lin, _) = add_variant(&app, &version, values(&sizes[1], &colours[1])).await;

        assert_eq!(
            l_lin["sku"], "AC/LAM/L-LI",
            "a new variant gets the SKU of the settings' pattern"
        );
        assert_eq!(
            app.get(&m_cafe_uri).await.1["sku"],
            "VAL-LAM-NOV-M-CA",
            "changing the pattern keeps the existing SKUs"
        );
        assert_eq!(
            sku_preview(&app, &version, &m_cafe_uri, None).await.1,
            json!({ "status": "free", "sku": "AC/LAM/M-CA" })
        );

        app.json("PATCH", "/api/settings", &json!({ "sku_pattern": "AC-{name}" }))
            .await;

        let (m_lin, _) = add_variant(&app, &version, values(&sizes[0], &colours[1])).await;
        let (l_cafe, l_cafe_uri) = add_variant(&app, &version, values(&sizes[1], &colours[0])).await;

        assert_eq!(
            (&m_lin["sku"], &l_cafe["sku"]),
            (&json!("AC-NOV"), &json!("AC-NOV-2")),
            "a SKU another variant has takes the first free number"
        );
        assert_eq!(
            sku_preview(&app, &version, &l_cafe_uri, None).await.1,
            json!({ "status": "numbered", "sku": "AC-NOV-2" }),
            "another variant has the SKU its values make"
        );

        let (status, error) = app.json("PUT", &format!("{l_cafe_uri}/sku"), &json!({})).await;

        assert_eq!(status, StatusCode::CONFLICT, "{error}");
        assert_eq!(error["code"], "sku_taken");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn values_tell_the_sku_a_new_variant_would_get_without_adding_it(pool: PgPool) {
        let app = TestApp::new(pool);
        let (_, taille, sizes) = attribute(&app, "Taille", "code", &["M", "L"]).await;
        let (_, couleur, colours) = attribute(&app, "Couleur", "colour", &["Café", "Blé"]).await;

        let (_, version) = with_version(
            &app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Nuvo" } }),
        )
        .await;

        let size = add_option(
            &app,
            &version,
            json!({ "referential_id": taille, "value_ids": [sizes[0]["id"], sizes[1]["id"]] }),
        )
        .await;

        let colour = add_option(
            &app,
            &version,
            json!({ "referential_id": couleur, "value_ids": [colours[0]["id"], colours[1]["id"]] }),
        )
        .await;

        let sku_uri = format!("{version}/variants/sku");
        let l_cafe = json!({ "values": [value(&size, &sizes[1]), value(&colour, &colours[0])] });
        let l_ble = json!({ "values": [value(&size, &sizes[1]), value(&colour, &colours[1])] });

        let (l_cafe_variant, _) = add_variant(&app, &version, l_cafe.clone()).await;

        let (status, free) = app.json("POST", &sku_uri, &l_ble).await;

        assert_eq!(status, StatusCode::OK, "{free}");
        assert_eq!(free, json!({ "status": "free", "sku": "NUV-LAM-L-BL" }));
        assert_eq!(
            app.json("POST", &sku_uri, &l_cafe).await.1,
            json!({ "status": "values_taken", "sku": "NUV-LAM-L-CA" })
        );
        assert_eq!(
            app.json(
                "POST",
                &sku_uri,
                &json!({ "values": l_cafe["values"], "excluded_variant_id": l_cafe_variant["id"] })
            )
            .await
            .1,
            json!({ "status": "free", "sku": "NUV-LAM-L-CA" }),
            "the variant left out takes neither the values nor the SKU"
        );
        assert_eq!(
            app.json("POST", &sku_uri, &json!({ "values": [value(&size, &sizes[1])] }))
                .await
                .1,
            json!({ "status": "none" }),
            "an option lacking its value makes no SKU"
        );
        assert_eq!(
            app.json("POST", &sku_uri, &json!({ "values": [value(&size, &colours[1])] }))
                .await
                .0,
            StatusCode::UNPROCESSABLE_ENTITY,
            "a value its option does not use is refused"
        );
        assert_eq!(
            app.get(&format!("{version}/variants"))
                .await
                .1
                .as_array()
                .unwrap()
                .len(),
            1,
            "nothing is stored"
        );

        app.json(
            "PATCH",
            "/api/settings",
            &json!({ "sku_pattern": "{collection}-{category}" }),
        )
        .await;

        let m_cafe = json!({ "values": [value(&size, &sizes[0]), value(&colour, &colours[0])] });
        let (m_cafe, _) = add_variant(&app, &version, m_cafe).await;

        assert_eq!(m_cafe["sku"], "NUV-LAM");

        assert_eq!(
            app.json("POST", &sku_uri, &l_ble).await.1,
            json!({ "status": "numbered", "sku": "NUV-LAM-2" }),
            "a SKU another variant has shows the number adding the variant gives"
        );
        assert_eq!(
            app.json("POST", "/api/products/0/versions/0/variants/sku", &l_ble)
                .await
                .0,
            StatusCode::NOT_FOUND
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn variants_take_one_value_of_each_option_and_follow_their_values(pool: PgPool) {
        let app = TestApp::new(pool);
        let (_, taille, sizes) = attribute(&app, "Taille", "code", &["M", "L"]).await;
        let (couleur_uri, couleur, colours) = attribute(&app, "Couleur", "colour", &["Café", "Blé"]).await;

        let (_, lampe) = with_version(
            &app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Orbit" } }),
        )
        .await;

        let (_, applique) = with_version(
            &app,
            json!({ "category": { "name": "Applique" }, "collection": { "name": "Orbit" } }),
        )
        .await;

        let size = add_option(
            &app,
            &lampe,
            json!({ "referential_id": taille, "value_ids": [sizes[1]["id"]] }),
        )
        .await;

        let colour = add_option(
            &app,
            &lampe,
            json!({ "referential_id": couleur, "value_ids": [colours[0]["id"], colours[1]["id"]] }),
        )
        .await;

        let elsewhere = add_option(
            &app,
            &applique,
            json!({ "referential_id": couleur, "value_ids": [colours[0]["id"]] }),
        )
        .await;

        let [l, cafe, ble] = [&sizes[1], &colours[0], &colours[1]];

        for values in [
            json!([value(&size, l)]),
            json!([value(&size, &sizes[0]), value(&colour, cafe)]),
            json!([value(&size, l), value(&colour, cafe), value(&colour, ble)]),
            json!([value(&size, l), value(&colour, cafe), value(&elsewhere, cafe)]),
        ] {
            let (status, error) = app
                .json("POST", &format!("{lampe}/variants"), &json!({ "values": values }))
                .await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{values}");
            assert_eq!(error["code"], "invalid_input", "{values}: {error}");
        }

        let photo = app.upload_file("Lampe Orbit L Café.jpg", b"JPEG").await;

        let (variant, variant_uri) = add_variant(
            &app,
            &lampe,
            json!({
                "values": [value(&size, l), value(&colour, cafe)],
                "photo_file_id": photo,
                "price": "150",
                "length": "300000",
                "weight": "1200",
            }),
        )
        .await;

        assert_eq!((&variant["photo_file_id"], &variant["price"]), (&photo, &json!("150")));
        assert_eq!(
            (&variant["length"], &variant["width"], &variant["weight"]),
            (&json!("300000"), &Value::Null, &json!("1200"))
        );

        let (status, cleared) = app
            .json("PATCH", &variant_uri, &json!({ "price": null, "length": null }))
            .await;

        assert_eq!(status, StatusCode::OK, "{cleared}");
        assert_eq!(
            (&cleared["price"], &cleared["length"], &cleared["weight"]),
            (&Value::Null, &Value::Null, &json!("1200")),
            "null clears the price and a dimension; other fields stay"
        );

        let (status, _) = app
            .json(
                "PATCH",
                &format!("{lampe}/options/{}", colour["id"]),
                &json!({ "name": "Teinte" }),
            )
            .await;

        let cafe_uri = format!("{couleur_uri}/entries/{}", cafe["id"]);

        let (status_code, _) = app
            .json("PATCH", &cafe_uri, &json!({ "name": "Moka", "code": "MO" }))
            .await;

        let (_, variant) = app.get(&variant_uri).await;

        assert_eq!((status, status_code), (StatusCode::OK, StatusCode::OK));
        assert_eq!(
            variant["values"],
            json!([value(&size, l), value(&colour, cafe)]),
            "changing an option or renaming a value keeps the variant's values"
        );
        assert_eq!(variant["sku"], "ORB-LAM-L-CA", "changing a code keeps the SKU");
        assert_eq!(
            sku_preview(&app, &lampe, &variant_uri, None).await.1,
            json!({ "status": "free", "sku": "ORB-LAM-L-MO" })
        );

        let (_, finition, finishes) = attribute(&app, "Finition", "code", &["Mat"]).await;

        add_option(
            &app,
            &lampe,
            json!({ "referential_id": finition, "value_ids": [finishes[0]["id"]] }),
        )
        .await;

        assert_eq!(
            sku_preview(&app, &lampe, &variant_uri, None).await.1,
            json!({ "status": "none" }),
            "an option given after the variant leaves it without a value"
        );

        let (status, error) = app.json("PUT", &format!("{variant_uri}/sku"), &json!({})).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
        assert_eq!(error["code"], "invalid_input", "values missing an option make no SKU");

        let (_, before) = app.get(&variant_uri).await;

        let (status, kept) = app
            .json("PATCH", &variant_uri, &json!({ "values": before["values"] }))
            .await;

        assert_eq!(status, StatusCode::OK, "{kept}");
        assert_eq!(
            kept["values"], before["values"],
            "an unchanged selection need not supply the later option"
        );

        let elsewhere_uri = format!("{applique}/variants/{}", variant["id"]);

        assert_eq!(app.get(&elsewhere_uri).await.0, StatusCode::NOT_FOUND);
        assert_eq!(app.delete(&elsewhere_uri).await.0, StatusCode::NOT_FOUND);

        let (status, _) = app.delete(&variant_uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(app.get(&format!("{lampe}/variants")).await.1, json!([]));
        assert_eq!(
            app.get(&format!("/api/files/{photo}")).await.0,
            StatusCode::OK,
            "deleting a variant keeps its photo"
        );
    }

    /// Lampe Orbit v2 with the options Taille (L) and Couleur (Café, Blé) and the variants L Café and L Blé: the URIs
    /// of the version and of Couleur, the options, the values L, Café and Blé, and the variants.
    async fn lampe_orbit_l_cafe_and_l_ble(app: &TestApp) -> (String, String, [Value; 2], [Value; 3], [Value; 2]) {
        let (_, taille, sizes) = attribute(app, "Taille", "code", &["L"]).await;
        let (couleur_uri, couleur, colours) = attribute(app, "Couleur", "colour", &["Café", "Blé"]).await;

        let (versions_uri, _) = with_version(
            app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Orbit" } }),
        )
        .await;

        let (_, v2) = app.json("POST", &versions_uri, &json!({})).await;
        let v2 = format!("{versions_uri}/{}", v2["id"]);
        let [l, cafe, ble] = [&sizes[0], &colours[0], &colours[1]];

        let size = add_option(app, &v2, json!({ "referential_id": taille, "value_ids": [l["id"]] })).await;

        let colour = add_option(
            app,
            &v2,
            json!({ "referential_id": couleur, "value_ids": [cafe["id"], ble["id"]] }),
        )
        .await;

        let (l_cafe, _) = add_variant(app, &v2, json!({ "values": [value(&size, l), value(&colour, cafe)] })).await;
        let (l_ble, _) = add_variant(app, &v2, json!({ "values": [value(&size, l), value(&colour, ble)] })).await;

        (
            v2,
            couleur_uri,
            [size, colour],
            [l.clone(), cafe.clone(), ble.clone()],
            [l_cafe, l_ble],
        )
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn unpicking_a_value_or_removing_an_option_deletes_the_variants_taking_it(pool: PgPool) {
        let app = TestApp::new(pool);

        let (v2, couleur_uri, [size, colour], [l, cafe, ble], [l_cafe, l_ble]) =
            lampe_orbit_l_cafe_and_l_ble(&app).await;

        let cafe_uri = format!("{couleur_uri}/entries/{}", cafe["id"]);
        let (_, read_cafe) = app.get(&cafe_uri).await;
        assert_eq!(read_cafe["uses"], 2, "the option and the variant count as uses");
        assert_eq!(
            app.touched(&cafe_uri).await,
            [
                ("product_variant".to_owned(), l_cafe["id"].as_i64().unwrap()),
                ("product_version_option".to_owned(), colour["id"].as_i64().unwrap()),
            ],
            "deleting a value deletes the variants taking it"
        );

        let (_, l_cafe) = app.get(&format!("{v2}/variants/{}", l_cafe["id"])).await;
        let photo = app.upload_file("L Blé.png", b"PNG").await;
        let l_ble_uri = format!("{v2}/variants/{}", l_ble["id"]);
        let (status, _) = app.json("PATCH", &l_ble_uri, &json!({ "photo_file_id": photo })).await;

        assert_eq!(status, StatusCode::OK);

        let colour_uri = format!("{v2}/options/{}", colour["id"]);

        let (status, unpicked) = app
            .get(&format!("{v2}/variants?option={}&value={}", colour["id"], ble["id"]))
            .await;

        assert_eq!(status, StatusCode::OK, "{unpicked}");
        assert_eq!(
            unpicked,
            json!([app.get(&l_ble_uri).await.1]),
            "unpicking Blé would delete L Blé"
        );

        let (status, _) = app
            .json("PATCH", &colour_uri, &json!({ "value_ids": [cafe["id"]] }))
            .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            app.get(&format!("{v2}/variants")).await.1,
            json!([l_cafe]),
            "unpicking a value deletes the variants taking it"
        );
        assert_eq!(
            app.get(&format!("/api/files/{photo}")).await.0,
            StatusCode::OK,
            "their photos remain available"
        );

        let (status, _) = app
            .json("PATCH", &colour_uri, &json!({ "value_ids": [cafe["id"], ble["id"]] }))
            .await;

        let (new_l_ble, _) =
            add_variant(&app, &v2, json!({ "values": [value(&size, &l), value(&colour, &ble)] })).await;

        let (_, removed) = app.get(&format!("{v2}/variants?option={}", colour["id"])).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            removed,
            json!([new_l_ble, l_cafe]),
            "removing Couleur would delete the variants taking one of its values"
        );
        assert_eq!(
            app.get(&format!("{v2}/variants?value={}", ble["id"])).await.1,
            json!([new_l_ble])
        );

        let (status, _) = app.delete(&colour_uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(
            app.get(&format!("{v2}/variants")).await.1,
            json!([]),
            "removing an option deletes the variants taking one of its values"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn deleting_a_value_deletes_the_variants_taking_it(pool: PgPool) {
        let app = TestApp::new(pool);
        let (v2, _, [size, colour], [l, cafe, _], [l_cafe, l_ble]) = lampe_orbit_l_cafe_and_l_ble(&app).await;
        let l_uri = format!("/api/referentials/{}/entries/{}", size["referential_id"], l["id"]);
        let photo = app.upload_file("L Café.png", b"PNG").await;

        let (status, _) = app
            .json(
                "PATCH",
                &format!("{v2}/variants/{}", l_cafe["id"]),
                &json!({ "photo_file_id": photo }),
            )
            .await;

        assert_eq!(status, StatusCode::OK);

        assert_eq!(
            app.touched(&l_uri).await,
            [
                ("product_variant".to_owned(), l_ble["id"].as_i64().unwrap()),
                ("product_variant".to_owned(), l_cafe["id"].as_i64().unwrap()),
                ("product_version_option".to_owned(), size["id"].as_i64().unwrap()),
            ],
            "the impact lists the variants deleting the value deletes"
        );

        let (status, error) = app.delete(&format!("{l_uri}?replacement_id={}", cafe["id"])).await;

        assert_eq!(
            status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "a value of another attribute cannot replace it"
        );
        assert_eq!(error["code"], "unknown_reference");

        let (status, _) = app.delete(&l_uri).await;
        let mut size_without_l = size.clone();

        size_without_l["value_ids"] = json!([]);

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(app.get(&format!("{v2}/variants")).await.1, json!([]));
        assert_eq!(
            app.get(&format!("{v2}/options")).await.1,
            json!([size_without_l, colour]),
            "the option stays without the value"
        );
        assert_eq!(
            app.get(&format!("/api/files/{photo}")).await.0,
            StatusCode::OK,
            "the variants' photos remain available"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_replacement_value_takes_the_variants_and_options_unless_two_variants_become_alike(pool: PgPool) {
        let app = TestApp::new(pool);
        let (v2, couleur_uri, [_, colour], [_, cafe, ble], [l_cafe, l_ble]) = lampe_orbit_l_cafe_and_l_ble(&app).await;

        let lin = app
            .create(&format!("{couleur_uri}/entries"), &json!({ "name": "Lin" }))
            .await;

        let cafe_uri = format!("{couleur_uri}/entries/{}", cafe["id"]);
        let (status, impact) = app.get(&format!("{cafe_uri}/deletion-impact")).await;

        let shown: Vec<_> = impact
            .as_array()
            .unwrap()
            .iter()
            .map(|row| {
                (
                    row["kind"].clone(),
                    row["id"].clone(),
                    row["effect"].clone(),
                    row["field"].clone(),
                )
            })
            .collect();

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            shown,
            [
                (
                    json!("product_variant"),
                    l_cafe["id"].clone(),
                    json!("deleted"),
                    json!("value_id")
                ),
                (
                    json!("product_version_option"),
                    colour["id"].clone(),
                    json!("cleared"),
                    json!("value_ids")
                ),
            ]
        );

        let (status, error) = app.delete(&format!("{cafe_uri}?replacement_id={}", ble["id"])).await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "replacement_duplicates");
        assert_eq!(
            error["items"][0]["id"], l_cafe["id"],
            "L Café would take Blé like L Blé: {error}"
        );

        let (status, attribute_impact) = app.get(&format!("{couleur_uri}/deletion-impact")).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(attribute_impact[0]["kind"], "product_version_option");
        assert_eq!(
            attribute_impact[0]["takes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|variant| variant["id"].clone())
                .collect::<Vec<_>>(),
            [l_ble["id"].clone(), l_cafe["id"].clone()],
            "deleting Couleur deletes its option with the variants taking its values"
        );

        let (status, _) = app.delete(&format!("{cafe_uri}?replacement_id={}", lin["id"])).await;

        assert_eq!(status, StatusCode::NO_CONTENT);

        let (_, moved) = app.get(&format!("{v2}/variants/{}", l_cafe["id"])).await;
        let (_, options) = app.get(&format!("{v2}/options")).await;

        assert_eq!(moved["values"][1]["value_id"], lin["id"], "L Café now takes Lin");
        assert_eq!(moved["sku"], l_cafe["sku"], "a variant keeps its SKU");
        assert_eq!(options[1]["id"], colour["id"]);
        assert_eq!(
            options[1]["value_ids"],
            json!([ble["id"], lin["id"]]),
            "Couleur picks Lin instead of Café"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn copies_of_variants_take_their_source_and_a_new_version_its_variants(pool: PgPool) {
        let app = TestApp::new(pool);
        let (_, taille, sizes) = attribute(&app, "Taille", "code", &["L"]).await;
        let (_, couleur, colours) = attribute(&app, "Couleur", "colour", &["Café", "Blé", "Lin"]).await;
        let colour_ids: Vec<_> = colours.iter().map(|colour| colour["id"].clone()).collect();

        let (versions_uri, v1) = with_version(
            &app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Orbit" } }),
        )
        .await;

        add_option(
            &app,
            &v1,
            json!({ "referential_id": taille, "value_ids": [sizes[0]["id"]] }),
        )
        .await;
        add_option(&app, &v1, json!({ "referential_id": couleur, "value_ids": colour_ids })).await;

        let (_, v2) = app.json("POST", &versions_uri, &json!({ "copy_options": true })).await;
        let v2 = format!("{versions_uri}/{}", v2["id"]);
        let (_, v2_options) = app.get(&format!("{v2}/options")).await;
        let [size, colour] = [&v2_options[0], &v2_options[1]];
        let [cafe, ble, lin] = [&colours[0], &colours[1], &colours[2]];
        let photo = app.upload_file("L Blé.png", b"PNG").await;

        let (l_ble, l_ble_uri) = add_variant(
            &app,
            &v2,
            json!({
                "values": [value(size, &sizes[0]), value(colour, ble)],
                "photo_file_id": photo,
                "price_including_vat": "79",
                "length": "300000",
                "weight": "1200",
            }),
        )
        .await;

        let (status, l_lin) = app
            .json(
                "POST",
                &format!("{l_ble_uri}/copies"),
                &json!({ "values": [value(size, &sizes[0]), value(colour, lin)] }),
            )
            .await;

        assert_eq!(l_lin["price_including_vat"], "79");
        assert_eq!(status, StatusCode::CREATED, "{l_lin}");
        assert_eq!(l_lin["sku"], "ORB-LAM-L-LI", "a copy gets the SKU its values make");
        assert_eq!(
            (&l_lin["price"], &l_lin["length"], &l_lin["weight"]),
            (&l_ble["price"], &l_ble["length"], &l_ble["weight"]),
            "a copy takes its source's price and characteristics by default"
        );
        assert_eq!(l_lin["photo_file_id"], photo, "a copy links its source's photo");
        assert_eq!(content(&app, &l_lin["photo_file_id"]).await, b"PNG");

        let (status, l_cafe) = app
            .json(
                "POST",
                &format!("{l_ble_uri}/copies"),
                &json!({
                    "values": [value(size, &sizes[0]), value(colour, cafe)],
                    "price": null,
                    "copy_characteristics": false,
                }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{l_cafe}");
        assert_eq!(
            (
                &l_cafe["sku"],
                &l_cafe["photo_file_id"],
                &l_cafe["price"],
                &l_cafe["length"],
                &l_cafe["weight"]
            ),
            (
                &json!("ORB-LAM-L-CA"),
                &Value::Null,
                &Value::Null,
                &Value::Null,
                &Value::Null
            ),
            "a copy takes neither its source's characteristics nor its price when asked not to"
        );

        let (status, error) = app
            .json(
                "POST",
                &format!("{l_ble_uri}/copies"),
                &json!({ "values": [value(size, &sizes[0]), value(colour, ble)] }),
            )
            .await;

        assert_eq!(status, StatusCode::CONFLICT, "{error}");
        assert_eq!(
            error["code"], "variant_taken",
            "a copy cannot take the values of another variant"
        );

        let (status, v3) = app.json("POST", &versions_uri, &json!({ "copy_variants": true })).await;

        assert_eq!(status, StatusCode::CREATED, "{v3}");

        let v3 = format!("{versions_uri}/{}", v3["id"]);
        let (_, v3_options) = app.get(&format!("{v3}/options")).await;
        let (_, v2_variants) = app.get(&format!("{v2}/variants")).await;
        let (_, v3_variants) = app.get(&format!("{v3}/variants")).await;

        let skus_and_prices = |variants: &Value| -> Vec<_> {
            variants
                .as_array()
                .unwrap()
                .iter()
                .map(|variant| (variant["sku"].clone(), variant["price"].clone()))
                .collect()
        };

        assert_eq!(
            v3_options.as_array().unwrap().len(),
            2,
            "copying variants copies the options"
        );
        assert_eq!(
            skus_and_prices(&v3_variants),
            skus_and_prices(&v2_variants),
            "the copied variants keep their SKUs and prices"
        );
        assert_eq!(
            v3_variants[0]["values"],
            json!([value(&v3_options[0], &sizes[0]), value(&v3_options[1], ble)]),
            "the copied variants take the copied options' values"
        );
        assert_eq!(
            v3_variants[0]["photo_file_id"], photo,
            "a copied variant links its source's photo"
        );

        let (status, _) = app
            .json(
                "PATCH",
                &format!("{v3}/variants/{}", v3_variants[0]["id"]),
                &json!({ "price": "180", "photo_file_id": null }),
            )
            .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            app.get(&l_ble_uri).await.1,
            l_ble,
            "changing a copied variant leaves its source unchanged"
        );
        assert_eq!(content(&app, &photo).await, b"PNG");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn only_active_priced_variants_contribute_to_price_and_margin_ranges(pool: PgPool) {
        let app = TestApp::new(pool);
        let (_, size, sizes) = attribute(&app, "Size", "code", &["S", "M", "L"]).await;
        let ids: Vec<_> = sizes.iter().map(|size| &size["id"]).collect();

        let (_, version) = with_version(
            &app,
            json!({ "category": { "name": "Lamp" }, "collection": { "name": "Orbit" } }),
        )
        .await;

        let option = add_option(&app, &version, json!({ "referential_id": size, "value_ids": ids })).await;
        let values = |index: usize| [value(&option, &sizes[index])];
        let figures = format!("{version}/figures");
        let (_, small) = add_variant(&app, &version, json!({ "values": values(0) })).await;
        let (_, medium) = add_variant(&app, &version, json!({ "values": values(1), "price": "22.123456789" })).await;

        let large = app
            .create(
                &format!("{medium}/copies"),
                &json!({ "values": values(2), "price_including_vat": "52.8" }),
            )
            .await;

        assert_eq!(large["price"], "44");
        assert_eq!(app.get(&medium).await.1["price"], "22.123456789");

        let summary = app.get(&figures).await.1;

        assert_eq!(summary["unpriced_variants"], 1);
        assert_eq!(summary["price"], json!({ "lowest": "22.123456789", "highest": "44" }));

        assert_eq!(
            summary["price_including_vat"],
            json!({ "lowest": "26.5481481468", "highest": "52.8" })
        );

        let large = format!("{version}/variants/{}", large["id"]);

        for (uri, change) in [
            (&large, json!({ "archived": true })),
            (&medium, json!({ "price": null })),
        ] {
            assert_eq!(app.json("PATCH", uri, &change).await.0, StatusCode::OK);
        }

        let summary = app.get(&figures).await.1;
        let cleared = app.get(&format!("{medium}/figures")).await.1;

        assert_eq!(summary["unpriced_variants"], 2);
        assert_eq!(
            summary["manufacturing_cost"],
            json!({ "lowest": "10", "highest": "10" })
        );
        assert_eq!(cleared["manufacturing_cost"]["total"], "10");
        assert_eq!(
            cleared["suggested_price"],
            json!({"status":"available","price":"40","binding_target":"reseller","delta":null})
        );

        for field in [
            "price",
            "price_including_vat",
            "reseller_price",
            "direct_margin",
            "reseller_margin",
        ] {
            assert_eq!(summary[field], Value::Null);
            assert_eq!(cleared[field], Value::Null);
        }

        assert_eq!(
            app.json("PATCH", &small, &json!({ "price": "0" })).await.0,
            StatusCode::OK
        );

        let summary = app.get(&figures).await.1;

        assert_eq!(summary["unpriced_variants"], 1);

        for field in ["price", "price_including_vat", "reseller_price"] {
            assert_eq!(summary[field], json!({ "lowest": "0", "highest": "0" }));
        }

        assert_eq!(summary["direct_margin"], Value::Null);
        assert_eq!(summary["reseller_margin"], Value::Null);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn vat_changes_only_the_public_price_including_tax(pool: PgPool) {
        let app = TestApp::new(pool.clone());
        let (_, version) = with_version(
            &app,
            json!({ "category": { "name": "Lamp" }, "collection": { "name": "Orbit" } }),
        )
        .await;

        let (created, variant) =
            add_variant(&app, &version, json!({ "values": [], "price_including_vat": "120" })).await;

        assert_eq!(created["price"], "100");
        assert_eq!(created["price_including_vat"], "120");

        let figures = format!("{variant}/figures");
        let before = app.get(&figures).await.1;
        let change_rate = async |rate: &str| {
            let (status, settings) = app.json("PATCH", "/api/settings", &json!({ "vat_rate": rate })).await;

            assert_eq!(status, StatusCode::OK, "{settings}");
            assert_eq!(settings["vat_rate"], rate);
        };

        change_rate("0.1").await;

        let after = app.get(&figures).await.1;

        assert_eq!(after["price_including_vat"], "110");
        for field in ["price", "reseller_price", "direct_margin", "reseller_margin"] {
            assert_ne!(before[field], Value::Null);
            assert_eq!(before[field], after[field]);
        }

        let preview = "/api/products/price-preview";
        let ht = json!({ "price": "90" });
        let both = app.json("POST", preview, &ht).await.1;

        assert_eq!(both, json!({ "price": "90", "price_including_vat": "99" }));
        assert_eq!(app.get(&variant).await.1["price"], "100");
        assert_eq!(
            app.json("PATCH", &variant, &both).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(app.json("PATCH", &variant, &ht).await.1["price_including_vat"], "99");

        change_rate("0.2").await;

        let ttc = json!({ "price_including_vat": "19.95" });
        let saved = app.json("PATCH", &variant, &ttc).await.1;

        assert_eq!(saved["price"], "16.625");
        assert_eq!(app.get(&variant).await.1["price_including_vat"], "19.95");

        let ttc = json!({ "price_including_vat": "19.99" });
        let proposed = app.json("POST", preview, &ttc).await.1;

        assert_eq!(
            proposed,
            json!({ "price": "16.6583333333", "price_including_vat": "19.99" })
        );
        assert_eq!(app.json("PATCH", &variant, &ttc).await.0, StatusCode::OK);
        assert_eq!(
            app.json("PATCH", &variant, &json!({ "weight": "500" })).await.0,
            StatusCode::OK
        );
        assert_eq!(app.get(&variant).await.1["price_including_vat"], "19.99");

        let stored: String = sqlx::query_scalar("SELECT price::text FROM product_variants")
            .fetch_one(&pool)
            .await
            .unwrap();

        assert_eq!(stored, "16.6583333333");

        change_rate("0").await;

        let zero = app.get(&variant).await.1;

        assert_eq!(zero["price"], proposed["price"]);
        assert_eq!(zero["price_including_vat"], proposed["price"]);

        change_rate("0.2").await;
        assert_eq!(app.get(&variant).await.1["price_including_vat"], "19.99");

        let tiny_ttc = json!({ "price_including_vat": "0.00000000001" });

        assert_eq!(
            app.json("POST", preview, &tiny_ttc).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(
            app.json("PATCH", &variant, &tiny_ttc).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(app.get(&variant).await.1["price"], proposed["price"]);

        let clear = json!({ "price_including_vat": null });
        let cleared = app.json("PATCH", &variant, &clear).await.1;

        assert_eq!(cleared["price"], Value::Null);
        assert_eq!(cleared["price_including_vat"], Value::Null);
        assert_eq!(
            app.json("PATCH", &variant, &json!({ "price_including_vat": "0" }))
                .await
                .1["price"],
            "0"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_vat_increase_cannot_make_an_existing_price_unreadable(pool: PgPool) {
        let app = TestApp::new(pool);
        let (_, version) = with_version(
            &app,
            json!({ "category": { "name": "Lamp" }, "collection": { "name": "Orbit" } }),
        )
        .await;

        let (_, size, sizes) = attribute(&app, "Size", "code", &["S", "L"]).await;
        let option = add_option(
            &app,
            &version,
            json!({ "referential_id": size, "value_ids": [sizes[0]["id"], sizes[1]["id"]] }),
        )
        .await;
        let price = "50000000000000000000000000000";
        let (_, variant) = add_variant(
            &app,
            &version,
            json!({ "values": [value(&option, &sizes[1])], "price": price }),
        )
        .await;

        add_variant(
            &app,
            &version,
            json!({ "values": [value(&option, &sizes[0])], "price": "10" }),
        )
        .await;

        assert_eq!(
            app.json("PATCH", "/api/settings", &json!({ "vat_rate": "1" })).await.0,
            StatusCode::OK
        );

        let (status, record) = app.get(&variant).await;

        assert_eq!(status, StatusCode::OK, "{record}");
        assert_eq!(record["price"], price);
        assert_eq!(record["price_including_vat"], Value::Null);

        let (status, figures) = app.get(&format!("{version}/figures")).await;

        assert_eq!(status, StatusCode::OK, "{figures}");
        assert_eq!(figures["price"]["highest"], price);
        assert_eq!(figures["price_including_vat"], Value::Null);
        assert_eq!(figures["reseller_price"], Value::Null);
        assert_eq!(
            app.json("PATCH", &variant, &json!({ "price": price })).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(
            app.json("PATCH", &variant, &json!({ "price": null })).await.0,
            StatusCode::OK
        );
        assert_eq!(app.get(&variant).await.1["price"], Value::Null);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn archived_variants_keep_their_sku_and_values_and_come_last(pool: PgPool) {
        let app = TestApp::new(pool);
        let (_, couleur, colours) = attribute(&app, "Couleur", "colour", &["Sable", "Brume", "Ardoise"]).await;
        let colour_ids: Vec<_> = colours.iter().map(|colour| colour["id"].clone()).collect();

        let (versions_uri, v1) = with_version(
            &app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Nordis" } }),
        )
        .await;

        let colour = add_option(&app, &v1, json!({ "referential_id": couleur, "value_ids": colour_ids })).await;
        let [sable, brume, ardoise] = [&colours[0], &colours[1], &colours[2]];
        let (sable_variant, _) = add_variant(&app, &v1, json!({ "values": [value(&colour, sable)] })).await;

        let (brume_variant, brume_uri) =
            add_variant(&app, &v1, json!({ "values": [value(&colour, brume)], "price": "180" })).await;

        let skus = |variants: &Value| -> Vec<Value> {
            variants
                .as_array()
                .unwrap()
                .iter()
                .map(|variant| variant["sku"].clone())
                .collect()
        };

        assert_eq!(brume_variant["archived"], false, "a variant starts active");
        assert_eq!(brume_variant["price"], "180");

        let (status, archived) = app.json("PATCH", &brume_uri, &json!({ "archived": true })).await;

        assert_eq!(status, StatusCode::OK, "{archived}");
        assert_eq!(
            (
                &archived["archived"],
                &archived["sku"],
                &archived["values"],
                &archived["price"]
            ),
            (
                &json!(true),
                &brume_variant["sku"],
                &brume_variant["values"],
                &brume_variant["price"]
            ),
            "an archived variant keeps its SKU, values and price"
        );
        assert_eq!(
            skus(&app.get(&format!("{v1}/variants")).await.1),
            [sable_variant["sku"].clone(), brume_variant["sku"].clone()],
            "archived variants come after the active ones"
        );

        let (status, error) = app
            .json(
                "POST",
                &format!("{v1}/variants"),
                &json!({ "values": [value(&colour, brume)] }),
            )
            .await;

        assert_eq!(status, StatusCode::CONFLICT, "{error}");
        assert_eq!(
            error["code"], "variant_taken",
            "another variant cannot take an archived variant's values"
        );

        let (status, _) = app
            .json("PATCH", &brume_uri, &json!({ "values": [value(&colour, ardoise)] }))
            .await;

        assert_eq!(status, StatusCode::OK);

        let (status, numbered) = app
            .json(
                "POST",
                &format!("{v1}/variants"),
                &json!({ "values": [value(&colour, brume)] }),
            )
            .await;

        let numbered_sku = format!("{}-2", brume_variant["sku"].as_str().unwrap());

        assert_eq!(status, StatusCode::CREATED, "{numbered}");
        assert_eq!(
            numbered["sku"], numbered_sku,
            "a new variant is numbered rather than taking an archived variant's SKU"
        );
        assert_eq!(
            app.delete(&format!("{v1}/variants/{}", numbered["id"])).await.0,
            StatusCode::NO_CONTENT
        );

        let (status, v2) = app.json("POST", &versions_uri, &json!({ "copy_variants": true })).await;
        let (_, copied) = app.get(&format!("{versions_uri}/{}/variants", v2["id"])).await;

        assert_eq!(status, StatusCode::CREATED, "{v2}");
        assert_eq!(
            (skus(&copied), &copied[1]["archived"]),
            (
                vec![sable_variant["sku"].clone(), brume_variant["sku"].clone()],
                &json!(true)
            ),
            "a new version copies the archived variants too, archived"
        );

        let (status, restored) = app.json("PATCH", &brume_uri, &json!({ "archived": false })).await;

        assert_eq!(status, StatusCode::OK, "{restored}");
        assert_eq!(
            (&restored["archived"], &restored["sku"], &restored["price"]),
            (&json!(false), &brume_variant["sku"], &brume_variant["price"]),
            "a restored variant keeps its SKU and price"
        );
        assert_eq!(
            skus(&app.get(&format!("{v1}/variants")).await.1),
            [brume_variant["sku"].clone(), sable_variant["sku"].clone()],
            "a restored variant is listed by SKU among the active ones again"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn deleting_a_product_deletes_its_variants_but_keeps_their_photos(pool: PgPool) {
        let app = TestApp::new(pool);

        let product = create(
            &app,
            json!({ "category": { "name": "Lampe" }, "collection": { "name": "Orbit" }, "name": "Mono" }),
        )
        .await;

        let product_uri = format!("/api/products/{}", product["id"]);

        let (_, version) = app
            .json("POST", &format!("{product_uri}/versions"), &first_version(&app).await)
            .await;

        let version_uri = format!("{product_uri}/versions/{}", version["id"]);
        let photo = app.upload_file("Lampe Orbit Mono.png", b"PNG").await;

        let (variant, _) = add_variant(&app, &version_uri, json!({ "values": [], "photo_file_id": photo })).await;

        assert_eq!(
            variant["sku"], "ORB-LAM-MON",
            "a version without options has a variant without values"
        );

        let (status, _) = app.delete(&product_uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(
            app.get(&format!("/api/files/{photo}")).await.0,
            StatusCode::OK,
            "deleting a product keeps its variants' photos"
        );
        assert_eq!(std::fs::read_dir(app.storage_dir()).unwrap().count(), 1);
    }

    /// Creates a product of the collection Velia named `name`, with `count` versions and returns its URI and versions.
    async fn velia_with_versions(app: &TestApp, name: &str, count: usize) -> (String, Vec<Value>) {
        let product = create(
            app,
            json!({ "category": { "name": "Lamp" }, "collection": { "name": "Velia" }, "name": name }),
        )
        .await;

        let product_uri = format!("/api/products/{}", product["id"]);
        let mut versions = Vec::new();

        for _ in 0..count {
            let (status, version) = app
                .json("POST", &format!("{product_uri}/versions"), &first_version(app).await)
                .await;

            assert_eq!(status, StatusCode::CREATED, "{version}");
            versions.push(version);
        }

        (product_uri, versions)
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn deleting_the_current_version_makes_its_replacement_current_and_never_gives_numbers_again(pool: PgPool) {
        let app = TestApp::new(pool);
        let (product_uri, versions) = velia_with_versions(&app, "Arden", 3).await;
        let [v1, v2, v3] = [&versions[0], &versions[1], &versions[2]];
        let (other_uri, other_versions) = velia_with_versions(&app, "Brisa", 1).await;
        let v3_uri = format!("{product_uri}/versions/{}", v3["id"]);

        for (uri, code) in [
            (v3_uri.clone(), "replacement_required"),
            (format!("{v3_uri}?replacement_id={}", v3["id"]), "unknown_reference"),
            (
                format!("{v3_uri}?replacement_id={}", other_versions[0]["id"]),
                "unknown_reference",
            ),
        ] {
            let (status, error) = app.delete(&uri).await;

            assert_eq!(
                (status, &error["code"]),
                (StatusCode::UNPROCESSABLE_ENTITY, &json!(code)),
                "{uri}"
            );
        }

        assert_eq!(
            app.get(&v3_uri).await.0,
            StatusCode::OK,
            "a refused deletion changes nothing"
        );

        let (status, _) = app.delete(&format!("{v3_uri}?replacement_id={}", v1["id"])).await;

        assert_eq!(status, StatusCode::NO_CONTENT);

        let (_, product) = app.get(&product_uri).await;

        assert_eq!(
            product["current_version_id"], v1["id"],
            "the replacement becomes current"
        );
        assert_eq!(
            product["last_version_number"], 3,
            "the product keeps the last number given"
        );

        let (status, v4) = app.json("POST", &format!("{product_uri}/versions"), &json!({})).await;

        assert_eq!(status, StatusCode::CREATED, "{v4}");
        assert_eq!(v4["number"], 4, "a deleted number is never given again");

        let (status, _) = app.delete(&format!("{product_uri}/versions/{}", v2["id"])).await;

        assert_eq!(status, StatusCode::NO_CONTENT, "another version needs no replacement");
        assert_eq!(
            app.get(&product_uri).await.1["current_version_id"],
            v4["id"],
            "deleting another version keeps the current one"
        );

        let (status, list) = app.get(&format!("{product_uri}/versions")).await;

        let numbers: Vec<_> = list
            .as_array()
            .unwrap()
            .iter()
            .map(|version| version["number"].clone())
            .collect();

        assert_eq!(status, StatusCode::OK);
        assert_eq!(numbers, [json!(1), json!(4)]);

        let (status, error) = app.delete(&format!("{other_uri}/versions/{}", v1["id"])).await;

        assert_eq!(
            (status, &error["code"]),
            (StatusCode::NOT_FOUND, &json!("not_found")),
            "a version is deleted only under its product"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn deleting_a_product_or_a_version_lists_the_versions_and_variants_it_takes(pool: PgPool) {
        let app = TestApp::new(pool);
        let (variant_uri, [product, v1, variant]) = app.create_variant("Desk").await;
        let product_uri = format!("/api/products/{}", product["id"]);
        let v1_uri = format!("{product_uri}/versions/{}", v1["id"]);
        let (other_uri, _) = velia_with_versions(&app, "Brisa", 1).await;

        let variant_item = json!({
            "kind": "product_variant",
            "id": variant["id"],
            "label": variant["sku"],
            "parents": [
                { "kind": "product", "id": product["id"] },
                { "kind": "product_version", "id": v1["id"] },
            ],
        });

        let deleted = |item: &Value, takes: Value| {
            let mut impact = item.clone();

            impact["effect"] = json!("deleted");
            impact["takes"] = takes;
            impact
        };

        let product_item = json!({ "kind": "product", "id": product["id"], "label": "Lamp Orbit Desk", "parents": [] });

        assert_eq!(
            app.get(&format!("{v1_uri}/deletion-impact")).await,
            (
                StatusCode::OK,
                json!([deleted(&product_item, json!([])), deleted(&variant_item, json!([]))])
            ),
            "deleting the last version deletes the product"
        );

        let (status, v2) = app.json("POST", &format!("{product_uri}/versions"), &json!({})).await;

        assert_eq!(status, StatusCode::CREATED, "{v2}");

        let v1_item = json!({
            "kind": "product_version",
            "id": v1["id"],
            "label": "Lamp Orbit Desk v1",
            "parents": [{ "kind": "product", "id": product["id"] }],
        });

        let v2_item = json!({
            "kind": "product_version",
            "id": v2["id"],
            "label": "Lamp Orbit Desk v2",
            "parents": [{ "kind": "product", "id": product["id"] }],
        });

        assert_eq!(
            app.get(&format!("{v1_uri}/deletion-impact")).await,
            (StatusCode::OK, json!([deleted(&variant_item, json!([]))]))
        );
        assert_eq!(
            app.get(&format!("{product_uri}/versions/{}/deletion-impact", v2["id"]))
                .await,
            (StatusCode::OK, json!([]))
        );
        assert_eq!(
            app.get(&format!("{product_uri}/deletion-impact")).await,
            (
                StatusCode::OK,
                json!([deleted(&v1_item, json!([variant_item])), deleted(&v2_item, json!([])),])
            )
        );

        for uri in [
            format!("{other_uri}/versions/{}/deletion-impact", v1["id"]),
            format!("{product_uri}/versions/0/deletion-impact"),
            "/api/products/0/deletion-impact".to_owned(),
        ] {
            assert_eq!(app.get(&uri).await.0, StatusCode::NOT_FOUND, "{uri}");
        }

        assert_eq!(app.delete(&v1_uri).await.0, StatusCode::NO_CONTENT);
        assert_eq!(app.get(&variant_uri).await.0, StatusCode::NOT_FOUND);
        assert_eq!(
            app.get(&format!("{v1_uri}/deletion-impact")).await.0,
            StatusCode::NOT_FOUND
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn deleting_the_only_version_deletes_the_product_and_its_variants_but_keeps_the_files(pool: PgPool) {
        let app = TestApp::new(pool);
        let (product_uri, versions) = velia_with_versions(&app, "Arden", 1).await;
        let version_uri = format!("{product_uri}/versions/{}", versions[0]["id"]);
        let model = app.upload_file("Velia Arden.3mf", MODEL).await;
        let notice = app.upload_file("Velia Arden.pdf", b"%PDF notice").await;
        let photo = app.upload_file("Velia Arden.png", b"PNG").await;

        let (status, _) = app
            .json("PATCH", &version_uri, &json!({ "model_file_id": model }))
            .await;

        assert_eq!(status, StatusCode::OK);

        let (status, _) = app
            .json(
                "POST",
                &format!("{version_uri}/files"),
                &json!({ "file_id": notice, "file_type": { "name": "Notice" } }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED);

        let (_, variant_uri) = add_variant(&app, &version_uri, json!({ "values": [], "photo_file_id": photo })).await;

        let (status, body) = app.delete(&version_uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT, "{body}");

        for gone in [product_uri, version_uri, variant_uri] {
            assert_eq!(app.get(&gone).await.0, StatusCode::NOT_FOUND, "{gone}");
        }

        for kept in [model, notice, photo] {
            assert_eq!(app.get(&format!("/api/files/{kept}")).await.0, StatusCode::OK);
        }

        assert_eq!(std::fs::read_dir(app.storage_dir()).unwrap().count(), 3);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn versions_added_at_once_take_their_own_numbers(pool: PgPool) {
        let app = TestApp::new(pool);
        let (product_uri, _) = velia_with_versions(&app, "Arden", 0).await;
        let versions_uri = format!("{product_uri}/versions");
        let body = first_version(&app).await;

        let ((first_status, first), (second_status, second)) = tokio::join!(
            app.json("POST", &versions_uri, &body),
            app.json("POST", &versions_uri, &body)
        );

        let mut numbers = [first["number"].as_i64(), second["number"].as_i64()];

        numbers.sort();

        assert_eq!(
            (first_status, second_status),
            (StatusCode::CREATED, StatusCode::CREATED)
        );
        assert_eq!(numbers, [Some(1), Some(2)]);
        assert_eq!(app.get(&product_uri).await.1["last_version_number"], 2);
    }

    /// The elements of a recipe: a printed piece with its two versions, the second current, a filament, a cable in
    /// metres and a box of the packaging kind.
    struct RecipeElements {
        piece: Value,
        versions: [Value; 2],
        filament: Value,
        cable: Value,
        box_: Value,
    }

    /// Creates the elements of a recipe, checking each is created.
    async fn recipe_elements(app: &TestApp) -> RecipeElements {
        let created = |(status, value): (StatusCode, Value)| {
            assert_eq!(status, StatusCode::CREATED, "{value}");

            value
        };

        let piece = created(
            app.json("POST", "/api/printed-pieces", &json!({ "reference": "NIMBO-BASE-M" }))
                .await,
        );

        let piece_uri = format!("/api/printed-pieces/{}", piece["id"]);
        let v2 = created(app.json("POST", &format!("{piece_uri}/versions"), &json!({})).await);

        let filament = created(
            app.json(
                "POST",
                "/api/filaments",
                &json!({ "brand": "Filaqo", "kind": { "name": "PLA" }, "colour": "Moka", "shade": "#6f4e37" }),
            )
            .await,
        );

        let cable = created(
            app.json(
                "POST",
                "/api/materials",
                &json!({ "name": "Textile cable", "unit": "metre" }),
            )
            .await,
        );

        let box_ = created(
            app.json(
                "POST",
                "/api/materials",
                &json!({ "name": "Box", "unit": "piece", "kind": "packaging" }),
            )
            .await,
        );

        RecipeElements {
            versions: [piece["current_version"].clone(), v2],
            piece,
            filament,
            cable,
            box_,
        }
    }

    /// Adds the line `new` to the recipe of the variant at `variant_uri`, checking it is added, and returns it.
    async fn add_line(app: &TestApp, variant_uri: &str, new: Value) -> Value {
        let (status, line) = app.json("POST", &format!("{variant_uri}/recipe-lines"), &new).await;

        assert_eq!(status, StatusCode::CREATED, "{line}");

        line
    }

    /// The lines of the recipe of the variant at `variant_uri`, without their identifiers and variant.
    async fn recipe(app: &TestApp, variant_uri: &str) -> Vec<Value> {
        let (status, lines) = app.get(&format!("{variant_uri}/recipe-lines")).await;

        assert_eq!(status, StatusCode::OK, "{lines}");

        lines
            .as_array()
            .unwrap()
            .iter()
            .map(|line| {
                let mut line = line.clone();
                let fields = line.as_object_mut().unwrap();

                fields.remove("id");
                fields.remove("product_variant_id");

                line
            })
            .collect()
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_variant_has_one_recipe_line_per_element(pool: PgPool) {
        let app = TestApp::new(pool);

        let (_, v1) = with_version(
            &app,
            json!({ "category": { "name": "Lamp" }, "collection": { "name": "Nimbo" } }),
        )
        .await;

        let (_, variant_uri) = add_variant(&app, &v1, json!({ "values": [] })).await;
        let lines_uri = format!("{variant_uri}/recipe-lines");
        let elements = recipe_elements(&app).await;

        let (status, wheat) = app
            .json(
                "POST",
                "/api/filaments",
                &json!({ "brand": "Filaqo", "kind": { "name": "PLA" }, "colour": "Wheat", "shade": "#f5deb3" }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{wheat}");

        let (status, cord) = app
            .json("POST", "/api/materials", &json!({ "name": "Cord", "unit": "metre" }))
            .await;

        assert_eq!(status, StatusCode::CREATED, "{cord}");

        let cable_line = json!({ "kind": "material", "material_id": elements.cable["id"], "quantity": "1.5" });
        let cable = add_line(&app, &variant_uri, cable_line.clone()).await;

        add_line(
            &app,
            &variant_uri,
            json!({ "kind": "material", "material_id": cord["id"], "quantity": "2" }),
        )
        .await;

        let piece_line = |filament: &Value| {
            json!({
                "kind": "printed_piece",
                "printed_piece_id": elements.piece["id"],
                "filament_id": filament["id"],
                "count": 1,
            })
        };

        add_line(&app, &variant_uri, piece_line(&elements.filament)).await;

        let wheat_line = add_line(&app, &variant_uri, piece_line(&wheat)).await;
        let recipe_before = recipe(&app, &variant_uri).await;

        assert_eq!(recipe_before.len(), 4, "a piece can be printed in two filaments");

        for new in [cable_line, piece_line(&elements.filament)] {
            let (status, error) = app.json("POST", &lines_uri, &new).await;

            assert_eq!(status, StatusCode::CONFLICT, "{new}: {error}");
            assert_eq!(error["code"], "recipe_element_taken", "{new}");
        }

        let (status, error) = app
            .json(
                "PATCH",
                &format!("{lines_uri}/{}", wheat_line["id"]),
                &json!({ "kind": "printed_piece", "filament_id": elements.filament["id"] }),
            )
            .await;

        assert_eq!(status, StatusCode::CONFLICT, "{error}");
        assert_eq!(error["code"], "recipe_element_taken");

        let (status, error) = app
            .delete(&format!(
                "/api/materials/{}?replacement_id={}",
                elements.cable["id"], cord["id"]
            ))
            .await;

        assert_eq!(status, StatusCode::CONFLICT, "{error}");
        assert_eq!(error["code"], "replacement_duplicates");
        assert_eq!(
            error["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|item| &item["id"])
                .collect::<Vec<_>>(),
            [&cable["id"]],
            "the refusal names the line"
        );
        assert_eq!(
            recipe(&app, &variant_uri).await,
            recipe_before,
            "a refused line or replacement changes nothing"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn replacing_a_recipe_element_keeps_the_line_and_refuses_invalid_replacements(pool: PgPool) {
        let app = TestApp::new(pool);
        let (_, version) = with_version(
            &app,
            json!({ "category": { "name": "Lamp" }, "collection": { "name": "Nimbo" } }),
        )
        .await;

        let (variant, variant_uri) = add_variant(&app, &version, json!({ "values": [] })).await;
        let elements = recipe_elements(&app).await;
        let line = add_line(
            &app,
            &variant_uri,
            json!({
                "kind": "printed_piece", "printed_piece_id": elements.piece["id"],
                "filament_id": elements.filament["id"], "count": 1,
            }),
        )
        .await;

        add_line(
            &app,
            &variant_uri,
            json!({ "kind": "material", "material_id": elements.cable["id"], "quantity": "1.5" }),
        )
        .await;

        let (status, piece) = app
            .json("POST", "/api/printed-pieces", &json!({ "reference": "NIMBO-LID" }))
            .await;

        assert_eq!(status, StatusCode::CREATED, "{piece}");

        let lines_uri = format!("{variant_uri}/recipe-lines");
        let line_uri = format!("{lines_uri}/{}", line["id"]);
        let printed_piece = json!({
            "kind": "printed_piece", "printed_piece_id": piece["id"],
            "printed_piece_version_id": piece["current_version"]["id"],
            "filament_id": elements.filament["id"], "count": 2,
        });

        let packaging = json!({ "kind": "material", "material_id": elements.box_["id"], "quantity": "3" });

        for (element, is_packaging) in [(&printed_piece, false), (&packaging, true), (&printed_piece, false)] {
            let (status, saved) = app
                .json("PATCH", &line_uri, &json!({ "kind": "replace", "element": element }))
                .await;

            assert_eq!(status, StatusCode::OK, "{saved}");

            let mut expected = element.clone();

            expected["id"] = line["id"].clone();
            expected["product_variant_id"] = variant["id"].clone();
            expected["packaging"] = json!(is_packaging);

            assert_eq!(saved, expected);

            let (status, lines) = app.get(&lines_uri).await;

            assert_eq!(status, StatusCode::OK, "{lines}");
            assert!(lines.as_array().unwrap().contains(&expected), "{lines}");
        }

        let (_, before) = app.get(&lines_uri).await;
        let mut wrong_version = printed_piece.clone();

        wrong_version["printed_piece_version_id"] = elements.versions[0]["id"].clone();

        for (element, status, code) in [
            (wrong_version, StatusCode::UNPROCESSABLE_ENTITY, "unknown_reference"),
            (
                json!({ "kind": "material", "material_id": 999, "quantity": "1" }),
                StatusCode::UNPROCESSABLE_ENTITY,
                "unknown_reference",
            ),
            (
                json!({ "kind": "material", "material_id": elements.cable["id"], "quantity": "1.5" }),
                StatusCode::CONFLICT,
                "recipe_element_taken",
            ),
        ] {
            let (actual, error) = app
                .json("PATCH", &line_uri, &json!({ "kind": "replace", "element": element }))
                .await;

            assert_eq!(actual, status, "{error}");
            assert_eq!(error["code"], code);
            assert_eq!(app.get(&lines_uri).await.1, before);
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_recipe_holds_pieces_materials_and_packaging_and_follows_copies(pool: PgPool) {
        let app = TestApp::new(pool);
        let (_, couleur, colours) = attribute(&app, "Colour", "colour", &["Moka", "Wheat", "Linen"]).await;
        let colour_ids: Vec<_> = colours.iter().map(|colour| colour["id"].clone()).collect();

        let (versions_uri, v1) = with_version(
            &app,
            json!({ "category": { "name": "Lamp" }, "collection": { "name": "Nimbo" } }),
        )
        .await;

        let colour = add_option(&app, &v1, json!({ "referential_id": couleur, "value_ids": colour_ids })).await;
        let (_, moka_uri) = add_variant(&app, &v1, json!({ "values": [value(&colour, &colours[0])] })).await;
        let elements = recipe_elements(&app).await;

        add_line(
            &app,
            &moka_uri,
            json!({ "kind": "material", "material_id": elements.box_["id"], "quantity": "1" }),
        )
        .await;

        let base = add_line(
            &app,
            &moka_uri,
            json!({
                "kind": "printed_piece",
                "printed_piece_id": elements.piece["id"],
                "filament_id": elements.filament["id"],
                "count": 1,
            }),
        )
        .await;

        add_line(
            &app,
            &moka_uri,
            json!({ "kind": "material", "material_id": elements.cable["id"], "quantity": "1.5" }),
        )
        .await;

        let piece_line = |version: &Value, count: i32| {
            json!({
                "kind": "printed_piece",
                "printed_piece_id": elements.piece["id"],
                "printed_piece_version_id": version["id"],
                "filament_id": elements.filament["id"],
                "count": count,
                "packaging": false,
            })
        };

        let cable_line = json!({
            "kind": "material", "material_id": elements.cable["id"], "quantity": "1.5", "packaging": false,
        });

        let box_line = json!({
            "kind": "material", "material_id": elements.box_["id"], "quantity": "1", "packaging": true,
        });

        assert_eq!(
            recipe(&app, &moka_uri).await,
            [
                piece_line(&elements.versions[1], 1),
                cable_line.clone(),
                box_line.clone()
            ],
            "the piece takes its current version, and the lines list the pieces, the materials then the packaging"
        );

        let base_uri = format!("{moka_uri}/recipe-lines/{}", base["id"]);

        let (status, changed) = app
            .json(
                "PATCH",
                &base_uri,
                &json!({ "kind": "printed_piece", "printed_piece_version_id": elements.versions[0]["id"], "count": 2 }),
            )
            .await;

        assert_eq!(status, StatusCode::OK, "{changed}");
        assert_eq!(
            (&changed["printed_piece_version_id"], &changed["count"]),
            (&elements.versions[0]["id"], &json!(2)),
            "a line can use an older version of its piece"
        );

        for (patch, code) in [
            (
                json!({ "kind": "material", "quantity": "2" }),
                "recipe_line_kind_mismatch",
            ),
            (json!({ "quantity": "2" }), "invalid_input"),
            (json!({ "kind": "printed_piece", "count": 0 }), "invalid_input"),
            (
                json!({ "kind": "printed_piece", "filament_id": 999 }),
                "unknown_reference",
            ),
        ] {
            let (status, error) = app.json("PATCH", &base_uri, &patch).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{patch}: {error}");
            assert_eq!(error["code"], code, "{patch}");
        }

        let (status, error) = app
            .json(
                "POST",
                &format!("{moka_uri}/recipe-lines"),
                &json!({
                    "kind": "printed_piece",
                    "printed_piece_id": elements.piece["id"],
                    "printed_piece_version_id": 999,
                    "filament_id": elements.filament["id"],
                    "count": 1,
                }),
            )
            .await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
        assert_eq!(error["code"], "unknown_reference", "a line uses a version of its piece");

        let (status, error) = app
            .json(
                "PATCH",
                &format!("/api/materials/{}", elements.cable["id"]),
                &json!({ "unit": "gram" }),
            )
            .await;

        assert_eq!(status, StatusCode::CONFLICT, "{error}");
        assert_eq!(
            error["code"], "unit_in_use",
            "a material keeps its unit while recipes count in it"
        );

        let recipe_of_moka = recipe(&app, &moka_uri).await;

        let (status, wheat) = app
            .json(
                "POST",
                &format!("{moka_uri}/copies"),
                &json!({ "values": [value(&colour, &colours[1])] }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{wheat}");

        let wheat_uri = format!("{v1}/variants/{}", wheat["id"]);

        assert_eq!(
            recipe(&app, &wheat_uri).await,
            recipe_of_moka,
            "a copy takes its source's recipe, keeping its piece versions"
        );

        let (status, error) = app
            .json(
                "PATCH",
                &format!("{wheat_uri}/recipe-lines/{}", base["id"]),
                &json!({ "kind": "printed_piece", "count": 5 }),
            )
            .await;

        assert_eq!(status, StatusCode::NOT_FOUND, "{error}");
        assert_eq!(error["code"], "not_found");
        assert_eq!(
            recipe(&app, &moka_uri).await,
            recipe_of_moka,
            "a line is changed only through its own variant"
        );

        let (status, linen) = app
            .json(
                "POST",
                &format!("{moka_uri}/copies"),
                &json!({ "values": [value(&colour, &colours[2])], "copy_recipe": false }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{linen}");

        let linen_uri = format!("{v1}/variants/{}", linen["id"]);

        assert_eq!(recipe(&app, &linen_uri).await, Vec::<Value>::new());

        let (_, other_uri) = with_version(
            &app,
            json!({ "category": { "name": "Lamp" }, "collection": { "name": "Nimbo" }, "name": "Mini" }),
        )
        .await;

        let (status, error) = app
            .json(
                "POST",
                &format!("{other_uri}/variants"),
                &json!({ "values": [], "copy_recipe_from": 999 }),
            )
            .await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{error}");
        assert_eq!(error["code"], "unknown_reference");

        let (_, mini_uri) = add_variant(
            &app,
            &other_uri,
            json!({ "values": [], "copy_recipe_from": wheat["id"] }),
        )
        .await;

        assert_eq!(
            recipe(&app, &mini_uri).await,
            recipe_of_moka,
            "a new variant can start from another variant's recipe"
        );

        let (status, archived) = app.json("PATCH", &wheat_uri, &json!({ "archived": true })).await;

        assert_eq!(status, StatusCode::OK, "{archived}");

        let (status, v2) = app.json("POST", &versions_uri, &json!({ "copy_variants": true })).await;

        assert_eq!(status, StatusCode::CREATED, "{v2}");

        let v2 = format!("{versions_uri}/{}", v2["id"]);
        let (_, v2_variants) = app.get(&format!("{v2}/variants")).await;

        let moka_copy = v2_variants
            .as_array()
            .unwrap()
            .iter()
            .find(|variant| variant["sku"] == "NIM-LAM-MO")
            .unwrap();

        assert_eq!(
            recipe(&app, &format!("{v2}/variants/{}", moka_copy["id"])).await,
            recipe_of_moka,
            "the variants a new version copies keep their recipes"
        );

        let wheat_copy = v2_variants
            .as_array()
            .unwrap()
            .iter()
            .find(|variant| variant["sku"] == wheat["sku"])
            .unwrap();

        assert_eq!(
            wheat_copy["archived"], true,
            "an archived variant stays archived in the copy"
        );
        assert_eq!(
            recipe(&app, &format!("{v2}/variants/{}", wheat_copy["id"])).await,
            recipe_of_moka,
            "and keeps its recipe"
        );

        let (status, _) = app.delete(&base_uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(
            recipe(&app, &moka_uri).await,
            [cable_line, box_line],
            "deleting a line leaves its copies"
        );
        assert_eq!(recipe(&app, &wheat_uri).await, recipe_of_moka);
        assert_eq!(app.delete(&base_uri).await.0, StatusCode::NOT_FOUND);
        assert_eq!(
            app.get(&format!("{other_uri}/variants/{}/recipe-lines", wheat["id"]))
                .await
                .0,
            StatusCode::NOT_FOUND,
            "a variant's recipe is reached through its own version"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn recipe_lines_go_with_their_variant_and_the_elements_they_use(pool: PgPool) {
        let app = TestApp::new(pool.clone());

        let lines = || async {
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM recipe_lines")
                .fetch_one(&pool)
                .await
                .unwrap()
        };

        let elements = recipe_elements(&app).await;

        let product = create(
            &app,
            json!({ "category": { "name": "Lamp" }, "collection": { "name": "Nimbo" }, "name": "Mini" }),
        )
        .await;

        let versions_uri = format!("/api/products/{}/versions", product["id"]);
        let mut version_ids = Vec::new();
        let mut variant_uris = Vec::new();

        for _ in 0..2 {
            let (status, version) = app.json("POST", &versions_uri, &first_version(&app).await).await;

            assert_eq!(status, StatusCode::CREATED, "{version}");

            let version_uri = format!("{versions_uri}/{}", version["id"]);

            version_ids.push(version["id"].clone());
            let (_, variant_uri) = add_variant(&app, &version_uri, json!({ "values": [] })).await;

            for version in &elements.versions {
                add_line(
                    &app,
                    &variant_uri,
                    json!({
                        "kind": "printed_piece",
                        "printed_piece_id": elements.piece["id"],
                        "printed_piece_version_id": version["id"],
                        "filament_id": elements.filament["id"],
                        "count": 1,
                    }),
                )
                .await;
            }

            for material in [&elements.cable, &elements.box_] {
                add_line(
                    &app,
                    &variant_uri,
                    json!({ "kind": "material", "material_id": material["id"], "quantity": "1" }),
                )
                .await;
            }

            variant_uris.push(variant_uri);
        }

        assert_eq!(lines().await, 8);

        let piece_uri = format!("/api/printed-pieces/{}", elements.piece["id"]);

        let deletions = [
            format!("{piece_uri}/versions/{}", elements.versions[0]["id"]),
            format!("/api/materials/{}", elements.cable["id"]),
        ];

        for uri in &deletions {
            assert_eq!(app.delete(uri).await.0, StatusCode::NO_CONTENT, "{uri}");
        }

        assert_eq!(
            recipe(&app, &variant_uris[0]).await.len(),
            2,
            "deleting a piece version or a material deletes the lines using it"
        );

        assert_eq!(
            app.delete(&format!("/api/filaments/{}", elements.filament["id"]))
                .await
                .0,
            StatusCode::NO_CONTENT
        );
        assert_eq!(
            recipe(&app, &variant_uris[0]).await.len(),
            1,
            "deleting a filament deletes the lines printed in it"
        );

        assert_eq!(app.delete(&variant_uris[0]).await.0, StatusCode::NO_CONTENT);
        assert_eq!(lines().await, 1, "deleting a variant deletes its recipe");

        assert_eq!(
            app.delete(&format!(
                "{versions_uri}/{}?replacement_id={}",
                version_ids[1], version_ids[0]
            ))
            .await
            .0,
            StatusCode::NO_CONTENT
        );
        assert_eq!(lines().await, 0, "deleting a version deletes its variants' recipes");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_variant_costs_each_piece_on_the_machines_of_its_environment_plus_its_materials_and_labour(pool: PgPool) {
        let app = TestApp::new(pool);
        let elements = recipe_elements(&app).await;

        let created = |(status, value): (StatusCode, Value)| {
            assert_eq!(status, StatusCode::CREATED, "{value}");

            value
        };

        let workshop = created(
            app.json(
                "POST",
                "/api/environments",
                &json!({ "name": "Workshop", "electricity_price": "0", "usage": "0.5", "labour_rate": "20" }),
            )
            .await,
        );

        let mut machine_models = Vec::new();

        // Bought 1000 €, lasting 1000 then 500 printing hours: 1 and 2 € an hour, plus 30 % of overhead.
        for (name, lifetime) in [("Swift", "3600000"), ("Fine", "1800000")] {
            let machine_model =
                json!({ "brand": "Printo", "name": name, "power_consumption": "100", "average_lifetime": lifetime });

            machine_models.push(created(app.json("POST", "/api/machine-models", &machine_model).await)["id"].clone());
        }

        for (nickname, machine_model_id, purchase_price, state) in [
            ("Ash", &machine_models[0], "1000", "available"),
            ("Elm", &machine_models[1], "1000", "available"),
            ("Oak", &machine_models[1], "100", "maintenance"),
        ] {
            let machine = json!({
                "nickname": nickname,
                "machine_model_id": machine_model_id,
                "environment_id": workshop["id"],
                "purchase_price": purchase_price,
                "nozzle_diameter": "400",
                "printed_time": "0",
                "state": state,
            });

            created(app.json("POST", "/api/machines", &machine).await);
        }

        let piece_version_uri = format!(
            "/api/printed-pieces/{}/versions/{}/profiles",
            elements.piece["id"], elements.versions[1]["id"]
        );

        // 100 g in 2 h rated 3 stars on the first model, 80 g in 3 h rated 5 stars on the second.
        for (machine_model_id, printing_time, filament_mass, quality) in [
            (&machine_models[0], "7200", "100", 3),
            (&machine_models[1], "10800", "80", 5),
        ] {
            let profile = json!({
                "machine_model_id": machine_model_id,
                "nozzle_diameter": "400",
                "printing_time": printing_time,
                "filament_mass": filament_mass,
                "quality": quality,
            });

            created(app.json("POST", &piece_version_uri, &profile).await);
        }

        let supplier = created(app.json("POST", "/api/suppliers", &json!({ "name": "Makvora" })).await);

        created(
            app.json(
                "POST",
                &format!("/api/filaments/{}/offers", elements.filament["id"]),
                &json!({ "supplier_id": supplier["id"], "lot_price": "20" }),
            )
            .await,
        );

        for (material, lot_price) in [(&elements.cable, "12.90"), (&elements.box_, "3")] {
            created(
                app.json(
                    "POST",
                    &format!("/api/materials/{}/offers", material["id"]),
                    &json!({ "supplier_id": supplier["id"], "lot_price": lot_price, "quantity_per_lot": "10" }),
                )
                .await,
            );
        }

        let (_, version_uri) = with_version(
            &app,
            json!({ "category": { "name": "Lamp" }, "collection": { "name": "Nimbo" } }),
        )
        .await;

        let (variant, variant_uri) = add_variant(&app, &version_uri, json!({ "values": [] })).await;
        let cost_uri = format!("{variant_uri}/cost");

        assert_eq!(
            app.get(&version_uri).await.1["environment_id"],
            workshop["id"],
            "the only environment is the version's by default"
        );

        let lines = [
            json!({ "kind": "printed_piece", "printed_piece_id": elements.piece["id"], "filament_id": elements.filament["id"], "count": 2 }),
            json!({ "kind": "material", "material_id": elements.cable["id"], "quantity": "1.5" }),
            json!({ "kind": "material", "material_id": elements.box_["id"], "quantity": "1" }),
        ];

        let mut line_ids = Vec::new();

        for line in lines {
            line_ids.push(add_line(&app, &variant_uri, line).await["id"].clone());
        }

        let cost =
            |best_price: &str, best_quality: &str| json!({ "best_price": best_price, "best_quality": best_quality });

        let line_cost =
            |line_id: &Value, cost: Value| json!({ "recipe_line_id": line_id, "cost": cost, "missing": null });

        // A piece: 100 g × 0.02 €/g × 1.05 + 2 h × 1.3 €/h = 4.7 €, or 80 g × 0.02 €/g × 1.05 + 3 h × 2.6 €/h = 9.48 €
        // at best quality; the cheaper machine in maintenance does not count. 30 min at 20 €/h of labour.
        assert_eq!(
            app.get(&cost_uri).await.1,
            json!({
                "product_variant_id": variant["id"],
                "manufacturing_cost": cost("21.635", "31.195"),
                "complete": true,
                "labour_cost": "10",
                "recipe_lines": [
                    line_cost(&line_ids[0], cost("9.4", "18.96")),
                    line_cost(&line_ids[1], cost("1.935", "1.935")),
                    line_cost(&line_ids[2], cost("0.3", "0.3")),
                ],
            })
        );

        let (status, body) = app.json("PATCH", &version_uri, &json!({ "environment_id": 0 })).await;

        assert_eq!(
            (status, &body["code"]),
            (StatusCode::UNPROCESSABLE_ENTITY, &json!("unknown_reference"))
        );

        let environment = async |name: &str, labour_rate: &str| {
            let environment =
                json!({ "name": name, "electricity_price": "0", "usage": "0.5", "labour_rate": labour_rate });

            created(app.json("POST", "/api/environments", &environment).await)
        };

        let annex = environment("Annex", "30").await;
        let depot = environment("Depot", "20").await;

        let machine = json!({
            "nickname": "Fir",
            "machine_model_id": machine_models[1],
            "environment_id": annex["id"],
            "purchase_price": "1000",
            "nozzle_diameter": "400",
            "printed_time": "0",
        });

        created(app.json("POST", "/api/machines", &machine).await);

        let (status, body) = app
            .json("PATCH", &version_uri, &json!({ "environment_id": annex["id"] }))
            .await;

        assert_eq!(status, StatusCode::OK, "{body}");

        // Only on the annex's machine of the second model: 9.48 € a piece. 30 min at 30 €/h of labour.
        let (_, in_annex) = app.get(&cost_uri).await;

        assert_eq!(
            (
                &in_annex["recipe_lines"][0]["cost"],
                &in_annex["labour_cost"],
                &in_annex["manufacturing_cost"]
            ),
            (&cost("18.96", "18.96"), &json!("15"), &cost("36.195", "36.195")),
            "a piece prints only on the machines of its version's environment"
        );

        let versions_uri = version_uri.rsplit_once('/').unwrap().0;
        let next = created(app.json("POST", versions_uri, &json!({})).await);

        assert_eq!(
            next["environment_id"], annex["id"],
            "a new version takes the current one's"
        );

        let (status, body) = app
            .json("PATCH", &version_uri, &json!({ "environment_id": depot["id"] }))
            .await;

        assert_eq!(status, StatusCode::OK, "{body}");

        let (_, in_depot) = app.get(&cost_uri).await;

        // The cable, the box and the labour: 1.935 + 0.3 + 10.
        assert_eq!(
            (
                &in_depot["recipe_lines"][0],
                &in_depot["recipe_lines"][1]["cost"],
                &in_depot["labour_cost"],
                &in_depot["manufacturing_cost"],
                &in_depot["complete"],
            ),
            (
                &json!({ "recipe_line_id": line_ids[0], "cost": null, "missing": "no_machine_can_print" }),
                &cost("1.935", "1.935"),
                &json!("10"),
                &cost("12.235", "12.235"),
                &json!(false),
            ),
            "no machine of the depot can print the piece, and the cost adds up the other lines and the labour"
        );

        let piece_line_uri = format!("{variant_uri}/recipe-lines/{}", line_ids[0]);

        let use_piece_version = async |version: &Value| {
            let (status, body) = app
                .json(
                    "PATCH",
                    &piece_line_uri,
                    &json!({ "kind": "printed_piece", "printed_piece_version_id": version["id"] }),
                )
                .await;

            assert_eq!(status, StatusCode::OK, "{body}");
        };

        use_piece_version(&elements.versions[0]).await;

        assert_eq!(
            app.get(&cost_uri).await.1["recipe_lines"][0]["missing"],
            "piece_without_profile"
        );

        use_piece_version(&elements.versions[1]).await;

        let (status, body) = app
            .json("PATCH", &version_uri, &json!({ "environment_id": workshop["id"] }))
            .await;

        assert_eq!(status, StatusCode::OK, "{body}");

        let bulb = created(
            app.json("POST", "/api/materials", &json!({ "name": "Bulb", "unit": "piece" }))
                .await,
        );

        let bulb_line = add_line(
            &app,
            &variant_uri,
            json!({ "kind": "material", "material_id": bulb["id"], "quantity": "1" }),
        )
        .await;

        assert_eq!(
            app.get(&cost_uri).await.1,
            json!({
                "product_variant_id": variant["id"],
                "manufacturing_cost": cost("21.635", "31.195"),
                "complete": false,
                "labour_cost": "10",
                "recipe_lines": [
                    line_cost(&line_ids[0], cost("9.4", "18.96")),
                    line_cost(&line_ids[1], cost("1.935", "1.935")),
                    { "recipe_line_id": bulb_line["id"], "cost": null, "missing": "material_without_offer" },
                    line_cost(&line_ids[2], cost("0.3", "0.3")),
                ],
            }),
            "a material without an offer leaves the cost at the other lines and the labour"
        );

        let spool = created(
            app.json(
                "POST",
                "/api/filaments",
                &json!({ "brand": "Filaqo", "kind": { "name": "PLA" }, "colour": "Wheat", "shade": "#f5deb3" }),
            )
            .await,
        );

        let (status, body) = app
            .json(
                "PATCH",
                &piece_line_uri,
                &json!({ "kind": "printed_piece", "filament_id": spool["id"] }),
            )
            .await;

        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            app.get(&cost_uri).await.1["recipe_lines"][0]["missing"],
            "filament_without_offer"
        );
        assert_eq!(
            app.get(&format!("{version_uri}/variants/0/cost")).await.0,
            StatusCode::NOT_FOUND
        );
    }

    fn reseller_suggestion(price: &str, delta: &str) -> Value {
        json!({"status": "available", "price": price, "binding_target": "reseller", "delta": delta})
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn variant_figures_and_version_spans_follow_the_cost_and_loss_settings(pool: PgPool) {
        let app = TestApp::new(pool);
        let elements = recipe_elements(&app).await;

        let workshop = app
            .create(
                "/api/environments",
                &json!({ "name": "Workshop", "electricity_price": "0", "usage": "0.5", "labour_rate": "20" }),
            )
            .await;

        let models = [
            app.create(
                "/api/machine-models",
                &json!({ "brand": "Printo", "name": "Swift", "power_consumption": "100", "average_lifetime": "3600000" }),
            )
            .await,
            app.create(
                "/api/machine-models",
                &json!({ "brand": "Printo", "name": "Fine", "power_consumption": "100", "average_lifetime": "1800000" }),
            )
            .await,
        ];

        for (nickname, machine_model) in [("Ash", &models[0]), ("Elm", &models[1])] {
            app.create(
                "/api/machines",
                &json!({
                    "nickname": nickname,
                    "machine_model_id": machine_model["id"],
                    "environment_id": workshop["id"],
                    "purchase_price": "1000",
                    "nozzle_diameter": "400",
                    "printed_time": "0",
                }),
            )
            .await;
        }

        let profiles_uri = format!(
            "/api/printed-pieces/{}/versions/{}/profiles",
            elements.piece["id"], elements.versions[1]["id"]
        );

        for (machine_model, printing_time, filament_mass, quality) in
            [(&models[0], "7200", "100", 3), (&models[1], "10800", "80", 5)]
        {
            app.create(
                &profiles_uri,
                &json!({
                    "machine_model_id": machine_model["id"],
                    "nozzle_diameter": "400",
                    "printing_time": printing_time,
                    "filament_mass": filament_mass,
                    "quality": quality,
                }),
            )
            .await;
        }

        let supplier = app.create("/api/suppliers", &json!({ "name": "Material store" })).await;

        app.create(
            &format!("/api/filaments/{}/offers", elements.filament["id"]),
            &json!({ "supplier_id": supplier["id"], "lot_price": "20" }),
        )
        .await;

        let (_, version_uri) = with_version(
            &app,
            json!({ "category": { "name": "Lamp" }, "collection": { "name": "Nimbo" } }),
        )
        .await;

        let (variant, variant_uri) = add_variant(&app, &version_uri, json!({ "values": [], "price": "120" })).await;

        let line = add_line(
            &app,
            &variant_uri,
            json!({
                "kind": "printed_piece",
                "printed_piece_id": elements.piece["id"],
                "printed_piece_version_id": elements.versions[1]["id"],
                "filament_id": elements.filament["id"],
                "count": 1,
            }),
        )
        .await;

        let version_figures_uri = format!("{version_uri}/figures");
        let variant_cost_uri = format!("{variant_uri}/cost");
        let variant_figures_uri = format!("{variant_uri}/figures");
        let margin = |rate: &str| json!({ "rate": rate, "under_target": false });

        let figures = |printing: &str, total: &str, direct: &str, reseller: &str, suggestion: Value| {
            json!({
                "product_variant_id": variant["id"],
                "price": "120",
                "suggested_price": suggestion,
                "price_including_vat": "144",
                "reseller_price": "54.5454545455",
                "unpriced_lines": 0,
                "manufacturing_cost": {
                    "total": total,
                    "printing": printing,
                    "materials": "0",
                    "packaging": "0",
                    "labour": "10",
                },
                "complete": true,
                "direct_margin": margin(direct),
                "reseller_margin": margin(reseller),
            })
        };

        let span = |value: Value| json!({ "lowest": value, "highest": value });

        let assert_figures = async |printing: &str, total: &str, direct: &str, reseller: &str, suggestion: Value| {
            let expected = figures(printing, total, direct, reseller, suggestion);

            assert_eq!(app.get(&variant_figures_uri).await, (StatusCode::OK, expected.clone()));

            let (status, version) = app.get(&version_figures_uri).await;

            assert_eq!(status, StatusCode::OK, "{version}");
            assert_eq!(version["variants"], json!([expected]));
            assert_eq!(version["manufacturing_cost"], span(json!(total)));
            assert_eq!(version["direct_margin"], span(margin(direct)));
            assert_eq!(version["reseller_margin"], span(margin(reseller)));
        };

        let assert_cost = async |best_price: &str, best_quality: &str| {
            let (status, cost) = app.get(&variant_cost_uri).await;

            assert_eq!(status, StatusCode::OK, "{cost}");
            assert_eq!(
                cost["recipe_lines"],
                json!([{
                    "recipe_line_id": line["id"],
                    "cost": { "best_price": best_price, "best_quality": best_quality },
                    "missing": null,
                }])
            );
        };

        // Two hours of the cheaper profile's machine plus 100 g, or three hours of the best profile's plus 80 g.
        assert_cost("4.7", "9.48").await;
        assert_figures(
            "9.48",
            "19.48",
            "0.8376666667",
            "0.6428666667",
            reseller_suggestion("77.92", "42.08"),
        )
        .await;

        app.json("PATCH", "/api/settings", &json!({ "shown_cost": "best_price" }))
            .await;

        assert_figures("4.7", "14.7", "0.8775", "0.7305", reseller_suggestion("58.8", "61.2")).await;

        let (status, settings) = app
            .json("PATCH", "/api/settings", &json!({ "shown_cost": "best_quality" }))
            .await;

        assert_eq!(status, StatusCode::OK, "{settings}");
        assert_figures(
            "9.48",
            "19.48",
            "0.8376666667",
            "0.6428666667",
            reseller_suggestion("77.92", "42.08"),
        )
        .await;

        let (status, settings) = app.json("PATCH", "/api/settings", &json!({ "loss_rate": "0.1" })).await;

        assert_eq!(status, StatusCode::OK, "{settings}");
        assert_cost("4.8", "9.56").await;
        assert_figures(
            "9.56",
            "19.56",
            "0.837",
            "0.6414",
            reseller_suggestion("78.24", "41.76"),
        )
        .await;
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn variants_give_their_reseller_price_split_cost_and_margins_and_versions_their_span(pool: PgPool) {
        let app = TestApp::new(pool);
        let elements = recipe_elements(&app).await;

        let created = |(status, value): (StatusCode, Value)| {
            assert_eq!(status, StatusCode::CREATED, "{value}");

            value
        };

        let supplier = created(app.json("POST", "/api/suppliers", &json!({ "name": "Makvora" })).await);

        for (material, lot_price) in [(&elements.cable, "12.90"), (&elements.box_, "3")] {
            created(
                app.json(
                    "POST",
                    &format!("/api/materials/{}/offers", material["id"]),
                    &json!({ "supplier_id": supplier["id"], "lot_price": lot_price, "quantity_per_lot": "10" }),
                )
                .await,
            );
        }

        let (_, colour, colours) = attribute(&app, "Colour", "colour", &["Moka", "Wheat", "Linen", "Sand"]).await;
        let colour_ids: Vec<_> = colours.iter().map(|colour| colour["id"].clone()).collect();

        let (_, version_uri) = with_version(
            &app,
            json!({ "category": { "name": "Lamp" }, "collection": { "name": "Nimbo" } }),
        )
        .await;

        let option = add_option(
            &app,
            &version_uri,
            json!({ "referential_id": colour, "value_ids": colour_ids }),
        )
        .await;

        let figures_uri = format!("{version_uri}/figures");

        let version = app.get(&version_uri).await.1;
        let version_id = version["id"].clone();
        let (status, empty) = app.get(&figures_uri).await;

        assert_eq!(status, StatusCode::OK, "{empty}");
        assert_eq!(
            empty,
            json!({
                "product_version_id": version_id,
                "unpriced_variants": 0,
                "active_variants": 0,
                "unpriced_lines": 0,
                "labour_cost": "10",
                "variants": [],
                "price": null,
                "price_including_vat": null,
                "reseller_price": null,
                "manufacturing_cost": null,
                "direct_margin": null,
                "reseller_margin": null,
                "complete": true,
            })
        );

        let material = |material: &Value, quantity: &str| json!({ "kind": "material", "material_id": material["id"], "quantity": quantity });
        let preview = format!("{version_uri}/recipe-cost-preview");
        let piece = json!({"kind":"printed_piece", "printed_piece_id":elements.piece["id"], "printed_piece_version_id":elements.versions[0]["id"], "filament_id":elements.filament["id"], "count":2});
        assert_eq!(
            app.json("POST", &preview, &piece).await,
            (StatusCode::OK, json!({"missing":"filament_without_offer"}))
        );
        assert_eq!(
            app.json("POST", &preview, &material(&elements.cable, "1.5")).await,
            (
                StatusCode::OK,
                json!({"cost": {"best_price":"1.935","best_quality":"1.935"}})
            )
        );
        assert_eq!(
            app.get(&figures_uri).await.1,
            empty,
            "a preview adds no line or variant"
        );

        // At 120 €: 1.5 m of cable, a box and 30 min of labour at 20 €/h.
        let (moka, moka_uri) = add_variant(
            &app,
            &version_uri,
            json!({ "values": [value(&option, &colours[0])], "price": "120" }),
        )
        .await;

        let cable_line = add_line(&app, &moka_uri, material(&elements.cable, "1.5")).await;

        add_line(&app, &moka_uri, material(&elements.box_, "1")).await;

        // At 150 €: 2 m of cable, a box and the labour.
        let (wheat, wheat_uri) = add_variant(
            &app,
            &version_uri,
            json!({ "values": [value(&option, &colours[1])], "price": "150" }),
        )
        .await;

        add_line(&app, &wheat_uri, material(&elements.cable, "2")).await;
        add_line(&app, &wheat_uri, material(&elements.box_, "1")).await;

        // At 90 €, with a piece whose filament has no offer.
        let (linen, linen_uri) = add_variant(
            &app,
            &version_uri,
            json!({ "values": [value(&option, &colours[2])], "price": "90" }),
        )
        .await;

        add_line(
            &app,
            &linen_uri,
            json!({ "kind": "printed_piece", "printed_piece_id": elements.piece["id"], "filament_id": elements.filament["id"], "count": 1 }),
        )
        .await;

        // Archived, at 300 € with a box only.
        let (sand, sand_uri) = add_variant(
            &app,
            &version_uri,
            json!({ "values": [value(&option, &colours[3])], "price": "300" }),
        )
        .await;

        add_line(&app, &sand_uri, material(&elements.box_, "1")).await;

        let (status, body) = app.json("PATCH", &sand_uri, &json!({ "archived": true })).await;

        assert_eq!(status, StatusCode::OK, "{body}");

        let (status, body) = app
            .json("PATCH", "/api/settings", &json!({ "reseller_target_margin": "0.8" }))
            .await;

        assert_eq!(status, StatusCode::OK, "{body}");

        let margin = |rate: &str, under_target: Value| json!({ "rate": rate, "under_target": under_target });
        let span = |lowest: Value, highest: Value| json!({ "lowest": lowest, "highest": highest });

        let preview = format!("{version_uri}/suggested-price-preview");
        let mut recipe = json!({"copy_recipe_from": moka["id"]});

        assert_eq!(
            app.json("POST", &preview, &json!({"copy_recipe_from": linen["id"]}))
                .await,
            (StatusCode::OK, json!({"status":"missing_cost"}))
        );
        assert_eq!(
            app.json("POST", &preview, &json!({"copy_recipe_from": 0})).await.0,
            StatusCode::NOT_FOUND
        );

        assert_eq!(
            app.json("POST", &preview, &recipe).await,
            (
                StatusCode::OK,
                json!({"status":"available","price":"134.59","binding_target":"reseller","delta":null})
            )
        );

        recipe["price"] = json!("127.09");
        assert_eq!(
            app.json("POST", &preview, &recipe).await,
            (StatusCode::OK, reseller_suggestion("134.59", "-7.5"))
        );
        assert_eq!(
            app.json(
                "POST",
                &preview,
                &json!({"copy_recipe_from": moka["id"], "price_including_vat": "79"})
            )
            .await,
            (StatusCode::OK, reseller_suggestion("134.59", "-68.7566666667"))
        );
        assert_eq!(app.get(&moka_uri).await.1["price"], "120");

        // 120 / 2.2; 1.935 + 0.3 + 10; (120 − 12.235) / 120 and (54.54… − 12.235) / 54.54…, under the 80 % target.
        let moka_figures = json!({
            "suggested_price": reseller_suggestion("134.59", "-14.59"),
            "unpriced_lines": 0,
            "product_variant_id": moka["id"],
            "price": "120",
            "price_including_vat": "144",
            "reseller_price": "54.5454545455",
            "manufacturing_cost": {
                "total": "12.235",
                "printing": "0",
                "materials": "1.935",
                "packaging": "0.3",
                "labour": "10",
            },
            "complete": true,
            "direct_margin": margin("0.8980416667", json!(false)),
            "reseller_margin": margin("0.7756916667", json!(true)),
        });

        let wheat_figures = json!({
            "suggested_price": reseller_suggestion("141.68", "8.32"),
            "unpriced_lines": 0,
            "product_variant_id": wheat["id"],
            "price": "150",
            "price_including_vat": "180",
            "reseller_price": "68.1818181818",
            "manufacturing_cost": {
                "total": "12.88",
                "printing": "0",
                "materials": "2.58",
                "packaging": "0.3",
                "labour": "10",
            },
            "complete": true,
            "direct_margin": margin("0.9141333333", json!(false)),
            "reseller_margin": margin("0.8110933333", json!(false)),
        });

        let linen_figures = json!({
            "suggested_price": {"status": "missing_cost"},
            "unpriced_lines": 1,
            "product_variant_id": linen["id"],
            "price": "90",
            "price_including_vat": "108",
            "reseller_price": "40.9090909091",
            "manufacturing_cost": {
                "total": "10",
                "printing": "0",
                "materials": "0",
                "packaging": "0",
                "labour": "10",
            },
            "complete": false,
            // Maximums: (90 − 10) / 90 does not tell against the 70 % target, but (40.90… − 10) / 40.90… is under 80 %.
            "direct_margin": margin("0.8888888889", Value::Null),
            "reseller_margin": margin("0.7555555556", json!(true)),
        });

        assert_eq!(
            app.get(&format!("{moka_uri}/figures")).await,
            (StatusCode::OK, moka_figures.clone())
        );

        let (status, figures) = app.get(&figures_uri).await;

        assert_eq!(status, StatusCode::OK, "{figures}");
        assert_eq!(
            app.get("/api/products/current-version-figures").await,
            (StatusCode::OK, json!([figures]))
        );

        let variants = figures["variants"].as_array().unwrap();

        assert_eq!(
            variants
                .iter()
                .map(|variant| &variant["product_variant_id"])
                .collect::<Vec<_>>(),
            [&linen["id"], &moka["id"], &wheat["id"], &sand["id"]],
            "active then archived, each by SKU"
        );
        assert_eq!(variants[..3], [linen_figures, moka_figures, wheat_figures.clone()]);
        assert_eq!(variants[3]["price"], "300", "an archived variant has its figures");
        assert_eq!(
            (
                &figures["price"],
                &figures["reseller_price"],
                &figures["manufacturing_cost"],
                &figures["direct_margin"],
                &figures["reseller_margin"],
                &figures["complete"],
            ),
            (
                &span(json!("90"), json!("150")),
                &span(json!("40.9090909091"), json!("68.1818181818")),
                &span(json!("10"), json!("12.88")),
                &span(
                    margin("0.8888888889", Value::Null),
                    margin("0.9141333333", json!(false))
                ),
                &span(
                    margin("0.7555555556", json!(true)),
                    margin("0.8110933333", json!(false))
                ),
                &json!(false),
            ),
            "spans leave out the archived variant, and count the one with a line without a cost at its minimum cost and \
             maximum margins"
        );

        let (status, body) = app.json("PATCH", &linen_uri, &json!({ "archived": true })).await;

        assert_eq!(status, StatusCode::OK, "{body}");

        let figures = app.get(&figures_uri).await.1;

        assert_eq!(
            (&figures["manufacturing_cost"], &figures["complete"]),
            (&span(json!("12.235"), json!("12.88")), &json!(true)),
            "an archived variant leaves the spans and their completeness alone"
        );

        // Give moka a printed piece with two offers on both its cable and its filament, from two suppliers.
        let machine_model = created(
            app.json(
                "POST",
                "/api/machine-models",
                &json!({ "brand": "Printo", "name": "Swift", "power_consumption": "100", "average_lifetime": "3600000" }),
            )
            .await,
        );

        created(
            app.json(
                "POST",
                "/api/machines",
                &json!({
                    "nickname": "Ash",
                    "machine_model_id": machine_model["id"],
                    "environment_id": version["environment_id"],
                    "purchase_price": "1000",
                    "nozzle_diameter": "400",
                    "printed_time": "0",
                    "state": "available",
                }),
            )
            .await,
        );

        // 100 g in 2 h at 1.3 €/h: 2.6 € of machine cost plus 105 g of filament per piece.
        created(
            app.json(
                "POST",
                &format!(
                    "/api/printed-pieces/{}/versions/{}/profiles",
                    elements.piece["id"], elements.versions[1]["id"]
                ),
                &json!({
                    "machine_model_id": machine_model["id"],
                    "nozzle_diameter": "400",
                    "printing_time": "7200",
                    "filament_mass": "100",
                    "quality": 3,
                }),
            )
            .await,
        );

        let piece_line = add_line(
            &app,
            &moka_uri,
            json!({
                "kind": "printed_piece",
                "printed_piece_id": elements.piece["id"],
                "filament_id": elements.filament["id"],
                "count": 2,
            }),
        )
        .await;

        let second_supplier = created(app.json("POST", "/api/suppliers", &json!({ "name": "Craftavo" })).await);

        let cable_offers_uri = format!("/api/materials/{}/offers", elements.cable["id"]);

        let second_cable_offer = created(
            app.json(
                "POST",
                &cable_offers_uri,
                &json!({ "supplier_id": second_supplier["id"], "lot_price": "15", "quantity_per_lot": "10" }),
            )
            .await,
        );

        let second_cable_offer_uri = format!("{cable_offers_uri}/{}", second_cable_offer["id"]);
        let filament_offers_uri = format!("/api/filaments/{}/offers", elements.filament["id"]);

        created(
            app.json(
                "POST",
                &filament_offers_uri,
                &json!({ "supplier_id": supplier["id"], "lot_price": "20" }),
            )
            .await,
        );

        let second_filament_offer = created(
            app.json(
                "POST",
                &filament_offers_uri,
                &json!({ "supplier_id": second_supplier["id"], "lot_price": "25" }),
            )
            .await,
        );

        let second_filament_offer_uri = format!("{filament_offers_uri}/{}", second_filament_offer["id"]);
        let moka_cost_uri = format!("{moka_uri}/cost");
        let moka_figures_uri = format!("{moka_uri}/figures");
        let cost = |value: &str| json!({ "best_price": value, "best_quality": value });

        let line_cost = |response: &Value, line_id: &Value| {
            response["recipe_lines"]
                .as_array()
                .unwrap()
                .iter()
                .find(|line| line["recipe_line_id"] == *line_id)
                .unwrap()["cost"]
                .clone()
        };

        let set_lot_price = async |offer_uri: &str, lot_price: &str| {
            let (status, body) = app.json("PATCH", offer_uri, &json!({ "lot_price": lot_price })).await;

            assert_eq!(status, StatusCode::OK, "{body}");
        };

        let moka_figures_at = |price: &str,
                               price_including_vat: &str,
                               reseller_price: &str,
                               total: &str,
                               printing: &str,
                               materials: &str,
                               direct: &str,
                               reseller: &str,
                               suggestion: Value| {
            json!({
                "suggested_price": suggestion,
                "product_variant_id": moka["id"],
                "price": price,
                "price_including_vat": price_including_vat,
                "reseller_price": reseller_price,
                "unpriced_lines": 0,
                "manufacturing_cost": {
                    "total": total,
                    "printing": printing,
                    "materials": materials,
                    "packaging": "0.3",
                    "labour": "10",
                },
                "complete": true,
                "direct_margin": margin(direct, json!(false)),
                "reseller_margin": margin(reseller, json!(true)),
            })
        };

        // Baseline: cable at 1.29 €/m (1.935 €) and filament at 20 €/kg (2 × 4.7 = 9.4 €).
        let baseline_figures = moka_figures_at(
            "120",
            "144",
            "54.5454545455",
            "21.635",
            "9.4",
            "1.935",
            "0.8197083333",
            "0.6033583333",
            reseller_suggestion("237.99", "-117.99"),
        );

        let moka_cost = app.get(&moka_cost_uri).await.1;

        assert_eq!(line_cost(&moka_cost, &cable_line["id"]), cost("1.935"));
        assert_eq!(line_cost(&moka_cost, &piece_line["id"]), cost("9.4"));
        assert_eq!(moka_cost["manufacturing_cost"], cost("21.635"));
        assert_eq!(
            app.get(&moka_figures_uri).await,
            (StatusCode::OK, baseline_figures.clone())
        );

        // Promotion on the second supplier's cable offer: 0.80 €/m lowers the cable line to 1.2 €.
        set_lot_price(&second_cable_offer_uri, "8").await;

        let moka_cost = app.get(&moka_cost_uri).await.1;

        assert_eq!(
            line_cost(&moka_cost, &cable_line["id"]),
            cost("1.2"),
            "the cable line follows the cheaper material offer"
        );
        assert_eq!(moka_cost["manufacturing_cost"], cost("20.9"));
        assert_eq!(
            app.get(&moka_figures_uri).await,
            (
                StatusCode::OK,
                moka_figures_at(
                    "120",
                    "144",
                    "54.5454545455",
                    "20.9",
                    "9.4",
                    "1.2",
                    "0.8258333333",
                    "0.6168333333",
                    reseller_suggestion("229.9", "-109.9"),
                ),
            )
        );

        set_lot_price(&second_cable_offer_uri, "15").await;

        let moka_cost = app.get(&moka_cost_uri).await.1;

        assert_eq!(line_cost(&moka_cost, &cable_line["id"]), cost("1.935"));
        assert_eq!(moka_cost["manufacturing_cost"], cost("21.635"));
        assert_eq!(
            app.get(&moka_figures_uri).await,
            (StatusCode::OK, baseline_figures.clone())
        );

        // Promotion on the second supplier's filament offer: 10 €/kg lowers each piece to 3.65 € (7.3 € for 2).
        set_lot_price(&second_filament_offer_uri, "10").await;

        let moka_cost = app.get(&moka_cost_uri).await.1;

        assert_eq!(
            line_cost(&moka_cost, &piece_line["id"]),
            cost("7.3"),
            "the printed piece line follows the cheaper filament offer"
        );
        assert_eq!(moka_cost["manufacturing_cost"], cost("19.535"));
        assert_eq!(
            app.get(&moka_figures_uri).await,
            (
                StatusCode::OK,
                moka_figures_at(
                    "120",
                    "144",
                    "54.5454545455",
                    "19.535",
                    "7.3",
                    "1.935",
                    "0.8372083333",
                    "0.6418583333",
                    reseller_suggestion("214.89", "-94.89"),
                ),
            )
        );

        set_lot_price(&second_filament_offer_uri, "25").await;

        let moka_cost = app.get(&moka_cost_uri).await.1;

        assert_eq!(line_cost(&moka_cost, &piece_line["id"]), cost("9.4"));
        assert_eq!(moka_cost["manufacturing_cost"], cost("21.635"));
        assert_eq!(app.get(&moka_figures_uri).await, (StatusCode::OK, baseline_figures));

        let (status, body) = app.json("PATCH", &moka_uri, &json!({ "price": "160" })).await;

        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            app.get(&moka_figures_uri).await,
            (
                StatusCode::OK,
                moka_figures_at(
                    "160",
                    "192",
                    "72.7272727273",
                    "21.635",
                    "9.4",
                    "1.935",
                    "0.86478125",
                    "0.70251875",
                    reseller_suggestion("237.99", "-77.99"),
                ),
            )
        );
        assert_eq!(
            app.get(&format!("{wheat_uri}/figures")).await,
            (StatusCode::OK, wheat_figures),
            "changing one variant's price leaves another's figures intact"
        );
        assert_eq!(
            app.get(&format!("{version_uri}/variants/0/figures")).await.0,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            app.get(&format!("{}/0/figures", version_uri.rsplit_once('/').unwrap().0))
                .await
                .0,
            StatusCode::NOT_FOUND
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_version_labour_cost_follows_its_labour_time_and_environment(pool: PgPool) {
        let app = TestApp::new(pool);

        let (_, version_uri) = with_version(
            &app,
            json!({ "category": { "name": "Lamp" }, "collection": { "name": "Nimbo" } }),
        )
        .await;

        let figures_uri = format!("{version_uri}/figures");
        let annex = json!({ "name": "Annex", "electricity_price": "0", "usage": "0.5", "labour_rate": "30" });
        let annex = app.create("/api/environments", &annex).await;

        assert_eq!(app.get(&figures_uri).await.1["labour_cost"], "10", "30 min at 20 €/h");

        let (status, body) = app
            .json(
                "PATCH",
                &version_uri,
                &json!({ "labour_time": "2700", "environment_id": annex["id"] }),
            )
            .await;

        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(app.get(&figures_uri).await.1["labour_cost"], "22.5", "45 min at 30 €/h");
    }
}
