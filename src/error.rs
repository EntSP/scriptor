//! Service-wide error type.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ScriptorError {
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),

    #[error("config error: {0}")]
    Config(#[from] config::ConfigError),

    #[error("nats error: {0}")]
    Nats(String),

    #[error("nats connect: {0}")]
    NatsConnect(#[from] async_nats::ConnectError),

    #[error("http client: {0}")]
    Http(#[from] reqwest::Error),

    #[error("io: {0}")]
    Io(#[from] std::io::Error),

    #[error("render failed: {0}")]
    Render(String),

    #[error("stamp failed: {0}")]
    Stamp(String),

    #[error("invalid input: {0}")]
    BadRequest(String),

    #[error("not found: {0}")]
    NotFound(String),

    #[error("unauthorised: {0}")]
    Unauthorised(String),

    #[error("forbidden: {0}")]
    Forbidden(String),

    #[error("internal: {0}")]
    Internal(String),
}

pub type ScriptorResult<T> = Result<T, ScriptorError>;

impl axum::response::IntoResponse for ScriptorError {
    fn into_response(self) -> axum::response::Response {
        use axum::http::StatusCode;
        let status = match &self {
            ScriptorError::BadRequest(_) => StatusCode::BAD_REQUEST,
            ScriptorError::NotFound(_) => StatusCode::NOT_FOUND,
            ScriptorError::Unauthorised(_) => StatusCode::UNAUTHORIZED,
            ScriptorError::Forbidden(_) => StatusCode::FORBIDDEN,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        (status, self.to_string()).into_response()
    }
}
