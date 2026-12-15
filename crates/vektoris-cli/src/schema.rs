//! `vektoris schema [KIND]`: print the JSON Schema of a document kind.

use std::process::ExitCode;

use clap::{Args, ValueEnum};

/// Arguments of `vektoris schema`.
#[derive(Debug, Args)]
pub struct SchemaArgs {
    /// The document kind whose schema is printed.
    #[arg(value_enum, default_value_t = SchemaKind::Shot)]
    pub kind: SchemaKind,
}

/// Document kinds that have a JSON Schema.
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum SchemaKind {
    /// A shot file (`docs/schema/shot.schema.json`).
    Shot,
}

/// Prints the schema of `args.kind` to stdout.
///
/// # Errors
///
/// None today; the `Result` keeps the signature shared with the other subcommands.
#[expect(clippy::print_stdout, reason = "CLI output")]
pub fn run(args: &SchemaArgs) -> anyhow::Result<ExitCode> {
    match args.kind {
        SchemaKind::Shot => print!("{}", vektoris::shot_json_schema_string()),
    }
    Ok(ExitCode::from(crate::output::EXIT_OK))
}
