//! JSON Schema validation for Chisel.
//!
//! *Chisel* is a game system-agnostic tool for validating structured data.
//! This crate validates JSON data against JSON Schemas and returns human- and
//! machine-readable diagnostics that other applications (such as a VTT) can
//! consume directly.

mod traits;
mod validation;

pub use traits::*;
pub use validation::types::*;

#[cfg(test)]
mod test {
    use std::assert_matches;

    use serde_json::{Value, json};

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
        assert_matches!(
            ValidationRequest::builder()
                .schema(schema())
                .data(json!(1))
                .build()
                .validate(),
            Ok(ValidationOutcome::Valid)
        );
        assert_matches!(
            ValidationRequest::builder()
                .schema(schema())
                .data(json!(0))
                .build()
                .validate(),
            Ok(ValidationOutcome::Valid)
        );
        assert_matches!(
            ValidationRequest::builder()
                .schema(schema())
                .data(json!(-1))
                .build()
                .validate(),
            Ok(ValidationOutcome::Valid)
        );

        for max in -2..=2 {
            for min in -2..=2 {
                assert_matches!(
                    ValidationRequest::builder()
                        .schema(schema())
                        .data(json!({"min": min, "max": max}))
                        .build()
                        .validate(),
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
        res = ValidationRequest::builder()
            .schema(schema())
            .data(json!(0.5))
            .build()
            .validate();
        println!("{res:?}");
        assert_matches!(res, Ok(ValidationOutcome::InvalidData { .. }));
        res = ValidationRequest::builder()
            .schema(schema())
            .data(json!(-0.5))
            .build()
            .validate();
        println!("{res:?}");
        assert_matches!(res, Ok(ValidationOutcome::InvalidData { .. }));
        // Arrays not allowed
        res = ValidationRequest::builder()
            .schema(schema())
            .data(json!([]))
            .build()
            .validate();
        println!("{res:?}");
        assert_matches!(res, Ok(ValidationOutcome::InvalidData { .. }));
        // String not allowed
        res = ValidationRequest::builder()
            .schema(schema())
            .data(json!(""))
            .build()
            .validate();
        println!("{res:?}");
        assert_matches!(res, Ok(ValidationOutcome::InvalidData { .. }));
        // Objects missing a "min" and "max" key not allowed
        res = ValidationRequest::builder()
            .schema(schema())
            .data(json!({}))
            .build()
            .validate();
        println!("{res:?}");
        assert_matches!(res, Ok(ValidationOutcome::InvalidData { .. }));
        // Incorrect value types
        res = ValidationRequest::builder()
            .schema(schema())
            .data(json!({ "min": 1 }))
            .build()
            .validate();
        println!("{res:?}");
        assert_matches!(res, Ok(ValidationOutcome::InvalidData { .. }));
        res = ValidationRequest::builder()
            .schema(schema())
            .data(json!({ "max": 1 }))
            .build()
            .validate();
        println!("{res:?}");
        assert_matches!(res, Ok(ValidationOutcome::InvalidData { .. }));
        res = ValidationRequest::builder()
            .schema(schema())
            .data(json!({ "min": "1", "max": 1 }))
            .build()
            .validate();
        println!("{res:?}");
        assert_matches!(res, Ok(ValidationOutcome::InvalidData { .. }));
        res = ValidationRequest::builder()
            .schema(schema())
            .data(json!({ "min": 1, "max": "1" }))
            .build()
            .validate();
        println!("{res:?}");
        assert_matches!(res, Ok(ValidationOutcome::InvalidData { .. }));
        // Objects with extra keys not allowed
        res = ValidationRequest::builder()
            .schema(schema())
            .data(json!({ "min": 1, "max": 1, "extra": true }))
            .build()
            .validate();
        println!("{res:?}");
        assert_matches!(res, Ok(ValidationOutcome::InvalidData { .. }));
        assert_matches!(
            ValidationRequest::builder()
                .schema(json!({
                    "type": "object",
                    "properties": {
                        "score": { "type": "integer" }
                    }
                }))
                .data(json!({ "score": "hello" }))
                .build()
                .validate(),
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

        res = ValidationRequest::builder()
            .schema(json!({ "type": 1 }))
            .data(json!(1))
            .build()
            .validate();
        println!("{res:?}");
        assert_matches!(res, Err(ValidationError::InvalidSchema { .. }));
        res = ValidationRequest::builder()
            .schema(json!({ "properties": true }))
            .data(json!(1))
            .build()
            .validate();
        println!("{res:?}");
        assert_matches!(res, Err(ValidationError::InvalidSchema { .. }));
    }
}
