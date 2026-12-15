//! Shared CLI output: exit codes and the `--json` error envelope.
//!
//! Exit codes: [`EXIT_OK`] on success, [`EXIT_INPUT`] for problems in the input the
//! agent must fix, [`EXIT_ENVIRONMENT`] for usage errors (clap) and environment
//! failures (no GPU, output files that cannot be written).

use std::process::ExitCode;

/// Success.
pub const EXIT_OK: u8 = 0;
/// The input has problems the agent must fix (any `vektoris::Error` except `Render`).
pub const EXIT_INPUT: u8 = 1;
/// Usage errors and environment failures (`vektoris::Error::Render`, output writes).
pub const EXIT_ENVIRONMENT: u8 = 2;

/// The exit code for `err`: [`EXIT_ENVIRONMENT`] for `Error::Render`, else [`EXIT_INPUT`].
pub fn exit_code_for(err: &vektoris::Error) -> ExitCode {
    match err {
        vektoris::Error::Render(_) => ExitCode::from(EXIT_ENVIRONMENT),
        _ => ExitCode::from(EXIT_INPUT),
    }
}

/// The `--json` error envelope `{"ok": false, "errors": [ErrorReport, …]}` for `err`,
/// as one JSON document.
pub fn error_json(err: &vektoris::Error) -> String {
    envelope(&err.report())
}

/// Serialises the envelope for `reports`.
fn envelope(reports: &[vektoris::ErrorReport]) -> String {
    let value = serde_json::json!({ "ok": false, "errors": reports });
    value.to_string()
}

/// The plain-text error output for `err`: one line `error {code}: {message}` per report.
pub fn error_text(err: &vektoris::Error) -> String {
    err.report()
        .iter()
        .map(|r| format!("error {}: {}\n", r.code, r.message))
        .collect()
}

/// Prints `err` (JSON envelope on stdout with `json`, text lines on stderr otherwise)
/// and returns its exit code.
#[expect(clippy::print_stdout, clippy::print_stderr, reason = "CLI output")]
pub fn report_error(err: &vektoris::Error, json: bool) -> ExitCode {
    if json {
        println!("{}", error_json(err));
    } else {
        eprint!("{}", error_text(err));
    }
    exit_code_for(err)
}

/// Reports a CLI-level failure (for example a file that cannot be written) with the code
/// `OUTPUT_WRITE_FAILED`, in the same envelope, and returns [`EXIT_ENVIRONMENT`].
#[expect(clippy::print_stdout, clippy::print_stderr, reason = "CLI output")]
pub fn report_anyhow(err: &anyhow::Error, json: bool) -> ExitCode {
    let message = format!("{err:#}");
    if json {
        let value = serde_json::json!({
            "ok": false,
            "errors": [{
                "code": "OUTPUT_WRITE_FAILED",
                "message": message,
                "details": {},
            }],
        });
        println!("{value}");
    } else {
        eprintln!("error OUTPUT_WRITE_FAILED: {message}");
    }
    ExitCode::from(EXIT_ENVIRONMENT)
}

#[cfg(test)]
mod tests;
