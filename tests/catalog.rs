//! Catalog invariants that hold from day one: the bundled core set stays within its
//! size budget, and the index and registry files are well-formed JSON.
//! Per-entry checks (license, hash, dimensions) are added by the catalog issues.

use vektoris_testkit::paths::workspace_root;

/// Bundled core set budget. The core set is committed to plain git (no LFS),
/// so it must stay small. Raising this is a decision for the project owner.
const CORE_SET_BUDGET_BYTES: u64 = 25 * 1024 * 1024;

#[test]
fn core_set_stays_within_budget() {
    let size = vektoris_tests::dir_size(&workspace_root().join("catalog/core"))
        .expect("read catalog/core");
    assert!(
        size <= CORE_SET_BUDGET_BYTES,
        "catalog/core is {size} bytes, budget is {CORE_SET_BUDGET_BYTES} bytes"
    );
}

#[test]
fn index_and_registries_are_valid_json_with_expected_shape() {
    for (file, key) in [
        ("catalog/index.json", "entries"),
        ("catalog/registries.json", "registries"),
    ] {
        let path = workspace_root().join(file);
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let value: serde_json::Value =
            serde_json::from_str(&text).unwrap_or_else(|e| panic!("{file}: {e}"));
        assert!(
            value["format_version"].is_u64(),
            "{file}: missing integer `format_version`"
        );
        assert!(value[key].is_array(), "{file}: missing array `{key}`");
    }
}
