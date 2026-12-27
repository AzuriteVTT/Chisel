use std::fmt::Display;

use bon::Builder;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use thiserror::Error;

use crate::traits::{HasDiagnostics, ToJson};

#[derive(Builder, Debug, Default, Deserialize)]
pub struct ValidationRequestContext {
    pub base_uri: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ValidationInput {
    pub schema: Option<Value>,
    pub data: Value,

    #[serde(default)]
    pub context: ValidationInputContext,
}

#[derive(Debug, Default, Deserialize)]
pub struct ValidationInputContext {
    pub base_uri: Option<String>,
    pub base_uri_schema: Option<String>,
    pub base_uri_data: Option<String>,
}

#[derive(Builder, Debug, Deserialize)]
pub struct ValidationRequest {
    pub schema: Value,
    pub data: Value,
    #[builder(default)]
    #[serde(default)]
    pub context: ValidationRequestContext,
}

impl ValidationRequest {
    /// Validates `data` against `schema` and reports the outcome.
    ///
    /// # Errors
    ///
    /// Returns [`ValidationError::InvalidSchema`] if `schema` is not a valid JSON
    /// Schema and therefore cannot be used to build a validator.
    ///
    /// # Examples
    ///
    /// ```
    /// use chisel::{ValidationOutcome, ValidationRequest};
    /// use serde_json::json;
    ///
    /// let outcome = ValidationRequest::builder()
    ///     .schema(json!({"type": "integer"}))
    ///     .data(json!(42))
    ///     .build()
    ///     .validate()
    ///     .unwrap();
    ///
    /// assert_eq!(outcome, ValidationOutcome::Valid);
    /// ```
    pub fn validate(&self) -> Result<ValidationOutcome, ValidationError> {
        let options = jsonschema::options();

        let options = match self.context.base_uri.as_deref() {
            Some(uri) => options.with_base_uri(uri),
            None => options,
        };

        let validator =
            options
                .build(&self.schema)
                .map_err(|e| ValidationError::InvalidSchema {
                    diagnostics: vec![
                        ValidationDiagnostic::builder()
                            .message(e.to_string())
                            .build(),
                    ],
                })?;

        let diagnostics = validator
            .iter_errors(&self.data)
            .map(ValidationDiagnostic::from)
            .collect::<Vec<_>>();

        Ok(match diagnostics.is_empty() {
            true => ValidationOutcome::Valid,
            false => ValidationOutcome::InvalidData { diagnostics },
        })
    }
}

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
