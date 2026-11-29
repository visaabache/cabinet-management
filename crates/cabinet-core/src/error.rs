use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("no vault exists in this folder yet")]
    VaultMissing,
    #[error("a vault already exists in this folder")]
    VaultExists,
    #[error("the password is incorrect")]
    WrongPassword,
    #[error("the recovery key is incorrect")]
    WrongRecoveryKey,
    #[error("the recovery key is not in the expected format")]
    InvalidRecoveryKeyFormat,
    #[error("the password must be at least {min} characters long")]
    WeakPassword { min: usize },
    #[error("the vault file is damaged: {0}")]
    CorruptVault(String),
    #[error("the database could not be opened with this key")]
    DatabaseKeyMismatch,
    #[error("invalid value for {field}: {code}")]
    Validation { field: String, code: &'static str },
    #[error("read-only: the trial or licence has ended")]
    ReadOnly,
    #[error("record not found")]
    NotFound,
    #[error("this record is still used by {by}")]
    InUse { by: &'static str },
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("file error: {0}")]
    Io(#[from] std::io::Error),
    #[error("data error: {0}")]
    Json(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, Error>;
