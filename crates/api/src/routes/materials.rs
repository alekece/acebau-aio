//! The materials that go into products.

use acebau_database::{
    Connection, Database, DeletionImpact, Entity, Error, Expanded, IsolationLevel, Page, PageQuery, Record,
    models::{
        Material, MaterialCategories, MaterialId, MaterialKind, MaterialPatch, MaterialUnit, NewMaterial, NewOffer,
        Offer, OfferError, OfferFilter, OfferId, OfferItem, OfferPatch, ReferentialEntry, ReferentialEntryRef,
        ReferentialEntryRefSchema,
    },
    types::NonBlank,
};
use acebau_unit::Price;
use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};

use crate::{
    json::Json,
    path::Path,
    query::{Query, Replacement},
    response::ErrorResponse,
    routes::offers::{OfferCopy, OfferResponse},
};

type MaterialPage = Page<MaterialResponse>;

/// A material with the figures of its offers, calculated each time it is read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct MaterialResponse {
    pub id: MaterialId,
    #[serde(flatten)]
    pub material: Material,
    /// How many offers it has.
    pub offer_count: usize,
    /// The lowest price of one unit of it among its offers, in its unit, excluding VAT; null without offers or when too
    /// large to be calculated.
    #[schema(required = true)]
    pub best_price: Option<Price>,
}

/// The fields of a material to change; a field left out keeps its value, and `null` clears an optional one.
#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize, utoipa::ToSchema)]
#[schema(as = MaterialPatch)]
pub struct MaterialPatchRequest {
    #[serde(default, deserialize_with = "serde_with::rust::unwrap_or_skip::deserialize")]
    #[schema(nullable = false)]
    pub name: Option<NonBlank>,
    /// Its category, as [`NewMaterial::category`] gives it.
    #[serde(default, with = "serde_with::rust::double_option")]
    #[schema(nullable = true, value_type = Option<ReferentialEntryRefSchema>)]
    pub category: Option<Option<ReferentialEntryRef<MaterialCategories>>>,
    #[serde(default, deserialize_with = "serde_with::rust::unwrap_or_skip::deserialize")]
    #[schema(nullable = false)]
    pub unit: Option<MaterialUnit>,
    #[serde(default, deserialize_with = "serde_with::rust::unwrap_or_skip::deserialize")]
    #[schema(nullable = false)]
    pub kind: Option<MaterialKind>,
    #[serde(default, with = "serde_with::rust::double_option")]
    #[schema(nullable = true)]
    pub note: Option<Option<NonBlank>>,
}

/// The fields of a new material, with an optional source for its supplier offers.
#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct CreateMaterialRequest {
    #[serde(flatten)]
    material: NewMaterial,
    /// The material whose current offers the new material takes.
    copy_offers_from: Option<MaterialId>,
}

impl From<Record<Expanded<Material>>> for MaterialResponse {
    fn from(material: Record<Expanded<Material>>) -> Self {
        let Expanded { entity, metadata } = material.data;

        Self {
            id: material.id,
            material: entity,
            offer_count: metadata.unit_prices.len(),
            best_price: metadata.best_price().and_then(|best| best.price().ok()),
        }
    }
}

/// Lists every material, or a page of them with how many there are, ordered by name.
#[utoipa::path(
    get,
    path = "/api/materials",
    tag = "materials",
    params(PageQuery),
    responses(
        (status = OK, description = "The materials or a page of them, ordered by name, with how many there are", body = MaterialPage),
        (status = UNPROCESSABLE_ENTITY, description = "A query parameter is malformed, or an offset comes without a limit", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_materials(
    State(mut database): State<Database>,
    Query(query): Query<PageQuery>,
) -> Result<Json<MaterialPage>, ErrorResponse> {
    let page = database.repository::<Material>().expand().fetch_page(query).await?;

    Ok(Json(page.map(Into::into)))
}

/// Creates a material. Its category is a material category given by its identifier, or by its name, which the
/// material categories gain with the material when they lack it.
#[utoipa::path(
    post,
    path = "/api/materials",
    tag = "materials",
    request_body = CreateMaterialRequest,
    responses(
        (status = CREATED, description = "The created material", body = MaterialResponse),
        (status = NOT_FOUND, description = "No material has the given offer source identifier (`not_found`)", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, such as an unknown unit or kind, the source uses another unit (`invalid_input`), or the category is no material category (`unknown_reference`)", body = ErrorResponse),
        (status = CONFLICT, description = "Another material has this name", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_material(
    State(mut database): State<Database>,
    Json(request): Json<CreateMaterialRequest>,
) -> Result<(StatusCode, Json<MaterialResponse>), ErrorResponse> {
    let record = match request.copy_offers_from {
        Some(source) => {
            let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;

            let source_material = transaction.repository::<Material>().fetch_by_id(source).await?;

            if source_material.unit != request.material.unit {
                return Err(Error::from(OfferError::DifferentMaterialUnit).into());
            }

            let created = transaction.repository::<Material>().insert(&request.material).await?;

            OfferCopy::Material {
                source,
                destination: created.id,
            }
            .insert(&mut transaction)
            .await?;

            let record = transaction
                .repository::<Material>()
                .expand()
                .fetch_by_id(created.id)
                .await?;

            transaction.commit().await?;

            record
        }
        None => {
            database
                .repository::<Material>()
                .expand()
                .insert(&request.material)
                .await?
        }
    };

    Ok((StatusCode::CREATED, Json(record.into())))
}

/// Reads a material.
#[utoipa::path(
    get,
    path = "/api/materials/{material_id}",
    tag = "materials",
    params(("material_id" = MaterialId, Path, description = "The material's identifier")),
    responses(
        (status = OK, description = "The material", body = MaterialResponse),
        (status = NOT_FOUND, description = "No material has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_material(
    State(mut database): State<Database>,
    Path(material_id): Path<MaterialId>,
) -> Result<Json<MaterialResponse>, ErrorResponse> {
    let record = database
        .repository::<Material>()
        .expand()
        .fetch_by_id(material_id)
        .await?;

    Ok(Json(record.into()))
}

/// Changes the fields the body holds and keeps the others; `null` clears an optional field. A category given by a name
/// the material categories lack joins them with the change. An empty JSON object changes nothing and answers the
/// material as it is.
#[utoipa::path(
    patch,
    path = "/api/materials/{material_id}",
    tag = "materials",
    params(("material_id" = MaterialId, Path, description = "The material's identifier")),
    request_body = MaterialPatchRequest,
    responses(
        (status = OK, description = "The material as saved", body = MaterialResponse),
        (status = NOT_FOUND, description = "No material has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, such as an unknown unit or kind, or the category is no material category (`unknown_reference`)", body = ErrorResponse),
        (status = CONFLICT, description = "Another material has this name (`name_taken`), or the unit changes while the material has offers, recipe lines or stock on hand (`unit_in_use`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_material(
    State(mut database): State<Database>,
    Path(material_id): Path<MaterialId>,
    Json(patch): Json<MaterialPatchRequest>,
) -> Result<Json<MaterialResponse>, ErrorResponse> {
    let mut transaction = database.begin().await?;

    transaction.repository::<Material>().ensure_exists(material_id).await?;

    let category_id = match patch.category {
        Some(Some(term)) => Some(Some(transaction.repository::<ReferentialEntry>().resolve(&term).await?)),
        Some(None) => Some(None),
        None => None,
    };

    let patch = MaterialPatch {
        category_id,
        name: patch.name,
        unit: patch.unit,
        kind: patch.kind,
        note: patch.note,
    };

    let record = transaction
        .repository::<Material>()
        .expand()
        .patch(material_id, patch)
        .await?;

    transaction.commit().await?;

    Ok(Json(record.into()))
}

/// Lists what deleting a material deletes with it: its offers, which are part of it, and the recipe lines using it,
/// which name `material_id`, which a replacement of the same unit given to the deletion takes instead.
#[utoipa::path(
    get,
    path = "/api/materials/{material_id}/deletion-impact",
    tag = "materials",
    params(("material_id" = MaterialId, Path, description = "The material's identifier")),
    responses(
        (status = OK, description = "What deleting the material deletes with it, by kind then label", body = Vec<DeletionImpact>),
        (status = NOT_FOUND, description = "No material has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_material_deletion_impact(
    State(mut database): State<Database>,
    Path(material_id): Path<MaterialId>,
) -> Result<Json<Vec<DeletionImpact>>, ErrorResponse> {
    let impacts = database.repository::<Material>().deletion_impact(material_id).await?;

    Ok(Json(impacts))
}

/// Deletes a material for good, with its offers and the recipe lines using it, unless a replacement takes the lines.
#[utoipa::path(
    delete,
    path = "/api/materials/{material_id}",
    tag = "materials",
    params(
        ("material_id" = MaterialId, Path, description = "The material's identifier"),
        ("replacement_id" = Option<MaterialId>, Query, description = "Another material, counted in the same unit, which the recipe lines using the deleted one take instead, keeping their quantities"),
    ),
    responses(
        (status = NO_CONTENT, description = "The material is deleted with its offers and their price history, the recipe lines using it moved to the replacement or deleted"),
        (status = NOT_FOUND, description = "No material has this identifier", body = ErrorResponse),
        (status = CONFLICT, description = "The variants of the listed recipe lines have a line of the replacement (`replacement_duplicates`); nothing changes", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The query is malformed, the replacement is not another material (`unknown_reference`), or it is counted in another unit than the listed recipe lines (`replacement_unit_mismatch`); nothing changes", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_material(
    State(mut database): State<Database>,
    Path(material_id): Path<MaterialId>,
    Query(query): Query<Replacement<MaterialId>>,
) -> Result<StatusCode, ErrorResponse> {
    match query.replacement_id {
        Some(replacement_id) => {
            database
                .repository::<Material>()
                .replace(material_id, replacement_id)
                .await?
        }
        None => database.repository::<Material>().delete(material_id).await?,
    }

    Ok(StatusCode::NO_CONTENT)
}

/// Lists the offers of a material, from the oldest.
#[utoipa::path(
    get,
    path = "/api/materials/{material_id}/offers",
    tag = "materials",
    params(("material_id" = MaterialId, Path, description = "The material's identifier")),
    responses(
        (status = OK, description = "The material's offers, from the oldest", body = Vec<OfferResponse>),
        (status = NOT_FOUND, description = "No material has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_material_offers(
    State(mut database): State<Database>,
    Path(material_id): Path<MaterialId>,
) -> Result<Json<Vec<OfferResponse>>, ErrorResponse> {
    let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;

    transaction.repository::<Material>().ensure_exists(material_id).await?;

    let offers = transaction
        .repository::<Offer>()
        .find(OfferFilter {
            material_id: Some(material_id),
            ..OfferFilter::default()
        })
        .await?;

    transaction.commit().await?;

    Ok(Json(offers.into_iter().map(OfferResponse::from).collect()))
}

/// Adds an offer to a material, starting its price history. Its quantity per lot is in the material's unit.
#[utoipa::path(
    post,
    path = "/api/materials/{material_id}/offers",
    tag = "materials",
    params(("material_id" = MaterialId, Path, description = "The material's identifier")),
    request_body = NewOffer,
    responses(
        (status = CREATED, description = "The added offer", body = OfferResponse),
        (status = NOT_FOUND, description = "No material has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, or the supplier does not exist (`unknown_reference`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn add_material_offer(
    State(mut database): State<Database>,
    Path(material_id): Path<MaterialId>,
    Json(new): Json<NewOffer>,
) -> Result<(StatusCode, Json<OfferResponse>), ErrorResponse> {
    let offer = new
        .offer(OfferItem::Material(material_id))
        .validate(&Default::default())?;

    let mut transaction = database.begin().await?;

    transaction.repository::<Material>().lock(material_id).await?;

    let offer = transaction.repository::<Offer>().insert(&offer).await?;

    transaction.commit().await?;

    Ok((StatusCode::CREATED, Json(offer.into())))
}

/// Changes the fields the body holds and keeps the others; `null` clears the brand or the link. A change of lot price
/// or quantity per lot joins the offer's price history. An empty JSON object changes nothing and answers the offer as
/// it is.
#[utoipa::path(
    patch,
    path = "/api/materials/{material_id}/offers/{offer_id}",
    tag = "materials",
    params(
        ("material_id" = MaterialId, Path, description = "The material's identifier"),
        ("offer_id" = OfferId, Path, description = "The offer's identifier"),
    ),
    request_body = OfferPatch,
    responses(
        (status = OK, description = "The offer as saved", body = OfferResponse),
        (status = NOT_FOUND, description = "The material has no offer with this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, or the supplier does not exist (`unknown_reference`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_material_offer(
    State(mut database): State<Database>,
    Path((material_id, offer_id)): Path<(MaterialId, OfferId)>,
    Json(patch): Json<OfferPatch>,
) -> Result<Json<OfferResponse>, ErrorResponse> {
    let offer = database
        .repository::<Offer>()
        .child::<Material>(material_id)
        .patch(offer_id, patch)
        .await?;

    Ok(Json(offer.into()))
}

/// Deletes an offer of a material and its price history for good.
#[utoipa::path(
    delete,
    path = "/api/materials/{material_id}/offers/{offer_id}",
    tag = "materials",
    params(
        ("material_id" = MaterialId, Path, description = "The material's identifier"),
        ("offer_id" = OfferId, Path, description = "The offer's identifier"),
    ),
    responses(
        (status = NO_CONTENT, description = "The offer is deleted"),
        (status = NOT_FOUND, description = "The material has no offer with this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_material_offer(
    State(mut database): State<Database>,
    Path((material_id, offer_id)): Path<(MaterialId, OfferId)>,
) -> Result<StatusCode, ErrorResponse> {
    database
        .repository::<Offer>()
        .child::<Material>(material_id)
        .delete(offer_id)
        .await?;

    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use acebau_unit::Price;
    use axum::http::StatusCode;
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::testing::TestApp;

    /// The material categories, each with its number of uses, in order.
    async fn material_categories(app: &TestApp) -> Vec<(Value, Value)> {
        let referential = app.referential("material_category").await;
        let (status, list) = app.get(&format!("{referential}/entries")).await;

        assert_eq!(status, StatusCode::OK, "{list}");

        list.as_array()
            .unwrap()
            .iter()
            .map(|value| (value["name"].clone(), value["uses"].clone()))
            .collect()
    }

    /// Creates `material`, checking it is created, and returns it.
    async fn create(app: &TestApp, material: Value) -> Value {
        app.create("/api/materials", &material).await
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn materials_are_created_listed_read_updated_and_deleted(pool: PgPool) {
        let app = TestApp::new(pool);
        let created = create(&app, json!({ "name": " Câble textile ", "unit": "metre" })).await;

        assert_eq!(created["name"], "Câble textile");
        assert_eq!(created["unit"], "metre");
        assert_eq!(created["category_id"], Value::Null);
        assert_eq!(created["kind"], "component", "a new material is a component");
        assert_eq!(created["note"], Value::Null);

        let carton = create(
            &app,
            json!({ "name": "Carton 30×20×20", "unit": "piece", "kind": "packaging" }),
        )
        .await;

        assert_eq!(carton["kind"], "packaging");

        let (status, list) = app.get("/api/materials").await;

        let names: Vec<_> = list["records"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["name"].clone())
            .collect();

        assert_eq!(status, StatusCode::OK);
        assert_eq!(names, ["Carton 30×20×20", "Câble textile"]);

        let uri = format!("/api/materials/{}", created["id"]);
        let changeset = json!({ "unit": "gram", "kind": "packaging", "note": "Coloris lin" });

        let (status, updated) = app.json("PATCH", &uri, &changeset).await;

        assert_eq!(status, StatusCode::OK, "{updated}");
        assert_eq!(updated["name"], "Câble textile", "fields left out keep their value");
        assert_eq!(updated["unit"], "gram");
        assert_eq!(updated["kind"], "packaging");
        assert_eq!(updated["note"], "Coloris lin");

        let (status, read) = app.get(&uri).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(read, updated);

        let (status, cleared) = app.json("PATCH", &uri, &json!({ "note": null })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(cleared["note"], Value::Null);

        let (status, body) = app.delete(&uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(body, Value::Null);

        for (status, error) in [
            app.get(&uri).await,
            app.json("PATCH", &uri, &json!({})).await,
            app.delete(&uri).await,
        ] {
            assert_eq!(status, StatusCode::NOT_FOUND);
            assert_eq!(error["code"], "not_found");
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn materials_take_their_category_by_id_or_by_name_and_follow_its_renames_and_deletion(pool: PgPool) {
        let app = TestApp::new(pool);

        let cable = create(
            &app,
            json!({ "name": "Câble textile", "unit": "metre", "category": { "name": "Électrique" } }),
        )
        .await;

        let electrique = cable["category_id"].clone();

        assert!(electrique.is_i64(), "a category given by a new name is added: {cable}");

        let socket = create(
            &app,
            json!({ "name": "Douille E14", "unit": "piece", "category": { "id": electrique } }),
        )
        .await;

        let wireclip = create(
            &app,
            json!({ "name": "Domino Wireclip", "unit": "piece", "category": { "name": "Électrique" } }),
        )
        .await;

        assert_eq!(socket["category_id"], electrique);
        assert_eq!(wireclip["category_id"], electrique, "a known name takes its value");
        assert_eq!(material_categories(&app).await, [(json!("Électrique"), json!(3))]);

        let electrique_uri = format!("{}/entries/{electrique}", app.referential("material_category").await);
        assert_eq!(
            app.touched(&electrique_uri).await,
            [&cable, &wireclip, &socket].map(|material| ("material".to_owned(), material["id"].as_i64().unwrap()))
        );

        let (status, renamed) = app
            .json("PATCH", &electrique_uri, &json!({ "name": "Électricité" }))
            .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(renamed["uses"], 3, "a rename keeps the uses");

        let cable_uri = format!("/api/materials/{}", cable["id"]);
        let (status, noted) = app.json("PATCH", &cable_uri, &json!({ "note": "Coloris lin" })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            noted["category_id"], electrique,
            "a change leaving the category out keeps it"
        );

        let (status, moved) = app
            .json("PATCH", &cable_uri, &json!({ "category": { "name": "Textile" } }))
            .await;

        assert_eq!(status, StatusCode::OK);
        assert_ne!(moved["category_id"], electrique);
        assert_eq!(
            material_categories(&app).await,
            [(json!("Électricité"), json!(2)), (json!("Textile"), json!(1))]
        );

        let textile = moved["category_id"].clone();
        let (status, _) = app.delete(&format!("{electrique_uri}?replacement_id={textile}")).await;

        assert_eq!(status, StatusCode::NO_CONTENT);

        let (_, socket) = app.get(&format!("/api/materials/{}", socket["id"])).await;

        assert_eq!(
            socket["category_id"], textile,
            "deleting a category moves its materials to the replacement"
        );

        let (status, cleared) = app.json("PATCH", &cable_uri, &json!({ "category": null })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(cleared["category_id"], Value::Null);
        assert_eq!(material_categories(&app).await, [(json!("Textile"), json!(2))]);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_category_must_be_a_material_category(pool: PgPool) {
        let app = TestApp::new(pool);
        let collections = app.referential("collection").await;
        let categories = app.referential("material_category").await;
        let couleur = json!({ "name": "Couleur", "shape": "colour" });
        let (_, couleur) = app.json("POST", "/api/referentials", &couleur).await;

        let (_, collection) = app
            .json("POST", &format!("{collections}/entries"), &json!({ "name": "Lumen" }))
            .await;

        let (_, cafe) = app
            .json(
                "POST",
                &format!("/api/referentials/{}/entries", couleur["id"]),
                &json!({ "name": "Café" }),
            )
            .await;

        app.json("POST", &format!("{categories}/entries"), &json!({ "name": "Bois" }))
            .await;

        for category in [
            json!({ "id": collection["id"] }),
            json!({ "id": cafe["id"] }),
            json!({ "id": 999_999 }),
        ] {
            let body = json!({ "name": "Douille E14", "unit": "piece", "category": category });
            let (status, error) = app.json("POST", "/api/materials", &body).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
            assert_eq!(error["code"], "unknown_reference", "{body}");
        }

        let (_, list) = app.get("/api/materials").await;

        assert_eq!(list["total"], 0, "a refused material is not stored");

        let socket = create(&app, json!({ "name": "Douille E14", "unit": "piece" })).await;
        let uri = format!("/api/materials/{}", socket["id"]);

        let (status, error) = app
            .json("PATCH", &uri, &json!({ "category": { "id": collection["id"] } }))
            .await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "unknown_reference");

        let lumen = json!({ "name": "Ampoule", "unit": "piece", "category": { "name": "Lumen" } });
        create(&app, lumen).await;

        assert_eq!(
            material_categories(&app).await,
            [(json!("Bois"), json!(0)), (json!("Lumen"), json!(1))],
            "a name is looked up among the material categories only"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn materials_are_read_page_by_page_ordered_by_name(pool: PgPool) {
        let app = TestApp::new(pool);

        for name in ["Douille E14", "Câble textile", "Domino Wireclip"] {
            create(&app, json!({ "name": name, "unit": "piece" })).await;
        }

        let (status, first) = app.get("/api/materials?limit=2").await;
        let (_, last) = app.get("/api/materials?limit=2&offset=2").await;

        let names = |page: &Value| {
            page["records"]
                .as_array()
                .unwrap()
                .iter()
                .map(|record| record["name"].clone())
                .collect::<Vec<_>>()
        };

        assert_eq!(status, StatusCode::OK);
        assert_eq!(names(&first), ["Câble textile", "Domino Wireclip"]);
        assert_eq!((&first["total"], &first["next"]), (&json!(3), &json!(2)));
        assert_eq!(names(&last), ["Douille E14"]);
        assert_eq!(last.get("next"), None, "the last page has no next offset");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn invalid_materials_are_rejected(pool: PgPool) {
        let app = TestApp::new(pool);

        for body in [
            json!({ "name": "Douille E14" }),
            json!({ "name": " ", "unit": "piece" }),
            json!({ "name": "Douille E14", "unit": "litre" }),
            json!({ "name": "Douille E14", "unit": "piece", "kind": "tool" }),
            json!({ "name": "Douille E14", "unit": "piece", "kind": null }),
            json!({ "name": "Douille E14", "unit": "piece", "category": "Électrique" }),
            json!({ "name": "Douille E14", "unit": "piece", "category": { "name": " " } }),
            json!({ "name": "Douille E14", "unit": "piece", "category": { "new": "Électrique" } }),
            json!({ "name": "Douille E14", "unit": "piece", "category": { "id": 1, "name": "Bois" } }),
            json!({ "name": "Douille E14", "unit": "piece", "note": "" }),
        ] {
            let (status, error) = app.json("POST", "/api/materials", &body).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
            assert_eq!(error["code"], "invalid_input", "{body}");
        }

        let socket = json!({ "name": "Douille E14", "unit": "piece" });
        let created = create(&app, socket.clone()).await;
        let (status, error) = app.json("POST", "/api/materials", &socket).await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "name_taken");

        let uri = format!("/api/materials/{}", created["id"]);

        for patch in [
            json!({ "unit": null }),
            json!({ "kind": "tool" }),
            json!({ "name": " " }),
        ] {
            let (status, error) = app.json("PATCH", &uri, &patch).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{patch}");
            assert_eq!(error["code"], "invalid_input", "{patch}");
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn the_unit_of_a_material_with_offers_cannot_change(pool: PgPool) {
        let app = TestApp::new(pool.clone());
        let cable = create(&app, json!({ "name": "Câble textile", "unit": "metre" })).await;
        let uri = format!("/api/materials/{}", cable["id"]);

        sqlx::query(
            "WITH supplier AS (INSERT INTO suppliers (name) VALUES ('Loft Depot') RETURNING id) \
             INSERT INTO offers (material_id, material_unit, supplier_id, lot_price, quantity_per_lot) \
             SELECT $1, 'metre', id, 12.90, 10 FROM supplier",
        )
        .bind(cable["id"].as_i64())
        .execute(&pool)
        .await
        .unwrap();

        let (status, error) = app.json("PATCH", &uri, &json!({ "unit": "piece" })).await;

        assert_eq!(status, StatusCode::CONFLICT, "{error}");
        assert_eq!(error["code"], "unit_in_use");
        assert_eq!(app.get(&uri).await.1["unit"], "metre");

        let (status, renamed) = app.json("PATCH", &uri, &json!({ "name": "Câble tressé" })).await;

        assert_eq!(status, StatusCode::OK, "other fields still change: {renamed}");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_material_copy_keeps_current_offers_only_in_the_same_unit(pool: PgPool) {
        let app = TestApp::new(pool.clone());
        let source = create(&app, json!({ "name": "Câble", "unit": "metre" })).await;
        let supplier = app.create("/api/suppliers", &json!({ "name": "Loft Depot" })).await;
        let source_offers = format!("/api/materials/{}/offers", source["id"]);

        let offer = app
            .create(
                &source_offers,
                &json!({
                    "supplier_id": supplier["id"], "brand": "Maison", "link": "https://example.com/cable",
                    "lot_price": "12.90", "quantity_per_lot": "10",
                }),
            )
            .await;

        let (status, current) = app
            .json(
                "PATCH",
                &format!("{source_offers}/{}", offer["id"]),
                &json!({ "lot_price": "15" }),
            )
            .await;

        assert_eq!(status, StatusCode::OK);

        let supplier_offers = format!("/api/suppliers/{}/offers", supplier["id"]);
        let original_materials = app.get("/api/materials").await.1;
        let original_offers = app.get(&supplier_offers).await.1;

        for (unit, id, status, code) in [
            (
                "piece",
                source["id"].clone(),
                StatusCode::UNPROCESSABLE_ENTITY,
                "invalid_input",
            ),
            ("metre", json!(999), StatusCode::NOT_FOUND, "not_found"),
        ] {
            let (response, error) = app
                .json(
                    "POST",
                    "/api/materials",
                    &json!({ "name": "Copie", "unit": unit, "copy_offers_from": id }),
                )
                .await;

            assert_eq!(response, status, "{error}");
            assert_eq!(error["code"], code);
            assert_eq!(app.get("/api/materials").await.1, original_materials);
            assert_eq!(app.get(&supplier_offers).await.1, original_offers);
        }

        let copy = create(
            &app,
            json!({ "name": "Copie", "unit": "metre", "copy_offers_from": source["id"] }),
        )
        .await;

        let (_, copied) = app.get(&format!("/api/materials/{}/offers", copy["id"])).await;

        assert_eq!(copy["offer_count"], 1);
        assert_eq!(copied.as_array().unwrap().len(), 1);
        assert_eq!(copied[0]["material_id"], copy["id"]);
        assert_ne!(copied[0]["id"], current["id"]);

        for field in ["supplier_id", "brand", "link", "lot_price", "quantity_per_lot"] {
            assert_eq!(copied[0][field], current[field]);
        }

        let source_id = current["id"].as_i64().unwrap();
        let copy_id = copied[0]["id"].as_i64().unwrap();
        let original_price = serde_json::from_value::<Price>(offer["lot_price"].clone()).unwrap();
        let current_price = Price::from_euros(15);

        let history = sqlx::query_as::<_, (i64, Price)>("SELECT offer_id, lot_price FROM offer_prices ORDER BY id")
            .fetch_all(&pool)
            .await
            .unwrap();

        assert_eq!(
            history,
            [
                (source_id, original_price),
                (source_id, current_price),
                (copy_id, current_price)
            ]
        );
        assert_eq!(app.get(&source_offers).await.1, json!([current]));
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_material_has_its_offers_and_their_best_unit_price(pool: PgPool) {
        let app = TestApp::new(pool);
        let cable = create(&app, json!({ "name": "Câble textile", "unit": "metre" })).await;

        let (_, supplier) = app
            .json("POST", "/api/suppliers", &json!({ "name": "Loft Depot" }))
            .await;

        let material_uri = format!("/api/materials/{}", cable["id"]);
        let offers_uri = format!("{material_uri}/offers");
        let supplier_offers_uri = format!("/api/suppliers/{}/offers", supplier["id"]);

        assert_eq!((&cable["offer_count"], &cable["best_price"]), (&json!(0), &Value::Null));

        let mut offers = Vec::new();

        for (lot_price, quantity_per_lot) in [("12.90", "10"), ("25", "20")] {
            let body = json!({
                "supplier_id": supplier["id"],
                "link": "https://example.com/cable",
                "lot_price": lot_price,
                "quantity_per_lot": quantity_per_lot,
            });

            let (status, offer) = app.json("POST", &offers_uri, &body).await;

            assert_eq!(status, StatusCode::CREATED, "{offer}");
            assert_eq!(offer["material_id"], cable["id"]);
            assert_eq!(offer["filament_id"], Value::Null);
            assert_eq!(offer["brand"], Value::Null);
            offers.push(offer);
        }

        assert_eq!(offers[0]["unit_price"], "1.29");
        assert_eq!(offers[1]["unit_price"], "1.25");

        let (status, listed) = app.get(&offers_uri).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(listed, json!(offers));

        let (_, read) = app.get(&material_uri).await;
        let (_, list) = app.get("/api/materials").await;

        assert_eq!((&read["offer_count"], &read["best_price"]), (&json!(2), &json!("1.25")));
        assert_eq!(list["records"][0], read);

        let (status, supplier_offers) = app.get(&supplier_offers_uri).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(supplier_offers.as_array().unwrap().len(), 2);
        assert_eq!(supplier_offers[0]["item_name"], "Câble textile");
        assert_eq!(supplier_offers[0]["lot_price"], offers[0]["lot_price"]);

        let first_uri = format!("{offers_uri}/{}", offers[0]["id"]);

        let (status, cheaper) = app
            .json(
                "PATCH",
                &first_uri,
                &json!({ "lot_price": "1", "quantity_per_lot": "3", "brand": "Lumi" }),
            )
            .await;

        assert_eq!(status, StatusCode::OK, "{cheaper}");
        assert_eq!(cheaper["brand"], "Lumi");
        assert_eq!(cheaper["link"], offers[0]["link"], "fields left out keep their value");
        assert_eq!(
            app.get(&material_uri).await.1["best_price"],
            "0.3333333333",
            "compared exactly, carried only once calculated"
        );

        let (status, _) = app.delete(&first_uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(app.get(&offers_uri).await.1, json!([offers[1]]));

        let (status, _) = app.delete(&material_uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(
            app.get(&supplier_offers_uri).await.1,
            json!([]),
            "deleting a material deletes its offers"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn an_offer_link_is_a_web_address(pool: PgPool) {
        let app = TestApp::new(pool);
        let cable = create(&app, json!({ "name": "Cable", "unit": "metre" })).await;
        let (_, supplier) = app.json("POST", "/api/suppliers", &json!({ "name": "Example" })).await;
        let offers_uri = format!("/api/materials/{}/offers", cable["id"]);
        let offer = |link: &str| json!({ "supplier_id": supplier["id"], "link": link, "lot_price": "1", "quantity_per_lot": "1" });

        for link in ["https://example.com/item", "http://example.com"] {
            let (status, created) = app.json("POST", &offers_uri, &offer(link)).await;

            assert_eq!(status, StatusCode::CREATED, "{created}");
            assert_eq!(created["link"], link);
        }

        let (_, created) = app.json("POST", &offers_uri, &offer("https://example.com")).await;
        let uri = format!("{offers_uri}/{}", created["id"]);

        for link in ["javascript:alert(1)", "ftp://example.com", "example.com", ""] {
            let (status, error) = app.json("POST", &offers_uri, &offer(link)).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{link}");
            assert_eq!(error["code"], "invalid_input", "{link}");

            let (status, error) = app.json("PATCH", &uri, &json!({ "link": link })).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{link}");
            assert_eq!(error["code"], "invalid_input", "{link}");
        }

        let (_, listed) = app.get(&offers_uri).await;

        assert_eq!(listed.as_array().unwrap().len(), 3, "a refused link stores nothing");
        assert_eq!(listed[2], created, "a refused link changes nothing");

        let (_, updated) = app
            .json("PATCH", &uri, &json!({ "link": "http://example.com/item" }))
            .await;

        assert_eq!(updated["link"], "http://example.com/item");

        let (_, cleared) = app.json("PATCH", &uri, &json!({ "link": null })).await;

        assert_eq!(cleared["link"], Value::Null);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn offers_of_a_material_reject_invalid_values_and_other_materials(pool: PgPool) {
        let app = TestApp::new(pool);
        let cable = create(&app, json!({ "name": "Câble textile", "unit": "metre" })).await;
        let socket = create(&app, json!({ "name": "Douille E14", "unit": "piece" })).await;

        let (_, supplier) = app
            .json("POST", "/api/suppliers", &json!({ "name": "Loft Depot" }))
            .await;

        let offers_uri = format!("/api/materials/{}/offers", cable["id"]);
        let offer = |lot_price: &str, quantity_per_lot: &str| json!({ "supplier_id": supplier["id"], "lot_price": lot_price, "quantity_per_lot": quantity_per_lot });

        for body in [
            offer("-1", "10"),
            offer("12.90", "0"),
            offer("12.90", "ten"),
            offer("12.90", "1e3"),
            offer("12.90", "0.12345678901234567890123456789"),
            json!({ "supplier_id": supplier["id"], "lot_price": "12.90", "quantity_per_lot": 12.5 }),
            json!({ "supplier_id": supplier["id"], "quantity_per_lot": "10" }),
        ] {
            let (status, error) = app.json("POST", &offers_uri, &body).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
            assert_eq!(error["code"], "invalid_input", "{body}");
        }

        let unknown_supplier = json!({ "supplier_id": 999_999, "lot_price": "1", "quantity_per_lot": "1" });
        let (status, error) = app.json("POST", &offers_uri, &unknown_supplier).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "unknown_reference");

        for (status, error) in [
            app.get("/api/materials/999999/offers").await,
            app.json("POST", "/api/materials/999999/offers", &offer("1", "1")).await,
            app.get("/api/suppliers/999999/offers").await,
        ] {
            assert_eq!(status, StatusCode::NOT_FOUND);
            assert_eq!(error["code"], "not_found");
        }

        let (_, created) = app.json("POST", &offers_uri, &offer("12.90", "10")).await;
        let other_uri = format!("/api/materials/{}/offers/{}", socket["id"], created["id"]);

        for (status, error) in [
            app.json("PATCH", &other_uri, &json!({ "brand": "Lumi" })).await,
            app.delete(&other_uri).await,
        ] {
            assert_eq!(
                status,
                StatusCode::NOT_FOUND,
                "an offer is reached through its own material"
            );
            assert_eq!(error["code"], "not_found");
        }

        let (status, error) = app
            .json(
                "PATCH",
                &format!("{offers_uri}/{}", created["id"]),
                &json!({ "quantity_per_lot": null }),
            )
            .await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "invalid_input");
        assert_eq!(app.get(&offers_uri).await.1, json!([created]));
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn deleting_a_material_lists_its_offers_and_lines_and_gives_the_lines_a_replacement_of_its_unit(
        pool: PgPool,
    ) {
        let app = TestApp::new(pool);
        let cable = create(&app, json!({ "name": "Câble textile", "unit": "metre" })).await;

        let tape = create(
            &app,
            json!({ "name": "Ruban adhésif", "unit": "metre", "kind": "packaging" }),
        )
        .await;

        let socket = create(&app, json!({ "name": "Douille E14", "unit": "piece" })).await;
        let supplier = app.create("/api/suppliers", &json!({ "name": "Loft Depot" })).await;
        let cable_uri = format!("/api/materials/{}", cable["id"]);
        let offer = json!({ "supplier_id": supplier["id"], "lot_price": "12.90", "quantity_per_lot": "10" });
        let offer = app.create(&format!("{cable_uri}/offers"), &offer).await;
        let (variant_uri, [product, version, variant]) = app.create_variant("Desk").await;
        let lines_uri = format!("{variant_uri}/recipe-lines");
        let line = json!({ "kind": "material", "material_id": cable["id"], "quantity": "1.5" });
        let line = app.create(&lines_uri, &line).await;

        let offer_impact = json!({
            "kind": "offer",
            "id": offer["id"],
            "label": "Câble textile · Loft Depot",
            "parents": [{ "kind": "material", "id": cable["id"] }],
            "effect": "deleted",
            "takes": [],
        });

        assert_eq!(
            app.get(&format!("{cable_uri}/deletion-impact")).await,
            (
                StatusCode::OK,
                json!([
                    offer_impact,
                    {
                        "kind": "recipe_line",
                        "id": line["id"],
                        "label": format!("Lamp Orbit Desk v1 · {} · Câble textile", variant["sku"].as_str().unwrap()),
                        "parents": [
                            { "kind": "product", "id": product["id"] },
                            { "kind": "product_version", "id": version["id"] },
                            { "kind": "product_variant", "id": variant["id"] },
                        ],
                        "effect": "deleted",
                        "field": "material_id",
                        "takes": [],
                    },
                ])
            )
        );

        let line_item = json!({
            "kind": "recipe_line",
            "id": line["id"],
            "label": format!("Lamp Orbit Desk v1 · {} · Câble textile", variant["sku"].as_str().unwrap()),
            "parents": [
                { "kind": "product", "id": product["id"] },
                { "kind": "product_version", "id": version["id"] },
                { "kind": "product_variant", "id": variant["id"] },
            ],
        });

        for (replacement_id, code, items) in [
            (&socket["id"], "replacement_unit_mismatch", json!([line_item])),
            (&json!(999), "unknown_reference", Value::Null),
            (&cable["id"], "unknown_reference", Value::Null),
        ] {
            let uri = format!("{cable_uri}?replacement_id={replacement_id}");
            let (status, error) = app.delete(&uri).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{uri}: {error}");
            assert_eq!((&error["code"], &error["items"]), (&json!(code), &items), "{uri}");
        }

        assert_eq!(
            app.get(&format!("{cable_uri}/deletion-impact"))
                .await
                .1
                .as_array()
                .map(Vec::len),
            Some(2),
            "a refused replacement changes nothing"
        );
        assert_eq!(
            app.delete(&format!("{cable_uri}?replacement_id={}", tape["id"]))
                .await
                .0,
            StatusCode::NO_CONTENT
        );
        assert_eq!(app.get(&format!("{cable_uri}/offers")).await.0, StatusCode::NOT_FOUND);

        let (status, lines) = app.get(&lines_uri).await;

        assert_eq!(status, StatusCode::OK, "{lines}");
        assert_eq!(lines.as_array().unwrap().len(), 1);
        assert_eq!(
            (
                &lines[0]["id"],
                &lines[0]["material_id"],
                &lines[0]["quantity"],
                &lines[0]["packaging"]
            ),
            (&line["id"], &tape["id"], &json!("1.5"), &json!(true)),
            "the line takes the replacement, keeps its quantity and takes the replacement's kind"
        );

        let (status, offers) = app.get(&format!("/api/suppliers/{}/offers", supplier["id"])).await;

        assert_eq!((status, offers), (StatusCode::OK, json!([])), "the offer is gone");
        assert_eq!(
            app.get(&format!("/api/materials/{}/deletion-impact", socket["id"]))
                .await,
            (StatusCode::OK, json!([]))
        );
        assert_eq!(
            app.get(&format!("{cable_uri}/deletion-impact")).await.0,
            StatusCode::NOT_FOUND
        );
    }
}
