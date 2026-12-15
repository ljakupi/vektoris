//! Semantic validation of parsed shots: stable error codes with field paths and fixes.

use std::path::Path;

use serde::Serialize;

use crate::error::SchemaError;
use crate::shot::Shot;
use crate::valid_shot::ValidShot;

/// One semantic problem in a shot file.
///
/// Issues are ordered by `path`, then `code` (the derived order).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct SchemaIssue {
    /// Field path, for example `set[1].size_m`; the entry path (for example `set[1]`)
    /// for problems that involve several fields of one entry.
    pub path: String,
    /// Stable error code in `SCREAMING_SNAKE_CASE`, for example `DUPLICATE_ID`.
    pub code: &'static str,
    /// What is wrong.
    pub message: String,
    /// How to fix it.
    pub fix: String,
}

/// Checks a parsed shot against the semantic rules and collects every problem.
///
/// # Errors
/// All issues found, sorted by path then code.
pub fn validate(shot: &Shot) -> Result<ValidShot, Vec<SchemaIssue>> {
    let _ = shot;
    todo!("RED #13: validate")
}

/// Error from loading a shot: parsing or semantic validation failed.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    /// The text could not be parsed into a shot.
    #[error(transparent)]
    Schema(#[from] SchemaError),
    /// The shot parsed but violates semantic rules.
    #[error("shot has {} schema issue(s)", .0.len())]
    Invalid(Vec<SchemaIssue>),
}

/// Parses JSON text and validates the shot.
///
/// # Errors
/// [`LoadError::Schema`] for parse errors, [`LoadError::Invalid`] for semantic issues.
pub fn load_json(text: &str) -> Result<ValidShot, LoadError> {
    let _ = text;
    todo!("RED #13: load_json")
}

/// Parses RON text and validates the shot.
///
/// # Errors
/// [`LoadError::Schema`] for parse errors, [`LoadError::Invalid`] for semantic issues.
pub fn load_ron(text: &str) -> Result<ValidShot, LoadError> {
    let _ = text;
    todo!("RED #13: load_ron")
}

/// Reads a `.json` or `.ron` shot file, parses and validates it.
///
/// # Errors
/// [`LoadError::Schema`] for read, extension or parse errors, [`LoadError::Invalid`] for
/// semantic issues.
pub fn load_path(path: &Path) -> Result<ValidShot, LoadError> {
    let _ = path;
    todo!("RED #13: load_path")
}
