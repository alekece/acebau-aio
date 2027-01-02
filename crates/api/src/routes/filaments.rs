//! The filaments pieces are printed in.

use acebau_database::{
    Connection, Database, DeletionImpact, Entity, Expanded, IsolationLevel, Page, PageQuery, Record,
    models::{
        Filament, FilamentId, FilamentKinds, FilamentPatch, NewFilament, NewFilamentOffer, Offer, OfferFilter, OfferId,
        OfferPatch, ReferentialEntry, ReferentialEntryRef, ReferentialEntryRefSchema,
    },
    types::{NonBlank, Shade},
    views::{FilamentBrand, FilamentColour, OfferPrice, OfferPriceFilter},
};
use acebau_unit::PricePerMass;
use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};

use crate::{
    json::Json,
    path::Path,
    query::{Query, Replacement},
    response::ErrorResponse,
    routes::offers::{OfferCopy, OfferResponse},
};

type FilamentPage = Page<FilamentResponse>;

/// A filament with the figures of its offers, calculated each time it is read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct FilamentResponse {
    pub id: FilamentId,
    #[serde(flatten)]
    pub filament: Filament,
    /// How many offers it has.
    pub offer_count: usize,
    /// The lowest price of one kilogram of it among its offers, excluding VAT; null without offers or when too large to
    /// be calculated.
    #[schema(required = true)]
    pub best_price: Option<PricePerMass>,
}

/// An offer of a filament with its price history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct FilamentOfferResponse {
    #[serde(flatten)]
    pub offer: OfferResponse,
    /// Every price per kilogram from the first, with its effective date.
    pub price_history: Vec<OfferPrice>,
}

/// The fields of a filament to change; a field left out keeps its value, and `null` clears an optional one.
#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize, utoipa::ToSchema)]
#[schema(as = FilamentPatch)]
pub struct FilamentPatchRequest {
    #[serde(default, deserialize_with = "serde_with::rust::unwrap_or_skip::deserialize")]
    #[schema(nullable = false)]
    pub brand: Option<NonBlank>,
    /// Its kind, as [`NewFilament::kind`] gives it.
    #[serde(default, deserialize_with = "serde_with::rust::unwrap_or_skip::deserialize")]
    #[schema(nullable = false, value_type = Option<ReferentialEntryRefSchema>)]
    pub kind: Option<ReferentialEntryRef<FilamentKinds>>,
    #[serde(default, deserialize_with = "serde_with::rust::unwrap_or_skip::deserialize")]
    #[schema(nullable = false)]
    pub colour: Option<NonBlank>,
    #[serde(default, deserialize_with = "serde_with::rust::unwrap_or_skip::deserialize")]
    #[schema(nullable = false)]
    pub shade: Option<Shade>,
    #[serde(default, with = "serde_with::rust::double_option")]
    #[schema(nullable = true)]
    pub note: Option<Option<NonBlank>>,
}

/// The fields of a new filament, with an optional source for its supplier offers.
#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct CreateFilamentRequest {
    #[serde(flatten)]
    filament: NewFilament,
    /// The filament whose current offers the new filament takes.
    copy_offers_from: Option<FilamentId>,
}

impl From<Record<Expanded<Filament>>> for FilamentResponse {
    fn from(filament: Record<Expanded<Filament>>) -> Self {
        let Expanded { entity, metadata } = filament.data;

        Self {
            id: filament.id,
            filament: entity,
            offer_count: metadata.unit_prices.len(),
            best_price: metadata.best_price().and_then(|best| best.price_per_mass().ok()),
        }
    }
}

impl FilamentOfferResponse {
    /// The offer `offer` with its entries among `prices`.
    fn new(offer: Record<Offer>, prices: &[OfferPrice]) -> Self {
        Self {
            price_history: prices
                .iter()
                .filter(|price| price.offer_id == offer.id)
                .cloned()
                .collect(),
            offer: offer.into(),
        }
    }

    /// The offer `offer` with its price history, read from `database`.
    async fn read(database: &mut impl Connection, offer: Record<Offer>) -> Result<Self, ErrorResponse> {
        let filter = OfferPriceFilter {
            offer_id: Some(offer.id),
            ..OfferPriceFilter::default()
        };

        let prices = database.view::<OfferPrice>().find(filter).await?;

        Ok(Self::new(offer, &prices))
    }
}

/// Lists every filament, or a page of them with how many there are, ordered by brand, kind and colour.
#[utoipa::path(
    get,
    path = "/api/filaments",
    tag = "filaments",
    params(PageQuery),
    responses(
        (status = OK, description = "The filaments or a page of them, ordered by brand, kind and colour, with how many there are", body = FilamentPage),
        (status = UNPROCESSABLE_ENTITY, description = "A query parameter is malformed, or an offset comes without a limit", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_filaments(
    State(mut database): State<Database>,
    Query(query): Query<PageQuery>,
) -> Result<Json<FilamentPage>, ErrorResponse> {
    let page = database.repository::<Filament>().expand().fetch_page(query).await?;

    Ok(Json(page.map(Into::into)))
}

/// Creates a filament.
#[utoipa::path(
    post,
    path = "/api/filaments",
    tag = "filaments",
    request_body = CreateFilamentRequest,
    responses(
        (status = CREATED, description = "The created filament", body = FilamentResponse),
        (status = NOT_FOUND, description = "No filament has the given offer source identifier (`not_found`)", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule, such as an invalid shade, or the kind is no filament kind (`unknown_reference`)", body = ErrorResponse),
        (status = CONFLICT, description = "Another filament has this brand, kind and colour (`name_taken`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_filament(
    State(mut database): State<Database>,
    Json(request): Json<CreateFilamentRequest>,
) -> Result<(StatusCode, Json<FilamentResponse>), ErrorResponse> {
    let record = match request.copy_offers_from {
        Some(source) => {
            let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;

            transaction.repository::<Filament>().ensure_exists(source).await?;

            let created = transaction.repository::<Filament>().insert(&request.filament).await?;

            OfferCopy::Filament {
                source,
                destination: created.id,
            }
            .insert(&mut transaction)
            .await?;

            let record = transaction
                .repository::<Filament>()
                .expand()
                .fetch_by_id(created.id)
                .await?;

            transaction.commit().await?;

            record
        }
        None => {
            database
                .repository::<Filament>()
                .expand()
                .insert(&request.filament)
                .await?
        }
    };

    Ok((StatusCode::CREATED, Json(record.into())))
}

/// Lists the brands filaments already use, for a field to pick from.
#[utoipa::path(
    get,
    path = "/api/filaments/brands",
    tag = "filaments",
    responses(
        (status = OK, description = "The brands used, in alphabetical order", body = Vec<FilamentBrand>),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_filament_brands(
    State(mut database): State<Database>,
) -> Result<Json<Vec<FilamentBrand>>, ErrorResponse> {
    Ok(Json(database.view::<FilamentBrand>().fetch_all().await?))
}

/// Lists the colour names filaments already use, each with every shade it shows, for a field to pick from.
#[utoipa::path(
    get,
    path = "/api/filaments/colours",
    tag = "filaments",
    responses(
        (status = OK, description = "The colour names used with their shades, in alphabetical order", body = Vec<FilamentColour>),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_filament_colours(
    State(mut database): State<Database>,
) -> Result<Json<Vec<FilamentColour>>, ErrorResponse> {
    Ok(Json(database.view::<FilamentColour>().fetch_all().await?))
}

/// Reads a filament.
#[utoipa::path(
    get,
    path = "/api/filaments/{filament_id}",
    tag = "filaments",
    params(("filament_id" = FilamentId, Path, description = "The filament's identifier")),
    responses(
        (status = OK, description = "The filament", body = FilamentResponse),
        (status = NOT_FOUND, description = "No filament has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_filament(
    State(mut database): State<Database>,
    Path(filament_id): Path<FilamentId>,
) -> Result<Json<FilamentResponse>, ErrorResponse> {
    let record = database
        .repository::<Filament>()
        .expand()
        .fetch_by_id(filament_id)
        .await?;

    Ok(Json(record.into()))
}

/// Changes the fields the body holds and keeps the others; `null` clears an optional field. An empty JSON object
/// changes nothing and answers the filament as it is.
#[utoipa::path(
    patch,
    path = "/api/filaments/{filament_id}",
    tag = "filaments",
    params(("filament_id" = FilamentId, Path, description = "The filament's identifier")),
    request_body = FilamentPatchRequest,
    responses(
        (status = OK, description = "The filament as saved", body = FilamentResponse),
        (status = NOT_FOUND, description = "No filament has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule, such as an invalid shade, or the kind is no filament kind (`unknown_reference`)", body = ErrorResponse),
        (status = CONFLICT, description = "Another filament has this brand, kind and colour (`name_taken`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_filament(
    State(mut database): State<Database>,
    Path(filament_id): Path<FilamentId>,
    Json(patch): Json<FilamentPatchRequest>,
) -> Result<Json<FilamentResponse>, ErrorResponse> {
    let mut transaction = database.begin().await?;

    transaction.repository::<Filament>().ensure_exists(filament_id).await?;

    let kind_id = match patch.kind {
        Some(term) => Some(transaction.repository::<ReferentialEntry>().resolve(&term).await?),
        None => None,
    };

    let patch = FilamentPatch {
        kind_id,
        brand: patch.brand,
        colour: patch.colour,
        shade: patch.shade,
        note: patch.note,
    };

    let record = transaction
        .repository::<Filament>()
        .expand()
        .patch(filament_id, patch)
        .await?;

    transaction.commit().await?;

    Ok(Json(record.into()))
}

/// Lists what deleting a filament deletes with it: its offers, which are part of it, and the recipe lines using it,
/// which name `filament_id`, which a replacement given to the deletion takes instead.
#[utoipa::path(
    get,
    path = "/api/filaments/{filament_id}/deletion-impact",
    tag = "filaments",
    params(("filament_id" = FilamentId, Path, description = "The filament's identifier")),
    responses(
        (status = OK, description = "What deleting the filament deletes with it, by kind then label", body = Vec<DeletionImpact>),
        (status = NOT_FOUND, description = "No filament has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_filament_deletion_impact(
    State(mut database): State<Database>,
    Path(filament_id): Path<FilamentId>,
) -> Result<Json<Vec<DeletionImpact>>, ErrorResponse> {
    let impacts = database.repository::<Filament>().deletion_impact(filament_id).await?;

    Ok(Json(impacts))
}

/// Deletes a filament for good, with its offers and the recipe lines using it, unless a replacement takes the lines.
#[utoipa::path(
    delete,
    path = "/api/filaments/{filament_id}",
    tag = "filaments",
    params(
        ("filament_id" = FilamentId, Path, description = "The filament's identifier"),
        ("replacement_id" = Option<FilamentId>, Query, description = "Another filament, which the recipe lines using the deleted one take instead"),
    ),
    responses(
        (status = NO_CONTENT, description = "The filament is deleted with its offers and their price history, the recipe lines using it moved to the replacement or deleted"),
        (status = NOT_FOUND, description = "No filament has this identifier", body = ErrorResponse),
        (status = CONFLICT, description = "The variants of the listed recipe lines have a line of the same piece version in the replacement (`replacement_duplicates`); nothing changes", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The query is malformed, or the replacement is not another filament (`unknown_reference`); nothing changes", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_filament(
    State(mut database): State<Database>,
    Path(filament_id): Path<FilamentId>,
    Query(query): Query<Replacement<FilamentId>>,
) -> Result<StatusCode, ErrorResponse> {
    match query.replacement_id {
        Some(replacement_id) => {
            database
                .repository::<Filament>()
                .replace(filament_id, replacement_id)
                .await?
        }
        None => database.repository::<Filament>().delete(filament_id).await?,
    }

    Ok(StatusCode::NO_CONTENT)
}

/// Lists the offers of a filament, from the oldest, each with its price history.
#[utoipa::path(
    get,
    path = "/api/filaments/{filament_id}/offers",
    tag = "filaments",
    params(("filament_id" = FilamentId, Path, description = "The filament's identifier")),
    responses(
        (status = OK, description = "The filament's offers, from the oldest", body = Vec<FilamentOfferResponse>),
        (status = NOT_FOUND, description = "No filament has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_filament_offers(
    State(mut database): State<Database>,
    Path(filament_id): Path<FilamentId>,
) -> Result<Json<Vec<FilamentOfferResponse>>, ErrorResponse> {
    let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;

    transaction.repository::<Filament>().ensure_exists(filament_id).await?;

    let prices = OfferPriceFilter {
        filament_id: Some(filament_id),
        ..OfferPriceFilter::default()
    };

    let offers = transaction
        .repository::<Offer>()
        .find(OfferFilter {
            filament_id: Some(filament_id),
            ..OfferFilter::default()
        })
        .await?;

    let prices = transaction.view::<OfferPrice>().find(prices).await?;

    transaction.commit().await?;

    Ok(Json(
        offers
            .into_iter()
            .map(|offer| FilamentOfferResponse::new(offer, &prices))
            .collect(),
    ))
}

/// Adds an offer of spools of 1 kg to a filament, starting its price history.
#[utoipa::path(
    post,
    path = "/api/filaments/{filament_id}/offers",
    tag = "filaments",
    params(("filament_id" = FilamentId, Path, description = "The filament's identifier")),
    request_body = NewFilamentOffer,
    responses(
        (status = CREATED, description = "The added offer", body = FilamentOfferResponse),
        (status = NOT_FOUND, description = "No filament has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, or the supplier does not exist (`unknown_reference`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn add_filament_offer(
    State(mut database): State<Database>,
    Path(filament_id): Path<FilamentId>,
    Json(new): Json<NewFilamentOffer>,
) -> Result<(StatusCode, Json<FilamentOfferResponse>), ErrorResponse> {
    let offer = new.offer(filament_id)?.validate(&Default::default())?;

    let mut transaction = database.begin().await?;

    transaction.repository::<Filament>().lock(filament_id).await?;

    let offer = transaction.repository::<Offer>().insert(&offer).await?;
    let response = FilamentOfferResponse::read(&mut transaction, offer).await?;

    transaction.commit().await?;

    Ok((StatusCode::CREATED, Json(response)))
}

/// Changes the supplied fields and keeps the others. A null link clears it. A filament offer has no brand.
/// The price and its history refer to one 1 kg spool. Changing the number of spools per pack preserves both.
#[utoipa::path(
    patch,
    path = "/api/filaments/{filament_id}/offers/{offer_id}",
    tag = "filaments",
    params(
        ("filament_id" = FilamentId, Path, description = "The filament's identifier"),
        ("offer_id" = OfferId, Path, description = "The offer's identifier"),
    ),
    request_body = OfferPatch,
    responses(
        (status = OK, description = "The offer as saved", body = FilamentOfferResponse),
        (status = NOT_FOUND, description = "The filament has no offer with this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, such as a quantity per lot other than 1000 g, or the supplier does not exist (`unknown_reference`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_filament_offer(
    State(mut database): State<Database>,
    Path((filament_id, offer_id)): Path<(FilamentId, OfferId)>,
    Json(patch): Json<OfferPatch>,
) -> Result<Json<FilamentOfferResponse>, ErrorResponse> {
    let mut transaction = database.begin().await?;

    let offer = transaction
        .repository::<Offer>()
        .child::<Filament>(filament_id)
        .patch(offer_id, patch)
        .await?;

    let response = FilamentOfferResponse::read(&mut transaction, offer).await?;

    transaction.commit().await?;

    Ok(Json(response))
}

/// Deletes an offer of a filament and its price history for good.
#[utoipa::path(
    delete,
    path = "/api/filaments/{filament_id}/offers/{offer_id}",
    tag = "filaments",
    params(
        ("filament_id" = FilamentId, Path, description = "The filament's identifier"),
        ("offer_id" = OfferId, Path, description = "The offer's identifier"),
    ),
    responses(
        (status = NO_CONTENT, description = "The offer is deleted"),
        (status = NOT_FOUND, description = "The filament has no offer with this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_filament_offer(
    State(mut database): State<Database>,
    Path((filament_id, offer_id)): Path<(FilamentId, OfferId)>,
) -> Result<StatusCode, ErrorResponse> {
    database
        .repository::<Offer>()
        .child::<Filament>(filament_id)
        .delete(offer_id)
        .await?;

    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::testing::TestApp;

    /// Creates `filament`, checking it is created, and returns it.
    async fn create(app: &TestApp, filament: Value) -> Value {
        app.create("/api/filaments", &filament).await
    }

    /// The identifier of the filament kind `name`.
    async fn filament_kind(app: &TestApp, name: &str) -> Value {
        let referential = app.referential("filament_kind").await;
        let (status, kinds) = app.get(&format!("{referential}/entries")).await;

        assert_eq!(status, StatusCode::OK);

        kinds
            .as_array()
            .unwrap()
            .iter()
            .find(|kind| kind["name"] == name)
            .map(|kind| kind["id"].clone())
            .unwrap_or_else(|| panic!("no filament kind {name}"))
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn filaments_are_created_listed_read_updated_and_deleted(pool: PgPool) {
        let app = TestApp::new(pool);
        let pla_matte = filament_kind(&app, "PLA Matte").await;

        let cafe =
            json!({ "brand": " Extrudo ", "kind": { "name": "PLA Matte" }, "colour": "Café", "shade": "#6F4E37" });

        let created = create(&app, cafe).await;

        assert_eq!(created["brand"], "Extrudo");
        assert_eq!(
            created["kind_id"], pla_matte,
            "a kind given by name is found among the filament kinds"
        );
        assert_eq!(created["colour"], "Café");
        assert_eq!(created["shade"], "#6f4e37");
        assert_eq!(created["note"], Value::Null);

        create(
            &app,
            json!({ "brand": "Bolt Lab", "kind": { "id": pla_matte }, "colour": "Blanc", "shade": "#ffffff" }),
        )
        .await;

        let (status, list) = app.get("/api/filaments").await;

        let brands: Vec<_> = list["records"]
            .as_array()
            .unwrap()
            .iter()
            .map(|record| record["brand"].clone())
            .collect();

        assert_eq!(status, StatusCode::OK);
        assert_eq!(brands, ["Bolt Lab", "Extrudo"]);

        let uri = format!("/api/filaments/{}", created["id"]);

        let (status, updated) = app
            .json(
                "PATCH",
                &uri,
                &json!({ "kind": { "name": "PLA Glitter" }, "shade": "#5c4033", "note": "Bobine carton" }),
            )
            .await;

        assert_eq!(status, StatusCode::OK, "{updated}");
        assert_eq!(updated["colour"], "Café", "fields left out keep their value");
        assert_eq!(
            updated["kind_id"],
            filament_kind(&app, "PLA Glitter").await,
            "a new kind joins the filament kinds"
        );
        assert_eq!(updated["shade"], "#5c4033");
        assert_eq!(updated["note"], "Bobine carton");

        let (status, read) = app.get(&uri).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(read, updated);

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
    async fn deleting_a_filament_kind_moves_its_filaments_to_its_replacement_or_clears_it(pool: PgPool) {
        let app = TestApp::new(pool);
        let petg = filament_kind(&app, "PETG").await;
        let pla = filament_kind(&app, "PLA").await;
        let tpu = filament_kind(&app, "TPU").await;

        let created = create(
            &app,
            json!({ "brand": "Extrudo", "kind": { "id": petg }, "colour": "Café", "shade": "#6f4e37" }),
        )
        .await;

        create(
            &app,
            json!({ "brand": "Extrudo", "kind": { "id": pla }, "colour": "Café", "shade": "#6f4e37" }),
        )
        .await;
        let kind_uri = format!("{}/entries/{petg}", app.referential("filament_kind").await);
        let filament_uri = format!("/api/filaments/{}", created["id"]);
        assert_eq!(
            app.touched(&kind_uri).await,
            [("filament".to_owned(), created["id"].as_i64().unwrap())]
        );

        let (status, error) = app.delete(&format!("{kind_uri}?replacement_id={pla}")).await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "replacement_duplicates");
        assert_eq!(error["items"][0]["id"], created["id"], "{error}");
        assert_eq!(
            app.get(&filament_uri).await.1["kind_id"],
            petg,
            "a refused replacement changes nothing"
        );

        let (status, _) = app.delete(&format!("{kind_uri}?replacement_id={tpu}")).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(app.get(&filament_uri).await.1["kind_id"], tpu);
        assert_eq!(app.get(&kind_uri).await.0, StatusCode::NOT_FOUND);

        let kinds = app.referential("filament_kind").await;

        for kind in [tpu, pla] {
            let (status, body) = app.delete(&format!("{kinds}/entries/{kind}")).await;

            assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
        }

        let (_, filaments) = app.get("/api/filaments").await;

        assert_eq!(
            filaments["records"]
                .as_array()
                .unwrap()
                .iter()
                .map(|filament| (filament["brand"].clone(), filament["kind_id"].clone()))
                .collect::<Vec<_>>(),
            [(json!("Extrudo"), Value::Null), (json!("Extrudo"), Value::Null)],
            "two filaments left alike once their kind is cleared are kept"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn the_brands_and_colours_used_are_listed_each_colour_with_its_shades(pool: PgPool) {
        let app = TestApp::new(pool);

        for uri in ["/api/filaments/brands", "/api/filaments/colours"] {
            let (status, used) = app.get(uri).await;

            assert_eq!(status, StatusCode::OK);
            assert_eq!(used, json!([]), "{uri}");
        }

        for (brand, kind, colour, shade) in [
            ("Extrudo", "PLA Matte", "Café", "#6f4e37"),
            ("Extrudo", "PLA Matte", "Blanc", "#ffffff"),
            ("Bolt Lab", "PLA Matte", "Blanc", "#ffffff"),
            ("Bolt Lab", "PETG", "Blanc", "#f5f5f5"),
        ] {
            create(
                &app,
                json!({ "brand": brand, "kind": { "name": kind }, "colour": colour, "shade": shade }),
            )
            .await;
        }

        let (status, brands) = app.get("/api/filaments/brands").await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(brands, json!([{ "name": "Bolt Lab" }, { "name": "Extrudo" }]));

        let (status, colours) = app.get("/api/filaments/colours").await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            colours,
            json!([
                { "name": "Blanc", "shade": "#f5f5f5" },
                { "name": "Blanc", "shade": "#ffffff" },
                { "name": "Café", "shade": "#6f4e37" },
            ])
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn invalid_filaments_are_rejected(pool: PgPool) {
        let app = TestApp::new(pool);
        let pla = json!({ "name": "PLA" });

        for body in [
            json!({ "brand": "Extrudo", "kind": pla, "colour": "Café" }),
            json!({ "brand": " ", "kind": pla, "colour": "Café", "shade": "#6f4e37" }),
            json!({ "brand": "Extrudo", "colour": "Café", "shade": "#6f4e37" }),
            json!({ "brand": "Extrudo", "kind": "PLA", "colour": "Café", "shade": "#6f4e37" }),
            json!({ "brand": "Extrudo", "kind": pla, "colour": "Café", "shade": "café" }),
            json!({ "brand": "Extrudo", "kind": pla, "colour": "Café", "shade": "#6f4e3" }),
            json!({ "brand": "Extrudo", "kind": pla, "colour": "Café", "shade": "#6f4e37", "note": "" }),
        ] {
            let (status, error) = app.json("POST", "/api/filaments", &body).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
            assert_eq!(error["code"], "invalid_input", "{body}");
        }

        let material_categories = app.referential("material_category").await;

        let (_, wood) = app
            .json(
                "POST",
                &format!("{material_categories}/entries"),
                &json!({ "name": "Bois" }),
            )
            .await;

        let (status, error) = app
            .json(
                "POST",
                "/api/filaments",
                &json!({ "brand": "Extrudo", "kind": { "id": wood["id"] }, "colour": "Café", "shade": "#6f4e37" }),
            )
            .await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "unknown_reference", "a kind must be a filament kind");

        let cafe = json!({ "brand": "Extrudo", "kind": pla, "colour": "Café", "shade": "#6f4e37" });
        let created = create(&app, cafe.clone()).await;
        let (status, error) = app.json("POST", "/api/filaments", &cafe).await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "name_taken");

        let uri = format!("/api/filaments/{}", created["id"]);

        for patch in [
            json!({ "shade": null }),
            json!({ "kind": null }),
            json!({ "brand": " " }),
            json!({ "shade": "#fff" }),
        ] {
            let (status, error) = app.json("PATCH", &uri, &patch).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{patch}");
            assert_eq!(error["code"], "invalid_input", "{patch}");
        }
    }

    /// Creates « Extrudo PLA Matte Café », checking it is created, and returns it.
    async fn create_cafe(app: &TestApp) -> Value {
        let kind = filament_kind(app, "PLA Matte").await;

        create(
            app,
            json!({ "brand": "Extrudo", "kind": { "id": kind }, "colour": "Café", "shade": "#6f4e37" }),
        )
        .await
    }

    /// Creates the supplier `name`, checking it is created, and returns its identifier.
    async fn create_supplier(app: &TestApp, name: &str) -> Value {
        let (status, supplier) = app.json("POST", "/api/suppliers", &json!({ "name": name })).await;

        assert_eq!(status, StatusCode::CREATED, "{supplier}");

        supplier["id"].clone()
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_filament_has_its_offers_with_their_price_history_and_its_best_price_per_kilogram(pool: PgPool) {
        let app = TestApp::new(pool);
        let cafe = create_cafe(&app).await;
        let extrudo = create_supplier(&app, "Extrudo").await;
        let allshop = create_supplier(&app, "Allshop").await;
        let filament_uri = format!("/api/filaments/{}", cafe["id"]);
        let offers_uri = format!("{filament_uri}/offers");

        assert_eq!((&cafe["offer_count"], &cafe["best_price"]), (&json!(0), &Value::Null));

        let mut offers = Vec::new();

        for (supplier, lot_price) in [(&extrudo, "14.39"), (&allshop, "16.99")] {
            let body = json!({ "supplier_id": supplier, "lot_price": lot_price, "link": "https://example.com/cafe" });
            let (status, offer) = app.json("POST", &offers_uri, &body).await;

            assert_eq!(status, StatusCode::CREATED, "{offer}");
            assert_eq!(offer["filament_id"], cafe["id"]);
            assert_eq!(offer["spools_per_pack"], 1);
            assert_eq!(offer["quantity_per_lot"], "1000", "a filament comes in spools of 1 kg");
            assert_eq!(offer["price_history"].as_array().unwrap().len(), 1);
            assert_eq!(offer["price_history"][0]["lot_price"], lot_price);
            offers.push(offer);
        }

        let (_, read) = app.get(&filament_uri).await;
        let (_, list) = app.get("/api/filaments").await;

        assert_eq!(
            (&read["offer_count"], &read["best_price"]),
            (&json!(2), &json!("14.39"))
        );
        assert_eq!(list["records"][0], read);

        let (_, extrudo_offers) = app.get(&format!("/api/suppliers/{extrudo}/offers")).await;

        assert_eq!(extrudo_offers.as_array().unwrap().len(), 1);
        assert_eq!(extrudo_offers[0]["item_name"], "Extrudo PLA Matte Café");
        assert_eq!(extrudo_offers[0]["lot_price"], "14.39");

        let allshop_uri = format!("{offers_uri}/{}", offers[1]["id"]);
        for size in [json!(0), json!(-1), json!(1.5), Value::Null] {
            let (status, _) = app.json("PATCH", &allshop_uri, &json!({"spools_per_pack": size})).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        }

        let (status, pack) = app.json("PATCH", &allshop_uri, &json!({"spools_per_pack": 5})).await;

        assert_eq!(status, StatusCode::OK, "{pack}");
        assert_eq!(pack["spools_per_pack"], 5);
        assert_eq!(pack["lot_price"], "16.99");
        assert_eq!(pack["quantity_per_lot"], "1000");
        assert_eq!(pack["price_history"], offers[1]["price_history"]);

        let (status, cheaper) = app.json("PATCH", &allshop_uri, &json!({ "lot_price": "13.99" })).await;

        assert_eq!(status, StatusCode::OK, "{cheaper}");

        let history: Vec<_> = cheaper["price_history"]
            .as_array()
            .unwrap()
            .iter()
            .map(|price| price["lot_price"].clone())
            .collect();

        assert_eq!(history, ["16.99", "13.99"]);
        assert_eq!(app.get(&filament_uri).await.1["best_price"], "13.99");

        let (status, listed) = app.get(&offers_uri).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(listed, json!([offers[0], cheaper]));

        let (status, body) = app.delete(&allshop_uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
        assert_eq!(app.get(&offers_uri).await.1, json!([offers[0]]));

        let (_, read) = app.get(&filament_uri).await;

        assert_eq!(
            (&read["offer_count"], &read["best_price"]),
            (&json!(1), &json!("14.39")),
            "deleting the cheapest offer brings back the next best price"
        );

        let (status, _) = app.delete(&filament_uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(
            app.get(&format!("/api/suppliers/{extrudo}/offers")).await.1,
            json!([]),
            "deleting a filament deletes its offers"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_filament_copy_can_take_the_source_offers(pool: PgPool) {
        let app = TestApp::new(pool);
        let source = create_cafe(&app).await;
        let supplier = create_supplier(&app, "Loft Depot").await;
        let source_offers = format!("/api/filaments/{}/offers", source["id"]);
        let supplier_offers = format!("/api/suppliers/{supplier}/offers");

        let offer = app
            .create(
                &source_offers,
                &json!({
                    "supplier_id": supplier, "lot_price": "14.39", "link": "https://example.com/cafe",
                }),
            )
            .await;

        let (status, current) = app
            .json(
                "PATCH",
                &format!("{source_offers}/{}", offer["id"]),
                &json!({ "lot_price": "16.99", "spools_per_pack": 5 }),
            )
            .await;

        assert_eq!(status, StatusCode::OK, "{current}");

        let mut request = json!({
            "brand": "Extrudo", "kind": { "name": "PLA Matte" }, "colour": "Café (copie)",
            "shade": "#6f4e37", "copy_offers_from": 999,
        });

        let original_filaments = app.get("/api/filaments").await.1;
        let original_offers = app.get(&supplier_offers).await.1;
        let (status, error) = app.json("POST", "/api/filaments", &request).await;

        assert_eq!(status, StatusCode::NOT_FOUND, "{error}");
        assert_eq!(error["code"], "not_found");
        assert_eq!(app.get("/api/filaments").await.1, original_filaments);
        assert_eq!(app.get(&supplier_offers).await.1, original_offers);

        request["copy_offers_from"] = source["id"].clone();

        let copy = create(&app, request).await;
        let (status, copied) = app.get(&format!("/api/filaments/{}/offers", copy["id"])).await;

        assert_eq!(status, StatusCode::OK, "{copied}");
        assert_eq!(copy["offer_count"], 1);
        assert_eq!(copied.as_array().unwrap().len(), 1);
        assert_eq!(copied[0]["filament_id"], copy["id"]);
        assert_eq!(copied[0]["supplier_id"], supplier);
        assert_eq!(copied[0]["link"], offer["link"]);
        assert_eq!(copied[0]["lot_price"], "16.99");
        assert_eq!(copied[0]["spools_per_pack"], 5);
        assert_ne!(copied[0]["id"], current["id"]);
        assert_eq!(copied[0]["price_history"].as_array().unwrap().len(), 1);
        assert_eq!(copied[0]["price_history"][0]["offer_id"], copied[0]["id"]);
        assert_eq!(copied[0]["price_history"][0]["lot_price"], "16.99");
        assert_eq!(current["price_history"].as_array().unwrap().len(), 2);
        assert_eq!(current["price_history"][0]["lot_price"], "14.39");
        assert_eq!(current["price_history"][1]["lot_price"], "16.99");
        assert_eq!(app.get(&source_offers).await.1, json!([current]));
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn offers_of_a_filament_reject_invalid_values_and_other_filaments(pool: PgPool) {
        let app = TestApp::new(pool);
        let cafe = create_cafe(&app).await;
        let kind = filament_kind(&app, "PLA Matte").await;

        let blanc = create(
            &app,
            json!({ "brand": "Extrudo", "kind": { "id": kind }, "colour": "Blanc", "shade": "#ffffff" }),
        )
        .await;

        let extrudo = create_supplier(&app, "Extrudo").await;
        let offers_uri = format!("/api/filaments/{}/offers", cafe["id"]);

        for body in [
            json!({ "supplier_id": extrudo, "lot_price": "-1" }),
            json!({ "supplier_id": extrudo }),
        ] {
            let (status, error) = app.json("POST", &offers_uri, &body).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
            assert_eq!(error["code"], "invalid_input", "{body}");
        }

        let (status, error) = app
            .json(
                "POST",
                "/api/filaments/999999/offers",
                &json!({ "supplier_id": extrudo, "lot_price": "1" }),
            )
            .await;

        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(error["code"], "not_found");

        let (_, created) = app
            .json(
                "POST",
                &offers_uri,
                &json!({ "supplier_id": extrudo, "lot_price": "14.39" }),
            )
            .await;

        let offer_uri = format!("{offers_uri}/{}", created["id"]);

        let (status, error) = app
            .json("PATCH", &offer_uri, &json!({ "quantity_per_lot": "500" }))
            .await;

        assert_eq!(
            status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "a filament's lot stays a spool of 1 kg"
        );
        assert_eq!(error["code"], "invalid_input");

        let (status, error) = app.json("PATCH", &offer_uri, &json!({ "brand": "Extrudo" })).await;

        assert_eq!(
            status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "a filament offer has no brand of its own"
        );
        assert_eq!(error["code"], "invalid_input");

        let other_uri = format!("/api/filaments/{}/offers/{}", blanc["id"], created["id"]);

        for (status, error) in [
            app.json("PATCH", &other_uri, &json!({ "lot_price": "1" })).await,
            app.delete(&other_uri).await,
        ] {
            assert_eq!(
                status,
                StatusCode::NOT_FOUND,
                "an offer is reached through its own filament"
            );
            assert_eq!(error["code"], "not_found");
        }

        assert_eq!(app.get(&offers_uri).await.1, json!([created]));
        assert_eq!(
            app.get(&format!("/api/filaments/{}/offers", blanc["id"])).await.1,
            json!([]),
            "a filament lists only its own offers and their history"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn deleting_a_filament_lists_then_deletes_its_offers_and_the_recipe_lines_using_it(pool: PgPool) {
        let app = TestApp::new(pool);
        let cafe = create_cafe(&app).await;

        let other = create(
            &app,
            json!({ "brand": "Extrudo", "kind": { "name": "PLA" }, "colour": "Pearl", "shade": "#eeeeee" }),
        )
        .await;

        let cafe_uri = format!("/api/filaments/{}", cafe["id"]);
        let supplier = create_supplier(&app, "Allshop").await;

        let offer = app
            .create(
                &format!("{cafe_uri}/offers"),
                &json!({ "supplier_id": supplier, "lot_price": "14.39" }),
            )
            .await;

        let piece = app
            .create("/api/printed-pieces", &json!({ "reference": "DESK-FOOT" }))
            .await;

        let (variant_uri, [product, version, variant]) = app.create_variant("Desk").await;
        let lines_uri = format!("{variant_uri}/recipe-lines");

        let line =
            json!({ "kind": "printed_piece", "printed_piece_id": piece["id"], "filament_id": cafe["id"], "count": 1 });

        let line = app.create(&lines_uri, &line).await;
        let (status, impact) = app.get(&format!("{cafe_uri}/deletion-impact")).await;

        assert_eq!(status, StatusCode::OK, "{impact}");
        assert_eq!(
            impact,
            json!([
                {
                    "kind": "offer",
                    "id": offer["id"],
                    "label": "Extrudo PLA Matte Café · Allshop",
                    "parents": [{ "kind": "filament", "id": cafe["id"] }],
                    "effect": "deleted",
                    "takes": [],
                },
                {
                    "kind": "recipe_line",
                    "id": line["id"],
                    "label": format!("Lamp Orbit Desk v1 · {} · DESK-FOOT", variant["sku"].as_str().unwrap()),
                    "parents": [
                        { "kind": "product", "id": product["id"] },
                        { "kind": "product_version", "id": version["id"] },
                        { "kind": "product_variant", "id": variant["id"] },
                    ],
                    "effect": "deleted",
                    "field": "filament_id",
                    "takes": [],
                },
            ])
        );
        assert_eq!(
            app.get(&format!("/api/filaments/{}/deletion-impact", other["id"]))
                .await,
            (StatusCode::OK, json!([]))
        );
        assert_eq!(app.delete(&cafe_uri).await.0, StatusCode::NO_CONTENT);
        assert_eq!(app.get(&lines_uri).await, (StatusCode::OK, json!([])));
        assert_eq!(
            app.get(&format!("/api/suppliers/{supplier}/offers")).await,
            (StatusCode::OK, json!([]))
        );
        assert_eq!(
            app.get(&format!("{cafe_uri}/deletion-impact")).await.0,
            StatusCode::NOT_FOUND
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_replacement_takes_the_recipe_lines_of_a_deleted_filament(pool: PgPool) {
        let app = TestApp::new(pool);
        let cafe = create_cafe(&app).await;

        let pearl = create(
            &app,
            json!({ "brand": "Extrudo", "kind": { "name": "PLA" }, "colour": "Pearl", "shade": "#eeeeee" }),
        )
        .await;

        let cafe_uri = format!("/api/filaments/{}", cafe["id"]);
        let supplier = create_supplier(&app, "Allshop").await;

        app.create(
            &format!("{cafe_uri}/offers"),
            &json!({ "supplier_id": supplier, "lot_price": "14.39" }),
        )
        .await;

        let piece = app
            .create("/api/printed-pieces", &json!({ "reference": "DESK-FOOT" }))
            .await;

        let (variant_uri, _) = app.create_variant("Desk").await;
        let lines_uri = format!("{variant_uri}/recipe-lines");

        let line =
            json!({ "kind": "printed_piece", "printed_piece_id": piece["id"], "filament_id": cafe["id"], "count": 1 });

        let line = app.create(&lines_uri, &line).await;
        let (status, error) = app.delete(&format!("{cafe_uri}?replacement_id=999")).await;

        assert_eq!(
            (status, &error["code"]),
            (StatusCode::UNPROCESSABLE_ENTITY, &json!("unknown_reference"))
        );

        let (status, body) = app.delete(&format!("{cafe_uri}?replacement_id={}", pearl["id"])).await;

        assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
        assert_eq!(app.get(&cafe_uri).await.0, StatusCode::NOT_FOUND);

        let (_, lines) = app.get(&lines_uri).await;

        assert_eq!(
            (&lines[0]["id"], &lines[0]["filament_id"]),
            (&line["id"], &pearl["id"]),
            "the line takes the replacement"
        );
        assert_eq!(
            app.get(&format!("/api/suppliers/{supplier}/offers")).await,
            (StatusCode::OK, json!([])),
            "the offers go with the filament"
        );
    }
}
