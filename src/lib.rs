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
    use {super::*, serde_json::json, std::assert_matches};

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
        assert_matches!(validate(&json!(-1), &schema()), Ok(ValidationOutcome::Valid));

        for max in -2..=2 {
            for min in -2..=2 {
                assert_matches!(validate(&json!({"min": min, "max": max}), &schema()), Ok(ValidationOutcome::Valid))
            }
        }
    }

    // TODO: replace with proptest tests
    #[test]
    fn invalid_data() {
        // Non-integer numbers not allowed
        assert_matches!(validate(&json!(0.5), &schema()), Ok(ValidationOutcome::InvalidData { .. }));
        assert_matches!(validate(&json!(-0.5), &schema()), Ok(ValidationOutcome::InvalidData { .. }));
        // Arrays not allowed
        assert_matches!(validate(&json!([]), &schema()), Ok(ValidationOutcome::InvalidData { .. }));
        // String not allowed
        assert_matches!(validate(&json!(""), &schema()), Ok(ValidationOutcome::InvalidData { .. }));
        // Objects missing a "min" and "max" key not allowed
        assert_matches!(validate(&json!({}), &schema()), Ok(ValidationOutcome::InvalidData { .. }));
        assert_matches!(validate(&json!({"min": 1}), &schema()), Ok(ValidationOutcome::InvalidData { .. }));
        assert_matches!(validate(&json!({"max": 1}), &schema()), Ok(ValidationOutcome::InvalidData { .. }));
            // Incorrect value types
        assert_matches!(validate(&json!({"min": "1", "max": 1}), &schema()), Ok(ValidationOutcome::InvalidData { .. }));
        assert_matches!(validate(&json!({"min": 1, "max": "1"}), &schema()), Ok(ValidationOutcome::InvalidData { .. }));
    }

    #[test]
    fn invalid_schema() {
        assert_matches!(validate(&json!(1), &json!({"type": 1})), Err(ValidationError::InvalidSchema { .. }));
        assert_matches!(validate(&json!(1), &json!({"properties": true})), Err(ValidationError::InvalidSchema { .. }));
    }
}
