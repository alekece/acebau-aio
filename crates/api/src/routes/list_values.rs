//! The values of the lists fields pick from, each with how many items use it.

use acebau_database::{
    Database, Expanded, ReadOnlyRepository, Record, Repository, Validated, View,
    models::{ListValue, ListValueFilter, ListValueId, ListValuePatch, ListValueUse, ListValueUseFilter},
};
use axum::{extract::State, http::StatusCode};
use serde::Serialize;

use crate::{json::Json, path::Path, query::Query, response::ErrorResponse, routes::crud};

/// A list value with how many items use it, counted each time it is read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct ListValueReport {
    pub id: ListValueId,
    #[serde(flatten)]
    pub value: ListValue,
    /// How many items use it.
    pub uses: u64,
}

impl From<Record<Expanded<ListValue>>> for ListValueReport {
    fn from(record: Record<Expanded<ListValue>>) -> Self {
        Self {
            id: record.id,
            uses: record.data.metadata.uses,
            value: record.data.entity,
        }
    }
}

/// Lists the list values, ordered by list then name: every one, or only those of a list.
#[utoipa::path(
    get,
    path = "/api/list-values",
    tag = "lists",
    params(ListValueFilter),
    responses(
        (status = OK, description = "The list values, ordered by list then name", body = Vec<ListValueReport>),
        (status = UNPROCESSABLE_ENTITY, description = "A query parameter is malformed", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_list_values(
    State(mut database): State<Database>,
    Query(filter): Query<ListValueFilter>,
) -> Result<Json<Vec<ListValueReport>>, ErrorResponse> {
    let list_values = ReadOnlyRepository::<Expanded<ListValue>>::find(&mut database, filter).await?;

    Ok(Json(list_values.into_iter().map(ListValueReport::from).collect()))
}

/// Adds a value to a list. A collection or a product category left without a code gets the first three letters of
/// its name in capitals, followed by a number from 2 when another value of its list has them.
#[utoipa::path(
    post,
    path = "/api/list-values",
    tag = "lists",
    request_body = ListValue,
    responses(
        (status = CREATED, description = "The created list value", body = ListValueReport),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, a list without codes is given one, or no code can be made from the name", body = ErrorResponse),
        (status = CONFLICT, description = "Another value of the list has this name (`name_taken`) or code (`code_taken`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_list_value(
    State(mut database): State<Database>,
    Json(entity): Json<Validated<ListValue>>,
) -> Result<(StatusCode, Json<ListValueReport>), ErrorResponse> {
    let list_value = Repository::<ListValue>::insert_then_expand(&mut database, &entity).await?;

    Ok((StatusCode::CREATED, Json(list_value.into())))
}

/// Reads a list value.
#[utoipa::path(
    get,
    path = "/api/list-values/{id}",
    tag = "lists",
    params(("id" = ListValueId, Path, description = "The list value's identifier")),
    responses(
        (status = OK, description = "The list value", body = ListValueReport),
        (status = NOT_FOUND, description = "No list value has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_list_value(
    State(mut database): State<Database>,
    Path(id): Path<ListValueId>,
) -> Result<Json<ListValueReport>, ErrorResponse> {
    let list_value = ReadOnlyRepository::<Expanded<ListValue>>::fetch_by_id(&mut database, id).await?;

    Ok(Json(list_value.into()))
}

/// Renames a list value wherever it is used or changes its code, keeping the fields the body leaves out. An empty
/// JSON object changes nothing and answers the value as it is.
#[utoipa::path(
    patch,
    path = "/api/list-values/{id}",
    tag = "lists",
    params(("id" = ListValueId, Path, description = "The list value's identifier")),
    request_body = ListValuePatch,
    responses(
        (status = OK, description = "The list value as saved", body = ListValueReport),
        (status = NOT_FOUND, description = "No list value has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, or a list without codes is given one", body = ErrorResponse),
        (status = CONFLICT, description = "Another value of the list has this name (`name_taken`) or code (`code_taken`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_list_value(
    State(mut database): State<Database>,
    Path(id): Path<ListValueId>,
    Json(patch): Json<ListValuePatch>,
) -> Result<Json<ListValueReport>, ErrorResponse> {
    let list_value = Repository::<ListValue>::update_then_expand(&mut database, id, patch).await?;

    Ok(Json(list_value.into()))
}

/// Deletes a list value for good; the items using it keep the field it filled, emptied.
#[utoipa::path(
    delete,
    path = "/api/list-values/{id}",
    tag = "lists",
    params(("id" = ListValueId, Path, description = "The list value's identifier")),
    responses(
        (status = NO_CONTENT, description = "The list value is deleted"),
        (status = NOT_FOUND, description = "No list value has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_list_value(database: State<Database>, id: Path<ListValueId>) -> Result<StatusCode, ErrorResponse> {
    crud::delete::<ListValue>(database, id).await
}

/// Lists the items using a list value, by kind of item and name, such as for a confirmation before deleting it. An
/// unknown list value has none.
#[utoipa::path(
    get,
    path = "/api/list-values/{id}/uses",
    tag = "lists",
    params(("id" = ListValueId, Path, description = "The list value's identifier")),
    responses(
        (status = OK, description = "The items using the list value, by kind of item and name; none for an unknown list value", body = Vec<ListValueUse>),
        (status = NOT_FOUND, description = "The identifier is not a number", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_list_value_uses(
    State(mut database): State<Database>,
    Path(id): Path<ListValueId>,
) -> Result<Json<Vec<ListValueUse>>, ErrorResponse> {
    let filter = ListValueUseFilter {
        list_value_id: Some(id),
    };

    Ok(Json(View::<ListValueUse>::find(&mut database, filter).await?))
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
            .json("POST", "/api/list-values", &json!({ "kind": kind, "name": name }))
            .await;

        assert_eq!(status, StatusCode::CREATED, "{created}");

        created
    }

    /// The names and codes of the values of the list `kind`, in order.
    async fn values(app: &TestApp, kind: &str) -> Vec<(Value, Value)> {
        let (status, list) = app.get(&format!("/api/list-values?kind={kind}")).await;

        assert_eq!(status, StatusCode::OK, "{list}");

        list.as_array()
            .unwrap()
            .iter()
            .map(|value| (value["name"].clone(), value["code"].clone()))
            .collect()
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

        let coded = json!({ "kind": "collection", "name": "Ondra", "code": "ONDRA" });
        let (status, ondra) = app.json("POST", "/api/list-values", &coded).await;

        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(ondra["code"], "ONDRA", "a code given on creation is kept");

        let (status, list) = app.get("/api/list-values").await;
        let kinds: Vec<_> = list
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value["kind"].clone())
            .collect();

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            kinds,
            [
                "collection",
                "collection",
                "collection",
                "product_category",
                "product_category",
                "material_category"
            ]
        );
        assert_eq!(
            values(&app, "collection").await,
            [
                (json!("Lumen"), json!("LUM")),
                (json!("Lumière"), json!("LUM2")),
                (json!("Ondra"), json!("ONDRA"))
            ]
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_code_changes_only_to_one_its_list_lacks(pool: PgPool) {
        let app = TestApp::new(pool);

        create(&app, "collection", "Lumen").await;
        create(&app, "product_category", "Lampe").await;

        let lumiere = create(&app, "collection", "Lumière").await;
        let uri = format!("/api/list-values/{}", lumiere["id"]);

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
        let uri = format!("/api/list-values/{}", file_type["id"]);
        let (status, error) = app.json("PATCH", &uri, &json!({ "code": "NOT" })).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "invalid_input", "file types have no code");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn invalid_list_values_are_rejected(pool: PgPool) {
        let app = TestApp::new(pool);

        create(&app, "collection", "Lumen").await;

        for body in [
            json!({ "kind": "colour", "name": "Rouge" }),
            json!({ "name": "Rouge" }),
            json!({ "kind": "collection", "name": " " }),
            json!({ "kind": "collection", "name": "—" }),
            json!({ "kind": "material_category", "name": "Bois", "code": "BOI" }),
        ] {
            let (status, error) = app.json("POST", "/api/list-values", &body).await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
            assert_eq!(error["code"], "invalid_input", "{body}");
        }

        let (status, error) = app
            .json(
                "POST",
                "/api/list-values",
                &json!({ "kind": "collection", "name": "Lumen" }),
            )
            .await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "name_taken");

        let (status, error) = app
            .json(
                "POST",
                "/api/list-values",
                &json!({ "kind": "collection", "name": "Lux", "code": "LUM" }),
            )
            .await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "code_taken");

        create(&app, "product_category", "Lumen").await;

        let (status, error) = app.get("/api/list-values?kind=colour").await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "invalid_input");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn list_values_are_renamed_and_deleted_wherever_items_use_them(pool: PgPool) {
        // Stands for the items that will use list values, such as materials.
        sqlx::raw_sql(
            "CREATE TABLE things (\
               id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY, \
               name text NOT NULL, \
               list_value_id bigint REFERENCES list_values ON DELETE SET NULL\
             ); \
             CREATE OR REPLACE VIEW list_value_uses AS \
             SELECT list_value_id, 'thing' AS item, id AS item_id, name FROM things;",
        )
        .execute(&pool)
        .await
        .unwrap();

        let app = TestApp::new(pool.clone());
        let electrique = create(&app, "material_category", "Électrique").await;
        let vela = create(&app, "collection", "Vela").await;
        let electrique_uri = format!("/api/list-values/{}", electrique["id"]);
        let vela_uri = format!("/api/list-values/{}", vela["id"]);

        create(&app, "material_category", "Bois").await;

        for (name, list_value) in [("Câble", &electrique), ("Lampe Vela", &vela), ("Abat-jour Vela", &vela)] {
            sqlx::query("INSERT INTO things (name, list_value_id) VALUES ($1, $2)")
                .bind(name)
                .bind(list_value["id"].as_i64())
                .execute(&pool)
                .await
                .unwrap();
        }

        let (status, renamed) = app
            .json("PATCH", &electrique_uri, &json!({ "name": "Électricité" }))
            .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(renamed["name"], "Électricité");
        assert_eq!(renamed["kind"], "material_category", "a value stays in its list");
        assert_eq!(renamed["uses"], 1);

        let (status, unchanged) = app
            .json("PATCH", &electrique_uri, &json!({ "kind": "file_type" }))
            .await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(unchanged, renamed, "a value never moves to another list");

        let (status, read) = app.get(&electrique_uri).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(read, renamed);
        assert_eq!(
            values(&app, "material_category").await,
            [(json!("Bois"), Value::Null), (json!("Électricité"), Value::Null)]
        );

        let (status, uses) = app.get(&format!("{vela_uri}/uses")).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(uses[0]["item"], "thing");
        assert_eq!(uses[0]["name"], "Abat-jour Vela");
        assert!(uses[0]["item_id"].is_i64(), "{uses}");
        assert_eq!(uses[1]["name"], "Lampe Vela");
        assert_eq!(uses.as_array().unwrap().len(), 2);

        let (status, body) = app.delete(&vela_uri).await;

        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(body, Value::Null);
        assert!(values(&app, "collection").await.is_empty());

        let things: Vec<(String, Option<i64>)> = sqlx::query_as("SELECT name, list_value_id FROM things ORDER BY id")
            .fetch_all(&pool)
            .await
            .unwrap();

        assert_eq!(
            things,
            [
                ("Câble".to_owned(), electrique["id"].as_i64()),
                ("Lampe Vela".to_owned(), None),
                ("Abat-jour Vela".to_owned(), None)
            ],
            "the items using a deleted value stay, with their field emptied"
        );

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
}
