use super::*;

#[test]
fn extracts_only_tagged_vektoris_blocks() {
    let md = "intro\n```json shot\n{\"a\": 1}\n```\n```rust\nfn x() {}\n```\n```ron sequence\n(a: 1)\n```\n```json\n{}\n```\n";
    let found = extract_examples(md);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].format, "json");
    assert_eq!(found[0].kind, "shot");
    assert_eq!(found[0].line, 2);
    assert_eq!(found[0].text, "{\"a\": 1}");
    assert_eq!(found[1].format, "ron");
    assert_eq!(found[1].kind, "sequence");
}

#[test]
fn ignored_block_contents_are_not_misread_as_fences() {
    let md = "```text\n```json shot\n```\n";
    // The second line closes the `text` block; nothing is extracted.
    assert!(extract_examples(md).is_empty());
}

#[test]
fn syntax_errors_are_reported() {
    let bad = DocExample {
        format: "json".into(),
        kind: "shot".into(),
        line: 1,
        text: "{ not json".into(),
    };
    assert!(validate_example(&bad).is_err());
}
