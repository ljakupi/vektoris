//! A closed stdout never makes the CLI panic (issue #127, AC3).
//!
//! Rust ignores SIGPIPE, so writing to a pipe without a reader returns `BrokenPipe`. The
//! CLI must turn that into exit 2 and one `OUTPUT_WRITE_FAILED` line on stderr.
//!
//! Two setups: the read end is closed right after the process started (the case of the
//! issue, a race the write may win) and before it starts (the write always fails).

use std::process::{Command, Output, Stdio};
use std::sync::{Mutex, MutexGuard, PoisonError};

use vektoris_testkit::paths::workspace_root;

/// Runs per racy case.
const RUNS: usize = 5;

/// Held while a child runs: a child started by a parallel test could otherwise inherit
/// the read end of a pipe and keep it open.
static ONE_CHILD: Mutex<()> = Mutex::new(());

fn one_child() -> MutexGuard<'static, ()> {
    ONE_CHILD.lock().unwrap_or_else(PoisonError::into_inner)
}

fn vektoris(args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_vektoris"));
    command.args(args).stderr(Stdio::piped());
    command
}

/// Runs the binary and closes the read end of its stdout right after the spawn.
fn run_closing_stdout_after_spawn(args: &[&str]) -> Output {
    let _guard = one_child();
    let mut child = vektoris(args)
        .stdout(Stdio::piped())
        .spawn()
        .expect("the vektoris binary starts");
    drop(child.stdout.take());
    child.wait_with_output().expect("the process ends")
}

/// Runs the binary with a stdout whose read end is already closed.
fn run_with_closed_stdout(args: &[&str]) -> Output {
    let _guard = one_child();
    let (reader, writer) = std::io::pipe().expect("a pipe can be created");
    drop(reader);
    vektoris(args)
        .stdout(writer)
        .spawn()
        .expect("the vektoris binary starts")
        .wait_with_output()
        .expect("the process ends")
}

fn clean_ground() -> String {
    workspace_root()
        .join("tests/validators/cases/clean_ground/shot.json")
        .to_str()
        .expect("UTF-8 test path")
        .to_owned()
}

/// Asserts that `output` is no panic and that its exit code is one of `codes`.
fn assert_no_panic(output: &Output, codes: &[i32], what: &str) {
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("panicked"), "{what}: panicked: {stderr}");
    let code = output.status.code();
    assert!(
        code.is_some_and(|c| codes.contains(&c)),
        "{what}: exit {code:?}, expected one of {codes:?}; stderr: {stderr}"
    );
}

/// Asserts exit 2 and exactly one `OUTPUT_WRITE_FAILED` line about stdout on stderr.
fn assert_reported_on_stderr(output: &Output, what: &str) {
    assert_no_panic(output, &[2], what);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(stderr.lines().count(), 1, "{what}: stderr: {stderr}");
    assert!(
        stderr.starts_with("error OUTPUT_WRITE_FAILED: ") && stderr.contains("writing to stdout"),
        "{what}: stderr: {stderr}"
    );
}

// AC3: `validate --json`, read end closed right after spawn (exit 0 if the write won).
#[test]
fn validate_json_does_not_panic_when_stdout_closes_after_spawn() {
    let shot = clean_ground();
    for run in 0..RUNS {
        let output = run_closing_stdout_after_spawn(&["validate", &shot, "--json"]);
        assert_no_panic(&output, &[0, 2], &format!("validate --json, run {run}"));
    }
}

// AC3: `schema`, read end closed right after spawn (exit 0 if the write won).
#[test]
fn schema_does_not_panic_when_stdout_closes_after_spawn() {
    for run in 0..RUNS {
        let output = run_closing_stdout_after_spawn(&["schema"]);
        assert_no_panic(&output, &[0, 2], &format!("schema, run {run}"));
    }
}

// AC3 without the race: the write of `validate` always fails, with and without `--json`.
#[test]
fn validate_reports_a_closed_stdout_on_stderr() {
    let shot = clean_ground();
    let json = run_with_closed_stdout(&["validate", &shot, "--json"]);
    assert_reported_on_stderr(&json, "validate --json");
    let text = run_with_closed_stdout(&["validate", &shot]);
    assert_reported_on_stderr(&text, "validate");
}

// AC3 without the race: the write of `schema` always fails.
#[test]
fn schema_reports_a_closed_stdout_on_stderr() {
    let output = run_with_closed_stdout(&["schema"]);
    assert_reported_on_stderr(&output, "schema");
}

// Scope of #127: `preview` uses the shared helper too (same message context).
#[test]
fn preview_reports_a_closed_stdout_on_stderr() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let out = dir.path().join("sheet");
    let out = out.to_str().expect("UTF-8 test path");
    let shot = clean_ground();
    let output = run_with_closed_stdout(&[
        "preview",
        &shot,
        "--out",
        out,
        "--cell-width",
        "64",
        "--json",
    ]);
    assert_reported_on_stderr(&output, "preview --json");
}
