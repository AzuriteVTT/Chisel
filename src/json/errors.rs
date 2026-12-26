//! Errors produced while loading JSON documents or establishing their context.

use std::io;
use std::path::PathBuf;

use serde_json::{Value, json};
use thiserror::Error;
use url::ParseError;

use crate::json::types::DocumentOrigin;
use crate::traits::ToJson;

/// Any error produced while loading a JSON document or establishing its context.
#[derive(Debug, Error)]
pub enum JsonError {
    /// The document could not be read.
    #[error(transparent)]
    Io(#[from] JsonIoError),
    /// The document's contents were not valid JSON.
    #[error(transparent)]
    Parse(#[from] JsonParseError),
    /// A base URI could not be established for the document.
    #[error(transparent)]
    BaseUri(#[from] BaseUriError),
}

impl JsonError {
    pub fn io(path: impl Into<PathBuf>, source: io::Error) -> Self {
        JsonIoError {
            path: path.into(),
            source,
        }
        .into()
    }

    pub fn file_parse(path: impl Into<PathBuf>, source: serde_json::Error) -> Self {
        JsonParseError {
            origin: DocumentOrigin::File(path.into()),
            source,
        }
        .into()
    }

    pub fn inline_parse(source: serde_json::Error) -> Self {
        JsonParseError {
            origin: DocumentOrigin::Inline,
            source,
        }
        .into()
    }

    pub fn invalid_uri(uri: impl Into<String>, source: ParseError) -> Self {
        BaseUriError::InvalidUri {
            uri: uri.into(),
            source,
        }
        .into()
    }

    pub fn base_uri_path(path: impl Into<PathBuf>, source: io::Error) -> Self {
        BaseUriError::Path {
            path: path.into(),
            source,
        }
        .into()
    }

    pub fn base_uri_file(path: impl Into<PathBuf>) -> Self {
        BaseUriError::FileUri { path: path.into() }.into()
    }
}

impl ToJson for JsonError {
    fn to_value(&self) -> Value {
        match self {
            Self::Io(e) => e.to_value(),
            Self::Parse(e) => e.to_value(),
            Self::BaseUri(e) => e.to_value(),
        }
    }
}

/// Failed to read a JSON document from the file system.
#[derive(Debug, Error)]
#[error("Unable to read {path}: {source}")]
pub struct JsonIoError {
    /// The path that could not be read.
    pub path: PathBuf,
    /// The underlying I/O error.
    pub source: io::Error,
}

impl ToJson for JsonIoError {
    fn to_value(&self) -> Value {
        json!({
            "status": "json_io_error",
            "path": self.path.to_string_lossy(),
            "message": self.source.to_string(),
        })
    }
}

/// Failed to parse a JSON document.
#[derive(Debug, Error)]
#[error("Unable to parse {origin:?} as JSON: {source}")]
pub struct JsonParseError {
    /// Where the malformed JSON came from.
    pub origin: DocumentOrigin,
    /// The underlying parse error.
    pub source: serde_json::Error,
}

impl ToJson for JsonParseError {
    fn to_value(&self) -> Value {
        match &self.origin {
            DocumentOrigin::File(path) => json!({
                "status": "json_parse_error",
                "origin": "file",
                "path": path.to_string_lossy(),
                "message": self.source.to_string(),
            }),
            DocumentOrigin::Uri(uri) => json!({
                "status": "json_parse_error",
                "origin": "uri",
                "uri": uri,
                "message": self.source.to_string(),
            }),
            DocumentOrigin::Inline => json!({
                "status": "json_parse_error",
                "origin": "inline",
                "message": self.source.to_string(),
            }),
        }
    }
}

/// Failed to establish a base URI for a JSON document.
#[derive(Debug, Error)]
pub enum BaseUriError {
    /// The document's path could not be converted to an absolute path.
    #[error("Unable to make {path} absolute: {source}")]
    Path { path: PathBuf, source: io::Error },
    /// An absolute path could not be converted to a file URI.
    #[error("Unable to convert {path} to a file URI")]
    FileUri { path: PathBuf },
    /// A base URI string could not be parsed.
    #[error("Unable to parse base URI {uri}: {source}")]
    InvalidUri { uri: String, source: ParseError },
}

impl ToJson for BaseUriError {
    fn to_value(&self) -> Value {
        match self {
            Self::Path { path, source } => json!({
                "status": "json_base_uri_error",
                "origin": "path",
                "path": path.to_string_lossy(),
                "message": source.to_string(),
            }),
            Self::FileUri { path } => json!({
                "status": "json_base_uri_error",
                "origin": "file_uri",
                "path": path.to_string_lossy(),
                "message": format!("Could not convert {} to a file URI", path.display()),
            }),
            Self::InvalidUri { uri, source } => json!({
                "status": "json_base_uri_error",
                "origin": "invalid_uri",
                "uri": uri,
                "message": source.to_string(),
            }),
        }
    }
}
