//! Helpers shared by the workspace-level tests in this package.
//!
//! The test targets live next to their data: `boundaries.rs`, `catalog.rs`,
//! `agent_guide.rs`, `e2e/main.rs` (+ `e2e/cases/`), `validators/main.rs`
//! (+ `validators/cases/`). Golden references are in `golden/`, glTF conformance
//! samples in `conformance/`.

use std::path::Path;

/// A fenced code block from a Markdown document whose info string names a
/// Vektoris document kind, for example ```` ```json shot ````.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocExample {
    /// Format: `json` or `ron`.
    pub format: String,
    /// Document kind: `shot` or `sequence`.
    pub kind: String,
    /// 1-based line of the opening fence.
    pub line: usize,
    /// Block contents without the fences.
    pub text: String,
}

/// Document kinds that are validated when they appear in documentation.
pub const VALIDATED_KINDS: &[&str] = &["shot", "sequence"];

/// Extract every fenced block whose info string is `<format> <kind>` with format
/// `json` or `ron` and kind in [`VALIDATED_KINDS`]. Other blocks are ignored.
pub fn extract_examples(markdown: &str) -> Vec<DocExample> {
    let mut examples = Vec::new();
    let mut open: Option<(String, String, usize, Vec<&str>)> = None;
    for (index, line) in markdown.lines().enumerate() {
        let trimmed = line.trim_start();
        match open.take() {
            None => {
                if let Some(info) = trimmed.strip_prefix("```") {
                    let mut words = info.split_whitespace();
                    let format = words.next().unwrap_or_default().to_owned();
                    let kind = words.next().unwrap_or_default().to_owned();
                    let wanted = matches!(format.as_str(), "json" | "ron")
                        && VALIDATED_KINDS.contains(&kind.as_str());
                    // Track every fence so closing fences of ignored blocks are not
                    // mistaken for openings; only wanted blocks are kept.
                    let tag = if wanted { format } else { String::new() };
                    open = Some((tag, kind, index + 1, Vec::new()));
                }
            }
            Some((format, kind, start, mut body)) => {
                if trimmed.starts_with("```") {
                    if !format.is_empty() {
                        examples.push(DocExample {
                            format,
                            kind,
                            line: start,
                            text: body.join("\n"),
                        });
                    }
                } else {
                    body.push(line);
                    open = Some((format, kind, start, body));
                }
            }
        }
    }
    examples
}

/// Validate one documentation example.
///
/// `shot` examples are parsed into `vektoris_schema::Shot` and checked with
/// `vektoris_schema::validate` (via `load_json` / `load_ron`), so guide examples can
/// never drift from the schema. `sequence` examples are checked for syntax only until
/// sequence files exist (Phase 6).
pub fn validate_example(example: &DocExample) -> Result<(), String> {
    if example.kind == "shot" {
        let loaded = match example.format.as_str() {
            "json" => vektoris_schema::load_json(&example.text),
            "ron" => vektoris_schema::load_ron(&example.text),
            other => return Err(format!("unsupported example format {other:?}")),
        };
        return match loaded {
            Ok(_) => Ok(()),
            Err(vektoris_schema::LoadError::Invalid(issues)) => Err(issues
                .iter()
                .map(|i| format!("{}: {} ({}); fix: {}", i.path, i.code, i.message, i.fix))
                .collect::<Vec<_>>()
                .join("; ")),
            Err(err) => Err(err.to_string()),
        };
    }
    match example.format.as_str() {
        "json" => serde_json::from_str::<serde_json::Value>(&example.text)
            .map(|_| ())
            .map_err(|e| e.to_string()),
        "ron" => ron::from_str::<ron::Value>(&example.text)
            .map(|_| ())
            .map_err(|e| e.to_string()),
        other => Err(format!("unsupported example format {other:?}")),
    }
}

/// Total size in bytes of all files under `dir`, recursively. Missing dir counts as 0.
pub fn dir_size(dir: &Path) -> std::io::Result<u64> {
    if !dir.exists() {
        return Ok(0);
    }
    let mut total = 0;
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let meta = entry.metadata()?;
        total += if meta.is_dir() {
            dir_size(&entry.path())?
        } else {
            meta.len()
        };
    }
    Ok(total)
}

#[cfg(test)]
mod tests;
