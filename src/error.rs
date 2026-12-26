use std::collections::BTreeMap;
use std::fmt::Display;

use axum::Json;
use axum::extract::{FromRequest, FromRequestParts, Query, Request};
use axum::http::request::Parts;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use jiff::{SignedDuration, Timestamp};
use serde::Serialize;
use serde::de::DeserializeOwned;

pub type ApiResult<T> = Result<T, ApiError>;

/// Rendered as an RFC 9457 problem document. `errors` is keyed by field name, so a
/// form can show each message next to the input it belongs to.
#[derive(Debug, Serialize)]
pub struct ApiError {
    #[serde(serialize_with = "status_code")]
    pub status: StatusCode,
    title: &'static str,
    pub detail: String,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    errors: BTreeMap<String, String>,
}

fn status_code<S: serde::Serializer>(status: &StatusCode, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_u16(status.as_u16())
}

impl ApiError {
    fn new(status: StatusCode, title: &'static str, detail: impl Into<String>) -> Self {
        Self { status, title, detail: detail.into(), errors: BTreeMap::new() }
    }

    pub fn not_found(detail: &str) -> Self {
        Self::new(StatusCode::NOT_FOUND, "Not found", detail)
    }

    pub fn conflict(detail: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, "Conflict", detail)
    }

    pub fn bad_request(detail: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "Bad request", detail)
    }

    pub fn unauthorized(detail: &str) -> Self {
        Self::new(StatusCode::UNAUTHORIZED, "Unauthorized", detail)
    }

    pub fn too_many_requests(detail: impl Into<String>) -> Self {
        Self::new(StatusCode::TOO_MANY_REQUESTS, "Too many requests", detail)
    }

    pub fn field(field: &str, message: &str) -> Self {
        let mut error = Self::new(StatusCode::BAD_REQUEST, "Validation failed", message);
        error.errors.insert(field.into(), message.into());
        error
    }

    /// The cause goes to the server's log only; the client learns nothing about it.
    pub fn internal(cause: impl Display) -> Self {
        eprintln!("internal error: {cause}");
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Internal error",
            "Something went wrong on the server.",
        )
    }
}

impl Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.detail)
    }
}

impl std::error::Error for ApiError {}

impl From<rusqlite::Error> for ApiError {
    fn from(error: rusqlite::Error) -> Self {
        Self::internal(error)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let content_type = [(header::CONTENT_TYPE, "application/problem+json")];
        (self.status, content_type, Json(self)).into_response()
    }
}

/// `axum::Json`, with failures reported as problem documents.
pub struct Body<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for Body<T> {
    type Rejection = ApiError;

    async fn from_request(request: Request, state: &S) -> ApiResult<Self> {
        match Json::from_request(request, state).await {
            Ok(Json(value)) => Ok(Self(value)),
            Err(rejection) => {
                let status = match rejection.status() {
                    StatusCode::UNPROCESSABLE_ENTITY => StatusCode::BAD_REQUEST,
                    other => other,
                };
                Err(ApiError::new(
                    status,
                    "Malformed request",
                    "The request body could not be read. Check that all required fields are present.",
                ))
            }
        }
    }
}

/// `axum::extract::Query`, with failures reported as problem documents.
pub struct Params<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequestParts<S> for Params<T> {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> ApiResult<Self> {
        match Query::from_request_parts(parts, state).await {
            Ok(Query(value)) => Ok(Self(value)),
            Err(_) => Err(ApiError::bad_request("A query parameter is not valid.")),
        }
    }
}

/// Collects validation failures, keeping the first message for each field.
#[derive(Default)]
pub struct Checks(BTreeMap<String, String>);

impl Checks {
    pub fn require(&mut self, valid: bool, field: impl Into<String>, message: &str) {
        if !valid {
            self.0.entry(field.into()).or_insert_with(|| message.into());
        }
    }

    pub fn notes(&mut self, notes: Option<&str>) {
        let short = notes.is_none_or(|n| n.chars().count() <= 1000);
        self.require(short, "notes", "Notes must be 1000 characters or fewer");
    }

    /// A diary records what already happened. The native date-time picker makes it easy
    /// to land twelve hours out by leaving AM/PM alone, and nothing downstream could
    /// tell that from a real late-night entry. Five minutes covers a fast device clock.
    pub fn not_in_future(&mut self, time: Timestamp, field: &str) {
        let limit = Timestamp::now() + SignedDuration::from_mins(5);
        self.require(
            time <= limit,
            field,
            "That time is in the future. Check the date and whether you meant AM or PM.",
        );
    }

    pub fn finish(self) -> ApiResult<()> {
        if self.0.is_empty() {
            return Ok(());
        }
        let mut error = ApiError::new(
            StatusCode::BAD_REQUEST,
            "Validation failed",
            "One or more fields are invalid.",
        );
        error.errors = self.0;
        Err(error)
    }
}

/// Trims free text, treating blank as absent.
pub fn clean(text: Option<String>) -> Option<String> {
    text.map(|t| t.trim().to_owned()).filter(|t| !t.is_empty())
}
