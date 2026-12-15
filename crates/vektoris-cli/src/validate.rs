//! `vektoris validate <SHOT> [--json] [--catalog <DIR>]`: load, build and validate a
//! shot and print its diagnostics.

use std::io::Write;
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
/// `output::report_error`. A failure to write to stdout is reported with
/// `output::report_anyhow`, as JSON when `--json` is set.
///
/// # Errors
///
/// None today: every failure is reported and turned into an exit code here.
pub fn run(args: &ValidateArgs) -> anyhow::Result<ExitCode> {
    let options = vektoris::ValidateOptions {
        catalog: args.catalog.clone(),
    };
    match vektoris::validate_shot(&args.shot, &options) {
        Ok(report) => {
            let text = if args.json {
                format!("{}\n", report_json(&report))
            } else {
                report.to_text()
            };
            let mut stdout = std::io::stdout().lock();
            let written = stdout
                .write_all(text.as_bytes())
                .and_then(|()| stdout.flush());
            match written {
                Ok(()) => Ok(ExitCode::from(report_exit_code(&report))),
                Err(err) => {
                    let err = anyhow::Error::new(err).context("writing the report to stdout");
                    Ok(crate::output::report_anyhow(&err, args.json))
                }
            }
        }
        Err(err) => Ok(crate::output::report_error(&err, args.json)),
    }
}

/// The JSON envelope for a successful validation (pure; unit-tested):
/// `{"ok": !report.has_errors(), "errors": [], "report": <Report JSON>}`.
pub fn report_json(report: &vektoris::Report) -> serde_json::Value {
    serde_json::json!({
        "ok": !report.has_errors(),
        "errors": [],
        "report": report,
    })
}

/// 1 if the report has an error diagnostic, else 0.
pub fn report_exit_code(report: &vektoris::Report) -> u8 {
    if report.has_errors() {
        crate::output::EXIT_INPUT
    } else {
        crate::output::EXIT_OK
    }
}

#[cfg(test)]
mod tests;
