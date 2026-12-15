//! `vektoris preview <SHOT> --out <DIR> [--time <S>]... [--cell-width <PX>]
//! [--shading flat|clay] [--no-labels] [--catalog <DIR>] [--json]`: render a shot's
//! contact sheet and its panels as PNG files.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, ValueEnum};

/// Arguments of `vektoris preview`.
#[derive(Debug, Args)]
pub struct PreviewArgs {
    /// Shot file (.json or .ron).
    pub shot: PathBuf,
    /// Output directory (created if missing).
    #[arg(long, value_name = "DIR")]
    pub out: PathBuf,
    /// Time of a camera panel in seconds; repeat for several panels (default: 0).
    #[arg(long = "time", value_name = "S")]
    pub times_s: Vec<f64>,
    /// Width of each panel in pixels.
    #[arg(long, default_value_t = 480)]
    pub cell_width: u32,
    /// Shading of all panels.
    #[arg(long, value_enum, default_value_t = ShadingArg::Flat)]
    pub shading: ShadingArg,
    /// Do not draw object labels on plan and elevation.
    #[arg(long)]
    pub no_labels: bool,
    /// Catalog directory (default: the bundled catalog).
    #[arg(long, value_name = "DIR")]
    pub catalog: Option<PathBuf>,
    /// Print one JSON document instead of text.
    #[arg(long)]
    pub json: bool,
}

/// Shading values of `--shading`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ShadingArg {
    /// Flat per-face colours.
    Flat,
    /// Uniform clay colour.
    Clay,
}

/// Renders the contact sheet of `args.shot` and writes `contact_sheet.png`,
/// `camera_NN.png`, `plan.png` and `elevation.png` into `args.out`.
///
/// # Errors
///
/// None expected: failures are reported and turned into an exit code here.
pub fn run(args: &PreviewArgs) -> anyhow::Result<ExitCode> {
    let _ = args;
    todo!()
}

/// File names and kinds written for a sheet, in output order (pure; unit-tested):
/// `("contact_sheet", None, out/contact_sheet.png)`, one
/// `("camera", Some(time_s), out/camera_NN.png)` per camera panel, then
/// `("plan", None, out/plan.png)` and `("elevation", None, out/elevation.png)`.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "used by `run` at GREEN; only tests call it at RED"
    )
)]
pub fn output_files(
    sheet: &vektoris::ContactSheet,
    out: &Path,
) -> Vec<(String, Option<f64>, PathBuf)> {
    let _ = (sheet, out);
    todo!()
}

#[cfg(test)]
mod tests;
