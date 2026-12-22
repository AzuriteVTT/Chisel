use {bon::Builder, serde_json::Value, thiserror::Error};

pub trait HasDiagnostics {
    fn diagnostics(&self) -> &[ValidationDiagnostic];
}

#[derive(Debug, Builder, PartialEq, Eq)]
pub struct ValidationDiagnostic {
    #[builder(default = "", into)]
    pub instance_path: String,
    #[builder(into)]
    pub message: String,
}

impl From<jsonschema::ValidationError<'_>> for ValidationDiagnostic {
    fn from(value: jsonschema::ValidationError) -> Self {
        Self::builder()
            .instance_path(value.instance_path().as_str())
            .message(value.to_string())
            .build()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ValidationOutcome {
    Valid,
    InvalidData {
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

#[derive(Debug, Error)]
pub enum ValidationError {
    #[error("Invalid schema: {:?}", diagnostics)]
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
    use std::fs::File;

use serde_json::json;

use super::*;

    #[test]
    fn really_go() {
        let sch_file =
            File::open("../azurite-vtt/globals/resources/facets/_schemas/_common/_numbers.json")
                .map_err(|e| ValidationError::InvalidSchema {
                    diagnostics: vec![
                        ValidationDiagnostic::builder()
                            .message(e.to_string())
                            .build(),
                    ],
                })
                .expect("An error occured");
        // println!("sch_file: {sch_file:?}");
        let schema: Value = serde_json::from_reader(sch_file)
            .map_err(|e| ValidationError::InvalidSchema {
                diagnostics: vec![
                    ValidationDiagnostic::builder()
                        .message(e.to_string())
                        .build(),
                ],
            })
            .expect("An error occured");
        // println!("schema: {schema:?}");

        let mut result: Result<ValidationOutcome, ValidationError>;
        result = validate(&json!(1), &schema);
        assert!(matches!(result, Ok(ValidationOutcome::Valid)));
        result = validate(&json!(0.5), &schema);
        assert!(matches!(result, Ok(ValidationOutcome::InvalidData { .. })));
        result = validate(&json!(0), &schema);
        assert!(matches!(result, Ok(ValidationOutcome::Valid)));
        result = validate(&json!(-0.5), &schema);
        assert!(matches!(result, Ok(ValidationOutcome::InvalidData { .. })));
        result = validate(&json!(-1), &schema);
        assert!(matches!(result, Ok(ValidationOutcome::Valid)));

        for max in -2..=2 {
            for min in -2..=2 {
                result = validate(&json!({"min": min, "max": max}), &schema);
                assert!(matches!(result, Ok(ValidationOutcome::Valid)))
            }
        }

        result = validate(&json!({"type": 1}), &schema);
        assert!(matches!(result, Ok(ValidationOutcome::InvalidData { .. })));
    }
}
