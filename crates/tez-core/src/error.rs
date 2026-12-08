use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("file error: {0}")]
    Io(#[from] std::io::Error),
    #[error("zip error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("the Documents folder could not be found")]
    NoDocumentsDir,
    #[error("not a Tez backup: {0}")]
    InvalidBackup(String),
    #[error("not found")]
    NotFound,
    #[error("a name cannot be empty")]
    EmptyName,
    #[error("Tez is already open with this data")]
    AlreadyOpen,
    #[error("this data was made by a newer Tez (schema {found}, this version reads up to {supported})")]
    NewerSchema { found: i64, supported: i64 },
}

pub type Result<T> = std::result::Result<T, Error>;
