//! A sorted set of diagnostics with counts, JSON and text output.

use serde::{Serialize, Serializer};

use crate::diagnostic::Diagnostic;

/// Diagnostics sorted by (time, severity, code, objects, message).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Report {
    diagnostics: Vec<Diagnostic>,
}

/// Number of diagnostics per severity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct Counts {
    /// Number of errors.
    pub errors: usize,
    /// Number of warnings.
    pub warnings: usize,
    /// Number of infos.
    pub infos: usize,
}

impl Report {
    /// Sorts `diagnostics` by `time_range.from_s` (`f64::total_cmp`), severity, code,
    /// objects (lexicographically) and message.
    pub fn new(diagnostics: Vec<Diagnostic>) -> Self {
        let _ = diagnostics;
        todo!("#25: Report::new")
    }

    /// The sorted diagnostics.
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// Number of diagnostics per severity.
    pub fn counts(&self) -> Counts {
        todo!("#25: Report::counts")
    }

    /// Whether any diagnostic is an error.
    pub fn has_errors(&self) -> bool {
        todo!("#25: Report::has_errors")
    }

    /// One line per diagnostic,
    /// `{severity} {code} [{objects}] {from_s:.3}-{to_s:.3} s: {message} Fix: {fix}`,
    /// then `{e} errors, {w} warnings, {i} infos`; every line ends with `\n`.
    pub fn to_text(&self) -> String {
        todo!("#25: Report::to_text")
    }
}

impl Serialize for Report {
    /// `{"diagnostics": [...], "errors": n, "warnings": n, "infos": n}`.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let _ = serializer;
        todo!("#25: Report serialisation")
    }
}
