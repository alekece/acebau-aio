//! Responses shared by every route.
//!
//! A failed request answers with [`ErrorResponse`], whose body is `{"code": code}`: a stable [`ErrorCode`] a client
//! translates. Debug builds add `"context"`, details that help a developer and never echo input or internal
//! details.

use acebau_database::{
    Error as DatabaseError,
    models::{RecipeLineError, ReferentialEntryError},
};
use acebau_storage::Error as StorageError;
use axum::{
    extract::{
        multipart::{MultipartError, MultipartRejection},
        rejection::{JsonRejection, PathRejection, QueryRejection},
    },
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use strum::{EnumMessage, VariantArray};
use utoipa::{
    PartialSchema, ToSchema,
    openapi::{ObjectBuilder, OneOfBuilder, RefOr, Schema, Type},
};

use crate::json::Json;

/// What went wrong, as a stable name a client maps to a translated message. Names are frozen: renaming one breaks
/// every client that knows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, EnumMessage, VariantArray)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// The requested route or record does not exist.
    NotFound,
    /// The route exists but does not accept the request's method.
    MethodNotAllowed,
    /// The API cannot serve requests for now; trying again later may work.
    Unavailable,
    /// The request's body or query is malformed or one of its values breaks a rule.
    InvalidInput,
    /// The request refers to a record that does not exist.
    UnknownReference,
    /// Another record of the same kind already has this name; for a model, this brand and name.
    NameTaken,
    /// Another entry of the same referential already has this code.
    CodeTaken,
    /// The record's unit cannot change while quantities elsewhere are counted in it.
    UnitInUse,
    /// Items use the referential entry, which a replacement must take the place of before it is deleted.
    EntryInUse,
    /// The piece version already has a print profile for this machine model and nozzle diameter.
    ProfileTaken,
    /// Another variant of the product version already takes these option values.
    VariantTaken,
    /// Another variant of the product version already has this SKU.
    SkuTaken,
    /// The change is of the other kind of element than the recipe line's: a printed piece's on a material's line, or
    /// the reverse.
    RecipeLineKindMismatch,
    /// The file sent is larger than the API accepts.
    FileTooLarge,
    /// The browser says a page of another origin sent this request, and the API refuses such requests when they
    /// change data.
    CrossOriginRequest,
}

impl PartialSchema for ErrorCode {
    fn schema() -> RefOr<Schema> {
        let schema = Self::VARIANTS.iter().fold(OneOfBuilder::new(), |schema, code| {
            schema.item(
                ObjectBuilder::new()
                    .schema_type(Type::String)
                    .enum_values(serde_json::to_value(code).ok().map(|name| [name]))
                    .description(code.get_documentation()),
            )
        });
        schema
            .description(Some(
                "What went wrong, as a stable name a client maps to a translated message. Names are frozen: \
                 renaming one breaks every client that knows it.",
            ))
            .into()
    }
}

impl ToSchema for ErrorCode {}

/// A failed request, as the client receives it.
#[derive(Debug, Serialize, ToSchema)]
pub struct ErrorResponse {
    #[serde(skip)]
    status: StatusCode,
    code: ErrorCode,
    /// Details for developers, sent by debug builds only.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    context: Vec<String>,
}

impl ErrorResponse {
    pub fn new(status: StatusCode, code: ErrorCode) -> Self {
        Self {
            status,
            code,
            context: Vec::new(),
        }
    }

    /// Adds a detail, sent by debug builds only; call it again to add more.
    #[must_use]
    pub fn with_context(mut self, message: impl Into<String>) -> Self {
        if cfg!(debug_assertions) {
            self.context.push(message.into());
        }

        self
    }

    pub fn not_found() -> Self {
        Self::new(StatusCode::NOT_FOUND, ErrorCode::NotFound)
    }

    pub fn method_not_allowed() -> Self {
        Self::new(StatusCode::METHOD_NOT_ALLOWED, ErrorCode::MethodNotAllowed)
    }

    pub fn unavailable() -> Self {
        Self::new(StatusCode::SERVICE_UNAVAILABLE, ErrorCode::Unavailable)
    }

    pub fn invalid_input() -> Self {
        Self::new(StatusCode::UNPROCESSABLE_ENTITY, ErrorCode::InvalidInput)
    }

    pub fn unknown_reference() -> Self {
        Self::new(StatusCode::UNPROCESSABLE_ENTITY, ErrorCode::UnknownReference)
    }

    pub fn name_taken() -> Self {
        Self::new(StatusCode::CONFLICT, ErrorCode::NameTaken)
    }

    pub fn code_taken() -> Self {
        Self::new(StatusCode::CONFLICT, ErrorCode::CodeTaken)
    }

    pub fn profile_taken() -> Self {
        Self::new(StatusCode::CONFLICT, ErrorCode::ProfileTaken)
    }

    pub fn variant_taken() -> Self {
        Self::new(StatusCode::CONFLICT, ErrorCode::VariantTaken)
    }

    pub fn sku_taken() -> Self {
        Self::new(StatusCode::CONFLICT, ErrorCode::SkuTaken)
    }

    pub fn unit_in_use() -> Self {
        Self::new(StatusCode::CONFLICT, ErrorCode::UnitInUse)
    }

    pub fn entry_in_use() -> Self {
        Self::new(StatusCode::CONFLICT, ErrorCode::EntryInUse)
    }

    pub fn recipe_line_kind_mismatch() -> Self {
        Self::new(StatusCode::UNPROCESSABLE_ENTITY, ErrorCode::RecipeLineKindMismatch)
    }

    pub fn file_too_large() -> Self {
        Self::new(StatusCode::PAYLOAD_TOO_LARGE, ErrorCode::FileTooLarge)
    }

    pub fn cross_origin_request() -> Self {
        Self::new(StatusCode::FORBIDDEN, ErrorCode::CrossOriginRequest)
    }
}

impl IntoResponse for ErrorResponse {
    fn into_response(self) -> Response {
        (self.status, Json(self)).into_response()
    }
}

impl From<DatabaseError> for ErrorResponse {
    fn from(error: DatabaseError) -> Self {
        match error {
            DatabaseError::NotFound => return Self::not_found(),
            // PostgreSQL names a unique constraint on a `code` column after it.
            DatabaseError::UniqueViolation { constraint } if constraint.ends_with("_code_key") => {
                return Self::code_taken();
            }
            DatabaseError::UniqueViolation { constraint }
                if constraint == "print_profiles_machine_model_nozzle_key" =>
            {
                return Self::profile_taken();
            }
            DatabaseError::UniqueViolation { constraint } if constraint == "product_variants_values_key" => {
                return Self::variant_taken();
            }
            DatabaseError::UniqueViolation { constraint } if constraint == "product_variants_sku_key" => {
                return Self::sku_taken();
            }
            DatabaseError::UniqueViolation { .. } => return Self::name_taken(),
            DatabaseError::ForeignKeyViolation { constraint }
                if constraint == "offers_material_unit_fkey" || constraint == "recipe_lines_material_unit_fkey" =>
            {
                return Self::unit_in_use();
            }
            DatabaseError::ForeignKeyViolation { .. } => return Self::unknown_reference(),
            DatabaseError::InvalidValue(source) if source.is::<RecipeLineError>() => {
                return Self::recipe_line_kind_mismatch();
            }
            DatabaseError::InvalidValue(source) => match source.downcast_ref::<ReferentialEntryError>() {
                Some(ReferentialEntryError::InUse) => return Self::entry_in_use(),
                Some(ReferentialEntryError::UnknownReplacement) => return Self::unknown_reference(),
                _ => return Self::invalid_input(),
            },
            _ => {}
        }

        tracing::error!(%error, "database operation failed");

        Self::unavailable().with_context("the database operation failed")
    }
}

/// Stored content that cannot be reached.
impl From<StorageError> for ErrorResponse {
    fn from(error: StorageError) -> Self {
        tracing::error!(%error, "storage operation failed");

        Self::unavailable().with_context("the storage operation failed")
    }
}

/// A body that is malformed or breaks a rule of its domain type. The context never quotes the body.
impl From<JsonRejection> for ErrorResponse {
    fn from(_rejection: JsonRejection) -> Self {
        Self::invalid_input().with_context("the request body could not be read")
    }
}

/// A query parameter that does not parse. The context never quotes it.
impl From<QueryRejection> for ErrorResponse {
    fn from(_rejection: QueryRejection) -> Self {
        Self::invalid_input().with_context("the query parameters could not be read")
    }
}

/// A body that is not a multipart form.
impl From<MultipartRejection> for ErrorResponse {
    fn from(_rejection: MultipartRejection) -> Self {
        Self::invalid_input().with_context("the request body is not a multipart form")
    }
}

/// A multipart form that is malformed or larger than the API accepts.
impl From<MultipartError> for ErrorResponse {
    fn from(error: MultipartError) -> Self {
        if error.status() == StatusCode::PAYLOAD_TOO_LARGE {
            return Self::file_too_large();
        }

        Self::invalid_input().with_context("the multipart form could not be read")
    }
}

/// A path parameter that does not parse names no existing record.
impl From<PathRejection> for ErrorResponse {
    fn from(_rejection: PathRejection) -> Self {
        Self::not_found().with_context("the path parameter could not be read")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_error_code_is_described_under_the_name_clients_receive() {
        let schema = serde_json::to_value(ErrorCode::schema()).unwrap();

        for code in ErrorCode::VARIANTS {
            let name = serde_json::to_value(code).unwrap();

            let described = schema["oneOf"]
                .as_array()
                .unwrap()
                .iter()
                .find(|item| item["enum"][0] == name)
                .unwrap_or_else(|| panic!("{name} is not in the schema"));

            assert!(described["description"].as_str().is_some_and(|text| !text.is_empty()));
        }
    }
}
