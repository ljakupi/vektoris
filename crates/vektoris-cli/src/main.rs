//! `vektoris` command-line interface.
//!
//! Subcommands (`validate`, `preview`, `render`, `assets search`, `assets fetch`) are
//! added by their own issues; see `docs/PLAN.md`. Exit codes and the `--json` error
//! envelope are shared through [`output`].

use std::process::ExitCode;

use clap::{Parser, Subcommand};

mod output;
mod schema;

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
    // Validate (#33), Preview (#34) are added by their issues
}

fn main() -> ExitCode {
    // RED stub: parse `Cli`, dispatch to the subcommand module, map errors through
    // `output::report_error`.
    let _ = (
        Cli::parse,
        schema::run,
        output::report_error,
        output::exit_code_for,
    );
    todo!("parse Cli and dispatch to the subcommand")
}
