//! Exit codes and JSON-loading errors for the `chisel` CLI.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use chisel::ToJson;
use serde_json::{Value, json};
use thiserror::Error;
use url::ParseError;

/// Process exit codes used by the Chisel CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ChiselExitCode {
    /// The operation completed successfully.
    Success = 0,
    /// The data failed validation against its schema.
    InvalidData = 1,
    /// Reserved for invalid command-line arguments.
    InvalidArguments = 2,
    /// The supplied JSON Schema could not be compiled.
    InvalidSchema = 3,
    /// A required I/O operation could not be completed.
    IoError = 4,
    /// The supplied file could not be parsed as JSON.
    JsonParseError = 5,
    /// The supplied context could not form a valid base URI.
    InvalidBaseUri = 6,
}

impl From<ChiselExitCode> for ExitCode {
    fn from(value: ChiselExitCode) -> Self { Self::from(value as u8) }
}

/// Errors encountered while loading JSON or establishing its context.
#[derive(Debug, Error)]
pub enum JsonLoadError {
    /// The file could not be read.
    #[error("Unable to read {path}: {source}")]
    IoError {
        path: PathBuf,
        source: std::io::Error,
    },
    /// The file was read successfully but its contents were not valid JSON.
    #[error("Unable to parse {path} as JSON: {source}")]
    FileParseError {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error("Unable to parse supplied text as JSON: {source}")]
    InlineParseError { source: serde_json::Error },
    #[error("Unable to establish a URI for {path}: {message}")]
    BaseUriError { path: PathBuf, message: String },
    #[error("Unable to parse base URI {uri}: {source}")]
    InvalidUriError { uri: String, source: ParseError },
}

// Renders load errors as JSON for the `--format json` output.
impl ToJson for JsonLoadError {
    fn to_value(&self) -> Value {
        match self {
            Self::IoError { path, source } => json!({
                "status": "io_error",
                "path": path.to_string_lossy(),
                "message": source.to_string(),
            }),
            Self::FileParseError { path, source } => json!({
                "status": "file_json_parse_error",
                "path": path.to_string_lossy(),
                "message": source.to_string(),
            }),
            Self::InlineParseError { source } => json!({
                "status": "inline_json_parse_error",
                "message": source.to_string()
            }),
            Self::BaseUriError { path, message } => json!({
                "status": "invalid_base_uri",
                "path": path.to_string_lossy(),
                "message": message,
            }),
            Self::InvalidUriError { uri, source } => json!({
                "status": "invalid_base_uri",
                "uri": uri,
                "message": source.to_string(),
            }),
        }
    }
}

impl JsonLoadError {
    /// Builds an `IoError` variant for the given path and I/O error.
    ///
    /// # Parameters
    ///
    /// - `path`: [`impl AsRef<Path>`](Path) - The path that could not be opened.
    /// - `source`: [`std::io::Error`] - The underlying I/O error.
    pub fn io(path: impl AsRef<Path>, source: std::io::Error) -> Self {
        Self::IoError {
            path: path.as_ref().to_path_buf(),
            source,
        }
    }

    /// Builds a [`FileParseError`](Self::FileParseError) variant for the given path and JSON
    /// error.
    ///
    /// # Parameters
    ///
    /// - `path`: [`impl AsRef<Path>`](Path) - The path that could not be parsed.
    /// - `source`: [`serde_json::Error`] - The underlying parse error.
    pub fn file_parse(path: impl AsRef<Path>, source: serde_json::Error) -> Self {
        Self::FileParseError {
            path: path.as_ref().to_path_buf(),
            source,
        }
    }

    /// Builds a [`InlineParseError`](Self::InlineParseError) variant for the given path and JSON
    /// error.
    ///
    /// # Parameters
    ///
    /// - `path`: [`impl AsRef<Path>`](Path) - The path that could not be parsed.
    /// - `source`: [`serde_json::Error`] - The underlying parse error.
    pub fn inline_parse(source: serde_json::Error) -> Self { Self::InlineParseError { source } }

    pub fn base_uri(path: impl AsRef<Path>, message: String) -> Self {
        Self::BaseUriError {
            path: path.as_ref().to_path_buf(),
            message,
        }
    }

    pub fn invalid_uri(uri: String, source: ParseError) -> Self {
        Self::InvalidUriError { uri, source }
    }

    pub fn exit_code(&self) -> ChiselExitCode {
        match self {
            Self::IoError { .. } => ChiselExitCode::IoError,
            Self::FileParseError { .. } | Self::InlineParseError { .. } => {
                ChiselExitCode::JsonParseError
            },
            Self::BaseUriError { .. } | Self::InvalidUriError { .. } => {
                ChiselExitCode::InvalidBaseUri
            },
        }
    }
}
