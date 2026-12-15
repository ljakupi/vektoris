//! Parsing shot files from JSON and RON.

use std::path::Path;

use crate::error::SchemaError;
use crate::shot::Shot;

/// Parses a shot from JSON text.
///
/// # Errors
/// [`SchemaError::Syntax`] for malformed JSON, [`SchemaError::Field`] (with the field
/// path) for unknown, missing or mistyped fields.
pub fn parse_json(_text: &str) -> Result<Shot, SchemaError> {
    todo!("#11: parse_json")
}

/// Parses a shot from RON text.
///
/// # Errors
/// [`SchemaError::Syntax`] for malformed RON, [`SchemaError::Field`] (with the field
/// path) for unknown, missing or mistyped fields.
pub fn parse_ron(_text: &str) -> Result<Shot, SchemaError> {
    todo!("#11: parse_ron")
}

/// Reads and parses a shot file, choosing the format by extension: `.json` or `.ron`
/// (case-insensitive).
///
/// # Errors
/// [`SchemaError::UnsupportedExtension`] for other extensions, [`SchemaError::Io`] if the
/// file cannot be read, otherwise the errors of [`parse_json`] / [`parse_ron`].
pub fn parse_path(_path: &Path) -> Result<Shot, SchemaError> {
    todo!("#11: parse_path")
}
