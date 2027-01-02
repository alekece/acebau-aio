//! Files, such as the 3MF models of printed pieces: their metadata in the database and their content in the
//! storage.

pub mod bank;
mod download;

use std::{collections::HashMap, convert::Infallible};

use acebau_database::{
    Connection, Database, Error, Record,
    models::{
        File, FileField, FileId, FilePatch, FileType, FinancialDocument, Invoice, InvoiceCollection, IssuedInvoice,
        NewProductVersion, ProductVariant, ProductVariantFilter, ProductVersion, ProductVersionFile,
        ProductVersionFileFilter,
    },
    types::FileName,
    views::FileListing,
};
use acebau_storage::{Error as StorageError, Storage, StorageKey, Upload};
use acebau_unit::{DataSize, Decimal};
use axum::{
    body::Body,
    extract::{FromRef, FromRequest, FromRequestParts, Request},
    http::{HeaderValue, header, request::Parts},
    response::{IntoResponse, Response},
};
pub use download::Download;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use time::OffsetDateTime;
use tokio::{fs::File as FsFile, io::AsyncReadExt};
use tokio_util::io::ReaderStream;
use utoipa::{
    PartialSchema, ToSchema,
    openapi::{
        ObjectBuilder, RefOr,
        schema::{Schema, Type},
    },
};

use crate::{
    FilesConfig,
    json::{Json, JsonFile},
    multipart::Multipart,
    response::ErrorResponse,
};

type FileRecord = Record<File>;

/// The characters a file name keeps unencoded in a `filename*` parameter: RFC 8187's `attr-char`.
const ATTR_CHAR_ESCAPES: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'!')
    .remove(b'#')
    .remove(b'$')
    .remove(b'&')
    .remove(b'+')
    .remove(b'-')
    .remove(b'.')
    .remove(b'^')
    .remove(b'_')
    .remove(b'`')
    .remove(b'|')
    .remove(b'~');

/// The files the API keeps, with how it receives them.
#[derive(Clone)]
pub struct FileLibrary {
    database: Database,
    storage: Storage,
    max_file_size: DataSize,
}

/// A received file with its name.
#[derive(Debug)]
pub struct ReceivedFile {
    pub name: FileName,
    pub content: Upload,
}

impl ReceivedFile {
    fn metadata(&self, key: &StorageKey, file_type: Option<FileType>) -> File {
        let extension = self.name.extension();

        File {
            protected: false,
            file_type: file_type.unwrap_or_else(|| FileType::from_extension(extension.as_deref())),
            extension,
            content_hash: Some(self.content.digest()),
            name: self.name.clone(),
            size: DataSize::from_bytes(Decimal::from(self.content.size())),
            added_at: OffsetDateTime::now_utc(),
            storage_key: key.clone(),
        }
    }
}

/// A library entry, including whether another available upload has the same contents.
#[derive(serde::Serialize, utoipa::ToSchema)]
pub struct LibraryEntry {
    #[serde(flatten)]
    listing: FileListing,
    missing_content: bool,
    duplicate: bool,
}

/// File metadata, including whether the content is still available.
#[derive(serde::Serialize, utoipa::ToSchema)]
pub struct FileDetail {
    #[serde(flatten)]
    file: FileRecord,
    missing_content: bool,
}

/// The formats in which the API accepts file uploads.
pub enum FileUpload {
    Multipart(Multipart),
    Json(JsonFile),
}

/// The download representation requested by the caller.
pub enum FileRepr {
    Binary,
    Json,
}

/// A file's content, downloaded with its name.
pub struct FileContent {
    name: FileName,
    content: FsFile,
}

/// A named file to download in the requested representation.
pub enum FileResponse {
    Binary(FileContent),
    Json(JsonFile),
}

pub(crate) trait StorageExt {
    /// The file's content, absent when missing. Fails if the file cannot be opened
    /// or its storage key is invalid.
    async fn content(&self, file: &File) -> Result<Option<FsFile>, ErrorResponse>;
}

impl StorageExt for Storage {
    async fn content(&self, file: &File) -> Result<Option<FsFile>, ErrorResponse> {
        match self.read(&file.storage_key).await {
            Ok(content) => Ok(Some(content)),
            Err(StorageError::NotFound(_)) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }
}

impl FileLibrary {
    /// The files whose metadata `database` holds, kept and received as `config` says. Fails when the storage
    /// cannot be opened.
    pub fn open(database: Database, config: &FilesConfig) -> Result<Self, StorageError> {
        Ok(Self {
            database,
            storage: Storage::open(&config.storage_dir)?,
            max_file_size: *config.max_file_size,
        })
    }

    /// Receives an upload into temporary storage. Fails for invalid file data, a file over the size limit, or
    /// unavailable storage.
    pub async fn receive(&self, upload: FileUpload) -> Result<ReceivedFile, ErrorResponse> {
        let file = match upload {
            FileUpload::Multipart(form) => return form.receive(&self.storage, self.max_file_size).await,
            FileUpload::Json(file) => file,
        };

        let (name, bytes) = file.into_bytes()?;

        self.receive_bytes(name, &bytes).await
    }

    async fn receive_bytes(&self, name: FileName, bytes: &[u8]) -> Result<ReceivedFile, ErrorResponse> {
        if DataSize::from_bytes(bytes.len()) > self.max_file_size {
            return Err(ErrorResponse::file_too_large());
        }

        let mut content = self.storage.upload()?;
        content.write(bytes).await?;

        Ok(ReceivedFile { name, content })
    }

    /// The largest file accepted by the API.
    pub fn max_file_size(&self) -> DataSize {
        self.max_file_size
    }

    /// Applies a stricter size limit for files received through this library.
    pub(crate) fn limited_to(mut self, max_file_size: DataSize) -> Self {
        self.max_file_size = self.max_file_size.min(max_file_size);

        self
    }

    /// The largest whole number of bytes accepted for one file.
    pub fn file_limit(&self) -> usize {
        self.max_file_size
            .canonicalize()
            .ok()
            .and_then(|size| usize::try_from(size.value().trunc()).ok())
            .unwrap_or(usize::MAX)
    }

    /// Prepares a download in the requested representation.
    pub fn download(&self, repr: FileRepr) -> Download {
        Download {
            repr,
            limit: self.file_limit(),
        }
    }

    /// Saves a new library file, optionally retaining it as a financial original.
    pub async fn create(
        &self,
        database: &mut impl Connection,
        file: ReceivedFile,
        file_type: Option<FileType>,
        document: Option<FinancialDocument>,
    ) -> Result<Record<File>, ErrorResponse> {
        let key = StorageKey::generate();
        let new = file.metadata(&key, file_type);

        let mut transaction = database.begin().await?;

        let record = match document {
            Some(document) => {
                transaction
                    .repository::<File>()
                    .insert_document(document, new, file.content.header())
                    .await?
            }
            None => transaction.repository::<File>().insert(&new).await?,
        };

        self.storage.keep(file.content, &key).await?;
        transaction.commit().await?;

        Ok(record)
    }

    /// Retains a reviewed invoice and its original together. Fails if either is invalid or already recorded,
    /// or if the original cannot be saved.
    pub async fn confirm_invoice(
        &mut self,
        invoice: &IssuedInvoice,
        collection: Option<InvoiceCollection>,
        file: ReceivedFile,
    ) -> Result<Record<Invoice>, ErrorResponse> {
        let key = StorageKey::generate();
        let metadata = file.metadata(&key, None);
        let mut transaction = self.database.begin().await?;

        let record = transaction
            .repository::<Invoice>()
            .confirm(invoice, collection, metadata, file.content.header())
            .await?;

        self.storage.keep(file.content, &key).await?;
        transaction.commit().await?;

        Ok(record)
    }

    /// Edits an available file's library metadata without changing its content.
    pub async fn patch(&mut self, id: FileId, patch: FilePatch) -> Result<Record<File>, ErrorResponse> {
        let mut transaction = self.database.begin().await?;
        let file = transaction.repository::<File>().lock(id).await?;

        if self.storage.content(&file).await?.is_none() {
            return Err(ErrorResponse::not_found());
        }

        let record = transaction.repository::<File>().patch(id, patch).await?;

        transaction.commit().await?;

        Ok(record)
    }

    /// Deletes a file even if its content is missing. Protected files cannot be deleted.
    pub async fn delete(&mut self, id: FileId) -> Result<(), ErrorResponse> {
        let mut transaction = self.database.begin().await?;
        let owners = transaction.repository::<File>().content_owners(id).await?;
        let file = owners.iter().find(|file| file.id == id).ok_or(Error::NotFound)?;

        if file.protected {
            return Err(ErrorResponse::protected_file());
        }

        transaction.repository::<File>().delete(id).await?;

        if owners.len() == 1 {
            self.storage.delete(&file.storage_key).await?;
        }

        transaction.commit().await?;

        Ok(())
    }

    /// Checks that the content of a selected file is available.
    pub async fn check_selection(
        &self,
        transaction: &mut impl Connection,
        id: Option<FileId>,
    ) -> Result<(), ErrorResponse> {
        let Some(id) = id else {
            return Ok(());
        };

        let file = transaction.repository::<File>().fetch_by_id(id).await?;

        self.require_content(&file).await
    }

    /// Checks the content inherited by a new product version before its creation commits.
    pub async fn check_version_copy(
        &self,
        transaction: &mut impl Connection,
        version: &Record<ProductVersion>,
        new: &NewProductVersion,
    ) -> Result<(), ErrorResponse> {
        let mut ids = Vec::new();

        if new.copy_files {
            let attachments = transaction
                .repository::<ProductVersionFile>()
                .find(ProductVersionFileFilter::from_product_version(version.id))
                .await?;

            ids.extend(version.model_file_id);
            ids.extend(attachments.iter().map(|link| link.file_id));
        }

        if new.copy_variants {
            let variants = transaction
                .repository::<ProductVariant>()
                .find(ProductVariantFilter::from_product_version(version.id))
                .await?;

            ids.extend(variants.iter().filter_map(|variant| variant.photo_file_id));
        }

        if !ids.is_empty() {
            for file in transaction.repository::<File>().fetch_many(&ids).await? {
                self.require_content(&file).await?;
            }
        }

        Ok(())
    }

    /// An inherited or selected reference is valid only while its content is available.
    async fn require_content(&self, file: &File) -> Result<(), ErrorResponse> {
        if self.storage.content(file).await?.is_none() {
            return Err(ErrorResponse::unknown_reference());
        }

        Ok(())
    }

    /// Library metadata for each upload, by name, limited to available compatible files when `field` is given.
    pub async fn list(&mut self, field: Option<FileField>) -> Result<Vec<LibraryEntry>, ErrorResponse> {
        let listings = self.database.view::<FileListing>().fetch_all().await?;
        let mut entries: Vec<LibraryEntry> = Vec::with_capacity(listings.len());
        let mut hashes = HashMap::<Vec<u8>, usize>::new();

        for mut listing in listings {
            let content = self.storage.content(&listing.file).await?;
            let missing_content = content.is_none();
            let mut duplicate = false;

            if let Some(content) = content {
                let hash = match listing.file.data.content_hash.take() {
                    Some(hash) => hash,
                    None => {
                        let hash = Storage::digest(content).await?;

                        self.database
                            .repository::<File>()
                            .remember_digest(listing.file.id, &hash)
                            .await?;

                        hash
                    }
                };

                if let Some(previous) = hashes.insert(hash, entries.len()) {
                    entries[previous].duplicate = true;
                    duplicate = true;
                }
            }

            entries.push(LibraryEntry {
                listing,
                missing_content,
                duplicate,
            });
        }

        if let Some(field) = field {
            entries.retain(|entry| {
                !entry.listing.file.protected && !entry.missing_content && field.accepts(&entry.listing.file)
            });
        }

        Ok(entries)
    }

    /// The file `id`. Fails with not found when it does not exist.
    pub async fn get(&mut self, id: FileId) -> Result<FileDetail, ErrorResponse> {
        let file = self.database.repository::<File>().fetch_by_id(id).await?;
        let missing_content = self.storage.content(&file).await?.is_none();

        Ok(FileDetail { file, missing_content })
    }

    /// Where the library keeps its file contents.
    pub fn into_storage(self) -> Storage {
        self.storage
    }

    /// The file `id` with its content. Fails with not found when the file does not exist.
    pub async fn read(&mut self, id: FileId) -> Result<(Record<File>, FsFile), ErrorResponse> {
        let file = self.database.repository::<File>().fetch_by_id(id).await?;

        let content = self
            .storage
            .content(&file)
            .await?
            .ok_or_else(ErrorResponse::not_found)?;

        Ok((file, content))
    }
}

impl<S: Send + Sync> FromRequest<S> for FileUpload
where
    FileLibrary: FromRef<S>,
{
    type Rejection = ErrorResponse;

    async fn from_request(request: Request, state: &S) -> Result<Self, ErrorResponse> {
        let is_json = request
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split(';').next())
            .is_some_and(|media_type| media_type.trim().eq_ignore_ascii_case("application/json"));

        if is_json {
            JsonFile::from_request(request, state).await.map(Self::Json)
        } else {
            Multipart::from_request(request, state).await.map(Self::Multipart)
        }
    }
}

impl<S: Sync> FromRequestParts<S> for FileRepr {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let accepts_json = parts
            .headers
            .get(header::ACCEPT)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.trim().eq_ignore_ascii_case("application/json"));

        Ok(if accepts_json { Self::Json } else { Self::Binary })
    }
}

impl FileContent {
    /// The `Content-Disposition` header downloading the content under its name: as is for clients that read UTF-8,
    /// with every character outside printable ASCII, quote and backslash replaced by `_` for the others.
    fn content_disposition(&self) -> HeaderValue {
        let name = self.name.as_str();

        let fallback: String = name
            .chars()
            .map(|character| match character {
                ' '..='~' if character != '"' && character != '\\' => character,
                _ => '_',
            })
            .collect();

        let encoded = utf8_percent_encode(name, ATTR_CHAR_ESCAPES);

        HeaderValue::try_from(format!(
            "attachment; filename=\"{fallback}\"; filename*=UTF-8''{encoded}"
        ))
        .unwrap_or(HeaderValue::from_static("attachment"))
    }

    /// Reads a stored file for a JSON response, up to the API's configured size limit.
    async fn into_json(self, limit: DataSize) -> Result<JsonFile, ErrorResponse> {
        let max_bytes = limit
            .canonicalize()
            .ok()
            .and_then(|size| u64::try_from(size.value().trunc()).ok())
            .unwrap_or(u64::MAX);

        let mut content = Vec::new();

        self.content
            .take(max_bytes.saturating_add(1))
            .read_to_end(&mut content)
            .await
            .map_err(acebau_storage::Error::from)?;

        if DataSize::from_bytes(content.len()) > limit {
            return Err(ErrorResponse::file_too_large());
        }

        Ok(JsonFile::empty(self.name).with_bytes(&content))
    }
}

/// Described as binary content of any type.
impl PartialSchema for FileContent {
    fn schema() -> RefOr<Schema> {
        ObjectBuilder::new()
            .schema_type(Type::String)
            .content_media_type("application/octet-stream")
            .into()
    }
}

impl ToSchema for FileContent {}

impl IntoResponse for FileContent {
    fn into_response(self) -> Response {
        let headers = [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/octet-stream"),
            ),
            (header::CONTENT_DISPOSITION, self.content_disposition()),
        ];

        (headers, Body::from_stream(ReaderStream::new(self.content))).into_response()
    }
}

impl FileResponse {
    /// Prepares the file for download. For JSON, fails if the file exceeds the size limit or cannot be read.
    pub async fn from_file(
        name: FileName,
        content: FsFile,
        repr: FileRepr,
        max_file_size: DataSize,
    ) -> Result<Self, ErrorResponse> {
        let file = FileContent { name, content };

        match repr {
            FileRepr::Binary => Ok(Self::Binary(file)),
            FileRepr::Json => file.into_json(max_file_size).await.map(Self::Json),
        }
    }
}

impl IntoResponse for FileResponse {
    fn into_response(self) -> Response {
        let mut response = match self {
            Self::Binary(file) => file.into_response(),
            Self::Json(file) => Json(file).into_response(),
        };

        response
            .headers_mut()
            .insert(header::VARY, HeaderValue::from_static("Accept"));

        response
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use acebau_database::models::DocumentPurpose;
    use axum::http::{Request, StatusCode};
    use serde_json::json;
    use sqlx::PgPool;

    use super::*;
    use crate::testing::TestApp;

    async fn receive(library: &FileLibrary, name: &str, bytes: &[u8]) -> ReceivedFile {
        let file = JsonFile::empty(FileName::new(name).unwrap()).with_bytes(bytes);

        library.receive(FileUpload::Json(file)).await.unwrap()
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn protection_applies_without_a_financial_record(pool: PgPool) {
        let app = TestApp::new(pool.clone());
        let (_, file) = app.upload("POST", "/api/files", "guide.pdf", b"%PDF-1.7").await;
        let id = FileId(file["id"].as_i64().unwrap());
        let uri = format!("/api/files/{}", id.0);

        sqlx::query("UPDATE files SET protected = true WHERE id = $1")
            .bind(id)
            .execute(&pool)
            .await
            .unwrap();

        assert_eq!(app.get("/api/files").await.1[0]["protected"], true);
        assert_eq!(app.get("/api/files?field=attachment").await.1, json!([]));
        assert_eq!(
            app.json("PATCH", &uri, &json!({"name":"copy.pdf"})).await.1["protected"],
            true
        );

        let (status, error) = app
            .json(
                "POST",
                "/api/printed-pieces",
                &json!({"reference":"Stand", "file_id":id}),
            )
            .await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(error["code"], "unknown_reference");
        assert_eq!(app.delete(&uri).await.0, StatusCode::CONFLICT);
        assert_eq!(app.get(&uri).await.1["missing_content"], false);

        let mut database = Database::from(pool);

        assert!(database.repository::<File>().for_reference(id).await.is_err());
        assert!(database.repository::<File>().delete(id).await.is_err());
        assert_eq!(app.get(&uri).await.1["protected"], true);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn ordinary_files_remain_selectable_and_deletable(pool: PgPool) {
        let app = TestApp::new(pool);
        let (status, file) = app.upload("POST", "/api/files", "guide.pdf", b"%PDF-1.7").await;

        assert_eq!(status, StatusCode::CREATED);

        let uri = format!("/api/files/{}", file["id"]);
        let (_, detail) = app.get(&uri).await;
        let (_, entries) = app.get("/api/files?field=attachment").await;

        for entry in [&detail, &entries[0]] {
            assert_eq!(entry["id"], file["id"]);
            assert_eq!(entry["protected"], false);
        }

        assert_eq!(app.delete(&uri).await.0, StatusCode::NO_CONTENT);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn financial_documents_keep_each_proof_and_its_history(pool: PgPool) {
        let app = TestApp::new(pool.clone());
        let mut database = Database::from(pool);
        let library = FileLibrary {
            database: database.clone(),
            storage: Storage::open(app.storage_dir()).unwrap(),
            max_file_size: DataSize::from_bytes(1024),
        };

        app.set_business_dates(json!({"business_start":"2025-01-01","vat_liability":{"from":"2025-01-01"}}))
            .await;

        let returns = app
            .json("POST", "/api/declarations", &json!({"period":"2025-04-01"}))
            .await
            .1;

        let filing = FinancialDocument {
            purpose: DocumentPurpose::FilingReceipt,
            record_id: returns["declarations"][0]["id"].as_i64().unwrap(),
        };
        let payment = FinancialDocument {
            purpose: DocumentPurpose::PaymentProof,
            ..filing
        };
        let other_return = FinancialDocument {
            record_id: returns["declarations"][1]["id"].as_i64().unwrap(),
            ..filing
        };

        let mut proofs = Vec::new();

        for (document, name, bytes) in [
            (filing, "receipt.pdf", b"%PDF-1.7 original".as_slice()),
            (payment, "payment.JPG", b"\xff\xd8\xff payment"),
            (filing, "revision.png", b"\x89PNG\r\n\x1a\n revision"),
        ] {
            let upload = receive(&library, name, bytes).await;

            let file = library
                .create(&mut database, upload, None, Some(document))
                .await
                .unwrap();

            proofs.push((file.id, bytes));
        }

        let invalid = receive(&library, "invalid.pdf", b"wrong format").await;

        let error = library
            .create(&mut database, invalid, None, Some(filing))
            .await
            .unwrap_err();

        assert_eq!(error.into_response().status(), StatusCode::UNPROCESSABLE_ENTITY);

        let upload = receive(&library, "retry.pdf", b"%PDF-1.7 retry").await;
        let offline = app.storage_dir().with_extension("offline");

        fs::rename(app.storage_dir(), &offline).unwrap();

        let failure = library
            .create(&mut database, upload, None, Some(filing))
            .await
            .unwrap_err();

        fs::rename(&offline, app.storage_dir()).unwrap();

        assert_eq!(failure.into_response().status(), StatusCode::SERVICE_UNAVAILABLE);

        for (document, expected) in [
            (filing, vec![proofs[2].0, proofs[0].0]),
            (payment, vec![proofs[1].0]),
            (other_return, vec![]),
        ] {
            let history = database.repository::<File>().document_history(document).await.unwrap();

            assert_eq!(history.iter().map(|file| file.id).collect::<Vec<_>>(), expected);
        }

        let (_, entries) = app.get("/api/files").await;
        let entries = entries.as_array().unwrap();

        assert_eq!(entries.len(), 3);
        assert!(
            entries
                .iter()
                .all(|entry| entry["protected"] == true && entry["uses"] == 1)
        );
        assert_eq!(app.get("/api/files?field=attachment").await.1, json!([]));
        assert_eq!(app.get("/api/files?field=photo").await.1, json!([]));

        let current = proofs[2].0;

        for (id, bytes) in proofs {
            let uri = format!("/api/files/{}", id.0);
            let (_, detail) = app.get(&uri).await;

            assert_eq!(detail["protected"], true);
            assert_eq!(
                app.json("PATCH", &uri, &json!({"protected":false})).await.0,
                StatusCode::UNPROCESSABLE_ENTITY
            );
            assert_eq!(
                app.delete(&uri).await,
                (StatusCode::CONFLICT, json!({"code":"protected_file"}))
            );

            let request = Request::get(format!("{uri}/content")).body(Body::empty()).unwrap();

            assert_eq!(app.send(request).await.2, bytes);
            assert!(database.repository::<File>().for_reference(id).await.is_err());
            assert!(database.repository::<File>().delete(id).await.is_err());
        }

        let file = database.repository::<File>().fetch_by_id(current).await.unwrap();
        let uri = format!("/api/files/{}", current.0);

        fs::remove_file(app.storage_dir().join(&file.storage_key)).unwrap();
        assert_eq!(app.get(&uri).await.1["missing_content"], true);
        assert_eq!(app.delete(&uri).await.0, StatusCode::CONFLICT);
        assert_eq!(app.get(&uri).await.1["protected"], true);
    }
}
