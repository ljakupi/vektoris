//! Integration tests for issue #79: hash-pinned dependency files of catalog entries.
//!
//! The fixture is #17's palette pack (`common/palette.rs`): `models/palette.gltf` with the
//! external buffer `models/palette.bin` and the image `models/textures/palette_2x2.png`
//! (CC0-1.0, see `tests/fixtures/LICENSES.md`). It is staged and ingested into a temp
//! catalog with `ingest_pack`, as in `ingest.rs`.
//!
//! Expected SHA-256 values are computed here with `sha2::Sha256` over the staged source
//! bytes (ingestion copies byte-for-byte, #17 AC7), never taken from the code under test.
//! Dependency paths are relative to the catalog root and spelled like `entry.file`:
//! `core/<source>/<pack>/<path relative to the staging root>`.
//!
//! Resolved choices:
//! - AC2–AC4 test `verify()` on its own: the entry's `dependencies` are written into
//!   `index.json` by the test (the list AC1 requires ingestion to produce), so these tests
//!   do not depend on `ingest_pack` filling the field.
//! - AC3: deleting the `.bin` also makes the glTF unimportable; whether `verify()` then
//!   additionally reports `IMPORT_FAILED` is left open (#15 behaviour). Only the
//!   `DEPENDENCY_*` issues and the overall (entry_id, code) ordering are asserted.
//! - "Exactly one DEPENDENCY_HASH_MISMATCH" (AC2) counts issues with that code; the PNG is
//!   overwritten with non-PNG bytes, so other codes (e.g. an import failure) are not
//!   asserted either way.

#[path = "common/palette.rs"]
mod palette;

use std::path::{Path, PathBuf};

use palette::{Palette, write_palette};
use sha2::{Digest, Sha256};
use tempfile::TempDir;
use vektoris_assets::catalog::{Catalog, CatalogIndex, DependencyFile, IntegrityIssue};
use vektoris_assets::ingest::ingest_pack;

const SOURCE: &str = "khronos";
const PACK: &str = "fixture_pack";
const PACK_DIR: &str = "core/khronos/fixture_pack";
const ID: &str = "test/palette";

const GLTF_REL: &str = "models/palette.gltf";
const BIN_REL: &str = "models/palette.bin";
const PNG_REL: &str = "models/textures/palette_2x2.png";
/// The image URI as written in `palette.gltf`.
const PNG_URI: &str = "textures/palette_2x2.png";

/// Variant (see [`Setup::stage_variant`]): the PNG moved so its path sorts before the
/// `.bin`, although the glTF lists the buffer first.
const VARIANT_PNG_REL: &str = "models/a/palette_2x2.png";
const VARIANT_PNG_URI: &str = "a/palette_2x2.png";

/// Temp dirs for one ingestion: staging pack, manifest dir and catalog root.
struct Setup {
    staging: TempDir,
    manifests: TempDir,
    catalog: TempDir,
}

impl Setup {
    /// Empty staging and manifest dirs; a catalog with an empty index and `core/`.
    fn new() -> Self {
        let s = Self {
            staging: tempfile::tempdir().expect("staging dir"),
            manifests: tempfile::tempdir().expect("manifest dir"),
            catalog: tempfile::tempdir().expect("catalog dir"),
        };
        std::fs::create_dir_all(s.catalog.path().join("core")).expect("create core");
        std::fs::write(
            s.catalog.path().join("index.json"),
            "{\n  \"format_version\": 1,\n  \"entries\": []\n}\n",
        )
        .expect("write index");
        s
    }

    /// Stages #17's standard palette fixture under `models/`.
    fn stage_standard(&self) {
        write_palette(&self.staging.path().join("models"), &Palette::standard());
    }

    /// Stages the palette fixture with the PNG at `models/a/palette_2x2.png`, referenced
    /// by two image entries with the same URI (one file, so one dependency).
    fn stage_variant(&self) {
        let models = self.staging.path().join("models");
        let gltf = write_palette(&models, &Palette::standard());
        std::fs::create_dir_all(models.join("a")).expect("create a/");
        std::fs::rename(
            models.join("textures/palette_2x2.png"),
            models.join("a/palette_2x2.png"),
        )
        .expect("move png");
        std::fs::remove_dir(models.join("textures")).expect("remove textures/");
        let text = std::fs::read_to_string(&gltf).expect("read gltf");
        let old = r#""images": [ { "uri": "textures/palette_2x2.png" } ]"#;
        assert!(text.contains(old), "palette.gltf images line changed");
        let new = format!(
            r#""images": [ {{ "uri": "{VARIANT_PNG_URI}" }}, {{ "uri": "{VARIANT_PNG_URI}" }} ]"#
        );
        std::fs::write(&gltf, text.replace(old, &new)).expect("write gltf");
    }

    fn manifest(&self) -> PathBuf {
        let path = self.manifests.path().join(format!("{PACK}.json"));
        let json = format!(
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
        std::fs::write(&path, json).expect("write manifest");
        path
    }

    fn ingest(&self) {
        if let Err(e) = ingest_pack(&self.manifest(), self.staging.path(), self.catalog.path()) {
            panic!("ingest failed: {e}");
        }
    }

    fn load(&self) -> Catalog {
        match Catalog::load(self.catalog.path()) {
            Ok(c) => c,
            Err(e) => panic!("loading catalog failed: {e}"),
        }
    }

    fn index_bytes(&self) -> Vec<u8> {
        std::fs::read(self.catalog.path().join("index.json")).expect("read index.json")
    }

    /// SHA-256 (lowercase hex) of a staged file, computed independently of the crate.
    fn staged_sha(&self, rel: &str) -> String {
        sha_hex(&std::fs::read(self.staging.path().join(rel)).expect("read staged file"))
    }

    /// Absolute path of a file copied into the catalog pack directory.
    fn copied(&self, rel: &str) -> PathBuf {
        self.catalog.path().join(PACK_DIR).join(rel)
    }

    /// Rewrites `index.json`, setting the `dependencies` of entry [`ID`] to `deps`
    /// (pairs of staging-relative path and SHA-256), written as plain JSON.
    fn pin_dependencies(&self, deps: &[(&str, String)]) {
        let path = self.catalog.path().join("index.json");
        let text = std::fs::read_to_string(&path).expect("read index.json");
        let mut json: serde_json::Value = serde_json::from_str(&text).expect("index parses");
        let entries = json["entries"].as_array_mut().expect("entries array");
        let entry = entries
            .iter_mut()
            .find(|e| e["id"] == ID)
            .expect("palette entry in index");
        let list: Vec<serde_json::Value> = deps
            .iter()
            .map(|(rel, sha)| serde_json::json!({ "path": catalog_path(rel), "sha256": sha }))
            .collect();
        entry["dependencies"] = serde_json::Value::Array(list);
        let out = serde_json::to_string_pretty(&json).expect("serialise") + "\n";
        std::fs::write(&path, out).expect("write index.json");
    }

    /// The correct, complete dependency pins of the standard fixture, sorted by path.
    fn pin_standard_correctly(&self) {
        let deps = [
            (BIN_REL, self.staged_sha(BIN_REL)),
            (PNG_REL, self.staged_sha(PNG_REL)),
        ];
        self.pin_dependencies(&deps);
    }
}

fn sha_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Path relative to the catalog root of a staging-relative path.
fn catalog_path(rel: &str) -> String {
    format!("{PACK_DIR}/{rel}")
}

fn dependency_issues(issues: &[IntegrityIssue]) -> Vec<&IntegrityIssue> {
    issues
        .iter()
        .filter(|i| i.code.starts_with("DEPENDENCY_") || i.code == "UNDECLARED_DEPENDENCY")
        .collect()
}

fn assert_sorted_by_entry_then_code(issues: &[IntegrityIssue]) {
    let keys: Vec<(&str, &str)> = issues
        .iter()
        .map(|i| (i.entry_id.as_str(), i.code))
        .collect();
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!(keys, sorted, "issues sorted by entry_id, then code");
}

// AC1: ingesting the palette pack writes an entry whose `dependencies` lists the `.bin`
// and the PNG with their SHA-256 (computed here), sorted by path; `verify()` is clean.
#[test]
fn ingested_palette_entry_pins_bin_and_png_and_verifies_clean() {
    let s = Setup::new();
    s.stage_standard();
    s.ingest();

    let catalog = s.load();
    let entry = catalog.get(ID).expect("palette entry");
    let expected = vec![
        DependencyFile {
            path: catalog_path(BIN_REL),
            sha256: s.staged_sha(BIN_REL),
        },
        DependencyFile {
            path: catalog_path(PNG_REL),
            sha256: s.staged_sha(PNG_REL),
        },
    ];
    assert_eq!(entry.dependencies, expected, "dependencies of {ID}");
    // Spelled like `entry.file`: same pack-directory prefix.
    assert_eq!(entry.file, catalog_path(GLTF_REL), "entry file");

    let issues = catalog.verify();
    assert!(issues.is_empty(), "verify issues: {issues:?}");
}

// AC1 (sorted by path, no duplicates): in the variant the glTF lists the buffer first but
// the PNG path `models/a/…` sorts before `models/palette.bin`; the PNG is referenced by two
// images and appears once.
#[test]
fn ingested_dependencies_are_sorted_by_path_without_duplicates() {
    let s = Setup::new();
    s.stage_variant();
    s.ingest();

    let catalog = s.load();
    let entry = catalog.get(ID).expect("palette entry");
    let expected = vec![
        DependencyFile {
            path: catalog_path(VARIANT_PNG_REL),
            sha256: s.staged_sha(VARIANT_PNG_REL),
        },
        DependencyFile {
            path: catalog_path(BIN_REL),
            sha256: s.staged_sha(BIN_REL),
        },
    ];
    assert_eq!(entry.dependencies, expected, "dependencies of {ID}");
    let issues = catalog.verify();
    assert!(issues.is_empty(), "verify issues: {issues:?}");
}

// AC2: overwriting the copied PNG with different bytes gives exactly one
// DEPENDENCY_HASH_MISMATCH for the entry, naming the PNG path.
#[test]
fn changed_png_is_one_dependency_hash_mismatch() {
    let s = Setup::new();
    s.stage_standard();
    s.ingest();
    s.pin_standard_correctly();
    assert!(
        s.load().verify().is_empty(),
        "correctly pinned entry verifies clean"
    );

    std::fs::write(s.copied(PNG_REL), b"not the palette png").expect("overwrite png");
    let issues = s.load().verify();
    let mismatches: Vec<&IntegrityIssue> = issues
        .iter()
        .filter(|i| i.code == "DEPENDENCY_HASH_MISMATCH")
        .collect();
    assert_eq!(mismatches.len(), 1, "one hash mismatch: {issues:?}");
    assert_eq!(mismatches[0].entry_id, ID, "entry id");
    assert!(
        mismatches[0].message.contains(&catalog_path(PNG_REL)),
        "message names the PNG path: {}",
        mismatches[0].message
    );
    let deps = dependency_issues(&issues);
    assert_eq!(deps.len(), 1, "no other dependency issues: {issues:?}");
    assert_sorted_by_entry_then_code(&issues);
}

// AC3: deleting the copied `.bin` gives DEPENDENCY_MISSING naming the entry ID and the
// `.bin` path. Together with AC2's changed PNG the dependency issues are ordered by code
// (DEPENDENCY_HASH_MISMATCH < DEPENDENCY_MISSING), then path.
#[test]
fn missing_bin_is_dependency_missing_and_ordered_after_hash_mismatch() {
    let s = Setup::new();
    s.stage_standard();
    s.ingest();
    s.pin_standard_correctly();

    std::fs::remove_file(s.copied(BIN_REL)).expect("delete bin");
    let issues = s.load().verify();
    let deps = dependency_issues(&issues);
    assert_eq!(deps.len(), 1, "only the missing bin: {issues:?}");
    assert_eq!(deps[0].code, "DEPENDENCY_MISSING", "code: {issues:?}");
    assert_eq!(deps[0].entry_id, ID, "entry id");
    assert!(
        deps[0].message.contains(ID) && deps[0].message.contains(&catalog_path(BIN_REL)),
        "message names the entry ID and the .bin path: {}",
        deps[0].message
    );

    std::fs::write(s.copied(PNG_REL), b"not the palette png").expect("overwrite png");
    let issues = s.load().verify();
    let deps: Vec<(&str, bool)> = dependency_issues(&issues)
        .iter()
        .map(|i| {
            let names_png = i.message.contains(&catalog_path(PNG_REL));
            let names_bin = i.message.contains(&catalog_path(BIN_REL));
            assert!(names_png != names_bin, "names one path: {}", i.message);
            (i.code, names_png)
        })
        .collect();
    assert_eq!(
        deps,
        [
            ("DEPENDENCY_HASH_MISMATCH", true),
            ("DEPENDENCY_MISSING", false)
        ],
        "dependency issues ordered by code: {issues:?}"
    );
    assert_sorted_by_entry_then_code(&issues);
}

// AC3 (within one entry and code, ordered by dependency path): in the variant both files
// are deleted; `models/a/palette_2x2.png` sorts before `models/palette.bin` although the
// glTF lists the buffer first.
#[test]
fn missing_dependencies_are_ordered_by_path() {
    let s = Setup::new();
    s.stage_variant();
    s.ingest();
    let deps = [
        (VARIANT_PNG_REL, s.staged_sha(VARIANT_PNG_REL)),
        (BIN_REL, s.staged_sha(BIN_REL)),
    ];
    s.pin_dependencies(&deps);

    std::fs::remove_file(s.copied(BIN_REL)).expect("delete bin");
    std::fs::remove_file(s.copied(VARIANT_PNG_REL)).expect("delete png");
    let issues = s.load().verify();
    let missing: Vec<&IntegrityIssue> = issues
        .iter()
        .filter(|i| i.code == "DEPENDENCY_MISSING")
        .collect();
    assert_eq!(missing.len(), 2, "two missing dependencies: {issues:?}");
    assert!(
        missing[0].message.contains(&catalog_path(VARIANT_PNG_REL)),
        "first names the PNG: {}",
        missing[0].message
    );
    assert!(
        missing[1].message.contains(&catalog_path(BIN_REL)),
        "second names the bin: {}",
        missing[1].message
    );
    assert_sorted_by_entry_then_code(&issues);
}

// AC4: removing the PNG from the entry's `dependencies` in index.json gives
// UNDECLARED_DEPENDENCY naming the PNG's URI; nothing else is wrong with the entry.
#[test]
fn png_missing_from_dependencies_is_undeclared() {
    let s = Setup::new();
    s.stage_standard();
    s.ingest();
    s.pin_dependencies(&[(BIN_REL, s.staged_sha(BIN_REL))]);

    let issues = s.load().verify();
    assert_eq!(issues.len(), 1, "exactly one issue: {issues:?}");
    assert_eq!(issues[0].entry_id, ID, "entry id");
    assert_eq!(issues[0].code, "UNDECLARED_DEPENDENCY", "code");
    assert!(
        issues[0].message.contains(PNG_URI),
        "message names the PNG URI: {}",
        issues[0].message
    );
}

// AC5: the repository's committed index.json (no `dependencies` fields) loads, verifies
// clean as before, and re-serialises byte-identically. Regression guard named by the issue.
#[test]
fn committed_index_loads_verifies_and_reserialises_identically() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog");
    let bytes = std::fs::read(root.join("index.json")).expect("read committed index.json");
    let text = String::from_utf8(bytes).expect("UTF-8");
    assert!(
        !text.contains("\"dependencies\""),
        "committed index has none"
    );
    let catalog = match Catalog::load(&root) {
        Ok(c) => c,
        Err(e) => panic!("committed catalog does not load: {e}"),
    };
    let issues = catalog.verify();
    assert!(issues.is_empty(), "verify issues: {issues:?}");
    let out = serde_json::to_string_pretty(catalog.index()).expect("serialise") + "\n";
    assert_eq!(out, text, "re-serialised index.json");
}

// AC5: an entry without a `dependencies` field whose file references no external files
// (the self-contained BoxVertexColors.glb, values as in `catalog.rs`) loads with empty
// dependencies, verifies clean and re-serialises byte-identically (no `dependencies` key).
// Regression guard named by the issue.
#[test]
fn entry_without_dependencies_field_is_unchanged() {
    let dir = tempfile::tempdir().expect("catalog dir");
    std::fs::create_dir_all(dir.path().join("core/test")).expect("create core/test");
    std::fs::copy(
        vektoris_testkit::paths::fixture("conformance/BoxVertexColors/BoxVertexColors.glb"),
        dir.path().join("core/test/box.glb"),
    )
    .expect("copy box");
    let text = r#"{
  "format_version": 1,
  "entries": [
    {
      "id": "test/unit_box",
      "kind": "prop",
      "tags": [
        "test"
      ],
      "description": "Unit cube",
      "file": "core/test/box.glb",
      "location": "core",
      "normalize": {
        "scale": 1.0,
        "up": "+y",
        "forward": "+z",
        "offset_m": [
          -0.5,
          0.0,
          -0.5
        ]
      },
      "dimensions_m": [
        1.0,
        1.0,
        1.0
      ],
      "sha256": "9c48227f33b0ba2fbcf23b98ebf60d1c8ae0c6e6c5281e0aa3cc58affee10382",
      "license": {
        "spdx": "CC0-1.0",
        "author": "Marco Hutter",
        "source_name": "Khronos glTF-Sample-Assets",
        "source_url": "https://github.com/KhronosGroup/glTF-Sample-Assets"
      }
    }
  ]
}
"#;
    std::fs::write(dir.path().join("index.json"), text).expect("write index");
    let catalog = match Catalog::load(dir.path()) {
        Ok(c) => c,
        Err(e) => panic!("loading catalog failed: {e}"),
    };
    assert!(catalog.entries()[0].dependencies.is_empty(), "no deps");
    let issues = catalog.verify();
    assert!(issues.is_empty(), "verify issues: {issues:?}");
    let out = serde_json::to_string_pretty(catalog.index()).expect("serialise") + "\n";
    assert_eq!(out, text, "re-serialised index.json");
}

// AC6: re-running the same ingestion leaves index.json byte-identical (as in #17 AC3),
// and the written entry carries its dependencies (so the identity is not vacuous).
#[test]
fn rerun_with_dependencies_is_byte_identical() {
    let s = Setup::new();
    s.stage_standard();
    s.ingest();
    let first = s.index_bytes();
    s.ingest();
    let second = s.index_bytes();
    assert!(first == second, "index.json changed on re-run");

    let index: CatalogIndex = serde_json::from_slice(&second).expect("index parses");
    let entry = index
        .entries
        .iter()
        .find(|e| e.id == ID)
        .expect("palette entry");
    assert_eq!(
        entry.dependencies.len(),
        2,
        "re-ingested entry lists its .bin and PNG: {:?}",
        entry.dependencies
    );
}
