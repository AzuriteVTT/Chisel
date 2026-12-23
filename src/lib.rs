//! JSON Schema validation for Chisel.
//!
//! *Chisel* is a game system-agnostic tool for validating structured data.
//! This crate validates JSON data against JSON Schemas and returns human- and
//! machine-readable diagnostics that other applications (such as a VTT) can
//! consume directly.

use std::fmt::Display;

use bon::Builder;
use serde::Serialize;
use serde_json::{Value, json};
use thiserror::Error;

/// Provides access to the validation diagnostics an item may carry.
pub trait HasDiagnostics {
    /// Returns the diagnostics associated with this item (possibly empty).
    fn diagnostics(&self) -> &[ValidationDiagnostic];
}

/// Serialises an item into a `serde_json::Value` for structured output.
pub trait ToJson {
    /// Returns this item represented as a JSON value.
    fn to_value(&self) -> Value;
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

/// Validates `data` against `schema` and reports the outcome.
///
/// # Parameters
///
/// - `data: &Value` - The JSON data to validate.
/// - `schema: &Value` - The JSON Schema to validate `data` against.
///
/// # Errors
///
/// Returns [`ValidationError::InvalidSchema`] if `schema` is not a valid JSON
/// Schema and therefore cannot be used to build a validator.
///
/// # Examples
///
/// ```
/// use chisel::validate;
/// use serde_json::json;
///
/// let outcome = validate(
///     &json!({"min": 1, "max": 6}),
///     &json!({
///         "type": "object",
///         "required": ["min", "max"],
///         "properties": {
///             "min": {"type": "integer"},
///             "max": {"type": "integer"},
///         },
///     }),
/// )
/// .unwrap();
///
/// assert_eq!(outcome, chisel::ValidationOutcome::Valid);
/// ```
pub fn validate(data: &Value, schema: &Value) -> Result<ValidationOutcome, ValidationError> {
    let validator =
        jsonschema::validator_for(schema).map_err(|e| ValidationError::InvalidSchema {
            diagnostics: vec![
                ValidationDiagnostic::builder()
                    .message(e.to_string())
                    .build(),
            ],
        })?;

    let diagnostics = validator
        .iter_errors(data)
        .map(ValidationDiagnostic::from)
        .collect::<Vec<_>>();

    Ok(match diagnostics.is_empty() {
        true => ValidationOutcome::Valid,
        false => ValidationOutcome::InvalidData { diagnostics },
    })
}

#[cfg(test)]
mod test {
    use std::assert_matches;

    use serde_json::json;

    use super::*;

    fn schema() -> Value {
        json!({
            "anyOf": [
                { "type": "integer" },
                {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["min", "max"],
                    "properties": {
                        "min": { "type": "integer" },
                        "max": { "type": "integer" }
                    }
                }
            ]
        })
    }

    #[test]
    // TODO: replace with proptest tests (maybe?)
    fn valid_data() {
        assert_matches!(validate(&json!(1), &schema()), Ok(ValidationOutcome::Valid));
        assert_matches!(validate(&json!(0), &schema()), Ok(ValidationOutcome::Valid));
        assert_matches!(
            validate(&json!(-1), &schema()),
            Ok(ValidationOutcome::Valid)
        );

        for max in -2..=2 {
            for min in -2..=2 {
                assert_matches!(
                    validate(&json!({"min": min, "max": max}), &schema()),
                    Ok(ValidationOutcome::Valid)
                )
            }
        }
    }

    // TODO: replace with proptest tests
    #[test]
    fn invalid_data() {
        let mut res: Result<ValidationOutcome, ValidationError>;

        // Non-integer numbers not allowed
        res = validate(&json!(0.5), &schema());
        println!("{res:?}");
        assert_matches!(res, Ok(ValidationOutcome::InvalidData { .. }));
        res = validate(&json!(-0.5), &schema());
        println!("{res:?}");
        assert_matches!(res, Ok(ValidationOutcome::InvalidData { .. }));
        // Arrays not allowed
        res = validate(&json!([]), &schema());
        println!("{res:?}");
        assert_matches!(res, Ok(ValidationOutcome::InvalidData { .. }));
        // String not allowed
        res = validate(&json!(""), &schema());
        println!("{res:?}");
        assert_matches!(res, Ok(ValidationOutcome::InvalidData { .. }));
        // Objects missing a "min" and "max" key not allowed
        res = validate(&json!({}), &schema());
        println!("{res:?}");
        assert_matches!(res, Ok(ValidationOutcome::InvalidData { .. }));
        // Incorrect value types
        res = validate(&json!({ "min": 1 }), &schema());
        println!("{res:?}");
        assert_matches!(res, Ok(ValidationOutcome::InvalidData { .. }));
        res = validate(&json!({ "max": 1 }), &schema());
        println!("{res:?}");
        assert_matches!(res, Ok(ValidationOutcome::InvalidData { .. }));
        res = validate(&json!({ "min": "1", "max": 1 }), &schema());
        println!("{res:?}");
        assert_matches!(res, Ok(ValidationOutcome::InvalidData { .. }));
        res = validate(&json!({ "min": 1, "max": "1" }), &schema());
        println!("{res:?}");
        assert_matches!(res, Ok(ValidationOutcome::InvalidData { .. }));
        // Objects with extra keys not allowed
        res = validate(&json!({ "min": 1, "max": 1, "extra": true }), &schema());
        println!("{res:?}");
        assert_matches!(res, Ok(ValidationOutcome::InvalidData { .. }));
        assert_matches!(
            validate(
                &json!({ "score": "hello" }),
                &json!({
                    "type": "object",
                    "properties": {
                        "score": { "type": "integer" }
                    }
                })
            ),
            Ok(ValidationOutcome::InvalidData { .. })
        );

        let outcome = ValidationOutcome::InvalidData {
            diagnostics: vec![
                ValidationDiagnostic::builder()
                    .instance_path("/level")
                    .message("Invalid level")
                    .build(),
            ],
        };
        println!("{outcome:?}");
        assert_eq!(
            outcome.to_value(),
            json!({
                "status": "invalid_data",
                "diagnostics": [{
                    "instance_path": "/level",
                    "message": "Invalid level"
                }]
            })
        );
    }

    #[test]
    fn outcome_json() {
        let valid = ValidationOutcome::Valid;
        assert_eq!(
            valid.to_value(),
            json!({"status": "valid", "diagnostics": []})
        );
        let invalid_data = ValidationOutcome::InvalidData {
            diagnostics: vec![],
        };
        assert_eq!(
            invalid_data.to_value(),
            json!({"status": "invalid_data", "diagnostics": []})
        );
        let invalid_schema = ValidationError::InvalidSchema {
            diagnostics: vec![],
        };
        assert_eq!(
            invalid_schema.to_value(),
            json!({"status": "invalid_schema", "diagnostics": []})
        );
    }

    #[test]
    fn invalid_schema() {
        let mut res: Result<ValidationOutcome, ValidationError>;

        res = validate(&json!(1), &json!({ "type": 1 }));
        println!("{res:?}");
        assert_matches!(res, Err(ValidationError::InvalidSchema { .. }));
        res = validate(&json!(1), &json!({ "properties": true }));
        println!("{res:?}");
        assert_matches!(res, Err(ValidationError::InvalidSchema { .. }));
    }
}
