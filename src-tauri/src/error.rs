use serde::Serialize;
use std::sync::{Mutex, MutexGuard};
use thiserror::Error;

pub type AppResult<T> = Result<T, AppError>;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Archive error: {0}")]
    Zip(#[from] zip::result::ZipError),

    #[error("DAT parse error: {0}")]
    DatParse(String),

    #[error("{0}")]
    NotFound(String),

    #[error("{0}")]
    InvalidInput(String),

    #[error("{0}")]
    Cancelled(String),

    #[error("{0}")]
    ExternalTool(String),

    #[error("{0}")]
    Internal(String),
}

impl AppError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Database(_) => "DATABASE_ERROR",
            Self::Io(_) => "IO_ERROR",
            Self::Zip(_) => "ZIP_ERROR",
            Self::DatParse(_) => "DAT_PARSE_ERROR",
            Self::NotFound(_) => "NOT_FOUND",
            Self::InvalidInput(_) => "INVALID_INPUT",
            Self::Cancelled(_) => "CANCELLED",
            Self::ExternalTool(_) => "EXTERNAL_TOOL_ERROR",
            Self::Internal(_) => "INTERNAL_ERROR",
        }
    }
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        #[derive(Serialize)]
        struct ErrorPayload<'a> {
            code: &'static str,
            message: &'a str,
        }

        let message = self.to_string();
        ErrorPayload {
            code: self.code(),
            message: &message,
        }
        .serialize(serializer)
    }
}

impl From<anyhow::Error> for AppError {
    fn from(err: anyhow::Error) -> Self {
        Self::Internal(err.to_string())
    }
}

pub fn lock_mutex<T>(mutex: &Mutex<T>) -> AppResult<MutexGuard<'_, T>> {
    mutex
        .lock()
        .map_err(|e| AppError::Internal(format!("Mutex lock poisoned: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_error_as_structured_code_and_message() {
        let cancelled = AppError::Cancelled("Scan cancelled by user.".to_string());
        let json = serde_json::to_value(&cancelled).unwrap();
        assert_eq!(json["code"], "CANCELLED");
        assert_eq!(json["message"], "Scan cancelled by user.");

        let not_found = AppError::NotFound("System 42 not found".to_string());
        let json_nf = serde_json::to_value(&not_found).unwrap();
        assert_eq!(json_nf["code"], "NOT_FOUND");
        assert_eq!(json_nf["message"], "System 42 not found");

        let io_err = AppError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "missing file",
        ));
        let json_io = serde_json::to_value(&io_err).unwrap();
        assert_eq!(json_io["code"], "IO_ERROR");
        assert!(json_io["message"]
            .as_str()
            .unwrap_or("")
            .contains("missing file"));
    }
}
