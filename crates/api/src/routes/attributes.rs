//! The attributes products take their options from, such as Couleur, and their ordered values, each with how many
//! items use it.

use acebau_database::{
    Database, Expanded, Page, PageQuery, ReadOnlyRepository, Record, Repository, Validated,
    models::{
        Attribute, AttributeId, AttributeKind, AttributePatch, AttributeValue, AttributeValueFilter, AttributeValueId,
        AttributeValuePatch, NewAttributeValue,
    },
    types::{Code, NonBlank, Shade},
};
use axum::{extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};

use crate::{json::Json, path::Path, query::Query, response::ErrorResponse};

type AttributePage = Page<AttributeResponse>;

/// An attribute with how many items use it, counted each time it is read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct AttributeResponse {
    pub id: AttributeId,
    /// Unique among attributes.
    pub name: NonBlank,
    /// Set when the attribute is created, and kept.
    pub kind: AttributeKind,
    /// How many items use it.
    pub uses: u64,
}

impl From<Record<Expanded<Attribute>>> for AttributeResponse {
    fn from(record: Record<Expanded<Attribute>>) -> Self {
        Self {
            id: record.id,
            name: record.data.entity.name,
            kind: record.data.entity.kind,
            uses: record.data.metadata.uses,
        }
    }
}

/// An attribute value with how many items use it, counted each time it is read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct AttributeValueResponse {
    pub id: AttributeValueId,
    /// Unique among its attribute's values.
    pub name: NonBlank,
    /// Its code for SKUs, unique among its attribute's values.
    pub code: Code,
    /// Its colour, only for a value of a colour attribute.
    pub shade: Option<Shade>,
    /// How many items use it.
    pub uses: u64,
}

impl From<Record<Expanded<AttributeValue>>> for AttributeValueResponse {
    fn from(record: Record<Expanded<AttributeValue>>) -> Self {
        Self {
            id: record.id,
            name: record.data.entity.name,
            code: record.data.entity.code,
            shade: record.data.entity.shade,
            uses: record.data.metadata.uses,
        }
    }
}

/// The value of an attribute, as read from the attribute's path.
impl AttributeValueResponse {
    /// The value `id` of the attribute `attribute`. Fails with not found when the attribute has no such value.
    async fn read(
        database: &mut Database,
        attribute: AttributeId,
        id: AttributeValueId,
    ) -> Result<Record<Expanded<AttributeValue>>, ErrorResponse> {
        let value = ReadOnlyRepository::<Expanded<AttributeValue>>::fetch_by_id(database, id).await?;

        if value.data.entity.attribute_id != attribute {
            return Err(ErrorResponse::not_found());
        }

        Ok(value)
    }
}

/// What a client sends to add a value to an attribute.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, utoipa::ToSchema)]
pub struct NewAttributeValueRequest {
    /// Unique among its attribute's values.
    pub name: NonBlank,
    /// Its code for SKUs, unique among its attribute's values; when left out, made of the first two letters of each
    /// word of its name in capitals, with a number when another value of the attribute already has it.
    #[serde(default)]
    pub code: Option<Code>,
    /// Its colour, only for a value of a colour attribute.
    #[serde(default)]
    pub shade: Option<Shade>,
}

/// Lists every attribute, or a page of them with how many there are, ordered by name.
#[utoipa::path(
    get,
    path = "/api/attributes",
    tag = "attributes",
    params(PageQuery),
    responses(
        (status = OK, description = "The attributes or a page of them, ordered by name, with how many there are", body = AttributePage),
        (status = UNPROCESSABLE_ENTITY, description = "A query parameter is malformed, or an offset comes without a limit", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_attributes(
    State(mut database): State<Database>,
    Query(query): Query<PageQuery>,
) -> Result<Json<AttributePage>, ErrorResponse> {
    let page = ReadOnlyRepository::<Expanded<Attribute>>::fetch_page(&mut database, query).await?;

    Ok(Json(page.map(AttributeResponse::from)))
}

/// Creates an attribute, without values.
#[utoipa::path(
    post,
    path = "/api/attributes",
    tag = "attributes",
    request_body = Attribute,
    responses(
        (status = CREATED, description = "The created attribute", body = AttributeResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule, such as a blank name", body = ErrorResponse),
        (status = CONFLICT, description = "Another attribute has this name", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_attribute(
    State(mut database): State<Database>,
    Json(attribute): Json<Validated<Attribute>>,
) -> Result<(StatusCode, Json<AttributeResponse>), ErrorResponse> {
    let record = Repository::<Attribute>::insert_then_expand(&mut database, &attribute).await?;

    Ok((StatusCode::CREATED, Json(record.into())))
}

/// Reads an attribute.
#[utoipa::path(
    get,
    path = "/api/attributes/{id}",
    tag = "attributes",
    params(("id" = AttributeId, Path, description = "The attribute's identifier")),
    responses(
        (status = OK, description = "The attribute", body = AttributeResponse),
        (status = NOT_FOUND, description = "No attribute has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_attribute(
    State(mut database): State<Database>,
    Path(id): Path<AttributeId>,
) -> Result<Json<AttributeResponse>, ErrorResponse> {
    let record = ReadOnlyRepository::<Expanded<Attribute>>::fetch_by_id(&mut database, id).await?;

    Ok(Json(record.into()))
}

/// Renames an attribute, wherever it is used; its kind is kept. An empty JSON object changes nothing and answers the
/// attribute as it is.
#[utoipa::path(
    patch,
    path = "/api/attributes/{id}",
    tag = "attributes",
    params(("id" = AttributeId, Path, description = "The attribute's identifier")),
    request_body = AttributePatch,
    responses(
        (status = OK, description = "The attribute as saved", body = AttributeResponse),
        (status = NOT_FOUND, description = "No attribute has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule, such as a blank name", body = ErrorResponse),
        (status = CONFLICT, description = "Another attribute has this name", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_attribute(
    State(mut database): State<Database>,
    Path(id): Path<AttributeId>,
    Json(patch): Json<AttributePatch>,
) -> Result<Json<AttributeResponse>, ErrorResponse> {
    let record = Repository::<Attribute>::update_then_expand(&mut database, id, patch).await?;

    Ok(Json(record.into()))
}

/// Deletes an attribute and its values for good.
#[utoipa::path(
    delete,
    path = "/api/attributes/{id}",
    tag = "attributes",
    params(("id" = AttributeId, Path, description = "The attribute's identifier")),
    responses(
        (status = NO_CONTENT, description = "The attribute and its values are deleted"),
        (status = NOT_FOUND, description = "No attribute has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_attribute(
    State(mut database): State<Database>,
    Path(id): Path<AttributeId>,
) -> Result<StatusCode, ErrorResponse> {
    Repository::<Attribute>::delete(&mut database, id).await?;

    Ok(StatusCode::NO_CONTENT)
}

/// Lists an attribute's values, in their order.
#[utoipa::path(
    get,
    path = "/api/attributes/{id}/values",
    tag = "attributes",
    params(("id" = AttributeId, Path, description = "The attribute's identifier")),
    responses(
        (status = OK, description = "The attribute's values, in their order", body = Vec<AttributeValueResponse>),
        (status = NOT_FOUND, description = "No attribute has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_attribute_values(
    State(mut database): State<Database>,
    Path(id): Path<AttributeId>,
) -> Result<Json<Vec<AttributeValueResponse>>, ErrorResponse> {
    ReadOnlyRepository::<Attribute>::fetch_by_id(&mut database, id).await?;

    let filter = AttributeValueFilter { attribute_id: Some(id) };
    let values = ReadOnlyRepository::<Expanded<AttributeValue>>::find(&mut database, filter).await?;

    Ok(Json(values.into_iter().map(AttributeValueResponse::from).collect()))
}

/// Adds a value after an attribute's other values.
#[utoipa::path(
    post,
    path = "/api/attributes/{id}/values",
    tag = "attributes",
    params(("id" = AttributeId, Path, description = "The attribute's identifier")),
    request_body = NewAttributeValueRequest,
    responses(
        (status = CREATED, description = "The created value", body = AttributeValueResponse),
        (status = NOT_FOUND, description = "No attribute has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule, such as a shade for a text attribute or a name without a letter to make a code from", body = ErrorResponse),
        (status = CONFLICT, description = "Another value of the attribute has this name (`name_taken`) or this code (`code_taken`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_attribute_value(
    State(mut database): State<Database>,
    Path(id): Path<AttributeId>,
    Json(request): Json<NewAttributeValueRequest>,
) -> Result<(StatusCode, Json<AttributeValueResponse>), ErrorResponse> {
    let new = NewAttributeValue {
        attribute_id: id,
        name: request.name,
        code: request.code,
        shade: request.shade,
    };

    let record = Repository::<AttributeValue>::insert_then_expand(&mut database, &new).await?;

    Ok((StatusCode::CREATED, Json(record.into())))
}

/// Reads a value of an attribute.
#[utoipa::path(
    get,
    path = "/api/attributes/{id}/values/{value_id}",
    tag = "attributes",
    params(
        ("id" = AttributeId, Path, description = "The attribute's identifier"),
        ("value_id" = AttributeValueId, Path, description = "The value's identifier"),
    ),
    responses(
        (status = OK, description = "The value", body = AttributeValueResponse),
        (status = NOT_FOUND, description = "The attribute has no value with this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_attribute_value(
    State(mut database): State<Database>,
    Path((id, value_id)): Path<(AttributeId, AttributeValueId)>,
) -> Result<Json<AttributeValueResponse>, ErrorResponse> {
    let record = AttributeValueResponse::read(&mut database, id, value_id).await?;

    Ok(Json(record.into()))
}

/// Changes the fields the body holds and keeps the others: a rename reaches wherever the value is used, and `null`
/// clears the shade. An empty JSON object changes nothing and answers the value as it is.
#[utoipa::path(
    patch,
    path = "/api/attributes/{id}/values/{value_id}",
    tag = "attributes",
    params(
        ("id" = AttributeId, Path, description = "The attribute's identifier"),
        ("value_id" = AttributeValueId, Path, description = "The value's identifier"),
    ),
    request_body = AttributeValuePatch,
    responses(
        (status = OK, description = "The value as saved", body = AttributeValueResponse),
        (status = NOT_FOUND, description = "The attribute has no value with this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed or a value breaks a rule, such as a shade for a text attribute", body = ErrorResponse),
        (status = CONFLICT, description = "Another value of the attribute has this name (`name_taken`) or this code (`code_taken`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_attribute_value(
    State(mut database): State<Database>,
    Path((id, value_id)): Path<(AttributeId, AttributeValueId)>,
    Json(patch): Json<AttributeValuePatch>,
) -> Result<Json<AttributeValueResponse>, ErrorResponse> {
    AttributeValueResponse::read(&mut database, id, value_id).await?;

    let record = Repository::<AttributeValue>::update_then_expand(&mut database, value_id, patch).await?;

    Ok(Json(record.into()))
}

/// Deletes a value of an attribute for good.
#[utoipa::path(
    delete,
    path = "/api/attributes/{id}/values/{value_id}",
    tag = "attributes",
    params(
        ("id" = AttributeId, Path, description = "The attribute's identifier"),
        ("value_id" = AttributeValueId, Path, description = "The value's identifier"),
    ),
    responses(
        (status = NO_CONTENT, description = "The value is deleted"),
        (status = NOT_FOUND, description = "The attribute has no value with this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_attribute_value(
    State(mut database): State<Database>,
    Path((id, value_id)): Path<(AttributeId, AttributeValueId)>,
) -> Result<StatusCode, ErrorResponse> {
    AttributeValueResponse::read(&mut database, id, value_id).await?;
    Repository::<AttributeValue>::delete(&mut database, value_id).await?;

    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::testing::TestApp;

    /// The codes of `values`, in their order.
    fn codes(values: &Value) -> Vec<&str> {
        values
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value["code"].as_str().unwrap())
            .collect()
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn values_get_two_letters_per_word_numbered_on_a_clash_and_keep_their_shade(pool: PgPool) {
        let app = TestApp::new(pool);

        let (status, couleur) = app
            .json(
                "POST",
                "/api/attributes",
                &json!({ "name": "Couleur", "kind": "colour" }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(couleur["kind"], "colour");
        assert_eq!(couleur["uses"], 0);

        let values = format!("/api/attributes/{}/values", couleur["id"]);

        for name in ["Café", "Blé", "Lin", "Bleu ciel"] {
            let (status, _) = app.json("POST", &values, &json!({ "name": name })).await;

            assert_eq!(status, StatusCode::CREATED, "{name}");
        }

        let (_, listed) = app.get(&values).await;

        assert_eq!(codes(&listed), ["CA", "BL", "LI", "BLCI"]);

        let cafe = format!("{values}/{}", listed[0]["id"]);
        let (status, shaded) = app.json("PATCH", &cafe, &json!({ "shade": "#6F4E37" })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(shaded["shade"], "#6f4e37");

        let (status, cachou) = app.json("POST", &values, &json!({ "name": "Cachou" })).await;

        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(cachou["code"], "CA2");

        let (_, cafe) = app.get(&cafe).await;

        assert_eq!(
            (cafe["name"].as_str(), cafe["code"].as_str()),
            (Some("Café"), Some("CA"))
        );
        assert_eq!(cafe["shade"], "#6f4e37");
        assert_eq!(cafe["uses"], 0);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn only_a_colour_attribute_gives_shades_and_names_and_codes_are_unique_within_an_attribute(pool: PgPool) {
        let app = TestApp::new(pool);

        let (_, taille) = app
            .json("POST", "/api/attributes", &json!({ "name": "Taille", "kind": "text" }))
            .await;
        let values = format!("/api/attributes/{}/values", taille["id"]);

        let (status, refused) = app
            .json("POST", &values, &json!({ "name": "Grand", "shade": "#000000" }))
            .await;

        assert_eq!(
            (status, refused["code"].as_str()),
            (StatusCode::UNPROCESSABLE_ENTITY, Some("invalid_input"))
        );

        let (_, grand) = app.json("POST", &values, &json!({ "name": "Grand" })).await;

        assert_eq!(grand["code"], "GR");

        let (status, refused) = app.json("POST", &values, &json!({ "name": "Grand" })).await;

        assert_eq!(
            (status, refused["code"].as_str()),
            (StatusCode::CONFLICT, Some("name_taken"))
        );

        let (status, refused) = app
            .json("POST", &values, &json!({ "name": "Petit", "code": "GR" }))
            .await;

        assert_eq!(
            (status, refused["code"].as_str()),
            (StatusCode::CONFLICT, Some("code_taken"))
        );

        let grand_path = format!("{values}/{}", grand["id"]);
        let (status, _) = app.json("PATCH", &grand_path, &json!({ "shade": "#000000" })).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

        let (_, couleur) = app
            .json(
                "POST",
                "/api/attributes",
                &json!({ "name": "Couleur", "kind": "colour" }),
            )
            .await;
        let (status, _) = app
            .json(
                "POST",
                &format!("/api/attributes/{}/values", couleur["id"]),
                &json!({ "name": "Grand" }),
            )
            .await;

        assert_eq!(
            status,
            StatusCode::CREATED,
            "another attribute may use the same name and code"
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn attributes_and_values_are_renamed_and_deleted_each_within_its_attribute(pool: PgPool) {
        let app = TestApp::new(pool);

        let (_, couleur) = app
            .json(
                "POST",
                "/api/attributes",
                &json!({ "name": "Couleur", "kind": "colour" }),
            )
            .await;
        let (_, taille) = app
            .json("POST", "/api/attributes", &json!({ "name": "Taille", "kind": "text" }))
            .await;
        let attribute = format!("/api/attributes/{}", couleur["id"]);
        let (_, cafe) = app
            .json("POST", &format!("{attribute}/values"), &json!({ "name": "Café" }))
            .await;

        let (status, renamed) = app
            .json(
                "PATCH",
                &attribute,
                &json!({ "name": "Couleur du socle", "kind": "text" }),
            )
            .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(renamed["name"], "Couleur du socle");
        assert_eq!(renamed["kind"], "colour", "the kind is kept");

        let (status, renamed) = app
            .json(
                "PATCH",
                &format!("{attribute}/values/{}", cafe["id"]),
                &json!({ "name": "Moka" }),
            )
            .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            (renamed["name"].as_str(), renamed["code"].as_str()),
            (Some("Moka"), Some("CA"))
        );

        let elsewhere = format!("/api/attributes/{}/values/{}", taille["id"], cafe["id"]);
        let (status, _) = app.get(&elsewhere).await;

        assert_eq!(
            status,
            StatusCode::NOT_FOUND,
            "a value is reached only through its attribute"
        );

        let (status, _) = app.delete(&elsewhere).await;

        assert_eq!(status, StatusCode::NOT_FOUND);

        let (_, ble) = app
            .json("POST", &format!("{attribute}/values"), &json!({ "name": "Blé" }))
            .await;
        let ble = format!("{attribute}/values/{}", ble["id"]);
        let (status, _) = app.delete(&ble).await;

        assert_eq!(status, StatusCode::NO_CONTENT);

        let (status, _) = app.get(&ble).await;

        assert_eq!(status, StatusCode::NOT_FOUND);

        let (_, values) = app.get(&format!("{attribute}/values")).await;
        let names: Vec<_> = values
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value["name"].as_str().unwrap())
            .collect();

        assert_eq!(names, ["Moka"], "only the deleted value is gone");

        let (status, _) = app.delete(&attribute).await;

        assert_eq!(status, StatusCode::NO_CONTENT);

        let (status, _) = app.get(&format!("{attribute}/values")).await;

        assert_eq!(status, StatusCode::NOT_FOUND);

        let (_, listed) = app.get("/api/attributes").await;
        let names: Vec<_> = listed["records"]
            .as_array()
            .unwrap()
            .iter()
            .map(|attribute| attribute["name"].as_str().unwrap())
            .collect();

        assert_eq!(names, ["Taille"]);
    }
}
