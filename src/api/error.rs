use thiserror::Error;

#[derive(Error, Debug)]
pub enum ApiError {
    #[error("HTTP request failed: {0}")]
    RequestFailed(#[from] reqwest::Error),

    #[error("Authentication failed: {0}")]
    AuthenticationFailed(String),

    #[error("API error: {status} - {message}")]
    ApiResponse { status: u16, message: String },

    #[error("Resource not found: {0}")]
    NotFound(String),

    #[error("Permission denied: {0}")]
    PermissionDenied(String),

    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),

    #[error("Task failed: {0}")]
    TaskFailed(String),

    #[error("Task timeout: {0}")]
    TaskTimeout(String),

    #[error("VM ID {0} already exists")]
    VmIdExists(u32),

    #[error("VM ID {0} not found")]
    VmNotFound(u32),

    #[error("Node {0} not found")]
    NodeNotFound(String),

    #[error("Storage {0} not found")]
    StorageNotFound(String),

    #[error("JSON parsing error: {0}")]
    JsonError(#[from] serde_json::Error),

    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),

    #[error("Invalid response format: {0}")]
    InvalidResponse(String),

    #[error("{0}")]
    Other(String),
}

impl ApiError {
    pub fn is_auth_error(&self) -> bool {
        matches!(self, ApiError::AuthenticationFailed(_) | ApiError::PermissionDenied(_))
    }

    pub fn is_not_found(&self) -> bool {
        matches!(self, ApiError::NotFound(_) | ApiError::VmNotFound(_))
    }
}
