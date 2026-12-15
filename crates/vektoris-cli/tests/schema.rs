//! `vektoris schema` and the CLI structure (issue #35, AC1–AC4).
//!
//! Runs the real binary. Expected stdout is the committed
//! `docs/schema/shot.schema.json` (#14) and `vektoris::shot_json_schema_string()`;
//! expected exit codes are the issue's (0 success, 2 clap usage error).

use std::process::{Command, Output};

use vektoris_testkit::paths::workspace_root;

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_vektoris"))
        .args(args)
        .output()
        .expect("the vektoris binary starts")
}

fn committed_schema() -> String {
    let path = workspace_root().join("docs/schema/shot.schema.json");
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout is UTF-8")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn assert_prints_schema(args: &[&str]) {
    let output = run(args);
    assert_eq!(
        output.status.code(),
        Some(0),
        "`vektoris {}` exit status; stderr: {}",
        args.join(" "),
        stderr(&output)
    );
    let out = stdout(&output);
    // Byte-equal, including the single trailing newline.
    assert_eq!(
        out,
        committed_schema(),
        "stdout vs docs/schema/shot.schema.json"
    );
    assert_eq!(
        out,
        vektoris::shot_json_schema_string(),
        "stdout vs shot_json_schema_string()"
    );
    assert!(out.ends_with("}\n") && !out.ends_with("\n\n"));
}

// AC1: `vektoris schema` (default kind) prints the shot schema and exits 0.
#[test]
fn schema_default_prints_shot_schema() {
    assert_prints_schema(&["schema"]);
}

// AC1: `vektoris schema shot` prints the shot schema and exits 0.
#[test]
fn schema_shot_prints_shot_schema() {
    assert_prints_schema(&["schema", "shot"]);
}

// AC2: `vektoris schema sequence` is rejected by clap: exit 2, usage error on stderr,
// nothing on stdout.
#[test]
fn schema_sequence_is_a_usage_error() {
    let output = run(&["schema", "sequence"]);
    assert_eq!(output.status.code(), Some(2), "stderr: {}", stderr(&output));
    assert!(output.stdout.is_empty(), "stdout: {}", stdout(&output));
    let err = stderr(&output);
    assert!(err.contains("error:"), "stderr: {err}");
    assert!(err.contains("sequence"), "stderr: {err}");
    assert!(err.contains("Usage"), "stderr: {err}");
}

// AC3: `vektoris --help` lists the `schema` subcommand.
#[test]
fn help_lists_schema_subcommand() {
    let output = run(&["--help"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(
        out.lines().any(|l| l.trim_start().starts_with("schema")),
        "--help output: {out}"
    );
}

// AC3: `vektoris schema --help` exits 0 and documents the `shot` kind.
#[test]
fn schema_help_exits_0() {
    let output = run(&["schema", "--help"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let out = stdout(&output);
    assert!(out.contains("shot"), "schema --help output: {out}");
}

// AC4: `vektoris` without a subcommand is a clap usage error (exit 2).
#[test]
fn no_subcommand_is_a_usage_error() {
    let output = run(&[]);
    assert_eq!(output.status.code(), Some(2), "stderr: {}", stderr(&output));
    assert!(output.stdout.is_empty(), "stdout: {}", stdout(&output));
    assert!(
        stderr(&output).contains("Usage"),
        "stderr: {}",
        stderr(&output)
    );
}
