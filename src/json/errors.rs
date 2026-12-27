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
    #[error(transparent)]
    SchemaDiscovery(#[from] SchemaDiscoveryError),
}

impl ToJson for JsonError {
    fn to_value(&self) -> Value {
        match self {
            Self::Io(e) => e.to_value(),
            Self::Parse(e) => e.to_value(),
            Self::BaseUri(e) => e.to_value(),
            Self::SchemaDiscovery(e) => e.to_value(),
        }
    }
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
                "kind": "path",
                "path": path.to_string_lossy(),
                "message": source.to_string(),
            }),
            Self::FileUri { path } => json!({
                "status": "json_base_uri_error",
                "kind": "file_uri",
                "path": path.to_string_lossy(),
                "message": format!("Could not convert {} to a file URI", path.display()),
            }),
            Self::InvalidUri { uri, source } => json!({
                "status": "json_base_uri_error",
                "kind": "invalid_uri",
                "uri": uri,
                "message": source.to_string(),
            }),
        }
    }
}

/// A schema could not be discovered from the supplied data.
#[derive(Debug, Error)]
pub enum SchemaDiscoveryError {
    /// The document's `$schema` property was present but not a non-empty string.
    #[error("The document's $schema property must be a non-empty string")]
    InvalidDeclaration,

    /// The declared schema URI could not be parsed or resolved.
    #[error("Unable to resolve schema URI {uri}: {source}")]
    InvalidSchemaUri {
        uri: String,
        source: url::ParseError,
    },

    /// A relative schema URI was declared but no base URI was available.
    #[error("Cannot resolve relative schema URI {uri} without a base URI")]
    MissingBaseUri { uri: String },

    /// Neither a schema argument nor a `$schema` declaration was provided.
    #[error("No schema has been supplied or declared")]
    MissingSchema,

    /// The schema URI did not refer to a local file path.
    #[error("Schema URI {uri} does not refer to a local file path")]
    NonFilePathUri { uri: String },
}

impl ToJson for SchemaDiscoveryError {
    fn to_value(&self) -> Value {
        match self {
            Self::InvalidDeclaration => json!({
                "status": "schema_discovery_error",
                "kind": "invalid_declaration",
                "message": self.to_string(),
            }),
            Self::InvalidSchemaUri { uri, source } => json!({
                "status": "schema_discovery_error",
                "kind": "invalid_schema_uri",
                "uri": uri,
                "message": source.to_string(),
            }),
            Self::MissingBaseUri { uri } => json!({
                "status": "schema_discovery_error",
                "kind": "missing_base_uri",
                "uri": uri,
                "message": self.to_string(),
            }),
            Self::MissingSchema => json!({
                "status": "schema_discovery_error",
                "kind": "missing_schema",
                "message": self.to_string(),
            }),
            Self::NonFilePathUri { uri } => json!({
                "status": "schema_discovery_error",
                "kind": "non_file_path_uri",
                "uri": uri,
                "message": self.to_string(),
            }),
        }
    }
}
