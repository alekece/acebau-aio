//! Files, such as the 3MF models of printed pieces: their metadata in the database and their content in the
//! storage.

use std::{collections::HashMap, convert::Infallible};

use acebau_database::{
    Connection, Database, Error, Record,
    models::{
        File, FileField, FileId, FilePatch, FileType, NewProductVersion, ProductVariant, ProductVariantFilter,
        ProductVersion, ProductVersionFile, ProductVersionFileFilter,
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
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use time::OffsetDateTime;
use tokio::io::AsyncReadExt;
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
    content: tokio::fs::File,
}

/// A named file to download in the requested representation.
pub enum FileResponse {
    Binary(FileContent),
    Json(JsonFile),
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

        if DataSize::from_bytes(bytes.len()) > self.max_file_size {
            return Err(ErrorResponse::file_too_large());
        }

        let mut content = self.storage.upload()?;
        content.write(&bytes).await?;

        Ok(ReceivedFile { name, content })
    }

    /// The largest file accepted by the API.
    pub fn max_file_size(&self) -> DataSize {
        self.max_file_size
    }

    /// Saves `file` as a new file.
    pub async fn create(
        &mut self,
        file: ReceivedFile,
        file_type: Option<FileType>,
    ) -> Result<Record<File>, ErrorResponse> {
        let key = StorageKey::generate();
        let extension = file.name.extension();

        let new = File {
            file_type: file_type.unwrap_or_else(|| FileType::from_extension(extension.as_deref())),
            extension,
            content_hash: Some(file.content.digest()),
            name: file.name,
            size: DataSize::from_bytes(Decimal::from(file.content.size())),
            added_at: OffsetDateTime::now_utc(),
            storage_key: key.to_string(),
        };

        let mut transaction = self.database.begin().await?;
        let record = transaction.repository::<File>().insert(&new).await?;

        self.storage.keep(file.content, &key).await?;
        transaction.commit().await?;

        Ok(record)
    }

    /// Edits an available file's library metadata without changing its content.
    pub async fn patch(&mut self, id: FileId, patch: FilePatch) -> Result<Record<File>, ErrorResponse> {
        let mut transaction = self.database.begin().await?;
        let file = transaction.repository::<File>().lock(id).await?;

        if Self::content(&self.storage, &file).await?.is_none() {
            return Err(ErrorResponse::not_found());
        }

        let record = transaction.repository::<File>().patch(id, patch).await?;

        transaction.commit().await?;

        Ok(record)
    }

    /// Removes the content before its last library entry. A missing content does not prevent deletion.
    pub async fn delete(&mut self, id: FileId) -> Result<(), ErrorResponse> {
        let mut transaction = self.database.begin().await?;
        let owners = transaction.repository::<File>().content_owners(id).await?;
        let file = owners.iter().find(|file| file.id == id).ok_or(Error::NotFound)?;

        if owners.len() == 1 {
            self.storage.delete(&file.storage_key.parse()?).await?;
        }

        transaction.repository::<File>().delete(id).await?;
        transaction.commit().await?;

        Ok(())
    }

    async fn content(storage: &Storage, file: &File) -> Result<Option<tokio::fs::File>, ErrorResponse> {
        match storage.read(&file.storage_key.parse()?).await {
            Ok(content) => Ok(Some(content)),
            Err(StorageError::NotFound(_)) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    /// Checks that a newly selected file has content compatible with its field.
    pub async fn check_selection(
        &self,
        transaction: &mut impl Connection,
        id: Option<FileId>,
        field: FileField,
    ) -> Result<(), ErrorResponse> {
        let Some(id) = id else {
            return Ok(());
        };

        let file = transaction.repository::<File>().for_reference(id).await?;

        self.require_content(&file).await?;

        if !field.accepts(&file) {
            return Err(ErrorResponse::invalid_input());
        }

        Ok(())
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
        if Self::content(&self.storage, file).await?.is_none() {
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
            let content = Self::content(&self.storage, &listing.file).await?;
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
            entries.retain(|entry| !entry.missing_content && field.accepts(&entry.listing.file));
        }

        Ok(entries)
    }

    /// The file `id`. Fails with not found when it does not exist.
    pub async fn get(&mut self, id: FileId) -> Result<FileDetail, ErrorResponse> {
        let file = self.database.repository::<File>().fetch_by_id(id).await?;
        let missing_content = Self::content(&self.storage, &file).await?.is_none();

        Ok(FileDetail { file, missing_content })
    }

    /// The file `id` with its content. Fails with not found when the file does not exist.
    pub async fn read(&mut self, id: FileId) -> Result<(Record<File>, tokio::fs::File), ErrorResponse> {
        let file = self.database.repository::<File>().fetch_by_id(id).await?;

        let content = Self::content(&self.storage, &file)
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
        content: tokio::fs::File,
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
