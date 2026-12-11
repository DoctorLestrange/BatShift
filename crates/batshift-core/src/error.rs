use thiserror::Error;

#[derive(Debug, Error)]
pub enum BatShiftError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Payload format error: {0}")]
    PayloadFormat(String),

    #[error("Compression error: {0}")]
    Compression(String),

    #[error("Encryption/decryption failed (wrong password or corrupted payload)")]
    Crypto,

    #[error("Password required to unlock this executable")]
    PasswordRequired,

    #[error("Icon processing error: {0}")]
    Icon(String),

    #[error("PE resource error: {0}")]
    PeResource(String),

    #[error("Code signing error: {0}")]
    Signing(String),

    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Windows API error: {0}")]
    Windows(#[from] windows::core::Error),
}

pub type Result<T> = std::result::Result<T, BatShiftError>;
