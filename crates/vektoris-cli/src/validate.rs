//! `vektoris validate <SHOT> [--json] [--catalog <DIR>]`: load, build and validate a
//! shot and print its diagnostics.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::Args;

/// Arguments of `vektoris validate`.
#[derive(Debug, Args)]
pub struct ValidateArgs {
    /// Shot file (.json or .ron).
    pub shot: PathBuf,
    /// Print one JSON document instead of text.
    #[arg(long)]
    pub json: bool,
    /// Catalog directory (default: the bundled catalog).
    #[arg(long, value_name = "DIR")]
    pub catalog: Option<PathBuf>,
}

/// Validates the shot of `args` and prints the report (text or `--json` envelope).
///
/// Exit code: [`report_exit_code`] when validators ran; otherwise the code of
/// `output::report_error`.
///
/// # Errors
///
/// Failures to write output.
pub fn run(args: &ValidateArgs) -> anyhow::Result<ExitCode> {
    let _ = (&args.shot, args.json, &args.catalog);
    todo!("#33: validate the shot and print the report")
}

/// The JSON envelope for a successful validation (pure; unit-tested):
/// `{"ok": !report.has_errors(), "errors": [], "report": <Report JSON>}`.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "RED stub; used by `run` after GREEN (#33)")
)]
pub fn report_json(report: &vektoris::Report) -> serde_json::Value {
    let _ = report;
    todo!("#33: report_json")
}

/// 1 if the report has an error diagnostic, else 0.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "RED stub; used by `run` after GREEN (#33)")
)]
pub fn report_exit_code(report: &vektoris::Report) -> u8 {
    let _ = report;
    todo!("#33: report_exit_code")
}

#[cfg(test)]
mod tests;
