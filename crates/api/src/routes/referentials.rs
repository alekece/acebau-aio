//! The referentials fields pick from, built in or created by the user, each with how many entries it holds, and their
//! entries, each with how many items use it.

use acebau_database::{
    Connection, Database, DeletionImpact, Expanded, IsolationLevel, Record,
    models::{
        NewReferential, NewReferentialEntry, Referential, ReferentialEntry, ReferentialEntryFilter, ReferentialEntryId,
        ReferentialEntryPatch, ReferentialId, ReferentialKind, ReferentialPatch, ReferentialShape,
    },
    types::{Code, NonBlank, Shade},
};
use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};

use crate::{json::Json, path::Path, query::Query, response::ErrorResponse};

/// A referential with how many entries it holds, counted each time it is read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct ReferentialResponse {
    pub id: ReferentialId,
    #[serde(flatten)]
    pub kind: ReferentialKind,
    /// What its entries hold beside their name, set when it is created and kept.
    pub shape: ReferentialShape,
    /// How many entries it holds.
    pub size: u64,
}

/// What takes the place of an entry being deleted.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ReferentialEntryDeletionQuery {
    /// Another entry of the same referential, which every item referring to the deleted entry takes instead.
    pub replacement_id: Option<ReferentialEntryId>,
}

impl From<Record<Expanded<Referential>>> for ReferentialResponse {
    fn from(record: Record<Expanded<Referential>>) -> Self {
        Self {
            id: record.id,
            kind: record.data.entity.kind,
            shape: record.data.entity.shape,
            size: record.data.metadata.size,
        }
    }
}

/// An entry with how many items use it, counted each time it is read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct ReferentialEntryResponse {
    pub id: ReferentialEntryId,
    /// Unique within its referential.
    pub name: NonBlank,
    /// Its code for SKUs, unique within its referential, only in a code or colour referential.
    pub code: Option<Code>,
    /// The shade of its colour, only in a colour referential.
    pub shade: Option<Shade>,
    /// How many items use it.
    pub uses: u64,
}

impl From<Record<Expanded<ReferentialEntry>>> for ReferentialEntryResponse {
    fn from(record: Record<Expanded<ReferentialEntry>>) -> Self {
        let shape = &record.data.entity.shape;

        Self {
            id: record.id,
            code: shape.code().cloned(),
            shade: shape.shade().cloned(),
            name: record.data.entity.name,
            uses: record.data.metadata.uses,
        }
    }
}

/// What a client sends to add an entry to a referential.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, utoipa::ToSchema)]
pub struct NewReferentialEntryRequest {
    /// Unique within its referential.
    pub name: NonBlank,
    /// Its code for SKUs, unique within its referential, only in a code or colour referential. Left out there, it is
    /// made from the name: its first three letters in capitals in a built-in referential, the first two letters of
    /// each of its words in capitals in another one, followed by a number from 2 when another entry of the
    /// referential has them.
    #[serde(default)]
    pub code: Option<Code>,
    /// The shade of its colour, only in a colour referential.
    #[serde(default)]
    pub shade: Option<Shade>,
}

/// Lists the referentials, the built-in ones first, then the others by name, each with how many entries it holds.
#[utoipa::path(
    get,
    path = "/api/referentials",
    tag = "referentials",
    responses(
        (status = OK, description = "Every referential, with how many entries it holds", body = Vec<ReferentialResponse>),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_referentials(
    State(mut database): State<Database>,
) -> Result<Json<Vec<ReferentialResponse>>, ErrorResponse> {
    let referentials = database.repository::<Referential>().expand().fetch_all().await?;

    Ok(Json(referentials.into_iter().map(ReferentialResponse::from).collect()))
}

/// Creates a referential, without entries.
#[utoipa::path(
    post,
    path = "/api/referentials",
    tag = "referentials",
    request_body = NewReferential,
    responses(
        (status = CREATED, description = "The created referential", body = ReferentialResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule, such as a blank name or the shape `plain`", body = ErrorResponse),
        (status = CONFLICT, description = "Another referential has this name", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_referential(
    State(mut database): State<Database>,
    Json(new): Json<NewReferential>,
) -> Result<(StatusCode, Json<ReferentialResponse>), ErrorResponse> {
    let record = database.repository::<Referential>().expand().insert(&new).await?;

    Ok((StatusCode::CREATED, Json(record.into())))
}

/// Reads a referential.
#[utoipa::path(
    get,
    path = "/api/referentials/{referential_id}",
    tag = "referentials",
    params(("referential_id" = ReferentialId, Path, description = "The referential's identifier")),
    responses(
        (status = OK, description = "The referential", body = ReferentialResponse),
        (status = NOT_FOUND, description = "No referential has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_referential(
    State(mut database): State<Database>,
    Path(referential_id): Path<ReferentialId>,
) -> Result<Json<ReferentialResponse>, ErrorResponse> {
    let record = database
        .repository::<Referential>()
        .expand()
        .fetch_by_id(referential_id)
        .await?;

    Ok(Json(record.into()))
}

/// Renames a referential created by the user, wherever it is used; its shape is kept. An empty JSON object changes
/// nothing and answers the referential as it is.
#[utoipa::path(
    patch,
    path = "/api/referentials/{referential_id}",
    tag = "referentials",
    params(("referential_id" = ReferentialId, Path, description = "The referential's identifier")),
    request_body = ReferentialPatch,
    responses(
        (status = OK, description = "The referential as saved", body = ReferentialResponse),
        (status = NOT_FOUND, description = "No referential has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, such as a blank name, or the referential is built in", body = ErrorResponse),
        (status = CONFLICT, description = "Another referential has this name", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_referential(
    State(mut database): State<Database>,
    Path(referential_id): Path<ReferentialId>,
    Json(patch): Json<ReferentialPatch>,
) -> Result<Json<ReferentialResponse>, ErrorResponse> {
    let record = database
        .repository::<Referential>()
        .expand()
        .patch(referential_id, patch)
        .await?;

    Ok(Json(record.into()))
}

/// Lists what deleting a referential created by the user deletes with it: its values, which are part of it, and the
/// options using it, each taking the variants taking one of its values.
#[utoipa::path(
    get,
    path = "/api/referentials/{referential_id}/deletion-impact",
    tag = "referentials",
    params(("referential_id" = ReferentialId, Path, description = "The referential's identifier")),
    responses(
        (status = OK, description = "What deleting the referential deletes with it, by kind then label", body = Vec<DeletionImpact>),
        (status = NOT_FOUND, description = "No referential has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The referential is built in", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_referential_deletion_impact(
    State(mut database): State<Database>,
    Path(referential_id): Path<ReferentialId>,
) -> Result<Json<Vec<DeletionImpact>>, ErrorResponse> {
    let impacts = database
        .repository::<Referential>()
        .deletion_impact(referential_id)
        .await?;

    Ok(Json(impacts))
}

/// Deletes a referential created by the user for good, with its entries, the options using it as their attribute and
/// the variants taking one of its values.
#[utoipa::path(
    delete,
    path = "/api/referentials/{referential_id}",
    tag = "referentials",
    params(("referential_id" = ReferentialId, Path, description = "The referential's identifier")),
    responses(
        (status = NO_CONTENT, description = "The referential, its entries, the options using it and the variants taking one of its values are deleted"),
        (status = NOT_FOUND, description = "No referential has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The referential is built in", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_referential(
    State(mut database): State<Database>,
    Path(referential_id): Path<ReferentialId>,
) -> Result<StatusCode, ErrorResponse> {
    database.repository::<Referential>().delete(referential_id).await?;

    Ok(StatusCode::NO_CONTENT)
}

/// Lists a referential's entries, in their order, from the first one created.
#[utoipa::path(
    get,
    path = "/api/referentials/{referential_id}/entries",
    tag = "referentials",
    params(("referential_id" = ReferentialId, Path, description = "The referential's identifier")),
    responses(
        (status = OK, description = "The referential's entries, in their order", body = Vec<ReferentialEntryResponse>),
        (status = NOT_FOUND, description = "No referential has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_entries(
    State(mut database): State<Database>,
    Path(referential_id): Path<ReferentialId>,
) -> Result<Json<Vec<ReferentialEntryResponse>>, ErrorResponse> {
    let entries = {
        let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;

        transaction
            .repository::<Referential>()
            .ensure_exists(referential_id)
            .await?;

        let entries = transaction
            .repository::<ReferentialEntry>()
            .expand()
            .find(ReferentialEntryFilter::from_referential(referential_id))
            .await?;

        transaction.commit().await?;

        entries
    };

    Ok(Json(entries.into_iter().map(ReferentialEntryResponse::from).collect()))
}

/// Adds an entry after a referential's other entries.
#[utoipa::path(
    post,
    path = "/api/referentials/{referential_id}/entries",
    tag = "referentials",
    params(("referential_id" = ReferentialId, Path, description = "The referential's identifier")),
    request_body = NewReferentialEntryRequest,
    responses(
        (status = CREATED, description = "The created entry", body = ReferentialEntryResponse),
        (status = NOT_FOUND, description = "No referential has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule, such as a code in a plain referential, a shade outside a colour one, or a name without a letter to make a code from", body = ErrorResponse),
        (status = CONFLICT, description = "Another entry of the referential has this name (`name_taken`) or this code (`code_taken`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_entry(
    State(mut database): State<Database>,
    Path(referential_id): Path<ReferentialId>,
    Json(request): Json<NewReferentialEntryRequest>,
) -> Result<(StatusCode, Json<ReferentialEntryResponse>), ErrorResponse> {
    let new = NewReferentialEntry {
        name: request.name,
        code: request.code,
        shade: request.shade,
    };

    let record = database
        .repository::<ReferentialEntry>()
        .expand()
        .insert(&(referential_id, new))
        .await?;

    Ok((StatusCode::CREATED, Json(record.into())))
}

/// Reads an entry of a referential.
#[utoipa::path(
    get,
    path = "/api/referentials/{referential_id}/entries/{referential_entry_id}",
    tag = "referentials",
    params(
        ("referential_id" = ReferentialId, Path, description = "The referential's identifier"),
        ("referential_entry_id" = ReferentialEntryId, Path, description = "The entry's identifier"),
    ),
    responses(
        (status = OK, description = "The entry", body = ReferentialEntryResponse),
        (status = NOT_FOUND, description = "The referential has no entry with this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_entry(
    State(mut database): State<Database>,
    Path((referential_id, referential_entry_id)): Path<(ReferentialId, ReferentialEntryId)>,
) -> Result<Json<ReferentialEntryResponse>, ErrorResponse> {
    let record = database
        .repository::<ReferentialEntry>()
        .child(referential_id)
        .expand()
        .fetch_by_id(referential_entry_id)
        .await?;

    Ok(Json(record.into()))
}

/// Changes the fields the body holds and keeps the others: a rename reaches wherever the entry is used, and `null`
/// clears the shade. An empty JSON object changes nothing and answers the entry as it is.
#[utoipa::path(
    patch,
    path = "/api/referentials/{referential_id}/entries/{referential_entry_id}",
    tag = "referentials",
    params(
        ("referential_id" = ReferentialId, Path, description = "The referential's identifier"),
        ("referential_entry_id" = ReferentialEntryId, Path, description = "The entry's identifier"),
    ),
    request_body = ReferentialEntryPatch,
    responses(
        (status = OK, description = "The entry as saved", body = ReferentialEntryResponse),
        (status = NOT_FOUND, description = "The referential has no entry with this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule, such as a code in a plain referential or a shade outside a colour one", body = ErrorResponse),
        (status = CONFLICT, description = "Another entry of the referential has this name (`name_taken`) or this code (`code_taken`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_entry(
    State(mut database): State<Database>,
    Path((referential_id, referential_entry_id)): Path<(ReferentialId, ReferentialEntryId)>,
    Json(patch): Json<ReferentialEntryPatch>,
) -> Result<Json<ReferentialEntryResponse>, ErrorResponse> {
    let record = database
        .repository::<ReferentialEntry>()
        .child(referential_id)
        .expand()
        .patch(referential_entry_id, patch)
        .await?;

    Ok(Json(record.into()))
}

/// Lists what deleting an entry of a referential touches: the products taking it as their category or collection,
/// naming `category_id` or `collection_id`, which require a replacement; the materials, filaments and
/// version files it is cleared from, naming `category_id`, `kind_id` or `file_type_id`; the options picking it,
/// cleared of it in `value_ids`; and the variants taking it, naming `value_id`. A replacement given to the deletion
/// takes its place in each named field.
#[utoipa::path(
    get,
    path = "/api/referentials/{referential_id}/entries/{referential_entry_id}/deletion-impact",
    tag = "referentials",
    params(
        ("referential_id" = ReferentialId, Path, description = "The referential's identifier"),
        ("referential_entry_id" = ReferentialEntryId, Path, description = "The entry's identifier"),
    ),
    responses(
        (status = OK, description = "What deleting the entry touches, by kind then label", body = Vec<DeletionImpact>),
        (status = NOT_FOUND, description = "The referential has no entry with this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_entry_deletion_impact(
    State(mut database): State<Database>,
    Path((referential_id, referential_entry_id)): Path<(ReferentialId, ReferentialEntryId)>,
) -> Result<Json<Vec<DeletionImpact>>, ErrorResponse> {
    let impacts = database
        .repository::<ReferentialEntry>()
        .child(referential_id)
        .deletion_impact(referential_entry_id)
        .await?;

    Ok(Json(impacts))
}

/// Deletes an entry of a referential for good, with the variants taking it as a value; the materials, filaments and
/// version files using it lose their category, kind or file type, and the options picking it lose that value. An
/// entry products take as their category or collection is deleted only with a replacement. With a replacement, every
/// item referring to it takes the replacement instead, all at once, and an option picking both keeps the replacement
/// once.
#[utoipa::path(
    delete,
    path = "/api/referentials/{referential_id}/entries/{referential_entry_id}",
    tag = "referentials",
    params(
        ("referential_id" = ReferentialId, Path, description = "The referential's identifier"),
        ("referential_entry_id" = ReferentialEntryId, Path, description = "The entry's identifier"),
        ReferentialEntryDeletionQuery,
    ),
    responses(
        (status = NO_CONTENT, description = "The entry is deleted, what refers to it moved to the replacement, deleted or cleared"),
        (status = NOT_FOUND, description = "The referential has no entry with this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The query is malformed, the replacement is not another entry of the referential (`unknown_reference`), or no replacement is given and the listed products take the entry as their category or collection (`replacement_required`); nothing changes", body = ErrorResponse),
        (status = CONFLICT, description = "The replacement would make the listed items alike another of theirs: two products of the same category, collection and name, two filaments of the same brand, kind and colour, or two variants of a version taking the same values (`replacement_duplicates`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_entry(
    State(mut database): State<Database>,
    Path((referential_id, referential_entry_id)): Path<(ReferentialId, ReferentialEntryId)>,
    Query(query): Query<ReferentialEntryDeletionQuery>,
) -> Result<StatusCode, ErrorResponse> {
    let entries = database.repository::<ReferentialEntry>().child(referential_id);

    match query.replacement_id {
        Some(replacement_id) => entries.replace(referential_entry_id, replacement_id).await?,
        None => entries.delete(referential_entry_id).await?,
    }

    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::testing::TestApp;

    /// Creates the referential `name` of shape `shape`, checking it is created, and returns its path.
    async fn create_referential(app: &TestApp, name: &str, shape: &str) -> String {
        let body = json!({ "name": name, "shape": shape });
        let (status, created) = app.json("POST", "/api/referentials", &body).await;

        assert_eq!(status, StatusCode::CREATED, "{created}");

        format!("/api/referentials/{}", created["id"])
    }

    /// Adds `entry` to the referential at `referential`, checking it is created, and returns it.
    async fn create(app: &TestApp, referential: &str, entry: Value) -> Value {
        app.create(&format!("{referential}/entries"), &entry).await
    }

    /// The names and codes of the entries of the referential at `referential`, in order.
    async fn entries(app: &TestApp, referential: &str) -> Vec<(Value, Value)> {
        let (status, entries) = app.get(&format!("{referential}/entries")).await;

        assert_eq!(status, StatusCode::OK, "{entries}");

        entries
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| (entry["name"].clone(), entry["code"].clone()))
            .collect()
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn renaming_a_payment_method_preserves_the_original_book_entries(pool: PgPool) {
        let app = TestApp::new(pool);
        let methods = app.referential("payment_method").await;
        let method = create(&app, &methods, json!({"name":"Local card"})).await;
        let receipt = app
            .create(
                "/api/receipts",
                &json!({
                    "collection_date":"2025-03-01","customer":"Studio Plume","origin":"Direct","activity":"Design",
                    "nature":"Sale","payment_method":"Local card","net":"40","vat":"8","gross":"48"
                }),
            )
            .await;
        let purchase = app
            .create(
                "/api/purchases",
                &json!({
                    "payment_date":"2025-03-01","supplier":"Linen Shop","payment_method":"Local card",
                    "gross":"96","vat_status":"pending","other_taxes":"0","professional_share":"1","retained_vat":"0"
                }),
            )
            .await;
        let uri = format!("{methods}/entries/{}", method["id"]);
        let (status, result) = app.json("PATCH", &uri, &json!({"name":"Workshop card"})).await;

        assert_eq!(status, StatusCode::OK, "{result}");

        for (book, id, label) in [
            ("receipts", &receipt["id"], "receipt"),
            ("purchases", &purchase["id"], "purchase"),
        ] {
            let (status, history) = app.get(&format!("/api/{book}/{id}/history")).await;

            assert_eq!(status, StatusCode::OK, "{history}");
            assert_eq!(history[0][label]["payment_method"], "Local card", "{history}");
            assert_eq!(history[1][label]["payment_method"], "Workshop card");
            assert_eq!(history[0][label]["gross"], history[1][label]["gross"]);
            assert_eq!(app.get(&format!("/api/{book}")).await.1["page"]["total"], 1);
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn the_referentials_answer_with_their_sizes_built_in_ones_first(pool: PgPool) {
        let app = TestApp::new(pool);
        let collections = app.referential("collection").await;
        let material_categories = app.referential("material_category").await;

        create(&app, &collections, json!({ "name": "Lumen" })).await;
        create(&app, &material_categories, json!({ "name": "Électrique" })).await;
        create(&app, &material_categories, json!({ "name": "Bois" })).await;
        create_referential(&app, "Taille", "code").await;
        create_referential(&app, "Couleur", "colour").await;

        let (status, referentials) = app.get("/api/referentials").await;

        let shown: Vec<_> = referentials
            .as_array()
            .unwrap()
            .iter()
            .map(|referential| {
                let mut referential = referential.clone();

                assert!(referential["id"].is_i64(), "{referential}");
                referential.as_object_mut().unwrap().remove("id");
                referential
            })
            .collect();

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            shown,
            [
                json!({ "builtin": "collection", "shape": "code", "size": 1 }),
                json!({ "builtin": "product_category", "shape": "code", "size": 0 }),
                json!({ "builtin": "material_category", "shape": "plain", "size": 2 }),
                json!({ "builtin": "filament_kind", "shape": "plain", "size": 9 }),
                json!({ "builtin": "file_type", "shape": "plain", "size": 0 }),
                json!({ "builtin": "sales_channel", "shape": "plain", "size": 3 }),
                json!({ "builtin": "payment_method", "shape": "plain", "size": 5 }),
                json!({ "name": "Couleur", "shape": "colour", "size": 0 }),
                json!({ "name": "Taille", "shape": "code", "size": 0 }),
            ]
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn new_entries_are_coded_from_their_names_by_the_rule_of_their_referential(pool: PgPool) {
        let app = TestApp::new(pool);
        let collections = app.referential("collection").await;
        let product_categories = app.referential("product_category").await;
        let material_categories = app.referential("material_category").await;
        let couleur = create_referential(&app, "Couleur", "colour").await;

        let lumen = create(&app, &collections, json!({ "name": " Lumen " })).await;
        let lumiere = create(&app, &collections, json!({ "name": "Lumière" })).await;
        let lumineux = create(&app, &product_categories, json!({ "name": "Lumineux" })).await;
        let electrique = create(&app, &material_categories, json!({ "name": "Électrique" })).await;
        let orbit = create(&app, &collections, json!({ "name": "Orbit", "code": "ORBIT" })).await;

        assert_eq!(lumen["name"], "Lumen");
        assert_eq!(lumen["code"], "LUM");
        assert_eq!(lumen["uses"], 0);
        assert_eq!(lumiere["code"], "LUM2", "a taken code is numbered");
        assert_eq!(lumineux["code"], "LUM", "each referential has its own codes");
        assert_eq!(electrique["code"], Value::Null, "a plain referential gives no code");
        assert_eq!(orbit["code"], "ORBIT", "a code given on creation is kept");

        for name in ["Café", "Blé", "Bleu ciel", "Cachou"] {
            create(&app, &couleur, json!({ "name": name })).await;
        }

        assert_eq!(
            entries(&app, &couleur).await,
            [
                (json!("Café"), json!("CA")),
                (json!("Blé"), json!("BL")),
                (json!("Bleu ciel"), json!("BLCI")),
                (json!("Cachou"), json!("CA2")),
            ],
            "a user referential takes two letters of each word, its entries in their order"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn entries_hold_only_what_the_shape_of_their_referential_gives(pool: PgPool) {
        let app = TestApp::new(pool);
        let material_categories = app.referential("material_category").await;
        let collections = app.referential("collection").await;
        let couleur = create_referential(&app, "Couleur", "colour").await;
        let taille = create_referential(&app, "Taille", "code").await;

        for (referential, body) in [
            (&material_categories, json!({ "name": "Bois", "code": "BOI" })),
            (&material_categories, json!({ "name": "Bois", "shade": "#000000" })),
            (&collections, json!({ "name": "Lumen", "shade": "#000000" })),
            (&taille, json!({ "name": "Grand", "shade": "#000000" })),
            (&couleur, json!({ "name": "Café", "shade": "café" })),
            (&collections, json!({})),
            (&collections, json!({ "name": " " })),
            (&collections, json!({ "name": "—" })),
        ] {
            let (status, error) = app.json("POST", &format!("{referential}/entries"), &body).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{referential} {body}");
            assert_eq!(error["code"], "invalid_input", "{referential} {body}");
        }

        let bois = create(&app, &material_categories, json!({ "name": "Bois" })).await;
        let bois = format!("{material_categories}/entries/{}", bois["id"]);
        let grand = create(&app, &taille, json!({ "name": "Grand" })).await;
        let grand = format!("{taille}/entries/{}", grand["id"]);

        for (uri, patch) in [
            (&bois, json!({ "shade": "#000000" })),
            (&bois, json!({ "code": "BOI" })),
            (&grand, json!({ "shade": "#000000" })),
            (&grand, json!({ "code": null })),
            (&grand, json!({ "code": "G R" })),
        ] {
            let (status, error) = app.json("PATCH", uri, &patch).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{uri} {patch}");
            assert_eq!(error["code"], "invalid_input", "{uri} {patch}");
        }

        let cafe = create(&app, &couleur, json!({ "name": "Café", "shade": "#6F4E37" })).await;

        assert_eq!(cafe["shade"], "#6f4e37");

        let cafe = format!("{couleur}/entries/{}", cafe["id"]);
        let (status, cleared) = app.json("PATCH", &cafe, &json!({ "shade": null })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(cleared["shade"], Value::Null);
        assert_eq!(cleared["code"], "CA", "clearing the shade keeps the code");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn names_and_codes_are_unique_within_a_referential(pool: PgPool) {
        let app = TestApp::new(pool);
        let collections = app.referential("collection").await;
        let product_categories = app.referential("product_category").await;

        create(&app, &collections, json!({ "name": "Lumen" })).await;
        create(&app, &product_categories, json!({ "name": "Lampe" })).await;

        for (body, code) in [
            (json!({ "name": "Lumen" }), "name_taken"),
            (json!({ "name": "Lux", "code": "LUM" }), "code_taken"),
        ] {
            let (status, error) = app.json("POST", &format!("{collections}/entries"), &body).await;

            assert_eq!(status, StatusCode::CONFLICT, "{body}");
            assert_eq!(error["code"], code, "{body}");
        }

        let lumiere = create(&app, &collections, json!({ "name": "Lumière" })).await;
        let uri = format!("{collections}/entries/{}", lumiere["id"]);
        let (status, error) = app.json("PATCH", &uri, &json!({ "code": "LUM" })).await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "code_taken");

        let (status, changed) = app.json("PATCH", &uri, &json!({ "code": "LAM" })).await;

        assert_eq!(status, StatusCode::OK, "another referential's code is free");
        assert_eq!(changed["code"], "LAM");

        let (status, renamed) = app.json("PATCH", &uri, &json!({ "name": "Lumina" })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(renamed["code"], "LAM", "a rename keeps the code");

        create_referential(&app, "Couleur", "colour").await;

        let (status, error) = app
            .json(
                "POST",
                "/api/referentials",
                &json!({ "name": "Couleur", "shape": "code" }),
            )
            .await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "name_taken");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn built_in_referentials_are_neither_created_renamed_nor_deleted(pool: PgPool) {
        let app = TestApp::new(pool);
        let collections = app.referential("collection").await;

        for body in [
            json!({ "name": "Matière", "shape": "plain" }),
            json!({ "name": "Matière" }),
            json!({ "builtin": "collection", "shape": "code" }),
        ] {
            let (status, error) = app.json("POST", "/api/referentials", &body).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
            assert_eq!(error["code"], "invalid_input", "{body}");
        }

        for (status, error) in [
            app.json("PATCH", &collections, &json!({ "name": "Gammes" })).await,
            app.delete(&collections).await,
        ] {
            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
            assert_eq!(error["code"], "invalid_input");
        }

        let (status, read) = app.get(&collections).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(read["builtin"], "collection");
        assert_eq!(read.get("name"), None);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn an_unused_entry_of_a_built_in_referential_is_deleted_without_a_replacement(pool: PgPool) {
        let app = TestApp::new(pool);
        let categories = app.referential("product_category").await;
        let applique = create(&app, &categories, json!({ "name": "Applique" })).await;
        let suspension = create(&app, &categories, json!({ "name": "Suspension" })).await;
        let applique_uri = format!("{categories}/entries/{}", applique["id"]);
        let (status, body) = app.delete(&applique_uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
        assert_eq!(app.get(&applique_uri).await.0, StatusCode::NOT_FOUND);
        assert_eq!(
            entries(&app, &categories).await,
            [(suspension["name"].clone(), suspension["code"].clone())],
            "only the deleted entry is gone"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn referentials_and_entries_are_renamed_and_deleted_each_within_its_referential(pool: PgPool) {
        let app = TestApp::new(pool);
        let couleur = create_referential(&app, "Couleur", "colour").await;
        let taille = create_referential(&app, "Taille", "code").await;
        let cafe = create(&app, &couleur, json!({ "name": "Café" })).await;

        let (status, renamed) = app
            .json(
                "PATCH",
                &couleur,
                &json!({ "name": "Couleur du socle", "shape": "code" }),
            )
            .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(renamed["name"], "Couleur du socle");
        assert_eq!(renamed["shape"], "colour", "the shape is kept");
        assert_eq!(renamed["size"], 1);

        let cafe_uri = format!("{couleur}/entries/{}", cafe["id"]);
        let (status, renamed) = app.json("PATCH", &cafe_uri, &json!({ "name": "Moka" })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            (renamed["name"].as_str(), renamed["code"].as_str()),
            (Some("Moka"), Some("CA"))
        );

        let (status, read) = app.get(&cafe_uri).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(read, renamed);

        let elsewhere = format!("{taille}/entries/{}", cafe["id"]);

        for (status, error) in [
            app.json("POST", "/api/referentials/0/entries", &json!({ "name": "Inconnu" }))
                .await,
            app.get(&elsewhere).await,
            app.get(&format!("{elsewhere}/deletion-impact")).await,
            app.json("PATCH", &elsewhere, &json!({ "name": "Inconnu" })).await,
            app.delete(&elsewhere).await,
        ] {
            assert_eq!(
                status,
                StatusCode::NOT_FOUND,
                "an entry is reached only through its referential"
            );
            assert_eq!(error["code"], "not_found");
        }

        assert_eq!(app.get(&cafe_uri).await.1, renamed);
        assert!(entries(&app, &taille).await.is_empty());

        let ble = create(&app, &couleur, json!({ "name": "Blé" })).await;
        let ble = format!("{couleur}/entries/{}", ble["id"]);
        let (status, body) = app.delete(&ble).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(body, Value::Null);
        assert_eq!(app.get(&ble).await.0, StatusCode::NOT_FOUND);
        assert_eq!(
            entries(&app, &couleur).await,
            [(json!("Moka"), json!("CA"))],
            "only the deleted entry is gone"
        );

        let (status, _) = app.delete(&couleur).await;

        assert_eq!(status, StatusCode::NO_CONTENT);

        for (status, error) in [
            app.get(&couleur).await,
            app.get(&format!("{couleur}/entries")).await,
            app.get(&cafe_uri).await,
            app.json("PATCH", &couleur, &json!({})).await,
            app.delete(&couleur).await,
        ] {
            assert_eq!(status, StatusCode::NOT_FOUND, "a deleted referential takes its entries");
            assert_eq!(error["code"], "not_found");
        }

        let (_, referentials) = app.get("/api/referentials").await;

        let names: Vec<_> = referentials
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|referential| referential["name"].as_str())
            .collect();

        assert_eq!(names, ["Taille"]);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn deleting_a_term_clears_it_from_materials_and_requires_a_replacement_for_the_products_taking_it(
        pool: PgPool,
    ) {
        let app = TestApp::new(pool);
        let (_, [product, ..]) = app.create_variant("Desk").await;
        let material = json!({ "name": "Câble textile", "unit": "metre", "category": { "name": "Électrique" } });
        let material = app.create("/api/materials", &material).await;
        let material_uri = format!("/api/materials/{}", material["id"]);

        let category_uri = format!(
            "{}/entries/{}",
            app.referential("material_category").await,
            material["category_id"]
        );

        let collection_uri = format!(
            "{}/entries/{}",
            app.referential("collection").await,
            product["collection_id"]
        );

        let (status, impact) = app.get(&format!("{category_uri}/deletion-impact")).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            impact,
            json!([{
                "kind": "material", "id": material["id"], "label": "Câble textile", "effect": "cleared",
                "field": "category_id", "parents": [], "takes": [],
            }])
        );

        let (status, impact) = app.get(&format!("{collection_uri}/deletion-impact")).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            impact,
            json!([{
                "kind": "product", "id": product["id"], "label": "Lamp Orbit Desk",
                "effect": "replacement_required", "field": "collection_id", "parents": [], "takes": [],
            }])
        );

        let (status, body) = app.delete(&category_uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT, "{body}");

        let (status, material) = app.get(&material_uri).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            material["category_id"],
            Value::Null,
            "the material stays without a category"
        );

        let (status, error) = app.delete(&collection_uri).await;

        assert_eq!(
            (status, &error["code"], &error["items"]),
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                &json!("replacement_required"),
                &json!([{ "kind": "product", "id": product["id"], "label": "Lamp Orbit Desk", "parents": [] }])
            ),
            "the products of a collection need another collection first"
        );
        assert_eq!(
            app.get(&format!("/api/products/{}", product["id"])).await.0,
            StatusCode::OK,
            "a refused deletion keeps the product"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn an_unused_entry_or_attribute_touches_nothing_and_a_vocabulary_has_no_impact(pool: PgPool) {
        let app = TestApp::new(pool);
        let collections = app.referential("collection").await;
        let lumen = create(&app, &collections, json!({ "name": "Lumen" })).await;
        let couleur = create_referential(&app, "Couleur", "colour").await;
        let cafe = create(&app, &couleur, json!({ "name": "Café" })).await;
        let couleur_id = app.get(&couleur).await.1["id"].clone();

        for uri in [
            format!("{collections}/entries/{}/deletion-impact", lumen["id"]),
            format!("{couleur}/entries/{}/deletion-impact", cafe["id"]),
        ] {
            assert_eq!(app.get(&uri).await, (StatusCode::OK, json!([])), "{uri}");
        }

        let (status, impact) = app.get(&format!("{couleur}/deletion-impact")).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            impact,
            json!([{
                "kind": "referential_entry", "id": cafe["id"], "label": "Café", "effect": "deleted",
                "parents": [{ "kind": "referential", "id": couleur_id }],
                "takes": [],
            }]),
            "an attribute takes its values"
        );

        for (uri, status, code) in [
            (
                format!("{couleur}/entries/{}/deletion-impact", lumen["id"]),
                StatusCode::NOT_FOUND,
                "not_found",
            ),
            (
                format!("{collections}/deletion-impact"),
                StatusCode::UNPROCESSABLE_ENTITY,
                "invalid_input",
            ),
        ] {
            let (actual, error) = app.get(&uri).await;

            assert_eq!((actual, error["code"].as_str()), (status, Some(code)), "{uri}");
        }
    }
}
