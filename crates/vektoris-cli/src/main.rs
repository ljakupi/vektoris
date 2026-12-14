//! `vektoris` command-line interface.
//!
//! Subcommands (`validate`, `preview`, `render`, `assets search`, `assets fetch`,
//! `schema`) are added by their own issues; see `docs/PLAN.md`.

use clap::Parser;

/// Vektoris: AI-first headless 3D composition, animation and previz.
#[derive(Debug, Parser)]
#[command(name = "vektoris", version, about)]
struct Cli {}

fn main() {
    let _cli = Cli::parse();
}
