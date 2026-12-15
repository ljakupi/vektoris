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
    let _ = err;
    todo!("Render -> EXIT_ENVIRONMENT, else EXIT_INPUT")
}

/// The `--json` error envelope `{"ok": false, "errors": [ErrorReport, …]}` for `err`,
/// as one JSON document.
pub fn error_json(err: &vektoris::Error) -> String {
    let _ = err;
    todo!("build the JSON error envelope")
}

/// The plain-text error output for `err`: one line `error {code}: {message}` per report.
pub fn error_text(err: &vektoris::Error) -> String {
    let _ = err;
    todo!("one line per report")
}

/// Prints `err` (JSON envelope on stdout with `json`, text lines on stderr otherwise)
/// and returns its exit code.
pub fn report_error(err: &vektoris::Error, json: bool) -> ExitCode {
    let _ = (
        err,
        json,
        error_json,
        error_text,
        EXIT_OK,
        EXIT_INPUT,
        EXIT_ENVIRONMENT,
    );
    todo!("print error_json or error_text and return exit_code_for(err)")
}

#[cfg(test)]
mod tests;
