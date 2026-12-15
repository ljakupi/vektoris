//! `vektoris` command-line interface.
//!
//! Subcommands (`validate`, `preview`, `render`, `assets search`, `assets fetch`) are
//! added by their own issues; see `docs/PLAN.md`. Exit codes and the `--json` error
//! envelope are shared through [`output`].

use std::process::ExitCode;

use clap::error::ContextKind;
use clap::{CommandFactory, Parser, Subcommand};

mod output;
mod preview;
mod schema;
mod validate;

/// Vektoris: AI-first headless 3D composition, animation and previz.
#[derive(Debug, Parser)]
#[command(name = "vektoris", version, about)]
struct Cli {
    /// The subcommand to run.
    #[command(subcommand)]
    command: Command,
}

/// The subcommands of `vektoris`.
#[derive(Debug, Subcommand)]
enum Command {
    /// Print the JSON Schema of a document kind.
    Schema(schema::SchemaArgs),
    /// Validate a shot and print its diagnostics.
    Validate(validate::ValidateArgs),
    /// Render a shot's contact sheet (camera panels, plan, elevation) as PNG files.
    Preview(preview::PreviewArgs),
}

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(err) => return usage_error(&err),
    };
    let result = match &cli.command {
        Command::Schema(args) => schema::run(args),
        Command::Validate(args) => validate::run(args),
        Command::Preview(args) => preview::run(args),
    };
    match result {
        Ok(code) => code,
        Err(err) => output::report_anyhow(&err, false),
    }
}

/// Reports a clap parse error and returns its exit code.
///
/// Help and version requests go to stdout with exit 0. Real usage errors go to stderr
/// with exit 2; clap omits the usage line for some kinds (such as invalid values), so the
/// usage of the failed subcommand is added then.
#[expect(clippy::print_stderr, reason = "CLI output")]
fn usage_error(err: &clap::Error) -> ExitCode {
    if !err.use_stderr() {
        // Prints help or version text; clap's `print` only fails on a closed stream.
        return match err.print() {
            Ok(()) => ExitCode::from(output::EXIT_OK),
            Err(_) => ExitCode::from(output::EXIT_ENVIRONMENT),
        };
    }
    let text = err.to_string();
    eprint!("{text}");
    if err.get(ContextKind::Usage).is_none() {
        eprintln!("\n{}", failed_command_usage());
    }
    ExitCode::from(output::EXIT_ENVIRONMENT)
}

/// The usage of the subcommand named on the command line (first argument that names
/// one), or of the root command when there is none.
fn failed_command_usage() -> clap::builder::StyledStr {
    let mut root = Cli::command();
    // `build` propagates the binary name, so the usage reads `vektoris schema [KIND]`.
    root.build();
    let sub = std::env::args()
        .skip(1)
        .find(|arg| root.find_subcommand(arg).is_some());
    match sub {
        Some(name) => match root.find_subcommand_mut(&name) {
            Some(cmd) => cmd.render_usage(),
            None => root.render_usage(),
        },
        None => root.render_usage(),
    }
}
