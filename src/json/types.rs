use std::path::PathBuf;

use bon::Builder;
use serde::Deserialize;
use serde_json::Value;

use crate::SchemaDiscoveryError;

/// Represents a loaded document.
#[derive(Builder, Debug)]
pub struct JsonDocument {
    pub contents: Value,

    #[builder(default)]
    pub origin: DocumentOrigin,
}

impl From<JsonDocument> for Value {
    fn from(value: JsonDocument) -> Self { value.contents }
}

impl From<Value> for JsonDocument {
    fn from(contents: Value) -> Self { Self::builder().contents(contents).build() }
}

impl JsonDocument {
    pub fn declared_schema(&self) -> Result<Option<&str>, SchemaDiscoveryError> {
        Ok(match self.contents.get("$schema") {
            None => None,
            Some(value) => {
                let schema = value
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .ok_or(SchemaDiscoveryError::InvalidDeclaration)?;

                Some(schema.trim())
            },
        })
    }
}

/// Represents the possible sources a [`JsonDocument`] can originate from.
#[derive(Debug, Default, Deserialize)]
pub enum DocumentOrigin {
    /// The file path containing the JSON data.
    File(PathBuf),
    /// The URI containing the JSON data.
    Uri(String),
    /// The JSON data is provided inline (raw text).
    #[default]
    Inline,
}
