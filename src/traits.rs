use serde_json::Value;

use crate::validation::types::ValidationDiagnostic;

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
