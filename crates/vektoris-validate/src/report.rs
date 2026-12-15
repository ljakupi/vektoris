//! A sorted set of diagnostics with counts, JSON and text output.

use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};

use crate::diagnostic::{Diagnostic, Severity};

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
    /// objects (lexicographically), message, `time_range.to_s` (`f64::total_cmp`), fix
    /// and details (by key, then value with `f64::total_cmp`). The order is total, so
    /// any permutation of the input gives an identical report.
    pub fn new(diagnostics: Vec<Diagnostic>) -> Self {
        let mut diagnostics = diagnostics;
        diagnostics.sort_by(|a, b| {
            a.time_range
                .from_s
                .total_cmp(&b.time_range.from_s)
                .then(a.severity.cmp(&b.severity))
                .then(a.code.cmp(b.code))
                .then_with(|| a.objects.cmp(&b.objects))
                .then_with(|| a.message.cmp(&b.message))
                .then_with(|| a.time_range.to_s.total_cmp(&b.time_range.to_s))
                .then_with(|| a.fix.cmp(&b.fix))
                .then_with(|| {
                    let mut ai = a.details.iter();
                    let mut bi = b.details.iter();
                    loop {
                        match (ai.next(), bi.next()) {
                            (None, None) => return std::cmp::Ordering::Equal,
                            (None, Some(_)) => return std::cmp::Ordering::Less,
                            (Some(_), None) => return std::cmp::Ordering::Greater,
                            (Some((ka, va)), Some((kb, vb))) => {
                                let o = ka.cmp(kb).then_with(|| va.total_cmp(vb));
                                if o.is_ne() {
                                    return o;
                                }
                            }
                        }
                    }
                })
        });
        Self { diagnostics }
    }

    /// The sorted diagnostics.
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// Number of diagnostics per severity.
    pub fn counts(&self) -> Counts {
        let mut counts = Counts::default();
        for d in &self.diagnostics {
            match d.severity {
                Severity::Error => counts.errors += 1,
                Severity::Warning => counts.warnings += 1,
                Severity::Info => counts.infos += 1,
            }
        }
        counts
    }

    /// Whether any diagnostic is an error.
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error)
    }

    /// One line per diagnostic,
    /// `{severity} {code} [{objects}] {from_s:.3}-{to_s:.3} s: {message} Fix: {fix}`,
    /// then `{e} errors, {w} warnings, {i} infos`; every line ends with `\n`.
    pub fn to_text(&self) -> String {
        let mut text = String::new();
        for d in &self.diagnostics {
            let severity = match d.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
                Severity::Info => "info",
            };
            text.push_str(&format!(
                "{severity} {} [{}] {:.3}-{:.3} s: {} Fix: {}\n",
                d.code,
                d.objects.join(", "),
                d.time_range.from_s,
                d.time_range.to_s,
                d.message,
                d.fix
            ));
        }
        let c = self.counts();
        text.push_str(&format!(
            "{} errors, {} warnings, {} infos\n",
            c.errors, c.warnings, c.infos
        ));
        text
    }
}

impl Serialize for Report {
    /// `{"diagnostics": [...], "errors": n, "warnings": n, "infos": n}`.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let c = self.counts();
        let mut map = serializer.serialize_struct("Report", 4)?;
        map.serialize_field("diagnostics", &self.diagnostics)?;
        map.serialize_field("errors", &c.errors)?;
        map.serialize_field("warnings", &c.warnings)?;
        map.serialize_field("infos", &c.infos)?;
        map.end()
    }
}
