use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, Serialize)]
pub struct ErrorBody {
    pub error: ErrorDetail,
}

#[derive(Debug, Clone, Serialize)]
pub struct ErrorDetail {
    pub code: &'static str,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("unauthorized: {0}")]
    Unauthorized(String),

    #[error("forbidden: {0}")]
    Forbidden(String),

    #[error("csrf check failed: {0}")]
    CsrfFailed(String),

    #[error("not found: {0}")]
    NotFound(String),

    #[error("conflict: {0}")]
    Conflict(String),

    #[error("validation error: {0}")]
    Validation(String),

    #[error("validation error: {message}")]
    ValidationDetails { message: String, details: Value },

    #[error("payload too large: {0}")]
    PayloadTooLarge(String),

    #[error("rate limited")]
    RateLimited(u64),

    #[error("range not satisfiable")]
    RangeNotSatisfiable(u64),

    #[error("bad request: {0}")]
    BadRequest(String),

    #[error("service unavailable: {0}")]
    ServiceUnavailable(String),

    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),

    #[error("internal error: {0}")]
    Internal(#[from] anyhow::Error),
}

impl AppError {
    pub fn status_and_code(&self) -> (StatusCode, &'static str, String, Option<Value>) {
        match self {
            AppError::Unauthorized(m) => {
                (StatusCode::UNAUTHORIZED, "UNAUTHORIZED", m.clone(), None)
            }
            AppError::Forbidden(m) => (StatusCode::FORBIDDEN, "FORBIDDEN", m.clone(), None),
            AppError::CsrfFailed(m) => {
                (StatusCode::FORBIDDEN, "CSRF_CHECK_FAILED", m.clone(), None)
            }
            AppError::NotFound(m) => (StatusCode::NOT_FOUND, "NOT_FOUND", m.clone(), None),
            AppError::Conflict(m) => (StatusCode::CONFLICT, "CONFLICT", m.clone(), None),
            AppError::Validation(m) => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "VALIDATION_ERROR",
                m.clone(),
                None,
            ),
            AppError::ValidationDetails { message, details } => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "VALIDATION_ERROR",
                message.clone(),
                Some(details.clone()),
            ),
            AppError::PayloadTooLarge(m) => (
                StatusCode::PAYLOAD_TOO_LARGE,
                "PAYLOAD_TOO_LARGE",
                m.clone(),
                None,
            ),
            AppError::RateLimited(_) => (
                StatusCode::TOO_MANY_REQUESTS,
                "RATE_LIMITED",
                "Too many requests. Please retry shortly.".to_string(),
                None,
            ),
            AppError::RangeNotSatisfiable(_) => (
                StatusCode::RANGE_NOT_SATISFIABLE,
                "RANGE_NOT_SATISFIABLE",
                "Requested byte range is not satisfiable.".to_string(),
                None,
            ),
            AppError::BadRequest(m) => (StatusCode::BAD_REQUEST, "BAD_REQUEST", m.clone(), None),
            AppError::ServiceUnavailable(m) => (
                StatusCode::SERVICE_UNAVAILABLE,
                "SERVICE_UNAVAILABLE",
                m.clone(),
                None,
            ),
            AppError::Database(e) => {
                tracing::error!(error = %e, "database error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "INTERNAL_ERROR",
                    "An unexpected internal error occurred.".to_string(),
                    None,
                )
            }
            AppError::Internal(e) => {
                tracing::error!(error = %e, "internal error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "INTERNAL_ERROR",
                    "An unexpected internal error occurred.".to_string(),
                    None,
                )
            }
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let retry_after = match &self {
            AppError::RateLimited(secs) => Some(*secs),
            _ => None,
        };
        let total_size = match &self {
            AppError::RangeNotSatisfiable(sz) => Some(*sz),
            _ => None,
        };
        let (status, code, message, details) = self.status_and_code();
        let body = ErrorBody {
            error: ErrorDetail {
                code,
                message,
                details,
                request_id: None,
            },
        };
        let mut res = (status, Json(body)).into_response();
        if let Some(secs) = retry_after {
            if let Ok(val) = secs.to_string().parse() {
                res.headers_mut()
                    .insert(axum::http::header::RETRY_AFTER, val);
            }
        }
        if let Some(sz) = total_size {
            if let Ok(val) = format!("bytes */{sz}").parse() {
                res.headers_mut()
                    .insert(axum::http::header::CONTENT_RANGE, val);
            }
        }
        res
    }
}

pub type AppResult<T> = Result<T, AppError>;
