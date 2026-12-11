//! The vocabularies fields pick from and their terms, each with how many items use it.

use acebau_database::{
    Database, Entity, Expanded, Page, PageQuery, ReadOnlyRepository, Record, Repository,
    models::{
        Collections, FilamentKinds, FileTypes, MaterialCategories, NewTerm, ProductCategories, Term, TermId, TermPatch,
        TermUse, Vocabulary, VocabularyKind, VocabularySummary,
    },
    types::{Code, NonBlank},
};
use axum::{extract::State, http::StatusCode};
use serde::Serialize;

use crate::{json::Json, path::Path, query::Query, response::ErrorResponse, routes::crud};

type TermPage = Page<TermResponse>;

/// A term with how many items use it, counted each time it is read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, utoipa::ToSchema)]
pub struct TermResponse {
    pub id: TermId,
    /// Unique within its vocabulary.
    pub name: NonBlank,
    /// Its code for SKUs, unique within its vocabulary, given only by collections and product categories.
    pub code: Option<Code>,
    /// How many items use it.
    pub uses: u64,
}

impl<V: Vocabulary> From<Record<Expanded<Term<V>>>> for TermResponse {
    fn from(record: Record<Expanded<Term<V>>>) -> Self {
        Self {
            id: TermId::new(record.id.get()),
            uses: record.data.metadata.uses,
            name: record.data.entity.name,
            code: record.data.entity.code,
        }
    }
}

/// The operations on the terms of the vocabulary `V`, answered as responses.
impl TermResponse {
    async fn page<V: Vocabulary>(database: &mut Database, query: PageQuery) -> Result<TermPage, ErrorResponse> {
        Ok(ReadOnlyRepository::<Expanded<Term<V>>>::fetch_page(database, query)
            .await?
            .map(Self::from))
    }

    async fn create<V: Vocabulary>(database: &mut Database, new: NewTerm) -> Result<Self, ErrorResponse> {
        let term = Term::<V>::new(new.name, new.code).validate()?;

        Ok(Repository::<Term<V>>::insert_then_expand(database, &term).await?.into())
    }

    async fn read<V: Vocabulary>(database: &mut Database, id: i64) -> Result<Self, ErrorResponse> {
        let id = TermId::<V>::new(id);

        Ok(ReadOnlyRepository::<Expanded<Term<V>>>::fetch_by_id(database, id)
            .await?
            .into())
    }

    async fn update<V: Vocabulary>(database: &mut Database, id: i64, patch: TermPatch) -> Result<Self, ErrorResponse> {
        let id = TermId::<V>::new(id);

        Ok(Repository::<Term<V>>::update_then_expand(database, id, patch)
            .await?
            .into())
    }

    async fn delete<V: Vocabulary>(database: &mut Database, id: i64) -> Result<(), ErrorResponse> {
        Ok(Repository::<Term<V>>::delete(database, TermId::new(id)).await?)
    }

    async fn uses<V: Vocabulary>(database: &mut Database, id: i64) -> Result<Vec<TermUse>, ErrorResponse> {
        Ok(TermId::<V>::new(id).uses(database).await?)
    }
}

/// Lists the vocabularies fields pick from, each with how many terms it holds.
#[utoipa::path(
    get,
    path = "/api/vocabularies",
    tag = "vocabularies",
    responses(
        (status = OK, description = "Every vocabulary, with how many terms it holds", body = Vec<VocabularySummary>),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_vocabularies(database: State<Database>) -> Result<Json<Vec<VocabularySummary>>, ErrorResponse> {
    crud::view::<VocabularySummary>(database).await
}

/// Lists the terms of a vocabulary: every one, or a page of them, with how many the vocabulary holds.
#[utoipa::path(
    get,
    path = "/api/vocabularies/{kind}/terms",
    tag = "vocabularies",
    params(("kind" = VocabularyKind, Path, description = "The vocabulary"), PageQuery),
    responses(
        (status = OK, description = "The terms of the vocabulary, with how many the vocabulary holds", body = TermPage),
        (status = NOT_FOUND, description = "No vocabulary has this kind", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "A query parameter is malformed, such as an offset without a limit", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_terms(
    State(mut database): State<Database>,
    Path(kind): Path<VocabularyKind>,
    Query(query): Query<PageQuery>,
) -> Result<Json<TermPage>, ErrorResponse> {
    let database = &mut database;

    let terms = match kind {
        VocabularyKind::Collection => TermResponse::page::<Collections>(database, query).await,
        VocabularyKind::ProductCategory => TermResponse::page::<ProductCategories>(database, query).await,
        VocabularyKind::MaterialCategory => TermResponse::page::<MaterialCategories>(database, query).await,
        VocabularyKind::FilamentKind => TermResponse::page::<FilamentKinds>(database, query).await,
        VocabularyKind::FileType => TermResponse::page::<FileTypes>(database, query).await,
    }?;

    Ok(Json(terms))
}

/// Adds a term to a vocabulary. A collection or a product category left without a code gets the first three letters of
/// its name in capitals, followed by a number from 2 when another term of its vocabulary has them.
#[utoipa::path(
    post,
    path = "/api/vocabularies/{kind}/terms",
    tag = "vocabularies",
    params(("kind" = VocabularyKind, Path, description = "The vocabulary")),
    request_body = NewTerm,
    responses(
        (status = CREATED, description = "The created term", body = TermResponse),
        (status = NOT_FOUND, description = "No vocabulary has this kind", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, a vocabulary without codes is given one, or no code can be made from the name", body = ErrorResponse),
        (status = CONFLICT, description = "Another term of the vocabulary has this name (`name_taken`) or code (`code_taken`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn create_term(
    State(mut database): State<Database>,
    Path(kind): Path<VocabularyKind>,
    Json(new): Json<NewTerm>,
) -> Result<(StatusCode, Json<TermResponse>), ErrorResponse> {
    let database = &mut database;

    let term = match kind {
        VocabularyKind::Collection => TermResponse::create::<Collections>(database, new).await,
        VocabularyKind::ProductCategory => TermResponse::create::<ProductCategories>(database, new).await,
        VocabularyKind::MaterialCategory => TermResponse::create::<MaterialCategories>(database, new).await,
        VocabularyKind::FilamentKind => TermResponse::create::<FilamentKinds>(database, new).await,
        VocabularyKind::FileType => TermResponse::create::<FileTypes>(database, new).await,
    }?;

    Ok((StatusCode::CREATED, Json(term)))
}

/// Reads a term of a vocabulary.
#[utoipa::path(
    get,
    path = "/api/vocabularies/{kind}/terms/{id}",
    tag = "vocabularies",
    params(
        ("kind" = VocabularyKind, Path, description = "The vocabulary"),
        ("id" = TermId, Path, description = "The term's identifier"),
    ),
    responses(
        (status = OK, description = "The term", body = TermResponse),
        (status = NOT_FOUND, description = "No vocabulary has this kind, or no term of the vocabulary has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_term(
    State(mut database): State<Database>,
    Path((kind, id)): Path<(VocabularyKind, i64)>,
) -> Result<Json<TermResponse>, ErrorResponse> {
    let database = &mut database;

    let term = match kind {
        VocabularyKind::Collection => TermResponse::read::<Collections>(database, id).await,
        VocabularyKind::ProductCategory => TermResponse::read::<ProductCategories>(database, id).await,
        VocabularyKind::MaterialCategory => TermResponse::read::<MaterialCategories>(database, id).await,
        VocabularyKind::FilamentKind => TermResponse::read::<FilamentKinds>(database, id).await,
        VocabularyKind::FileType => TermResponse::read::<FileTypes>(database, id).await,
    }?;

    Ok(Json(term))
}

/// Renames a term wherever it is used or changes its code, keeping the fields the body leaves out. An empty
/// JSON object changes nothing and answers the term as it is.
#[utoipa::path(
    patch,
    path = "/api/vocabularies/{kind}/terms/{id}",
    tag = "vocabularies",
    params(
        ("kind" = VocabularyKind, Path, description = "The vocabulary"),
        ("id" = TermId, Path, description = "The term's identifier"),
    ),
    request_body = TermPatch,
    responses(
        (status = OK, description = "The term as saved", body = TermResponse),
        (status = NOT_FOUND, description = "No vocabulary has this kind, or no term of the vocabulary has this identifier", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "The body is malformed, a value breaks a rule, or a vocabulary without codes is given one", body = ErrorResponse),
        (status = CONFLICT, description = "Another term of the vocabulary has this name (`name_taken`) or code (`code_taken`)", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn update_term(
    State(mut database): State<Database>,
    Path((kind, id)): Path<(VocabularyKind, i64)>,
    Json(patch): Json<TermPatch>,
) -> Result<Json<TermResponse>, ErrorResponse> {
    let database = &mut database;

    let term = match kind {
        VocabularyKind::Collection => TermResponse::update::<Collections>(database, id, patch).await,
        VocabularyKind::ProductCategory => TermResponse::update::<ProductCategories>(database, id, patch).await,
        VocabularyKind::MaterialCategory => TermResponse::update::<MaterialCategories>(database, id, patch).await,
        VocabularyKind::FilamentKind => TermResponse::update::<FilamentKinds>(database, id, patch).await,
        VocabularyKind::FileType => TermResponse::update::<FileTypes>(database, id, patch).await,
    }?;

    Ok(Json(term))
}

/// Deletes a term for good; the items using it keep the field it filled, emptied.
#[utoipa::path(
    delete,
    path = "/api/vocabularies/{kind}/terms/{id}",
    tag = "vocabularies",
    params(
        ("kind" = VocabularyKind, Path, description = "The vocabulary"),
        ("id" = TermId, Path, description = "The term's identifier"),
    ),
    responses(
        (status = NO_CONTENT, description = "The term is deleted"),
        (status = NOT_FOUND, description = "No vocabulary has this kind, or no term of the vocabulary has this identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn delete_term(
    State(mut database): State<Database>,
    Path((kind, id)): Path<(VocabularyKind, i64)>,
) -> Result<StatusCode, ErrorResponse> {
    let database = &mut database;

    match kind {
        VocabularyKind::Collection => TermResponse::delete::<Collections>(database, id).await,
        VocabularyKind::ProductCategory => TermResponse::delete::<ProductCategories>(database, id).await,
        VocabularyKind::MaterialCategory => TermResponse::delete::<MaterialCategories>(database, id).await,
        VocabularyKind::FilamentKind => TermResponse::delete::<FilamentKinds>(database, id).await,
        VocabularyKind::FileType => TermResponse::delete::<FileTypes>(database, id).await,
    }?;

    Ok(StatusCode::NO_CONTENT)
}

/// Lists the items using a term, such as for a confirmation before deleting it. An unknown term has
/// none.
#[utoipa::path(
    get,
    path = "/api/vocabularies/{kind}/terms/{id}/uses",
    tag = "vocabularies",
    params(
        ("kind" = VocabularyKind, Path, description = "The vocabulary"),
        ("id" = TermId, Path, description = "The term's identifier"),
    ),
    responses(
        (status = OK, description = "The items using the term; none for an unknown term", body = Vec<TermUse>),
        (status = NOT_FOUND, description = "No vocabulary has this kind, or the identifier is not a number", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_term_uses(
    State(mut database): State<Database>,
    Path((kind, id)): Path<(VocabularyKind, i64)>,
) -> Result<Json<Vec<TermUse>>, ErrorResponse> {
    let database = &mut database;

    let uses = match kind {
        VocabularyKind::Collection => TermResponse::uses::<Collections>(database, id).await,
        VocabularyKind::ProductCategory => TermResponse::uses::<ProductCategories>(database, id).await,
        VocabularyKind::MaterialCategory => TermResponse::uses::<MaterialCategories>(database, id).await,
        VocabularyKind::FilamentKind => TermResponse::uses::<FilamentKinds>(database, id).await,
        VocabularyKind::FileType => TermResponse::uses::<FileTypes>(database, id).await,
    }?;

    Ok(Json(uses))
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::testing::TestApp;

    /// Adds the term `name` to the vocabulary `kind`, checking it is created, and returns it.
    async fn create(app: &TestApp, kind: &str, name: &str) -> Value {
        let (status, created) = app
            .json(
                "POST",
                &format!("/api/vocabularies/{kind}/terms"),
                &json!({ "name": name }),
            )
            .await;

        assert_eq!(status, StatusCode::CREATED, "{created}");

        created
    }

    /// The names and codes of the terms of the vocabulary `kind`, in order.
    async fn values(app: &TestApp, kind: &str) -> Vec<(Value, Value)> {
        let (status, vocabulary) = app.get(&format!("/api/vocabularies/{kind}/terms")).await;

        assert_eq!(status, StatusCode::OK, "{vocabulary}");

        vocabulary["records"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| (value["name"].clone(), value["code"].clone()))
            .collect()
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn the_vocabularies_answer_with_how_many_terms_each_holds(pool: PgPool) {
        let app = TestApp::new(pool);

        create(&app, "collection", "Lumen").await;
        create(&app, "material_category", "Électrique").await;
        create(&app, "material_category", "Bois").await;

        let (status, vocabularies) = app.get("/api/vocabularies").await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            vocabularies,
            json!([
                { "kind": "collection", "size": 1 },
                { "kind": "product_category", "size": 0 },
                { "kind": "material_category", "size": 2 },
                { "kind": "filament_kind", "size": 9 },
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
        assert_eq!(lumineux["code"], "LUM", "each vocabulary has its own codes");
        assert_eq!(electrique["code"], Value::Null, "material categories have no code");

        let coded = json!({ "name": "Ondra", "code": "ONDRA" });
        let (status, ondra) = app.json("POST", "/api/vocabularies/collection/terms", &coded).await;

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
    async fn a_code_changes_only_to_one_its_vocabulary_lacks(pool: PgPool) {
        let app = TestApp::new(pool);

        create(&app, "collection", "Lumen").await;
        create(&app, "product_category", "Lampe").await;

        let lumiere = create(&app, "collection", "Lumière").await;
        let uri = format!("/api/vocabularies/collection/terms/{}", lumiere["id"]);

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

        assert_eq!(status, StatusCode::OK, "another vocabulary's code is free");
        assert_eq!(changed["code"], "LAM");
        assert_eq!(changed["name"], "Lumière");

        let (status, renamed) = app.json("PATCH", &uri, &json!({ "name": "Lumina" })).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(renamed["code"], "LAM", "a rename keeps the code");

        let file_type = create(&app, "file_type", "Notice").await;
        let uri = format!("/api/vocabularies/file_type/terms/{}", file_type["id"]);
        let (status, error) = app.json("PATCH", &uri, &json!({ "code": "NOT" })).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "invalid_input", "file types have no code");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn invalid_terms_are_rejected(pool: PgPool) {
        let app = TestApp::new(pool);

        create(&app, "collection", "Lumen").await;

        for (kind, body) in [
            ("collection", json!({})),
            ("collection", json!({ "name": " " })),
            ("collection", json!({ "name": "—" })),
            ("material_category", json!({ "name": "Bois", "code": "BOI" })),
        ] {
            let (status, error) = app
                .json("POST", &format!("/api/vocabularies/{kind}/terms"), &body)
                .await;

            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
            assert_eq!(error["code"], "invalid_input", "{body}");
        }

        let (status, error) = app
            .json(
                "POST",
                "/api/vocabularies/collection/terms",
                &json!({ "name": "Lumen" }),
            )
            .await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "name_taken");

        let (status, error) = app
            .json(
                "POST",
                "/api/vocabularies/collection/terms",
                &json!({ "name": "Lux", "code": "LUM" }),
            )
            .await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(error["code"], "code_taken");

        create(&app, "product_category", "Lumen").await;

        for (status, error) in [
            app.get("/api/vocabularies/colour/terms").await,
            app.json("POST", "/api/vocabularies/colour/terms", &json!({ "name": "Rouge" }))
                .await,
        ] {
            assert_eq!(status, StatusCode::NOT_FOUND, "an unknown vocabulary");
            assert_eq!(error["code"], "not_found");
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn terms_are_renamed_and_deleted(pool: PgPool) {
        let app = TestApp::new(pool);
        let electrique = create(&app, "material_category", "Électrique").await;
        let vela = create(&app, "collection", "Vela").await;
        let electrique_uri = format!("/api/vocabularies/material_category/terms/{}", electrique["id"]);
        let vela_uri = format!("/api/vocabularies/collection/terms/{}", vela["id"]);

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
        assert_eq!(uses, json!([]), "no item uses a term yet");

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
    async fn terms_are_read_page_by_page_ordered_by_name(pool: PgPool) {
        let app = TestApp::new(pool);

        for name in ["Textile", "Bois", "Électrique"] {
            create(&app, "material_category", name).await;
        }

        create(&app, "collection", "Lumen").await;

        let (status, first) = app.get("/api/vocabularies/material_category/terms?limit=2").await;
        let (_, last) = app
            .get("/api/vocabularies/material_category/terms?limit=2&offset=2")
            .await;
        let (_, every) = app.get("/api/vocabularies/material_category/terms").await;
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
        assert_eq!(every["total"], 3, "only the vocabulary's own values count");

        let (status, error) = app.get("/api/vocabularies/material_category/terms?offset=2").await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "invalid_input");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_term_is_found_only_in_its_own_vocabulary(pool: PgPool) {
        let app = TestApp::new(pool);
        let lumen = create(&app, "collection", "Lumen").await;

        for kind in ["product_category", "material_category", "filament_kind", "file_type"] {
            let uri = format!("/api/vocabularies/{kind}/terms/{}", lumen["id"]);
            let (status, error) = app.get(&uri).await;

            assert_eq!(status, StatusCode::NOT_FOUND, "{uri}");
            assert_eq!(error["code"], "not_found");
        }
    }
}
