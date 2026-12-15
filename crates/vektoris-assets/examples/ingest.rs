//! Ingests a source pack: `cargo run -p vektoris-assets --example ingest -- catalog/packs/<pack>.json`.
//!
//! Reads the pack manifest, takes the source files from `catalog/staging/<pack>/` and
//! writes into `catalog/` (paths relative to the current directory, which is the
//! repository root when run through cargo from there).

#![expect(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "command-line example: reports to the terminal"
)]

use std::path::Path;
use std::process::ExitCode;

use vektoris_assets::ingest::ingest_pack;

fn main() -> ExitCode {
    let Some(manifest) = std::env::args_os().nth(1) else {
        eprintln!("usage: ingest <catalog/packs/<pack>.json>");
        return ExitCode::from(2);
    };
    let manifest = Path::new(&manifest);
    let Some(pack) = manifest.file_stem() else {
        eprintln!("manifest path {} has no file name", manifest.display());
        return ExitCode::from(2);
    };
    let staging_root = Path::new("catalog/staging").join(pack);
    match ingest_pack(manifest, &staging_root, Path::new("catalog")) {
        Ok(report) => {
            println!(
                "added {}, updated {}",
                report.added.len(),
                report.updated.len()
            );
            for id in &report.added {
                println!("  added {id}");
            }
            for id in &report.updated {
                println!("  updated {id}");
            }
            for warning in &report.warnings {
                println!("  warning: {warning}");
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("ingestion failed, nothing was written: {e}");
            ExitCode::FAILURE
        }
    }
}
