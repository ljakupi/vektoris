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
