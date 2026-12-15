//! Integration tests for issue #93: `Catalog::verify()` confines entry and dependency
//! paths to the catalog root (`PATH_OUTSIDE_CATALOG`), reports glTF URIs that resolve
//! outside the root as `UNDECLARED_DEPENDENCY`, orders `UNDECLARED_DEPENDENCY` issues by
//! raw URI, and the agent guide's §6 lists every integrity code.
//!
//! Fixtures: #17's palette pack (`common/palette.rs`, CC0-1.0, see
//! `tests/fixtures/LICENSES.md`) ingested with `ingest_pack` as in `dependency_hashes.rs`
//! (#79), and small hand-written catalogs. Every test works in one `TempDir` (`base`)
//! holding `staging/`, `manifests/` and the catalog root `catalog/`, so `../x` relative to
//! the catalog root is `base/x`, a path the test owns.
//!
//! Expected SHA-256 values are computed here with `sha2::Sha256`, never by the code under
//! test.
//!
//! Resolved choices:
//! - "Exactly one issue for that entry" (AC1, AC2) is checked on the whole result: the
//!   ingested palette entry is otherwise clean, so `verify()` must return only
//!   `PATH_OUTSIDE_CATALOG`.
//! - "The outside file is never read" (AC1, AC2) is checked by comparing results with the
//!   outside file absent, holding garbage bytes, and holding a byte-exact copy of the
//!   entry's glTF (whose hash matches the index); any read would change one of them.
//! - AC4/AC5 assert only on `UNDECLARED_DEPENDENCY` issues (the test plan allows it).
//! - AC4's message must name the raw URI and say "outside" (the issue: "says it resolves
//!   outside the catalog root").

#[path = "common/palette.rs"]
mod palette;

use std::path::{Path, PathBuf};

use palette::{Palette, palette_png, write_palette};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tempfile::TempDir;
use vektoris_assets::catalog::{Catalog, IntegrityIssue};
use vektoris_assets::ingest::ingest_pack;

const SOURCE: &str = "khronos";
const PACK: &str = "fixture_pack";
const PACK_DIR: &str = "core/khronos/fixture_pack";
const ID: &str = "test/palette";

const GLTF_REL: &str = "models/palette.gltf";
const BIN_REL: &str = "models/palette.bin";
const PNG_REL: &str = "models/textures/palette_2x2.png";

const PATH_OUTSIDE: &str = "PATH_OUTSIDE_CATALOG";

/// One temp dir with `staging/`, `manifests/` and the catalog root `catalog/`.
struct Setup {
    base: TempDir,
}

impl Setup {
    /// Empty staging and manifest dirs; a catalog with an empty index and `core/`.
    fn new() -> Self {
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
        s
    }

    /// A catalog with the ingested standard palette pack, dependencies pinned correctly.
    /// Asserts that it verifies clean, so later issues come from the test's edit alone.
    fn palette() -> Self {
        let s = Self::new();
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
        s.edit_entry(ID, |e| {
            e["dependencies"] = json!([
                { "path": catalog_path(BIN_REL), "sha256": bin_sha },
                { "path": catalog_path(PNG_REL), "sha256": png_sha },
            ]);
        });
        let issues = s.load().verify();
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

    /// Absolute path of a file copied into the catalog pack directory.
    fn copied(&self, rel: &str) -> PathBuf {
        self.root().join(PACK_DIR).join(rel)
    }

    /// Rewrites `index.json`, applying `edit` to the entry with ID `id`.
    fn edit_entry(&self, id: &str, edit: impl FnOnce(&mut Value)) {
        let path = self.root().join("index.json");
        let text = std::fs::read_to_string(&path).expect("read index.json");
        let mut index: Value = serde_json::from_str(&text).expect("index parses");
        let entry = index["entries"]
            .as_array_mut()
            .expect("entries array")
            .iter_mut()
            .find(|e| e["id"] == id)
            .expect("entry in index");
        edit(entry);
        self.write_index(&index);
    }

    fn write_index(&self, index: &Value) {
        let out = serde_json::to_string_pretty(index).expect("serialise") + "\n";
        std::fs::write(self.root().join("index.json"), out).expect("write index.json");
    }

    /// Writes an index with one hand-made entry `test/<name>` for `file` (relative to the
    /// root), hashed here, with the given dependencies (path relative to the root).
    fn write_single_entry(&self, name: &str, file: &str, deps: &[(&str, &Path)]) {
        let sha = sha_hex(&std::fs::read(self.root().join(file)).expect("read entry file"));
        let deps: Vec<Value> = deps
            .iter()
            .map(|(path, on_disk)| {
                json!({ "path": path, "sha256": sha_hex(&std::fs::read(on_disk).expect("read dep")) })
            })
            .collect();
        let index = json!({
            "format_version": 1,
            "entries": [{
                "id": format!("test/{name}"),
                "kind": "prop",
                "tags": ["test"],
                "description": "Hand-made test entry",
                "file": file,
                "location": "core",
                "normalize": { "scale": 1.0, "up": "+y", "forward": "+z", "offset_m": [0.0, 0.0, 0.0] },
                "dimensions_m": [3.0, 1.0, 0.0],
                "sha256": sha,
                "license": {
                    "spdx": "CC0-1.0",
                    "author": "Vektoris",
                    "source_name": "Vektoris test fixtures",
                    "source_url": "https://example.invalid"
                },
                "dependencies": deps,
            }]
        });
        self.write_index(&index);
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

/// `issues` is exactly one `PATH_OUTSIDE_CATALOG` for [`ID`] naming the ID and `path`.
fn assert_only_path_outside(issues: &[IntegrityIssue], path: &str) {
    assert_eq!(issues.len(), 1, "exactly one issue: {issues:?}");
    let issue = &issues[0];
    assert_eq!(issue.entry_id, ID, "entry id: {issues:?}");
    assert_eq!(issue.code, PATH_OUTSIDE, "code: {issues:?}");
    assert!(
        issue.message.contains(ID) && issue.message.contains(path),
        "message names {ID} and {path}: {}",
        issue.message
    );
}

fn with_code<'a>(issues: &'a [IntegrityIssue], code: &str) -> Vec<&'a IntegrityIssue> {
    issues.iter().filter(|i| i.code == code).collect()
}

// AC1: `file` = "../outside.gltf" gives exactly one PATH_OUTSIDE_CATALOG naming the entry
// ID and the path; the result is the same whether the outside file is absent, holds
// garbage, or is a byte-exact copy of the entry's glTF (so it is never read).
#[test]
fn file_escaping_root_is_path_outside_and_never_read() {
    let s = Setup::palette();
    let outside = s.base.path().join("outside.gltf");
    s.edit_entry(ID, |e| e["file"] = json!("../outside.gltf"));

    assert!(!outside.exists(), "outside file starts absent");
    let absent = s.load().verify();
    assert_only_path_outside(&absent, "../outside.gltf");

    std::fs::write(&outside, b"not a gltf file").expect("write garbage");
    assert_eq!(s.load().verify(), absent, "outside file holds garbage");

    std::fs::copy(s.copied(GLTF_REL), &outside).expect("copy gltf outside");
    assert_eq!(s.load().verify(), absent, "outside file is a valid copy");
}

// AC1 (scope: absolute, empty or lexically escaping `file`): an empty path and a path
// that leaves the root through `..` after a normal component also give exactly one
// PATH_OUTSIDE_CATALOG.
#[test]
fn empty_and_lexically_escaping_files_are_path_outside() {
    for file in ["", "core/../../outside.gltf"] {
        let s = Setup::palette();
        std::fs::copy(s.copied(GLTF_REL), s.base.path().join("outside.gltf")).expect("copy");
        s.edit_entry(ID, |e| e["file"] = json!(file));
        let issues = s.load().verify();
        assert_eq!(
            issues.len(),
            1,
            "file {file:?}: exactly one issue: {issues:?}"
        );
        assert_eq!(issues[0].code, PATH_OUTSIDE, "file {file:?}: {issues:?}");
        assert_eq!(issues[0].entry_id, ID, "file {file:?}: entry id");
        assert!(
            issues[0].message.contains(ID),
            "message names the entry: {}",
            issues[0].message
        );
    }
}

// AC1 (scope: the ID, license and normalisation checks still run for a bad `file`; the
// file-based checks do not): with a disallowed license and parallel up/forward axes, the
// issues are exactly DISALLOWED_LICENSE, INVALID_NORMALIZATION, PATH_OUTSIDE_CATALOG
// (sorted by code).
#[test]
fn bad_file_still_runs_license_and_normalization_checks() {
    let s = Setup::palette();
    s.edit_entry(ID, |e| {
        e["file"] = json!("../outside.gltf");
        e["license"]["spdx"] = json!("CC-BY-4.0");
        e["normalize"]["forward"] = json!("+y");
    });
    let issues = s.load().verify();
    let codes: Vec<&str> = issues.iter().map(|i| i.code).collect();
    assert_eq!(
        codes,
        ["DISALLOWED_LICENSE", "INVALID_NORMALIZATION", PATH_OUTSIDE],
        "issues: {issues:?}"
    );
}

// AC2: an absolute `file` (a real .glb outside the root, with its correct hash in the
// index) gives exactly one PATH_OUTSIDE_CATALOG naming the ID and the path; a missing
// absolute file gives the same result.
#[test]
fn absolute_file_outside_root_is_path_outside() {
    let s = Setup::palette();
    let glb = vektoris_testkit::paths::fixture("conformance/BoxVertexColors/BoxVertexColors.glb");
    assert!(
        glb.is_absolute(),
        "fixture path is absolute: {}",
        glb.display()
    );
    let glb_text = glb.to_str().expect("UTF-8 fixture path").to_string();
    let glb_sha = sha_hex(&std::fs::read(&glb).expect("read glb"));
    s.edit_entry(ID, |e| {
        e["file"] = json!(glb_text);
        e["sha256"] = json!(glb_sha);
    });
    let issues = s.load().verify();
    assert_only_path_outside(&issues, &glb_text);

    let missing = s.base.path().join("missing.glb");
    let missing_text = missing.to_str().expect("UTF-8 temp path").to_string();
    s.edit_entry(ID, |e| e["file"] = json!(missing_text));
    let issues = s.load().verify();
    assert_only_path_outside(&issues, &missing_text);
}

// AC2 (scope: any absolute `file`): even the absolute path of the entry's own file inside
// the root is PATH_OUTSIDE_CATALOG; entry paths must be relative to the root.
#[test]
fn absolute_file_inside_root_is_path_outside() {
    let s = Setup::palette();
    let own = s.copied(GLTF_REL);
    let own_text = own.to_str().expect("UTF-8 temp path").to_string();
    s.edit_entry(ID, |e| e["file"] = json!(own_text));
    let issues = s.load().verify();
    assert_only_path_outside(&issues, &own_text);
}

// AC3: a dependency `../x.bin` gives PATH_OUTSIDE_CATALOG naming the ID and `../x.bin`,
// and is not read (the outside file exists with bytes that do not match its pin, yet no
// DEPENDENCY_* issue appears). The valid dependencies are still checked: changing the PNG
// still yields DEPENDENCY_HASH_MISMATCH.
#[test]
fn escaping_dependency_is_path_outside_and_others_still_checked() {
    let s = Setup::palette();
    std::fs::write(s.base.path().join("x.bin"), b"outside bytes").expect("write x.bin");
    let bin_sha = s.staged_sha(BIN_REL);
    let png_sha = s.staged_sha(PNG_REL);
    let pinned = sha_hex(b"different bytes");
    s.edit_entry(ID, |e| {
        e["dependencies"] = json!([
            { "path": "../x.bin", "sha256": pinned },
            { "path": catalog_path(BIN_REL), "sha256": bin_sha },
            { "path": catalog_path(PNG_REL), "sha256": png_sha },
        ]);
    });
    let issues = s.load().verify();
    assert_only_path_outside(&issues, "../x.bin");

    std::fs::write(s.copied(PNG_REL), b"not the palette png").expect("overwrite png");
    let issues = s.load().verify();
    let outside = with_code(&issues, PATH_OUTSIDE);
    assert_eq!(outside.len(), 1, "one path issue: {issues:?}");
    assert!(outside[0].message.contains("../x.bin"), "{issues:?}");
    let mismatches = with_code(&issues, "DEPENDENCY_HASH_MISMATCH");
    assert_eq!(mismatches.len(), 1, "one hash mismatch: {issues:?}");
    assert!(
        mismatches[0].message.contains(&catalog_path(PNG_REL)),
        "mismatch names the PNG: {}",
        mismatches[0].message
    );
    assert!(
        with_code(&issues, "DEPENDENCY_MISSING").is_empty(),
        "no missing dependency: {issues:?}"
    );
}

// AC3 (scope: PATH_OUTSIDE_CATALOG issues within one entry are ordered by path): two
// escaping dependencies listed as `../y.bin`, `../x.bin` are reported x, then y.
#[test]
fn escaping_dependencies_are_ordered_by_path() {
    let s = Setup::palette();
    let bin_sha = s.staged_sha(BIN_REL);
    let png_sha = s.staged_sha(PNG_REL);
    let pinned = sha_hex(b"anything");
    s.edit_entry(ID, |e| {
        e["dependencies"] = json!([
            { "path": "../y.bin", "sha256": pinned },
            { "path": "../x.bin", "sha256": pinned },
            { "path": catalog_path(BIN_REL), "sha256": bin_sha },
            { "path": catalog_path(PNG_REL), "sha256": png_sha },
        ]);
    });
    let issues = s.load().verify();
    assert_eq!(issues.len(), 2, "two path issues: {issues:?}");
    assert!(
        issues.iter().all(|i| i.code == PATH_OUTSIDE),
        "codes: {issues:?}"
    );
    assert!(
        issues[0].message.contains("../x.bin"),
        "first x: {issues:?}"
    );
    assert!(
        issues[1].message.contains("../y.bin"),
        "second y: {issues:?}"
    );
}

// AC4: a glTF at `core/test/palette.gltf` whose buffer URI `../../../x.bin` resolves
// outside the root (to `base/x.bin`, which exists) gets one UNDECLARED_DEPENDENCY naming
// the raw URI and saying it is outside; the declared PNG raises nothing.
#[test]
fn buffer_uri_escaping_root_is_undeclared_dependency() {
    let s = Setup::new();
    let dir = s.root().join("core/test");
    let gltf = write_palette(&dir, &Palette::standard());
    std::fs::rename(dir.join("palette.bin"), s.base.path().join("x.bin")).expect("move bin");
    let text = std::fs::read_to_string(&gltf).expect("read gltf");
    let old = r#""uri": "palette.bin""#;
    assert!(text.contains(old), "palette.gltf buffer URI changed");
    std::fs::write(&gltf, text.replace(old, r#""uri": "../../../x.bin""#)).expect("write gltf");
    let png = dir.join("textures/palette_2x2.png");
    s.write_single_entry(
        "escape",
        "core/test/palette.gltf",
        &[("core/test/textures/palette_2x2.png", &png)],
    );

    let issues = s.load().verify();
    let undeclared = with_code(&issues, "UNDECLARED_DEPENDENCY");
    assert_eq!(undeclared.len(), 1, "one undeclared: {issues:?}");
    assert_eq!(undeclared[0].entry_id, "test/escape", "entry id");
    let message = &undeclared[0].message;
    assert!(
        message.contains("../../../x.bin"),
        "names the raw URI: {message}"
    );
    assert!(message.contains("outside"), "says outside: {message}");
}

// AC5: a glTF with a `data:` buffer and external images in document order
// `textures/b.png`, `textures/a.png`, `textures/b.png` gets two UNDECLARED_DEPENDENCY
// issues ordered a.png, b.png (each URI once).
#[test]
fn undeclared_uris_are_sorted_by_raw_uri() {
    let s = Setup::new();
    let dir = s.root().join("core/test");
    std::fs::create_dir_all(dir.join("textures")).expect("create textures");
    for name in ["a.png", "b.png"] {
        std::fs::copy(palette_png(), dir.join("textures").join(name)).expect("copy png");
    }
    // 4 zero bytes: base64 "AAAAAA==".
    let gltf = r#"{
  "asset": { "version": "2.0" },
  "scene": 0,
  "scenes": [ { "nodes": [] } ],
  "buffers": [ { "uri": "data:application/octet-stream;base64,AAAAAA==", "byteLength": 4 } ],
  "images": [
    { "uri": "textures/b.png" },
    { "uri": "textures/a.png" },
    { "uri": "textures/b.png" }
  ]
}
"#;
    std::fs::write(dir.join("images.gltf"), gltf).expect("write gltf");
    s.write_single_entry("images", "core/test/images.gltf", &[]);

    let issues = s.load().verify();
    let undeclared = with_code(&issues, "UNDECLARED_DEPENDENCY");
    assert_eq!(undeclared.len(), 2, "two undeclared: {issues:?}");
    assert!(
        undeclared[0].message.contains("textures/a.png"),
        "first a.png: {issues:?}"
    );
    assert!(
        undeclared[1].message.contains("textures/b.png"),
        "second b.png: {issues:?}"
    );
}

// AC6: the committed catalog and the #79 palette fixture catalog (built and checked by
// `Setup::palette`) still verify clean. Regression guard named by the issue.
#[test]
fn committed_and_palette_catalogs_verify_clean() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog");
    let catalog = match Catalog::load(&root) {
        Ok(c) => c,
        Err(e) => panic!("committed catalog does not load: {e}"),
    };
    let issues = catalog.verify();
    assert!(issues.is_empty(), "committed catalog: {issues:?}");

    let s = Setup::palette();
    assert!(s.load().verify().is_empty(), "palette catalog");
}

// AC7: `docs/agent-guide.md` §6 has a table row for every integrity code: the 13 codes
// the issue lists, plus every code-like string literal in `catalog.rs`.
#[test]
fn agent_guide_section_6_tables_every_integrity_code() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let guide = std::fs::read_to_string(manifest.join("../../docs/agent-guide.md"))
        .expect("read agent guide");
    let start = guide.find("\n## 6.").expect("guide has §6");
    let end = guide[start..]
        .find("\n## 7.")
        .map_or(guide.len(), |n| start + n);
    let section = &guide[start..end];

    let mut codes: Vec<String> = [
        "INVALID_ID",
        "DUPLICATE_ID",
        "DISALLOWED_LICENSE",
        "INVALID_NORMALIZATION",
        "MISSING_FILE",
        "HASH_MISMATCH",
        "IMPORT_FAILED",
        "DIMENSIONS_MISMATCH",
        "GROUND_POINT_OFFSET",
        "DEPENDENCY_MISSING",
        "DEPENDENCY_HASH_MISMATCH",
        "UNDECLARED_DEPENDENCY",
        "PATH_OUTSIDE_CATALOG",
    ]
    .iter()
    .map(|c| (*c).to_string())
    .collect();

    // Code-like literals in catalog.rs: any quote-delimited "UPPER_SNAKE" text (every
    // piece between two quotes is checked, so escaped quotes cannot shift the parity),
    // except environment variable names read with `env!(…)` / `var_os(…)`.
    let source = std::fs::read_to_string(manifest.join("src/catalog.rs")).expect("read catalog.rs");
    let pieces: Vec<&str> = source.split('"').collect();
    for (i, literal) in pieces
        .iter()
        .enumerate()
        .take(pieces.len().saturating_sub(1))
    {
        let literal = *literal;
        let env_var = i > 0 && {
            let before = pieces[i - 1].trim_end();
            before.ends_with("env!(") || before.ends_with("var_os(") || before.ends_with("var(")
        };
        let code_like = i > 0
            && !env_var
            && literal.contains('_')
            && literal.chars().all(|c| c.is_ascii_uppercase() || c == '_');
        if code_like && !codes.iter().any(|c| c == literal) {
            codes.push(literal.to_string());
        }
    }

    let rows: Vec<&str> = section
        .lines()
        .filter(|l| l.trim_start().starts_with('|'))
        .collect();
    let missing: Vec<&String> = codes
        .iter()
        .filter(|code| {
            let cell = format!("`{code}`");
            !rows.iter().any(|row| {
                row.trim_start()
                    .trim_start_matches('|')
                    .trim_start()
                    .starts_with(&cell)
            })
        })
        .collect();
    assert!(
        missing.is_empty(),
        "codes without a row in agent-guide §6: {missing:?}"
    );
}
