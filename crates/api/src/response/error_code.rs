use serde::Serialize;
use utoipa::ToSchema;

/// What went wrong, as a stable name the web app maps to a translated message. Names are frozen: renaming one
/// breaks every client that knows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// The requested route or record does not exist.
    NotFound,
    /// The route exists but does not accept the request's method.
    MethodNotAllowed,
    /// The API cannot serve requests for now; trying again later may work.
    Unavailable,
    /// The request's body is malformed or one of its values breaks a rule.
    InvalidInput,
    /// Another record of the same kind already has this name.
    NameTaken,
}
