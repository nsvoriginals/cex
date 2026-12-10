use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ExchangeError {
    #[error("unknown symbol: {0}")]
    UnknownSymbol(String),

    #[error("order not found: {0}")]
    OrderNotFound(u128),

    #[error("order rejected: {0}")]
    OrderRejected(String),

    #[error("invalid order: {0}")]
    InvalidOrder(String),

    #[error("{0}")]
    Validation(String),

    #[error("{0}")]
    Unauthorized(String),

    #[error("{0}")]
    Forbidden(String),

    #[error("{0}")]
    Conflict(String),

    #[error("internal error: {0}")]
    Internal(String),
}

impl ExchangeError {
    pub fn status(&self) -> StatusCode {
        match self {
            ExchangeError::UnknownSymbol(_) | ExchangeError::OrderNotFound(_) => {
                StatusCode::NOT_FOUND
            }
            ExchangeError::OrderRejected(_)
            | ExchangeError::InvalidOrder(_)
            | ExchangeError::Validation(_) => StatusCode::BAD_REQUEST,
            ExchangeError::Unauthorized(_) => StatusCode::UNAUTHORIZED,
            ExchangeError::Forbidden(_) => StatusCode::FORBIDDEN,
            ExchangeError::Conflict(_) => StatusCode::CONFLICT,
            ExchangeError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

impl IntoResponse for ExchangeError {
    fn into_response(self) -> Response {
        let body = Json(json!({
            "error": self.to_string(),
        }));
        (self.status(), body).into_response()
    }
}

pub type ExchangeResult<T> = Result<T, ExchangeError>;
