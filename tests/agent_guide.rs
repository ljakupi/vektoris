//! Every shot or sequence example in the agent-facing docs must be valid, so the
//! guide cannot drift from the code. Examples are fenced blocks tagged
//! `json shot`, `ron shot`, `json sequence` or `ron sequence`.

use vektoris_testkit::paths::workspace_root;

/// Documents whose examples are validated.
const DOCS: &[&str] = &["docs/agent-guide.md"];

#[test]
fn documentation_examples_are_valid() {
    let mut failures = Vec::new();
    for doc in DOCS {
        let path = workspace_root().join(doc);
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        for example in vektoris_tests::extract_examples(&text) {
            if let Err(err) = vektoris_tests::validate_example(&example) {
                failures.push(format!(
                    "{doc}:{} ({} {}): {err}",
                    example.line, example.format, example.kind
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "invalid documentation examples:\n  {}",
        failures.join("\n  ")
    );
}

/// The part of the agent guide from the first line starting with `start` up to the next
/// line starting with `end`.
fn guide_part(start: &str, end: &str) -> String {
    let path = workspace_root().join("docs/agent-guide.md");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let lines: Vec<&str> = text
        .lines()
        .skip_while(|line| !line.starts_with(start))
        .collect();
    assert!(!lines.is_empty(), "the guide has no line `{start}...`");
    let length = lines
        .iter()
        .skip(1)
        .position(|line| line.starts_with(end))
        .map_or(lines.len(), |i| i + 1);
    lines[..length].join("\n")
}

/// The paragraphs of `text`, each on one line.
fn paragraphs(text: &str) -> Vec<String> {
    text.split("\n\n")
        .map(|p| p.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect()
}

// #127 AC6: one sentence of section 9 says that `OUTPUT_WRITE_FAILED` covers output files
// and stdout. Checked per sentence: the paragraph mentions stdout for other reasons too.
#[test]
fn guide_says_output_write_failed_covers_files_and_stdout() {
    let found = paragraphs(&guide_part("## 9.", "## ")).iter().any(|p| {
        p.split(". ").any(|sentence| {
            sentence.contains("OUTPUT_WRITE_FAILED")
                && sentence.contains("file")
                && sentence.contains("stdout")
        })
    });
    assert!(
        found,
        "section 9 needs a sentence that names `OUTPUT_WRITE_FAILED`, output files and stdout"
    );
}

// #127 AC6: the `--shading` row of `preview` names the clay colour (`CLAY_COLOR`).
#[test]
fn guide_names_the_clay_colour() {
    let preview = guide_part("**`vektoris preview", "## ");
    let row = preview
        .lines()
        .find(|line| line.starts_with("| `--shading`"))
        .expect("the preview table has a `--shading` row");
    assert!(row.contains("#b9b2a6"), "clay colour missing: {row}");
    assert!(
        !row.contains("uniform grey"),
        "clay is not a plain grey: {row}"
    );
}

// #127 AC6: the `preview` subsection says that a failed write leaves the files already
// written and that rerunning overwrites them.
#[test]
fn guide_documents_partial_preview_output() {
    let found = paragraphs(&guide_part("**`vektoris preview", "## "))
        .iter()
        .any(|p| p.contains("already written") && p.contains("overwrit"));
    assert!(
        found,
        "the preview subsection must say that a failed write keeps the files already \
         written and that rerunning overwrites them"
    );
}
