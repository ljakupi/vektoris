//! Schema parsing errors.

use std::path::PathBuf;

/// Source format of a shot file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// JSON.
    Json,
    /// RON (Rusty Object Notation).
    Ron,
}

/// Error from parsing a shot file.
#[derive(Debug, thiserror::Error)]
pub enum SchemaError {
    /// The text is not well-formed JSON or RON.
    #[error("{format:?} syntax error at line {line}, column {column}: {message}")]
    Syntax {
        /// Format being parsed.
        format: Format,
        /// 1-based line of the error.
        line: usize,
        /// 1-based column of the error.
        column: usize,
        /// Parser message.
        message: String,
    },
    /// A field is unknown, missing or has the wrong type or value.
    #[error("{path}: {message}")]
    Field {
        /// Field path, for example `set[1].position_m`.
        path: String,
        /// What is wrong with the field.
        message: String,
    },
    /// The file extension is neither `.json` nor `.ron`.
    #[error("unsupported shot file extension: {}", path.display())]
    UnsupportedExtension {
        /// Path of the file.
        path: PathBuf,
    },
    /// The file could not be read.
    #[error("cannot read {}: {message}", path.display())]
    Io {
        /// Path of the file.
        path: PathBuf,
        /// I/O error message.
        message: String,
    },
}
