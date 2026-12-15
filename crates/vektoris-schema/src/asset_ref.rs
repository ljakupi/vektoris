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

impl AssetRef {
    fn parse(text: &str) -> Result<Self, String> {
        if let Some(rest) = text.strip_prefix("catalog:") {
            return match rest.split_once('/') {
                Some((category, name))
                    if !category.is_empty() && !name.is_empty() && !name.contains('/') =>
                {
                    Ok(Self::Catalog {
                        category: category.to_owned(),
                        name: name.to_owned(),
                    })
                }
                _ => Err(format!(
                    "invalid asset reference `{text}`: expected `catalog:<category>/<name>`"
                )),
            };
        }
        if let Some(path) = text.strip_prefix("file:") {
            if path.is_empty() {
                return Err(format!(
                    "invalid asset reference `{text}`: file path is empty"
                ));
            }
            return Ok(Self::File(path.to_owned()));
        }
        Err(format!(
            "invalid asset reference `{text}`: expected `catalog:<category>/<name>` or `file:<path>`"
        ))
    }
}

impl Serialize for AssetRef {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let text = match self {
            Self::Catalog { category, name } => format!("catalog:{category}/{name}"),
            Self::File(path) => format!("file:{path}"),
        };
        serializer.serialize_str(&text)
    }
}

impl<'de> Deserialize<'de> for AssetRef {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).map_err(serde::de::Error::custom)
    }
}

impl JsonSchema for AssetRef {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("AssetRef")
    }

    fn json_schema(_generator: &mut SchemaGenerator) -> Schema {
        schemars::json_schema!({
            "type": "string",
            "pattern": "^(catalog:[^/:]+/[^/]+|file:.+)$",
            "description": "Asset reference: `catalog:<category>/<name>` or `file:<path>` (path relative to the shot file)."
        })
    }
}

#[cfg(test)]
mod tests;
