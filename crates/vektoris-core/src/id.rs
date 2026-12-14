//! Object identifiers (see `docs/conventions.md`, "Naming").

use std::fmt;

/// A validated `snake_case` object ID: `^[a-z][a-z0-9_]*$`, at most 64 characters, no
/// `"__"` and no trailing `"_"`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ObjectId(String);

impl ObjectId {
    /// Validates and wraps an ID.
    ///
    /// # Errors
    /// [`IdError::Invalid`] with a reason if `s` is not a valid `snake_case` ID.
    pub fn new(s: impl Into<String>) -> Result<Self, IdError> {
        let _ = s.into();
        todo!()
    }

    /// The ID as a string slice.
    pub fn as_str(&self) -> &str {
        todo!()
    }
}

impl fmt::Display for ObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let _ = f;
        todo!()
    }
}

/// Errors from ID validation.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum IdError {
    /// The input is not a valid `snake_case` ID.
    #[error("invalid object id {input:?}: {reason}")]
    Invalid {
        /// The rejected input.
        input: String,
        /// Why it was rejected.
        reason: &'static str,
    },
}

#[cfg(test)]
mod tests;
