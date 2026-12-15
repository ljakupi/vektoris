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
    envelope(&serde_json::json!(err.report()))
}

/// Serialises the envelope `{"ok": false, "errors": errors}`.
fn envelope(errors: &serde_json::Value) -> String {
    serde_json::json!({ "ok": false, "errors": errors }).to_string()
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

/// The `--json` envelope for a CLI-level failure `err`, with the code `OUTPUT_WRITE_FAILED`.
pub fn anyhow_error_json(err: &anyhow::Error) -> String {
    envelope(&serde_json::json!([{
        "code": ANYHOW_CODE,
        "message": format!("{err:#}"),
        "details": {},
    }]))
}

/// The plain-text line for a CLI-level failure `err`.
pub fn anyhow_error_text(err: &anyhow::Error) -> String {
    format!("error {ANYHOW_CODE}: {err:#}\n")
}

/// Error code of CLI-level failures.
const ANYHOW_CODE: &str = "OUTPUT_WRITE_FAILED";

/// Reports a CLI-level failure and returns [`EXIT_ENVIRONMENT`].
///
/// For failures to write output files only: it always uses the code `OUTPUT_WRITE_FAILED`.
/// Failures to write to stdout go through [`write_stdout`], which never writes to stdout.
#[expect(clippy::print_stdout, clippy::print_stderr, reason = "CLI output")]
pub fn report_anyhow(err: &anyhow::Error, json: bool) -> ExitCode {
    if json {
        println!("{}", anyhow_error_json(err));
    } else {
        eprint!("{}", anyhow_error_text(err));
    }
    ExitCode::from(EXIT_ENVIRONMENT)
}

/// Writes `text` to `out` and flushes it. Returns [`EXIT_OK`] on success.
///
/// If the write fails, writes one `error OUTPUT_WRITE_FAILED: …` line to `err_out`
/// (a failure there is ignored) and returns [`EXIT_ENVIRONMENT`]. Never writes the
/// error to `out`, also with `--json`: a broken stdout cannot carry the envelope.
pub fn write_stdout(
    text: &str,
    out: &mut dyn std::io::Write,
    err_out: &mut dyn std::io::Write,
) -> ExitCode {
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Ok(()) => ExitCode::from(EXIT_OK),
        Err(err) => {
            let err = anyhow::Error::new(err).context("writing to stdout");
            // Nothing more can be done if stderr fails as well.
            let _ = err_out.write_all(anyhow_error_text(&err).as_bytes());
            ExitCode::from(EXIT_ENVIRONMENT)
        }
    }
}

#[cfg(test)]
mod tests;
