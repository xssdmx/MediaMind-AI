//! Error types for MediaMind AI

use thiserror::Error;

#[derive(Error, Debug)]
pub enum MediaMindError {
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Image processing error: {0}")]
    Image(String),

    #[error("AI inference error: {0}")]
    Inference(String),

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("Scan error: {0}")]
    Scan(String),

    #[error("Metadata error: {0}")]
    Metadata(String),

    #[error("Thumbnail error: {0}")]
    Thumbnail(String),

    #[error("Task error: {0}")]
    Task(String),

    #[error("Search error: {0}")]
    Search(String),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("Unknown error: {0}")]
    Unknown(String),
}

impl serde::Serialize for MediaMindError {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut s = serializer.serialize_struct("MediaMindError", 2)?;
        s.serialize_field("type", &format!("{:?}", std::mem::discriminant(self)))?;
        s.serialize_field("message", &self.to_string())?;
        s.end()
    }
}

impl From<anyhow::Error> for MediaMindError {
    fn from(e: anyhow::Error) -> Self {
        MediaMindError::Unknown(e.to_string())
    }
}
