//! Object identifiers (see `docs/conventions.md`, "Naming").

use std::fmt;

const MAX_LEN: usize = 64;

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
        let s = s.into();
        match validate(&s) {
            Ok(()) => Ok(Self(s)),
            Err(reason) => Err(IdError::Invalid { input: s, reason }),
        }
    }

    /// The ID as a string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn validate(s: &str) -> Result<(), &'static str> {
    if s.is_empty() {
        return Err("must not be empty");
    }
    if s.len() > MAX_LEN {
        return Err("must be at most 64 characters");
    }
    if !s.starts_with(|c: char| c.is_ascii_lowercase()) {
        return Err("must start with a lowercase letter a-z");
    }
    if !s
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    {
        return Err("may contain only lowercase letters a-z, digits and '_'");
    }
    if s.contains("__") {
        return Err("must not contain consecutive underscores");
    }
    if s.ends_with('_') {
        return Err("must not end with an underscore");
    }
    Ok(())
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
