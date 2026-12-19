//! The suppliers materials and filaments are bought from.

use acebau_database::{
    Connection, Database, DeletionImpact, IsolationLevel, Page, PageQuery, Record, Validated,
    models::{Supplier, SupplierId, SupplierPatch},
    types::NonBlank,
    views::{SupplierOffer, SupplierOfferFilter},
};
use axum::{extract::State, http::StatusCode};
use serde::Serialize;

use crate::{json::Json, path::Path, query::Query, response::ErrorResponse, routes::offers::OfferResponse};

type SupplierRecord = Record<Supplier>;
type SupplierPage = Page<Record<Supplier>>;

/// An offer of a supplier with the item it sells.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct SupplierOfferResponse {
    #[serde(flatten)]
    pub offer: OfferResponse,
    /// The item's name: a material's name, or a filament's brand, kind and colour.
    pub item_name: NonBlank,
}

impl From<SupplierOffer> for SupplierOfferResponse {
    fn from(offer: SupplierOffer) -> Self {
        Self {
            offer: offer.offer.into(),
            item_name: offer.item_name,
        }
    }
}

/// Lists every supplier, or a page of them with how many there are, ordered by name.
#[utoipa::path(
    get,
    path = "/api/suppliers",
    tag = "suppliers",
    params(PageQuery),
    responses(
        (status = OK, description = "The suppliers or a page of them, ordered by name, with how many there are", body = SupplierPage),
        (status = UNPROCESSABLE_ENTITY, description = "A query parameter is malformed, or an offset comes without a limit", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_suppliers(
    State(mut database): State<Database>,
    Query(query): Query<PageQuery>,
) -> Result<Json<SupplierPage>, ErrorResponse> {
    Ok(Json(database.repository::<Supplier>().fetch_page(query).await?))
}

/// Creates a supplier.
#[utoipa::path(
    post,
    path = "/api/suppliers",
    tag = "suppliers",
    request_body = Supplier,
    responses(
        (status = CREATED, description = "The created supplier", body = SupplierRecord),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule, such as an invalid email or phone", body = ErrorResponse),
        (status = CONFLICT, description = "Another supplier has this name", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_supplier(
    State(mut database): State<Database>,
    Json(entity): Json<Validated<Supplier>>,
) -> Result<(StatusCode, Json<SupplierRecord>), ErrorResponse> {
    let record = database.repository::<Supplier>().insert(&entity).await?;

    Ok((StatusCode::CREATED, Json(record)))
}

/// Reads a supplier.
#[utoipa::path(
    get,
    path = "/api/suppliers/{supplier_id}",
    tag = "suppliers",
    params(("supplier_id" = SupplierId, Path, description = "The supplier's identifier")),
    responses(
        (status = OK, description = "The supplier", body = SupplierRecord),
        (status = NOT_FOUND, description = "No supplier has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_supplier(
    State(mut database): State<Database>,
    Path(supplier_id): Path<SupplierId>,
) -> Result<Json<SupplierRecord>, ErrorResponse> {
    Ok(Json(database.repository::<Supplier>().fetch_by_id(supplier_id).await?))
}

/// Changes the fields the body holds and keeps the others; `null` clears an optional field. An empty JSON object
/// changes nothing and answers the supplier as it is.
#[utoipa::path(
    patch,
    path = "/api/suppliers/{supplier_id}",
    tag = "suppliers",
    params(("supplier_id" = SupplierId, Path, description = "The supplier's identifier")),
    request_body = SupplierPatch,
    responses(
        (status = OK, description = "The supplier as saved", body = SupplierRecord),
        (status = NOT_FOUND, description = "No supplier has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule, such as an invalid email or phone", body = ErrorResponse),
        (status = CONFLICT, description = "Another supplier has this name", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_supplier(
    State(mut database): State<Database>,
    Path(supplier_id): Path<SupplierId>,
    Json(patch): Json<SupplierPatch>,
) -> Result<Json<SupplierRecord>, ErrorResponse> {
    Ok(Json(database.repository::<Supplier>().patch(supplier_id, patch).await?))
}

/// Lists what deleting a supplier deletes with it: its offers, which are part of it.
#[utoipa::path(
    get,
    path = "/api/suppliers/{supplier_id}/deletion-impact",
    tag = "suppliers",
    params(("supplier_id" = SupplierId, Path, description = "The supplier's identifier")),
    responses(
        (status = OK, description = "What deleting the supplier deletes with it, by kind then label", body = Vec<DeletionImpact>),
        (status = NOT_FOUND, description = "No supplier has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_supplier_deletion_impact(
    State(mut database): State<Database>,
    Path(supplier_id): Path<SupplierId>,
) -> Result<Json<Vec<DeletionImpact>>, ErrorResponse> {
    let impacts = database.repository::<Supplier>().deletion_impact(supplier_id).await?;

    Ok(Json(impacts))
}

/// Deletes a supplier for good.
#[utoipa::path(
    delete,
    path = "/api/suppliers/{supplier_id}",
    tag = "suppliers",
    params(("supplier_id" = SupplierId, Path, description = "The supplier's identifier")),
    responses(
        (status = NO_CONTENT, description = "The supplier is deleted"),
        (status = NOT_FOUND, description = "No supplier has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_supplier(
    State(mut database): State<Database>,
    Path(supplier_id): Path<SupplierId>,
) -> Result<StatusCode, ErrorResponse> {
    database.repository::<Supplier>().delete(supplier_id).await?;

    Ok(StatusCode::NO_CONTENT)
}

/// Lists the offers of a supplier, materials and filaments together, by item name.
#[utoipa::path(
    get,
    path = "/api/suppliers/{supplier_id}/offers",
    tag = "suppliers",
    params(("supplier_id" = SupplierId, Path, description = "The supplier's identifier")),
    responses(
        (status = OK, description = "The supplier's offers, by item name", body = Vec<SupplierOfferResponse>),
        (status = NOT_FOUND, description = "No supplier has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_supplier_offers(
    State(mut database): State<Database>,
    Path(supplier_id): Path<SupplierId>,
) -> Result<Json<Vec<SupplierOfferResponse>>, ErrorResponse> {
    let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;

    transaction.repository::<Supplier>().ensure_exists(supplier_id).await?;

    let filter = SupplierOfferFilter {
        supplier_id: Some(supplier_id),
    };
    let offers = transaction.view::<SupplierOffer>().find(filter).await?;

    transaction.commit().await?;

    Ok(Json(offers.into_iter().map(SupplierOfferResponse::from).collect()))
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::testing::TestApp;

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn suppliers_are_created_listed_read_updated_and_deleted(pool: PgPool) {
        let app = TestApp::new(pool);
        let leroy_merlin = json!({ "name": " Leroy Merlin ", "phone": "02 97 00 00 00" });

        let (status, created) = app.json("POST", "/api/suppliers", &leroy_merlin).await;

        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(created["name"], "Leroy Merlin");
        assert_eq!(created["phone"], "+33297000000");
        assert_eq!(created["website"], Value::Null);
        assert_eq!(created["email"], Value::Null);
        assert_eq!(created["note"], Value::Null);

        let (status, _) = app.json("POST", "/api/suppliers", &json!({ "name": "Amazon" })).await;

        assert_eq!(status, StatusCode::CREATED);

        let (status, list) = app.get("/api/suppliers").await;
        let names: Vec<_> = list["records"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["name"].clone())
            .collect();

        assert_eq!(status, StatusCode::OK);
        assert_eq!(names, ["Amazon", "Leroy Merlin"]);

        let uri = format!("/api/suppliers/{}", created["id"]);
        let changeset = json!({
            "website": "https://www.leroymerlin.fr",
            "email": " contact@leroymerlin.fr ",
            "phone": "+44 20 7946 0000",
            "note": "Free delivery from 50 €",
        });

        let (status, updated) = app.json("PATCH", &uri, &changeset).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(updated["name"], "Leroy Merlin", "fields left out keep their value");
        assert_eq!(updated["website"], "https://www.leroymerlin.fr");
        assert_eq!(updated["email"], "contact@leroymerlin.fr");
        assert_eq!(updated["phone"], "+442079460000");
        assert_eq!(updated["note"], "Free delivery from 50 €");

        let (status, read) = app.get(&uri).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(read, updated);

        let (status, cleared) = app.json("PATCH", &uri, &json!({ "email": null, "phone": null })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(cleared["email"], Value::Null);
        assert_eq!(cleared["phone"], Value::Null);
        assert_eq!(cleared["website"], "https://www.leroymerlin.fr");

        let (status, body) = app.delete(&uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(body, Value::Null);

        let (status, body) = app.get(&uri).await;

        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body["code"], "not_found");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn invalid_suppliers_are_rejected_as_invalid_input(pool: PgPool) {
        let app = TestApp::new(pool);
        let invalid_values = [
            ("name", json!(" ")),
            ("name", json!(null)),
            ("website", json!("")),
            ("email", json!("leroy@")),
            ("email", json!("leroy@leroymerlin")),
            ("email", json!("Leroy <leroy@leroymerlin.fr>")),
            ("phone", json!("02 97 00 00")),
            ("phone", json!("297000000")),
            ("phone", json!("+33 02 97 00 00 00")),
            ("phone", json!("02 97 00 00 0A")),
            ("note", json!("")),
        ];

        for (field, value) in &invalid_values {
            let mut body = json!({ "name": "Leroy Merlin" });

            body[field] = value.clone();
            let (status, error) = app.json("POST", "/api/suppliers", &body).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
            assert_eq!(error["code"], "invalid_input", "{body}");
        }

        let (_, list) = app.get("/api/suppliers").await;

        assert_eq!(list, json!({ "records": [], "total": 0 }));

        let (_, created) = app
            .json("POST", "/api/suppliers", &json!({ "name": "Leroy Merlin" }))
            .await;
        let uri = format!("/api/suppliers/{}", created["id"]);

        for (field, value) in invalid_values {
            let changeset = json!({ field: value });
            let (status, error) = app.json("PATCH", &uri, &changeset).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{changeset}");
            assert_eq!(error["code"], "invalid_input", "{changeset}");
        }

        let (_, read) = app.get(&uri).await;

        assert_eq!(read, created, "a rejected changeset changes nothing");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_supplier_website_is_a_web_address(pool: PgPool) {
        let app = TestApp::new(pool);

        for (name, website) in [("First", "https://example.com/item"), ("Second", "http://example.com")] {
            let body = json!({ "name": name, "website": website });
            let (status, created) = app.json("POST", "/api/suppliers", &body).await;

            assert_eq!(status, StatusCode::CREATED, "{created}");
            assert_eq!(created["website"], website);
        }

        let (_, created) = app.json("POST", "/api/suppliers", &json!({ "name": "Example" })).await;
        let uri = format!("/api/suppliers/{}", created["id"]);

        for website in ["javascript:alert(1)", "ftp://example.com", "example.com", ""] {
            let body = json!({ "name": "Other", "website": website });
            let (status, error) = app.json("POST", "/api/suppliers", &body).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
            assert_eq!(error["code"], "invalid_input", "{body}");

            let (status, error) = app.json("PATCH", &uri, &json!({ "website": website })).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{website}");
            assert_eq!(error["code"], "invalid_input", "{website}");
        }

        assert_eq!(app.get(&uri).await.1, created, "a refused website changes nothing");
        assert_eq!(app.get("/api/suppliers").await.1["total"], 3);

        let (_, updated) = app
            .json("PATCH", &uri, &json!({ "website": "https://example.com" }))
            .await;

        assert_eq!(updated["website"], "https://example.com");

        let (_, cleared) = app.json("PATCH", &uri, &json!({ "website": null })).await;

        assert_eq!(cleared["website"], Value::Null);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn supplier_names_are_unique(pool: PgPool) {
        let app = TestApp::new(pool);
        let (_, created) = app
            .json("POST", "/api/suppliers", &json!({ "name": "Leroy Merlin" }))
            .await;
        let (_, other) = app.json("POST", "/api/suppliers", &json!({ "name": "Amazon" })).await;

        let (status, error) = app
            .json("POST", "/api/suppliers", &json!({ "name": " Leroy Merlin " }))
            .await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "name_taken");

        let rename = json!({ "name": "Leroy Merlin" });
        let uri = format!("/api/suppliers/{}", other["id"]);
        let (status, error) = app.json("PATCH", &uri, &rename).await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "name_taken");

        let uri = format!("/api/suppliers/{}", created["id"]);
        let (status, _) = app.json("PATCH", &uri, &rename).await;

        assert_eq!(status, StatusCode::OK, "a supplier keeps its own name");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn suppliers_are_read_page_by_page_ordered_by_name(pool: PgPool) {
        let app = TestApp::new(pool);

        for name in ["Leroy Merlin", "Amazon", "Castorama"] {
            let (status, _) = app.json("POST", "/api/suppliers", &json!({ "name": name })).await;

            assert_eq!(status, StatusCode::CREATED);
        }

        let (status, first) = app.get("/api/suppliers?limit=2").await;
        let (_, last) = app.get("/api/suppliers?limit=2&offset=2").await;
        let names = |page: &Value| {
            page["records"]
                .as_array()
                .unwrap()
                .iter()
                .map(|record| record["name"].clone())
                .collect::<Vec<_>>()
        };

        assert_eq!(status, StatusCode::OK);
        assert_eq!(names(&first), ["Amazon", "Castorama"]);
        assert_eq!((&first["total"], &first["next"]), (&json!(3), &json!(2)));
        assert_eq!(names(&last), ["Leroy Merlin"]);
        assert_eq!(last.get("next"), None, "the last page has no next offset");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn deleting_a_supplier_lists_then_deletes_its_offers(pool: PgPool) {
        let app = TestApp::new(pool);
        let leroy_merlin = app.create("/api/suppliers", &json!({ "name": "Leroy Merlin" })).await;
        let amazon = app.create("/api/suppliers", &json!({ "name": "Amazon" })).await;
        let supplier_uri = format!("/api/suppliers/{}", leroy_merlin["id"]);
        let cable = json!({ "name": "Câble textile", "unit": "metre" });
        let cable = app.create("/api/materials", &cable).await;
        let filament = json!({ "brand": "Elegoo", "kind": { "name": "PLA" }, "colour": "Pearl", "shade": "#eeeeee" });
        let filament = app.create("/api/filaments", &filament).await;
        let cable_offer = json!({ "supplier_id": leroy_merlin["id"], "lot_price": "12.90", "quantity_per_lot": "10" });
        let cable_offer = app
            .create(&format!("/api/materials/{}/offers", cable["id"]), &cable_offer)
            .await;
        let filament_offer = json!({ "supplier_id": leroy_merlin["id"], "lot_price": "14.39" });
        let filament_offer = app
            .create(&format!("/api/filaments/{}/offers", filament["id"]), &filament_offer)
            .await;

        assert_eq!(
            app.get(&format!("{supplier_uri}/deletion-impact")).await,
            (
                StatusCode::OK,
                json!([
                    {
                        "kind": "offer",
                        "id": cable_offer["id"],
                        "label": "Câble textile · Leroy Merlin",
                        "parents": [{ "kind": "material", "id": cable["id"] }],
                        "effect": "deleted",
                        "takes": [],
                    },
                    {
                        "kind": "offer",
                        "id": filament_offer["id"],
                        "label": "Elegoo PLA Pearl · Leroy Merlin",
                        "parents": [{ "kind": "filament", "id": filament["id"] }],
                        "effect": "deleted",
                        "takes": [],
                    },
                ])
            )
        );
        assert_eq!(
            app.get(&format!("/api/suppliers/{}/deletion-impact", amazon["id"]))
                .await,
            (StatusCode::OK, json!([]))
        );
        assert_eq!(app.delete(&supplier_uri).await.0, StatusCode::NO_CONTENT);
        assert_eq!(
            app.get(&format!("/api/materials/{}/offers", cable["id"])).await,
            (StatusCode::OK, json!([]))
        );
        assert_eq!(
            app.get(&format!("/api/filaments/{}/offers", filament["id"])).await,
            (StatusCode::OK, json!([]))
        );
        assert_eq!(
            app.get(&format!("{supplier_uri}/deletion-impact")).await.0,
            StatusCode::NOT_FOUND
        );
    }
}
