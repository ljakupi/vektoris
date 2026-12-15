//! Guide sync for validator codes (issue #98, AC6): every code a registered validator can
//! emit (`Validator::codes()` of `default_validators()`) appears in backticks in §8.2
//! "Spatial validators" of `docs/agent-guide.md`, and §8.2 has the code table header that
//! the validator issues (#26–#31) add rows to.
//!
//! This test lives in `vektoris-validate` (not in the `tests/validators` harness) because
//! the `vektoris-tests` package has no dependency on `vektoris-validate` and #98 adds none,
//! and the facade does not re-export `default_validators`.

use std::path::PathBuf;

use vektoris_validate::default_validators;

/// The lines of §8.2 of the agent guide, without its heading.
fn section_8_2() -> Vec<String> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/agent-guide.md");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    let lines: Vec<&str> = text.lines().collect();
    let start = lines
        .iter()
        .position(|l| l.starts_with("### 8.2"))
        .expect("docs/agent-guide.md has a `### 8.2` heading");
    let end = lines[start + 1..]
        .iter()
        .position(|l| l.starts_with("## ") || l.starts_with("### "))
        .map_or(lines.len(), |i| start + 1 + i);
    lines[start + 1..end]
        .iter()
        .map(|l| (*l).to_owned())
        .collect()
}

// AC6: every code of every registered validator is documented in backticks in §8.2.
#[test]
fn every_registered_code_is_in_guide_section_8_2() {
    let section = section_8_2().join("\n");
    let mut missing = Vec::new();
    for validator in default_validators() {
        for code in validator.codes() {
            if !section.contains(&format!("`{code}`")) {
                missing.push(format!("{} ({})", code, validator.name()));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "validator codes missing from guide §8.2: {missing:?}"
    );
}

// AC6 / Docs impact: §8.2 replaces its "Not yet available" note and has the code table
// header `| Code | Validator | Severity | Meaning | How to fix |`.
#[test]
fn guide_section_8_2_has_the_code_table() {
    let section = section_8_2();
    assert!(
        section
            .iter()
            .any(|l| l.trim() == "| Code | Validator | Severity | Meaning | How to fix |"),
        "guide §8.2 needs the table header `| Code | Validator | Severity | Meaning | How to fix |`"
    );
    assert!(
        !section.iter().any(|l| l.contains("Not yet available")),
        "guide §8.2 still has its \"Not yet available\" note"
    );
}
