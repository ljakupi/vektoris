//! Integration tests for issue #104: `Catalog::entry_path` joins the catalog root with the
//! lexically normalised `file` (`.` and `name/..` removed), so `verify()` and
//! `load_model()` read the same file that the `PATH_OUTSIDE_CATALOG` check approved; and
//! the agent guide's §6 `INVALID_NORMALIZATION` row (plus the matching `verify()` message)
//! says "finite number > 0".
//!
//! Fixtures: #17's palette pack (`common/palette.rs`, CC0-1.0, see
//! `tests/fixtures/LICENSES.md`) ingested with `ingest_pack`, then `index.json` edited, as
//! in `catalog_paths.rs` (#93). One `TempDir` per test.
//!
//! Resolved choices:
//! - AC3 compares paths by their `OsStr` (byte-exact), because `Path` equality compares
//!   components and already treats `a/./b` and `a/b` as equal.
//! - AC4 compares the `Aabb` of the model loaded through the rewritten `file` with the one
//!   loaded from the unmodified entry (same file on disk, so bit-identical bounds).

#[path = "common/palette.rs"]
mod palette;

use std::path::{Path, PathBuf};

use palette::{Palette, write_palette};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tempfile::TempDir;
use vektoris_assets::catalog::Catalog;
use vektoris_assets::ingest::ingest_pack;

const SOURCE: &str = "khronos";
const PACK: &str = "fixture_pack";
const PACK_DIR: &str = "core/khronos/fixture_pack";
const ID: &str = "test/palette";

const GLTF_REL: &str = "models/palette.gltf";
const BIN_REL: &str = "models/palette.bin";
const PNG_REL: &str = "models/textures/palette_2x2.png";

/// `<dir>` of the ingested entry's `file` (`<dir>/<name>`), relative to the catalog root.
const ENTRY_DIR: &str = "core/khronos/fixture_pack/models";
/// `<name>` of the ingested entry's `file`.
const ENTRY_NAME: &str = "palette.gltf";

/// One temp dir with `staging/`, `manifests/` and the catalog root `catalog/`.
struct Setup {
    base: TempDir,
}

impl Setup {
    /// A catalog with the ingested standard palette pack, dependencies pinned correctly.
    /// Asserts that it verifies clean and that its `file` is `<ENTRY_DIR>/<ENTRY_NAME>`.
    fn palette() -> Self {
        let s = Self {
            base: tempfile::tempdir().expect("base dir"),
        };
        for dir in ["staging", "manifests", "catalog/core"] {
            std::fs::create_dir_all(s.base.path().join(dir)).expect("create dir");
        }
        std::fs::write(
            s.root().join("index.json"),
            "{\n  \"format_version\": 1,\n  \"entries\": []\n}\n",
        )
        .expect("write index");
        write_palette(&s.staging().join("models"), &Palette::standard());
        let manifest = s.base.path().join("manifests").join(format!("{PACK}.json"));
        let text = format!(
            r#"{{
  "pack": "{PACK}",
  "source": "{SOURCE}",
  "license": {{
    "spdx": "CC0-1.0",
    "author": "Vektoris",
    "source_name": "Vektoris test fixtures",
    "source_url": "https://example.invalid"
  }},
  "normalize": {{ "scale": 1.0, "up": "+y", "forward": "+z" }},
  "files": [
    {{ "path": "{GLTF_REL}", "id": "{ID}", "tags": ["test"], "description": "Palette quads" }}
  ]
}}
"#
        );
        std::fs::write(&manifest, text).expect("write manifest");
        if let Err(e) = ingest_pack(&manifest, &s.staging(), &s.root()) {
            panic!("ingest failed: {e}");
        }
        let bin_sha = s.staged_sha(BIN_REL);
        let png_sha = s.staged_sha(PNG_REL);
        s.edit_entry(|e| {
            e["dependencies"] = json!([
                { "path": format!("{PACK_DIR}/{BIN_REL}"), "sha256": bin_sha },
                { "path": format!("{PACK_DIR}/{PNG_REL}"), "sha256": png_sha },
            ]);
        });
        let catalog = s.load();
        let entry = catalog.get(ID).expect("ingested entry");
        assert_eq!(
            entry.file,
            format!("{ENTRY_DIR}/{ENTRY_NAME}"),
            "ingested file path"
        );
        let issues = catalog.verify();
        assert!(issues.is_empty(), "fixture verifies clean: {issues:?}");
        s
    }

    fn root(&self) -> PathBuf {
        self.base.path().join("catalog")
    }

    fn staging(&self) -> PathBuf {
        self.base.path().join("staging")
    }

    fn load(&self) -> Catalog {
        match Catalog::load(&self.root()) {
            Ok(c) => c,
            Err(e) => panic!("loading catalog failed: {e}"),
        }
    }

    fn staged_sha(&self, rel: &str) -> String {
        sha_hex(&std::fs::read(self.staging().join(rel)).expect("read staged file"))
    }

    /// Rewrites `index.json`, applying `edit` to the entry [`ID`].
    fn edit_entry(&self, edit: impl FnOnce(&mut Value)) {
        let path = self.root().join("index.json");
        let text = std::fs::read_to_string(&path).expect("read index.json");
        let mut index: Value = serde_json::from_str(&text).expect("index parses");
        let entry = index["entries"]
            .as_array_mut()
            .expect("entries array")
            .iter_mut()
            .find(|e| e["id"] == ID)
            .expect("entry in index");
        edit(entry);
        let out = serde_json::to_string_pretty(&index).expect("serialise") + "\n";
        std::fs::write(&path, out).expect("write index.json");
    }

    /// Rewrites the entry's `file` to `file`.
    fn set_file(&self, file: &str) {
        self.edit_entry(|e| e["file"] = json!(file));
    }
}

fn sha_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// `<dir>/missing_subdir/../<name>` (AC1).
fn via_missing_subdir() -> String {
    format!("{ENTRY_DIR}/missing_subdir/../{ENTRY_NAME}")
}

/// `<dir>/./<name>` (AC2).
fn with_inner_dot() -> String {
    format!("{ENTRY_DIR}/./{ENTRY_NAME}")
}

/// `./<dir>/<name>` (AC2).
fn with_leading_dot() -> String {
    format!("./{ENTRY_DIR}/{ENTRY_NAME}")
}

// AC1: `file` = `<dir>/missing_subdir/../<name>` with no `<dir>/missing_subdir/` on disk
// verifies clean (no MISSING_FILE, DEPENDENCY_* or UNDECLARED_DEPENDENCY).
#[test]
fn file_through_missing_subdir_verifies_clean() {
    let s = Setup::palette();
    let missing = s.root().join(ENTRY_DIR).join("missing_subdir");
    assert!(!missing.exists(), "missing_subdir must not exist");
    s.set_file(&via_missing_subdir());
    let issues = s.load().verify();
    assert_eq!(issues, [], "file {:?}", via_missing_subdir());
}

// AC2: `<dir>/./<name>` and `./<dir>/<name>` also verify clean.
#[test]
fn dotted_file_spellings_verify_clean() {
    for file in [with_inner_dot(), with_leading_dot()] {
        let s = Setup::palette();
        s.set_file(&file);
        let issues = s.load().verify();
        assert_eq!(issues, [], "file {file:?}");
    }
}

// AC3: `entry_path` returns exactly `root.join("<dir>/<name>")` (byte-exact) for the three
// spellings of AC1–AC2.
#[test]
fn entry_path_normalises_relative_spellings() {
    let s = Setup::palette();
    let expected = s.root().join(format!("{ENTRY_DIR}/{ENTRY_NAME}"));
    for file in [via_missing_subdir(), with_inner_dot(), with_leading_dot()] {
        s.set_file(&file);
        let catalog = s.load();
        let entry = catalog.get(ID).expect("entry");
        assert_eq!(entry.file, file, "index rewrite applied");
        let path = catalog.entry_path(entry);
        assert_eq!(
            path.as_os_str(),
            expected.as_os_str(),
            "entry_path for file {file:?}"
        );
    }
}

// AC3: for a `file` that `normalize_relative` rejects ("../outside.gltf", an absolute
// path), `entry_path` returns `root.join(file)` unchanged.
#[test]
fn entry_path_keeps_rejected_files_unchanged() {
    let s = Setup::palette();
    let absolute = s.base.path().join("elsewhere").join("model.gltf");
    assert!(absolute.is_absolute(), "temp path is absolute");
    let absolute = absolute.to_str().expect("UTF-8 temp path").to_string();
    for file in ["../outside.gltf".to_string(), absolute] {
        s.set_file(&file);
        let catalog = s.load();
        let entry = catalog.get(ID).expect("entry");
        let expected = s.root().join(&file);
        let path = catalog.entry_path(entry);
        assert_eq!(
            path.as_os_str(),
            expected.as_os_str(),
            "entry_path for rejected file {file:?}"
        );
    }
}

// AC4: `load_model` succeeds for the AC1 entry and gives the same bounds as for the
// unmodified entry.
#[test]
fn load_model_through_missing_subdir_matches_unmodified() {
    let s = Setup::palette();
    let original = match s.load().load_model(ID) {
        Ok(m) => m,
        Err(e) => panic!("unmodified entry loads: {e}"),
    };
    let original_bounds = original.bounds().expect("palette model has bounds");

    s.set_file(&via_missing_subdir());
    let rewritten = match s.load().load_model(ID) {
        Ok(m) => m,
        Err(e) => panic!("entry with file {:?} loads: {e}", via_missing_subdir()),
    };
    assert_eq!(
        rewritten.bounds(),
        Some(original_bounds),
        "bounds match the unmodified entry"
    );
}

/// The §6 table row of `docs/agent-guide.md` that starts with `` | `code` | ``.
fn guide_section_6_row(code: &str) -> String {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let guide = std::fs::read_to_string(manifest.join("../../docs/agent-guide.md"))
        .expect("read agent guide");
    let start = guide.find("\n## 6.").expect("guide has §6");
    let end = guide[start..]
        .find("\n## 7.")
        .map_or(guide.len(), |n| start + n);
    let prefix = format!("| `{code}` |");
    let rows: Vec<&str> = guide[start..end]
        .lines()
        .filter(|l| l.trim_start().starts_with(&prefix))
        .collect();
    assert_eq!(rows.len(), 1, "exactly one §6 row for {code}: {rows:?}");
    rows[0].to_string()
}

// AC6: the guide's §6 `INVALID_NORMALIZATION` row contains the exact sentence.
#[test]
fn agent_guide_invalid_normalization_row_is_clarified() {
    let row = guide_section_6_row("INVALID_NORMALIZATION");
    assert!(
        row.contains("Scale is not a finite number > 0, or up/forward are parallel."),
        "row: {row}"
    );
}

// AC6 (scope: "Make the `verify()` message match"): a scale of 0 gives an
// INVALID_NORMALIZATION issue with the message from the issue.
#[test]
fn invalid_normalization_message_matches_guide() {
    let s = Setup::palette();
    s.edit_entry(|e| e["normalize"]["scale"] = json!(0.0));
    let issues = s.load().verify();
    let normalization: Vec<_> = issues
        .iter()
        .filter(|i| i.code == "INVALID_NORMALIZATION")
        .collect();
    assert_eq!(
        normalization.len(),
        1,
        "one normalisation issue: {issues:?}"
    );
    assert_eq!(
        normalization[0].message,
        format!(
            "entry {ID:?}: scale must be a finite number > 0 and up/forward must not be parallel"
        ),
        "message"
    );
}
