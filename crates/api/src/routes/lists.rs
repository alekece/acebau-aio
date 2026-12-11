//! The lists fields pick from and their values, each with how many items use it.

use acebau_database::{
    Database, Entity, Expanded, Page, PageQuery, ReadOnlyRepository, Record, Repository, View,
    models::{
        Collections, FileTypes, List, ListKind, ListSummary, ListValue, ListValueId, ListValuePatch, ListValueUse,
        MaterialCategories, NewListValue, ProductCategories,
    },
    types::{Code, NonBlank},
};
use axum::{extract::State, http::StatusCode};
use serde::Serialize;

use crate::{json::Json, path::Path, query::Query, response::ErrorResponse};

/// A list value with how many items use it, counted each time it is read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct ListValueReport {
    #[schema(value_type = acebau_database::models::list_schema::ListValueId)]
    pub id: i64,
    /// Unique within its list.
    pub name: NonBlank,
    /// Its code for SKUs, unique within its list, given only by collections and product categories.
    pub code: Option<Code>,
    /// How many items use it.
    pub uses: u64,
}

impl<L: List> From<Record<Expanded<ListValue<L>>>> for ListValueReport {
    fn from(record: Record<Expanded<ListValue<L>>>) -> Self {
        Self {
            id: record.id.get(),
            uses: record.data.metadata.uses,
            name: record.data.entity.name,
            code: record.data.entity.code,
        }
    }
}

/// Values of a list, ordered by name, with how many values the list holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct ListValuePage {
    pub records: Vec<ListValueReport>,
    /// How many values the whole list holds.
    pub total: usize,
    /// The offset of the following page; absent on the last page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<usize>,
}

impl<L: List> From<Page<Expanded<ListValue<L>>>> for ListValuePage {
    fn from(page: Page<Expanded<ListValue<L>>>) -> Self {
        Self {
            records: page.records.into_iter().map(ListValueReport::from).collect(),
            total: page.total,
            next: page.next,
        }
    }
}

/// The operations on the values of the list `L`, answered as reports.
impl ListValueReport {
    async fn page<L: List>(database: &mut Database, query: PageQuery) -> Result<ListValuePage, ErrorResponse> {
        Ok(
            ReadOnlyRepository::<Expanded<ListValue<L>>>::fetch_page(database, query)
                .await?
                .into(),
        )
    }

    async fn create<L: List>(database: &mut Database, new: NewListValue) -> Result<Self, ErrorResponse> {
        let list_value = ListValue::<L>::new(new.name, new.code).validate()?;

        Ok(Repository::<ListValue<L>>::insert_then_expand(database, &list_value)
            .await?
            .into())
    }

    async fn read<L: List>(database: &mut Database, id: i64) -> Result<Self, ErrorResponse> {
        let id = ListValueId::<L>::new(id);

        Ok(ReadOnlyRepository::<Expanded<ListValue<L>>>::fetch_by_id(database, id)
            .await?
            .into())
    }

    async fn update<L: List>(database: &mut Database, id: i64, patch: ListValuePatch) -> Result<Self, ErrorResponse> {
        let id = ListValueId::<L>::new(id);

        Ok(Repository::<ListValue<L>>::update_then_expand(database, id, patch)
            .await?
            .into())
    }

    async fn delete<L: List>(database: &mut Database, id: i64) -> Result<(), ErrorResponse> {
        Ok(Repository::<ListValue<L>>::delete(database, ListValueId::new(id)).await?)
    }

    async fn uses<L: List>(database: &mut Database, id: i64) -> Result<Vec<ListValueUse>, ErrorResponse> {
        Ok(ListValueId::<L>::new(id).uses(database).await?)
    }
}

/// Lists the lists fields pick from, each with how many values it holds.
#[utoipa::path(
    get,
    path = "/api/lists",
    tag = "lists",
    responses(
        (status = OK, description = "Every list, with how many values it holds", body = Vec<ListSummary>),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_lists(State(mut database): State<Database>) -> Result<Json<Vec<ListSummary>>, ErrorResponse> {
    Ok(Json(View::<ListSummary>::find(&mut database, ()).await?))
}

/// Lists the values of a list, ordered by name: every one, or a page of them, with how many the list holds.
#[utoipa::path(
    get,
    path = "/api/lists/{kind}",
    tag = "lists",
    params(("kind" = ListKind, Path, description = "The list"), PageQuery),
    responses(
        (status = OK, description = "The values of the list, ordered by name, with how many the list holds", body = ListValuePage),
        (status = NOT_FOUND, description = "No list has this kind", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "A query parameter is malformed, such as an offset without a limit", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_list_values(
    State(mut database): State<Database>,
    Path(kind): Path<ListKind>,
    Query(query): Query<PageQuery>,
) -> Result<Json<ListValuePage>, ErrorResponse> {
    let database = &mut database;

    let list_values = match kind {
        ListKind::Collection => ListValueReport::page::<Collections>(database, query).await,
        ListKind::ProductCategory => ListValueReport::page::<ProductCategories>(database, query).await,
        ListKind::MaterialCategory => ListValueReport::page::<MaterialCategories>(database, query).await,
        ListKind::FileType => ListValueReport::page::<FileTypes>(database, query).await,
    }?;

    Ok(Json(list_values))
}

/// Adds a value to a list. A collection or a product category left without a code gets the first three letters of
/// its name in capitals, followed by a number from 2 when another value of its list has them.
#[utoipa::path(
    post,
    path = "/api/lists/{kind}",
    tag = "lists",
    params(("kind" = ListKind, Path, description = "The list")),
    request_body = NewListValue,
    responses(
        (status = CREATED, description = "The created list value", body = ListValueReport),
        (status = NOT_FOUND, description = "No list has this kind", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, a list without codes is given one, or no code can be made from the name", body = ErrorResponse),
        (status = CONFLICT, description = "Another value of the list has this name (`name_taken`) or code (`code_taken`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_list_value(
    State(mut database): State<Database>,
    Path(kind): Path<ListKind>,
    Json(new): Json<NewListValue>,
) -> Result<(StatusCode, Json<ListValueReport>), ErrorResponse> {
    let database = &mut database;

    let list_value = match kind {
        ListKind::Collection => ListValueReport::create::<Collections>(database, new).await,
        ListKind::ProductCategory => ListValueReport::create::<ProductCategories>(database, new).await,
        ListKind::MaterialCategory => ListValueReport::create::<MaterialCategories>(database, new).await,
        ListKind::FileType => ListValueReport::create::<FileTypes>(database, new).await,
    }?;

    Ok((StatusCode::CREATED, Json(list_value)))
}

/// Reads a value of a list.
#[utoipa::path(
    get,
    path = "/api/lists/{kind}/{id}",
    tag = "lists",
    params(
        ("kind" = ListKind, Path, description = "The list"),
        ("id" = acebau_database::models::list_schema::ListValueId, Path, description = "The value's identifier within its list"),
    ),
    responses(
        (status = OK, description = "The list value", body = ListValueReport),
        (status = NOT_FOUND, description = "No list has this kind, or no value of the list has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_list_value(
    State(mut database): State<Database>,
    Path((kind, id)): Path<(ListKind, i64)>,
) -> Result<Json<ListValueReport>, ErrorResponse> {
    let database = &mut database;

    let list_value = match kind {
        ListKind::Collection => ListValueReport::read::<Collections>(database, id).await,
        ListKind::ProductCategory => ListValueReport::read::<ProductCategories>(database, id).await,
        ListKind::MaterialCategory => ListValueReport::read::<MaterialCategories>(database, id).await,
        ListKind::FileType => ListValueReport::read::<FileTypes>(database, id).await,
    }?;

    Ok(Json(list_value))
}

/// Renames a list value wherever it is used or changes its code, keeping the fields the body leaves out. An empty
/// JSON object changes nothing and answers the value as it is.
#[utoipa::path(
    patch,
    path = "/api/lists/{kind}/{id}",
    tag = "lists",
    params(
        ("kind" = ListKind, Path, description = "The list"),
        ("id" = acebau_database::models::list_schema::ListValueId, Path, description = "The value's identifier within its list"),
    ),
    request_body = ListValuePatch,
    responses(
        (status = OK, description = "The list value as saved", body = ListValueReport),
        (status = NOT_FOUND, description = "No list has this kind, or no value of the list has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, or a list without codes is given one", body = ErrorResponse),
        (status = CONFLICT, description = "Another value of the list has this name (`name_taken`) or code (`code_taken`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_list_value(
    State(mut database): State<Database>,
    Path((kind, id)): Path<(ListKind, i64)>,
    Json(patch): Json<ListValuePatch>,
) -> Result<Json<ListValueReport>, ErrorResponse> {
    let database = &mut database;

    let list_value = match kind {
        ListKind::Collection => ListValueReport::update::<Collections>(database, id, patch).await,
        ListKind::ProductCategory => ListValueReport::update::<ProductCategories>(database, id, patch).await,
        ListKind::MaterialCategory => ListValueReport::update::<MaterialCategories>(database, id, patch).await,
        ListKind::FileType => ListValueReport::update::<FileTypes>(database, id, patch).await,
    }?;

    Ok(Json(list_value))
}

/// Deletes a list value for good; the items using it keep the field it filled, emptied.
#[utoipa::path(
    delete,
    path = "/api/lists/{kind}/{id}",
    tag = "lists",
    params(
        ("kind" = ListKind, Path, description = "The list"),
        ("id" = acebau_database::models::list_schema::ListValueId, Path, description = "The value's identifier within its list"),
    ),
    responses(
        (status = NO_CONTENT, description = "The list value is deleted"),
        (status = NOT_FOUND, description = "No list has this kind, or no value of the list has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_list_value(
    State(mut database): State<Database>,
    Path((kind, id)): Path<(ListKind, i64)>,
) -> Result<StatusCode, ErrorResponse> {
    let database = &mut database;

    match kind {
        ListKind::Collection => ListValueReport::delete::<Collections>(database, id).await,
        ListKind::ProductCategory => ListValueReport::delete::<ProductCategories>(database, id).await,
        ListKind::MaterialCategory => ListValueReport::delete::<MaterialCategories>(database, id).await,
        ListKind::FileType => ListValueReport::delete::<FileTypes>(database, id).await,
    }?;

    Ok(StatusCode::NO_CONTENT)
}

/// Lists the items using a list value, by kind of item and name, such as for a confirmation before deleting it. An
/// unknown list value has none.
#[utoipa::path(
    get,
    path = "/api/lists/{kind}/{id}/uses",
    tag = "lists",
    params(
        ("kind" = ListKind, Path, description = "The list"),
        ("id" = acebau_database::models::list_schema::ListValueId, Path, description = "The value's identifier within its list"),
    ),
    responses(
        (status = OK, description = "The items using the list value, by kind of item and name; none for an unknown list value", body = Vec<ListValueUse>),
        (status = NOT_FOUND, description = "No list has this kind, or the identifier is not a number", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_list_value_uses(
    State(mut database): State<Database>,
    Path((kind, id)): Path<(ListKind, i64)>,
) -> Result<Json<Vec<ListValueUse>>, ErrorResponse> {
    let database = &mut database;

    let uses = match kind {
        ListKind::Collection => ListValueReport::uses::<Collections>(database, id).await,
        ListKind::ProductCategory => ListValueReport::uses::<ProductCategories>(database, id).await,
        ListKind::MaterialCategory => ListValueReport::uses::<MaterialCategories>(database, id).await,
        ListKind::FileType => ListValueReport::uses::<FileTypes>(database, id).await,
    }?;

    Ok(Json(uses))
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::testing::TestApp;

    /// Adds the value `name` to the list `kind`, checking it is created, and returns it.
    async fn create(app: &TestApp, kind: &str, name: &str) -> Value {
        let (status, created) = app
            .json("POST", &format!("/api/lists/{kind}"), &json!({ "name": name }))
            .await;

        assert_eq!(status, StatusCode::CREATED, "{created}");

        created
    }

    /// The names and codes of the values of the list `kind`, in order.
    async fn values(app: &TestApp, kind: &str) -> Vec<(Value, Value)> {
        let (status, list) = app.get(&format!("/api/lists/{kind}")).await;

        assert_eq!(status, StatusCode::OK, "{list}");

        list["records"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| (value["name"].clone(), value["code"].clone()))
            .collect()
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn the_lists_answer_with_how_many_values_each_holds(pool: PgPool) {
        let app = TestApp::new(pool);

        create(&app, "collection", "Lumen").await;
        create(&app, "material_category", "Électrique").await;
        create(&app, "material_category", "Bois").await;

        let (status, lists) = app.get("/api/lists").await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            lists,
            json!([
                { "kind": "collection", "size": 1 },
                { "kind": "product_category", "size": 0 },
                { "kind": "material_category", "size": 2 },
                { "kind": "file_type", "size": 0 },
            ])
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn collections_and_product_categories_code_their_new_values_from_their_names(pool: PgPool) {
        let app = TestApp::new(pool);
        let lumen = create(&app, "collection", " Lumen ").await;
        let lumiere = create(&app, "collection", "Lumière").await;
        let lampe = create(&app, "product_category", "Lampe").await;
        let lumineux = create(&app, "product_category", "Lumineux").await;
        let electrique = create(&app, "material_category", "Électrique").await;

        assert_eq!(lumen["name"], "Lumen");
        assert_eq!(lumen["code"], "LUM");
        assert_eq!(lumen["uses"], 0);
        assert_eq!(lumiere["code"], "LUM2", "a taken code is numbered");
        assert_eq!(lampe["code"], "LAM");
        assert_eq!(lumineux["code"], "LUM", "each list has its own codes");
        assert_eq!(electrique["code"], Value::Null, "material categories have no code");

        let coded = json!({ "name": "Ondra", "code": "ONDRA" });
        let (status, ondra) = app.json("POST", "/api/lists/collection", &coded).await;

        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(ondra["code"], "ONDRA", "a code given on creation is kept");
        assert_eq!(
            values(&app, "collection").await,
            [
                (json!("Lumen"), json!("LUM")),
                (json!("Lumière"), json!("LUM2")),
                (json!("Ondra"), json!("ONDRA"))
            ]
        );
        assert_eq!(
            values(&app, "product_category").await,
            [(json!("Lampe"), json!("LAM")), (json!("Lumineux"), json!("LUM"))]
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_code_changes_only_to_one_its_list_lacks(pool: PgPool) {
        let app = TestApp::new(pool);

        create(&app, "collection", "Lumen").await;
        create(&app, "product_category", "Lampe").await;

        let lumiere = create(&app, "collection", "Lumière").await;
        let uri = format!("/api/lists/collection/{}", lumiere["id"]);

        let (status, error) = app.json("PATCH", &uri, &json!({ "code": "LUM" })).await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "code_taken");

        for invalid in [json!(null), json!(" "), json!("LU M")] {
            let patch = json!({ "code": invalid });
            let (status, error) = app.json("PATCH", &uri, &patch).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{patch}");
            assert_eq!(error["code"], "invalid_input", "{patch}");
        }

        let (status, changed) = app.json("PATCH", &uri, &json!({ "code": "LAM" })).await;

        assert_eq!(status, StatusCode::OK, "another list's code is free");
        assert_eq!(changed["code"], "LAM");
        assert_eq!(changed["name"], "Lumière");

        let (status, renamed) = app.json("PATCH", &uri, &json!({ "name": "Lumina" })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(renamed["code"], "LAM", "a rename keeps the code");

        let file_type = create(&app, "file_type", "Notice").await;
        let uri = format!("/api/lists/file_type/{}", file_type["id"]);
        let (status, error) = app.json("PATCH", &uri, &json!({ "code": "NOT" })).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "invalid_input", "file types have no code");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn invalid_list_values_are_rejected(pool: PgPool) {
        let app = TestApp::new(pool);

        create(&app, "collection", "Lumen").await;

        for (kind, body) in [
            ("collection", json!({})),
            ("collection", json!({ "name": " " })),
            ("collection", json!({ "name": "—" })),
            ("material_category", json!({ "name": "Bois", "code": "BOI" })),
        ] {
            let (status, error) = app.json("POST", &format!("/api/lists/{kind}"), &body).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
            assert_eq!(error["code"], "invalid_input", "{body}");
        }

        let (status, error) = app
            .json("POST", "/api/lists/collection", &json!({ "name": "Lumen" }))
            .await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "name_taken");

        let (status, error) = app
            .json(
                "POST",
                "/api/lists/collection",
                &json!({ "name": "Lux", "code": "LUM" }),
            )
            .await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "code_taken");

        create(&app, "product_category", "Lumen").await;

        for (status, error) in [
            app.get("/api/lists/colour").await,
            app.json("POST", "/api/lists/colour", &json!({ "name": "Rouge" })).await,
        ] {
            assert_eq!(status, StatusCode::NOT_FOUND, "an unknown list");
            assert_eq!(error["code"], "not_found");
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn list_values_are_renamed_and_deleted(pool: PgPool) {
        let app = TestApp::new(pool);
        let electrique = create(&app, "material_category", "Électrique").await;
        let vela = create(&app, "collection", "Vela").await;
        let electrique_uri = format!("/api/lists/material_category/{}", electrique["id"]);
        let vela_uri = format!("/api/lists/collection/{}", vela["id"]);

        create(&app, "material_category", "Bois").await;

        let (status, renamed) = app
            .json("PATCH", &electrique_uri, &json!({ "name": "Électricité" }))
            .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(renamed["name"], "Électricité");
        assert_eq!(renamed["uses"], 0);

        let (status, read) = app.get(&electrique_uri).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(read, renamed);
        assert_eq!(
            values(&app, "material_category").await,
            [(json!("Bois"), Value::Null), (json!("Électricité"), Value::Null)]
        );

        let (status, uses) = app.get(&format!("{vela_uri}/uses")).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(uses, json!([]), "no item uses a list value yet");

        let (status, body) = app.delete(&vela_uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(body, Value::Null);
        assert!(values(&app, "collection").await.is_empty());

        let (status, uses) = app.get(&format!("{vela_uri}/uses")).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(uses, json!([]), "an unknown value has no use");

        for (status, error) in [
            app.get(&vela_uri).await,
            app.json("PATCH", &vela_uri, &json!({})).await,
            app.delete(&vela_uri).await,
        ] {
            assert_eq!(status, StatusCode::NOT_FOUND);
            assert_eq!(error["code"], "not_found");
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn list_values_are_read_page_by_page_ordered_by_name(pool: PgPool) {
        let app = TestApp::new(pool);

        for name in ["Textile", "Bois", "Électrique"] {
            create(&app, "material_category", name).await;
        }

        create(&app, "collection", "Lumen").await;

        let (status, first) = app.get("/api/lists/material_category?limit=2").await;
        let (_, last) = app.get("/api/lists/material_category?limit=2&offset=2").await;
        let (_, every) = app.get("/api/lists/material_category").await;
        let names = |page: &Value| {
            page["records"]
                .as_array()
                .unwrap()
                .iter()
                .map(|value| value["name"].clone())
                .collect::<Vec<_>>()
        };

        assert_eq!(status, StatusCode::OK);
        assert_eq!(names(&first), ["Bois", "Textile"]);
        assert_eq!((&first["total"], &first["next"]), (&json!(3), &json!(2)));
        assert_eq!(names(&last), ["Électrique"]);
        assert_eq!(last.get("next"), None, "the last page has no next offset");
        assert_eq!(names(&every), ["Bois", "Textile", "Électrique"]);
        assert_eq!(every["total"], 3, "only the list's own values count");

        let (status, error) = app.get("/api/lists/material_category?offset=2").await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "invalid_input");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_value_is_found_only_in_its_own_list(pool: PgPool) {
        let app = TestApp::new(pool);
        let lumen = create(&app, "collection", "Lumen").await;

        for kind in ["product_category", "material_category", "file_type"] {
            let uri = format!("/api/lists/{kind}/{}", lumen["id"]);
            let (status, error) = app.get(&uri).await;

            assert_eq!(status, StatusCode::NOT_FOUND, "{uri}");
            assert_eq!(error["code"], "not_found");
        }
    }
}
