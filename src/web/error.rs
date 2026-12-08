//! The one error type of the handlers, and how each failure is answered.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

use crate::web::http;

#[derive(Debug)]
pub(crate) enum Error {
    /// A status with no body, for a request that can't apply.
    Status(StatusCode),
    /// Something went wrong here; the visitor gets a bare 500.
    Internal(Box<dyn std::error::Error + Send + Sync>),
}

pub(crate) type Result<T = http::Page> = std::result::Result<T, Error>;

impl Error {
    pub(crate) fn internal(error: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Self {
        Error::Internal(error.into())
    }
}

impl From<crate::db::Error> for Error {
    fn from(error: crate::db::Error) -> Self {
        Error::internal(error)
    }
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        match self {
            Error::Status(status) => status.into_response(),
            Error::Internal(error) => {
                tracing::error!(%error, "request failed");
                http::error(StatusCode::INTERNAL_SERVER_ERROR)
            }
        }
    }
}
