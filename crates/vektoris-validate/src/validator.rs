//! The validator trait and running a set of validators.

use crate::context::ValidationContext;
use crate::diagnostic::Diagnostic;
use crate::report::Report;

/// A spatial check that reports problems as diagnostics.
pub trait Validator {
    /// Stable snake_case name, e.g. `"framing"`.
    fn name(&self) -> &'static str;
    /// Every code this validator can emit (documented in `docs/agent-guide.md` §8.2).
    fn codes(&self) -> &'static [&'static str];
    /// Appends this validator's diagnostics for `ctx` to `out`, in any order.
    fn check(&self, ctx: &ValidationContext<'_>, out: &mut Vec<Diagnostic>);
}

/// Runs every validator on `ctx` and returns one sorted report.
pub fn run_validators(ctx: &ValidationContext<'_>, validators: &[Box<dyn Validator>]) -> Report {
    let mut out = Vec::new();
    for validator in validators {
        validator.check(ctx, &mut out);
    }
    Report::new(out)
}
