use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::json;

#[derive(Debug)]
pub struct AppError(pub StatusCode, pub String, Option<ErrorCategory>);

#[derive(Clone, Copy, Debug)]
pub(crate) enum ErrorCategory {
    Database,
    Session,
    Internal,
}

impl ErrorCategory {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Database => "database",
            Self::Session => "session",
            Self::Internal => "internal",
        }
    }
}

impl AppError {
    pub fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self(status, message.into(), None)
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(StatusCode::UNPROCESSABLE_ENTITY, message)
    }

    pub fn unauthorized() -> Self {
        Self::new(StatusCode::UNAUTHORIZED, "Please log in to continue.")
    }

    pub fn not_found() -> Self {
        Self::new(StatusCode::NOT_FOUND, "That record was not found.")
    }

    pub fn internal(_error: impl std::fmt::Display) -> Self {
        Self::server_error(ErrorCategory::Internal)
    }

    fn server_error(category: ErrorCategory) -> Self {
        Self(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Something went wrong. Please try again.".into(),
            Some(category),
        )
    }
}

impl From<sqlx::Error> for AppError {
    fn from(_error: sqlx::Error) -> Self {
        Self::server_error(ErrorCategory::Database)
    }
}

impl From<tower_sessions::session::Error> for AppError {
    fn from(_error: tower_sessions::session::Error) -> Self {
        Self::server_error(ErrorCategory::Session)
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let Self(status, message, category) = self;
        let mut response = (status, Json(json!({ "error": message }))).into_response();
        if let Some(category) = category {
            response.extensions_mut().insert(category);
        }
        response
    }
}

pub type Result<T> = std::result::Result<T, AppError>;
