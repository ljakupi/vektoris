//! Structured diagnostics: a stable code, a severity, object IDs, a time range, a
//! message, a suggested fix and numeric details.

use std::collections::BTreeMap;

use serde::Serialize;

/// How serious a diagnostic is. Orders `Error < Warning < Info`, so errors sort first;
/// serialises lowercase (`"error"`, `"warning"`, `"info"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// The shot is wrong and must be fixed.
    Error,
    /// The shot is probably not what was intended.
    Warning,
    /// A notable fact; nothing to fix.
    Info,
}

/// Half-open interval `[from_s, to_s)` in seconds.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct TimeRange {
    /// Start of the interval in seconds (inclusive).
    pub from_s: f64,
    /// End of the interval in seconds (exclusive).
    pub to_s: f64,
}

/// One finding of a validator.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Diagnostic {
    /// Stable code in `SCREAMING_SNAKE_CASE`.
    pub code: &'static str,
    /// Severity.
    pub severity: Severity,
    /// Shot object IDs involved; the order is defined per code.
    pub objects: Vec<String>,
    /// Time range the finding applies to.
    pub time_range: TimeRange,
    /// What is wrong, naming objects and numbers.
    pub message: String,
    /// What to change in the shot.
    pub fix: String,
    /// Numeric facts with unit-suffixed keys, e.g. `"depth_m"` → 0.2.
    pub details: BTreeMap<&'static str, f64>,
}

impl Diagnostic {
    /// A diagnostic without details.
    pub fn new(
        code: &'static str,
        severity: Severity,
        objects: Vec<String>,
        time_range: TimeRange,
        message: impl Into<String>,
        fix: impl Into<String>,
    ) -> Self {
        let _ = (
            code,
            severity,
            objects,
            time_range,
            message.into(),
            fix.into(),
        );
        todo!("#25: Diagnostic::new")
    }

    /// Adds (or replaces) the numeric detail `key`.
    pub fn with_detail(self, key: &'static str, value: f64) -> Self {
        let _ = (key, value);
        todo!("#25: Diagnostic::with_detail")
    }
}
