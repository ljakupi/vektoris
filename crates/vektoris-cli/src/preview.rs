//! `vektoris preview <SHOT> --out <DIR> [--time <S>]... [--cell-width <PX>]
//! [--shading flat|clay] [--no-labels] [--catalog <DIR>] [--json]`: render a shot's
//! contact sheet and its panels as PNG files.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::Context;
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
/// Exit code: 0 on success; the code of `output::report_error` for shot, time and GPU
/// problems (the output directory is created only after the sheet rendered); 2 with
/// `OUTPUT_WRITE_FAILED` if a file cannot be written.
///
/// # Errors
///
/// None today: every failure is reported and turned into an exit code here.
pub fn run(args: &PreviewArgs) -> anyhow::Result<ExitCode> {
    let options = vektoris::PreviewOptions {
        times_s: if args.times_s.is_empty() {
            vec![0.0]
        } else {
            args.times_s.clone()
        },
        cell_width_px: args.cell_width,
        shading: match args.shading {
            ShadingArg::Flat => vektoris::Shading::Flat,
            ShadingArg::Clay => vektoris::Shading::Clay,
        },
        labels: !args.no_labels,
        catalog: args.catalog.clone(),
    };
    let sheet = match vektoris::preview_shot(&args.shot, &options) {
        Ok(sheet) => sheet,
        Err(err) => return Ok(crate::output::report_error(&err, args.json)),
    };
    let files = output_files(&sheet, &args.out);
    if let Err(err) = write_files(&sheet, &files, &args.out) {
        return Ok(crate::output::report_anyhow(&err, args.json));
    }
    let text = if args.json {
        format!("{}\n", files_json(&files))
    } else {
        files
            .iter()
            .map(|(_, _, path)| format!("wrote {}\n", path.display()))
            .collect()
    };
    let mut stdout = std::io::stdout().lock();
    let written = stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush());
    match written {
        Ok(()) => Ok(ExitCode::from(crate::output::EXIT_OK)),
        Err(err) => {
            // Stdout is broken: report on stderr only.
            let err = anyhow::Error::new(err).context("writing the file list to stdout");
            let mut stderr = std::io::stderr().lock();
            // Nothing more can be done if stderr fails as well.
            let _ = stderr.write_all(crate::output::anyhow_error_text(&err).as_bytes());
            Ok(ExitCode::from(crate::output::EXIT_ENVIRONMENT))
        }
    }
}

/// Creates the output directory and writes the sheet and its panels to `files`.
fn write_files(
    sheet: &vektoris::ContactSheet,
    files: &[(String, Option<f64>, PathBuf)],
    out: &Path,
) -> anyhow::Result<()> {
    std::fs::create_dir_all(out)
        .with_context(|| format!("creating output directory {}", out.display()))?;
    // `files` is the sheet followed by one entry per panel, in panel order.
    let images = std::iter::once(&sheet.image).chain(sheet.panels.iter().map(|p| &p.image));
    for (image, (_, _, path)) in images.zip(files) {
        vektoris::save_png(image, path).with_context(|| format!("writing {}", path.display()))?;
    }
    Ok(())
}

/// The `--json` document `{"ok": true, "files": [...]}` for `files`.
fn files_json(files: &[(String, Option<f64>, PathBuf)]) -> serde_json::Value {
    let entries: Vec<serde_json::Value> = files
        .iter()
        .map(|(kind, time_s, path)| {
            let mut entry = serde_json::json!({
                "kind": kind,
                "path": path.to_string_lossy(),
            });
            if let (Some(t), Some(map)) = (time_s, entry.as_object_mut()) {
                map.insert("time_s".to_owned(), serde_json::json!(t));
            }
            entry
        })
        .collect();
    serde_json::json!({ "ok": true, "files": entries })
}

/// File names and kinds written for a sheet, in output order (pure; unit-tested):
/// `("contact_sheet", None, out/contact_sheet.png)`, one
/// `("camera", Some(time_s), out/camera_NN.png)` per camera panel, then
/// `("plan", None, out/plan.png)` and `("elevation", None, out/elevation.png)`.
///
/// `NN` is the camera index with at least two digits.
pub fn output_files(
    sheet: &vektoris::ContactSheet,
    out: &Path,
) -> Vec<(String, Option<f64>, PathBuf)> {
    let mut files = vec![(
        "contact_sheet".to_owned(),
        None,
        out.join("contact_sheet.png"),
    )];
    let mut camera_index = 0usize;
    for panel in &sheet.panels {
        match panel.kind {
            vektoris::PanelKind::Camera { time_s } => {
                files.push((
                    "camera".to_owned(),
                    Some(time_s),
                    out.join(format!("camera_{camera_index:02}.png")),
                ));
                camera_index += 1;
            }
            vektoris::PanelKind::Plan => {
                files.push(("plan".to_owned(), None, out.join("plan.png")));
            }
            vektoris::PanelKind::Elevation => {
                files.push(("elevation".to_owned(), None, out.join("elevation.png")));
            }
        }
    }
    files
}

#[cfg(test)]
mod tests;
