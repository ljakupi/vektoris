//! Asset references: `catalog:<category>/<name>` or `file:<path>`.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Reference to an asset.
///
/// Serialised as a string: `"catalog:furniture/chair_wood_01"` or `"file:props/lamp.glb"`
/// (file paths are relative to the shot file).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssetRef {
    /// Catalog asset `catalog:<category>/<name>`.
    Catalog {
        /// Catalog category, for example `furniture`.
        category: String,
        /// Asset name within the category, for example `chair_wood_01`.
        name: String,
    },
    /// File asset `file:<path>`, the path relative to the shot file.
    File(String),
}

impl Serialize for AssetRef {
    fn serialize<S: Serializer>(&self, _serializer: S) -> Result<S::Ok, S::Error> {
        todo!("#11: serialise AssetRef as a string")
    }
}

impl<'de> Deserialize<'de> for AssetRef {
    fn deserialize<D: Deserializer<'de>>(_deserializer: D) -> Result<Self, D::Error> {
        todo!("#11: parse AssetRef from a string")
    }
}

impl JsonSchema for AssetRef {
    fn schema_name() -> Cow<'static, str> {
        todo!("#11: AssetRef schema name")
    }

    fn json_schema(_generator: &mut SchemaGenerator) -> Schema {
        todo!("#11: AssetRef schema (a string)")
    }
}

#[cfg(test)]
mod tests;
