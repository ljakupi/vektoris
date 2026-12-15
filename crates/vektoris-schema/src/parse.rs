//! Parsing shot files from JSON and RON.

use std::path::Path;

use crate::error::{Format, SchemaError};
use crate::shot::Shot;

/// Parses a shot from JSON text.
///
/// # Errors
/// [`SchemaError::Syntax`] for malformed JSON, [`SchemaError::Field`] (with the field
/// path) for unknown, missing or mistyped fields.
pub fn parse_json(text: &str) -> Result<Shot, SchemaError> {
    let mut de = serde_json::Deserializer::from_str(text);
    let shot: Shot = serde_path_to_error::deserialize(&mut de).map_err(|e| {
        let path = path_string(e.path(), trailing_segment(&e.inner().to_string()));
        let inner = e.into_inner();
        if inner.is_data() {
            field_error(&path, inner.to_string())
        } else {
            SchemaError::Syntax {
                format: Format::Json,
                line: inner.line(),
                column: inner.column(),
                message: inner.to_string(),
            }
        }
    })?;
    de.end().map_err(|e| SchemaError::Syntax {
        format: Format::Json,
        line: e.line(),
        column: e.column(),
        message: e.to_string(),
    })?;
    Ok(shot)
}

/// Parses a shot from RON text.
///
/// # Errors
/// [`SchemaError::Syntax`] for malformed RON, [`SchemaError::Field`] (with the field
/// path) for unknown, missing or mistyped fields.
pub fn parse_ron(text: &str) -> Result<Shot, SchemaError> {
    let syntax = |e: ron::error::SpannedError| SchemaError::Syntax {
        format: Format::Ron,
        line: e.span.start.line,
        column: e.span.start.col,
        message: e.code.to_string(),
    };
    let mut de = ron::Deserializer::from_str(text).map_err(syntax)?;
    let shot: Shot = serde_path_to_error::deserialize(&mut de).map_err(|e| {
        let trailing = match e.inner() {
            ron::Error::NoSuchStructField { found, .. } => Some(found.clone()),
            other => trailing_segment(&other.to_string()),
        };
        let path = path_string(e.path(), trailing);
        let inner = e.into_inner();
        if is_data_error(&inner, &path) {
            field_error(&path, inner.to_string())
        } else {
            syntax(de.span_error(inner))
        }
    })?;
    de.end().map_err(|e| syntax(de.span_error(e)))?;
    Ok(shot)
}

/// Reads and parses a shot file, choosing the format by extension: `.json` or `.ron`
/// (case-insensitive).
///
/// # Errors
/// [`SchemaError::UnsupportedExtension`] for other extensions, [`SchemaError::Io`] if the
/// file cannot be read, otherwise the errors of [`parse_json`] / [`parse_ron`].
pub fn parse_path(path: &Path) -> Result<Shot, SchemaError> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    let format = match ext.as_deref() {
        Some("json") => Format::Json,
        Some("ron") => Format::Ron,
        _ => {
            return Err(SchemaError::UnsupportedExtension {
                path: path.to_path_buf(),
            });
        }
    };
    let text = std::fs::read_to_string(path).map_err(|e| SchemaError::Io {
        path: path.to_path_buf(),
        message: e.to_string(),
    })?;
    match format {
        Format::Json => parse_json(&text),
        Format::Ron => parse_ron(&text),
    }
}

/// For an unknown-field or unknown-variant error, the name of the path segment that
/// belongs to the offending key (`type` for variants of internally tagged enums).
fn trailing_segment(message: &str) -> Option<String> {
    if let Some(rest) = message.strip_prefix("unknown field `") {
        return rest.split('`').next().map(str::to_owned);
    }
    if message.starts_with("unknown variant") {
        return Some("type".to_owned());
    }
    None
}

/// Renders an error path; for an unknown field or variant the path of the enclosing
/// struct or entry is reported (the name is in the message). The last segment is dropped
/// only when it is the offending key itself (`trailing`).
fn path_string(path: &serde_path_to_error::Path, trailing: Option<String>) -> String {
    let Some(trailing) = trailing else {
        return path.to_string();
    };
    use serde_path_to_error::Segment;
    let mut segments: Vec<&Segment> = path.iter().collect();
    if matches!(segments.last(), Some(Segment::Map { key }) if *key == trailing) {
        segments.pop();
    }
    let mut out = String::new();
    for segment in segments {
        match segment {
            Segment::Seq { index } => out.push_str(&format!("[{index}]")),
            Segment::Map { key } | Segment::Enum { variant: key } => {
                if !out.is_empty() {
                    out.push('.');
                }
                out.push_str(key);
            }
            Segment::Unknown => {}
        }
    }
    if out.is_empty() { ".".to_owned() } else { out }
}

/// Builds a field error; an empty path (`.`) is the document root.
fn field_error(path: &str, message: String) -> SchemaError {
    let path = if path == "." { "" } else { path };
    SchemaError::Field {
        path: path.to_owned(),
        message,
    }
}

/// Whether a RON error is about the data (unknown, missing or mistyped field) rather
/// than malformed text.
fn is_data_error(error: &ron::Error, path: &str) -> bool {
    use ron::Error as E;
    match error {
        E::Message(_)
        | E::NoSuchStructField { .. }
        | E::NoSuchEnumVariant { .. }
        | E::MissingStructField { .. }
        | E::DuplicateStructField { .. }
        | E::InvalidValueForType { .. }
        | E::ExpectedDifferentLength { .. }
        | E::ExpectedDifferentStructName { .. } => true,
        E::ExpectedInteger
        | E::ExpectedFloat
        | E::ExpectedString
        | E::ExpectedBoolean
        | E::ExpectedChar
        | E::ExpectedOption
        | E::ExpectedMap
        | E::ExpectedArray
        | E::ExpectedUnit
        | E::ExpectedStructLike
        | E::ExpectedNamedStructLike(_)
        | E::IntegerOutOfBounds => path != ".",
        _ => false,
    }
}
