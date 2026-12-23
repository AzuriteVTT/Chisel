use std::fmt::Display;

use bon::Builder;
use serde::Serialize;
use serde_json::{Value, json};
use thiserror::Error;

use crate::traits::{HasDiagnostics, ToJson};

/// A single validation problem, located within the validated data.
#[derive(Builder, Debug, Eq, PartialEq, Serialize)]
pub struct ValidationDiagnostic {
    /// JSON Pointer path to the offending value; empty means the document root.
    #[builder(default = "", into)]
    pub instance_path: String,
    /// Human-readable description of the problem.
    #[builder(into)]
    pub message: String,
}

// Adapts the `jsonschema` crate's error type into Chisel's diagnostic type.
impl From<jsonschema::ValidationError<'_>> for ValidationDiagnostic {
    fn from(value: jsonschema::ValidationError) -> Self {
        Self::builder()
            .instance_path(value.instance_path().as_str())
            .message(value.to_string())
            .build()
    }
}

impl Display for ValidationDiagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // An empty instance path denotes the document root.
        let path = match self.instance_path.as_str() {
            "" => "(root)",
            path => path,
        };

        write!(f, "{path}: {}", self.message)
    }
}

/// The result of a validation attempt.
#[derive(Debug, PartialEq, Eq)]
pub enum ValidationOutcome {
    /// The data satisfied the schema.
    Valid,
    /// The data failed validation; the diagnostics describe why.
    InvalidData {
        /// The individual validation problems encountered.
        diagnostics: Vec<ValidationDiagnostic>,
    },
}

impl HasDiagnostics for ValidationOutcome {
    fn diagnostics(&self) -> &[ValidationDiagnostic] {
        match self {
            Self::Valid => &[],
            Self::InvalidData { diagnostics } => diagnostics,
        }
    }
}

impl ToJson for ValidationOutcome {
    fn to_value(&self) -> Value {
        match self {
            Self::Valid => json!({"status": "valid", "diagnostics": []}),
            Self::InvalidData { diagnostics } => {
                json!({"status": "invalid_data", "diagnostics": diagnostics})
            },
        }
    }
}

/// Errors produced while validating.
#[derive(Debug, Error)]
pub enum ValidationError {
    /// The schema could not be compiled into a validator.
    #[error("Invalid schema: {diagnostics:?}")]
    InvalidSchema {
        diagnostics: Vec<ValidationDiagnostic>,
    },
}

impl HasDiagnostics for ValidationError {
    fn diagnostics(&self) -> &[ValidationDiagnostic] {
        match self {
            Self::InvalidSchema { diagnostics } => diagnostics,
        }
    }
}

impl ToJson for ValidationError {
    fn to_value(&self) -> Value {
        match self {
            Self::InvalidSchema { diagnostics } => {
                json!({"status": "invalid_schema", "diagnostics": diagnostics})
            },
        }
    }
}
