//! Integration tests for issue #17: pack manifests and `ingest_pack`.
//!
//! Staging packs, manifests and catalogs are built by hand in temp dirs; the manifest
//! JSON format is part of the spec, so it is written as text here.
//!
//! Models (CC0-1.0, see `tests/conformance/LICENSES.md`):
//! - `BoxVertexColors.glb`: a unit cube spanning [0, 1]³ (one root node, identity).
//! - `Triangle.gltf` + `Triangle.bin`: one triangle (0,0,0), (1,0,0), (0,1,0).
//! - the palette fixture of `common/palette.rs` (two quads, x ∈ [0, 3], y ∈ [0, 1], z = 0).
//!
//! Hand derivation for the fixture pack (scale 2, up `+y`, forward `-z`): the rotation
//! maps source +Y → +Y and source −Z → +Z, i.e. 180° about Y: (x, y, z) → (−x, y, −z).
//! - Box: [0,1]³ → x ∈ [−2, 0], y ∈ [0, 2], z ∈ [−2, 0]; ground point (−1, 0, −1);
//!   `offset_m` = (1, 0, 1), `dimensions_m` = [2, 2, 2].
//! - Triangle: x ∈ [−2, 0], y ∈ [0, 2], z = 0; ground point (−1, 0, 0);
//!   `offset_m` = (1, 0, 0), `dimensions_m` = [2, 2, 0] (flat: zero depth).
//!
//! SHA-256 values come from `tests/conformance/samples.json`.

#[path = "common/palette.rs"]
mod palette;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use palette::{Palette, write_palette};
use tempfile::TempDir;
use vektoris_assets::catalog::{Catalog, CatalogEntry, CatalogIndex, EntryKind, License, Location};
use vektoris_assets::ingest::{IngestError, IngestReport, ingest_pack};
use vektoris_assets::normalize::Axis;
use vektoris_core::glam::Vec3;

const EPS: f32 = 1e-5;
const BOX_SHA256: &str = "9c48227f33b0ba2fbcf23b98ebf60d1c8ae0c6e6c5281e0aa3cc58affee10382";
const TRIANGLE_SHA256: &str = "6f4a8a1fbefbac2d0adde0800864279fd98c3f119077380e6840810ed62b6cfc";

const SOURCE: &str = "khronos";
const PACK: &str = "fixture_pack";
const PACK_DIR: &str = "core/khronos/fixture_pack";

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
        s.write_index("{\n  \"format_version\": 1,\n  \"entries\": []\n}\n");
        s
    }

    fn write_index(&self, text: &str) {
        std::fs::write(self.catalog.path().join("index.json"), text).expect("write index");
    }

    fn index_bytes(&self) -> Vec<u8> {
        std::fs::read(self.catalog.path().join("index.json")).expect("read index.json")
    }

    /// Copies the box to `box.glb` and Triangle.gltf/.bin to `tri/` in staging.
    fn stage_box_and_triangle(&self) {
        let s = self.staging.path();
        std::fs::copy(
            conformance("BoxVertexColors/BoxVertexColors.glb"),
            s.join("box.glb"),
        )
        .expect("stage box");
        std::fs::create_dir_all(s.join("tri")).expect("create tri");
        for f in ["Triangle.gltf", "Triangle.bin"] {
            std::fs::copy(conformance(&format!("Triangle/{f}")), s.join("tri").join(f))
                .expect("stage triangle");
        }
    }

    fn write_manifest(&self, json: &str) -> PathBuf {
        let path = self.manifests.path().join(format!("{PACK}.json"));
        std::fs::write(&path, json).expect("write manifest");
        path
    }

    fn ingest(&self, manifest: &Path) -> Result<IngestReport, IngestError> {
        ingest_pack(manifest, self.staging.path(), self.catalog.path())
    }

    fn ingest_ok(&self, manifest: &Path) -> IngestReport {
        match self.ingest(manifest) {
            Ok(r) => r,
            Err(e) => panic!("ingest failed: {e}"),
        }
    }

    fn load_catalog(&self) -> Catalog {
        match Catalog::load(self.catalog.path()) {
            Ok(c) => c,
            Err(e) => panic!("loading catalog failed: {e}"),
        }
    }

    /// Every file and directory below the catalog root with file bytes.
    fn snapshot(&self) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
        let mut out = BTreeMap::new();
        walk(self.catalog.path(), self.catalog.path(), &mut out);
        out
    }
}

fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, Option<Vec<u8>>>) {
    for e in std::fs::read_dir(dir).expect("read dir") {
        let path = e.expect("dir entry").path();
        let rel = path.strip_prefix(root).expect("below root").to_path_buf();
        if path.is_dir() {
            out.insert(rel, None);
            walk(root, &path, out);
        } else {
            out.insert(rel, Some(std::fs::read(&path).expect("read file")));
        }
    }
}

fn conformance(relative: &str) -> PathBuf {
    vektoris_testkit::paths::fixture(format!("conformance/{relative}"))
}

/// One manifest file entry: (path, id, description).
type FileSpec<'a> = (&'a str, &'a str, &'a str);

fn manifest_json(spdx: &str, scale: f32, up: &str, forward: &str, files: &[FileSpec]) -> String {
    let files: Vec<String> = files
        .iter()
        .map(|(path, id, description)| {
            format!(
                r#"    {{ "path": "{path}", "id": "{id}", "tags": ["test", "fixture"], "description": "{description}" }}"#
            )
        })
        .collect();
    format!(
        r#"{{
  "pack": "{PACK}",
  "source": "{SOURCE}",
  "license": {{
    "spdx": "{spdx}",
    "author": "Marco Hutter",
    "source_name": "Khronos glTF-Sample-Assets",
    "source_url": "https://github.com/KhronosGroup/glTF-Sample-Assets"
  }},
  "normalize": {{ "scale": {scale:?}, "up": "{up}", "forward": "{forward}" }},
  "files": [
{}
  ]
}}
"#,
        files.join(",\n")
    )
}

const BOX_FILE: FileSpec = ("box.glb", "test/box", "Unit cube");
const TRI_FILE: FileSpec = ("tri/Triangle.gltf", "test/triangle", "One triangle");

fn fixture_manifest(spdx: &str) -> String {
    manifest_json(spdx, 2.0, "+y", "-z", &[BOX_FILE, TRI_FILE])
}

fn expected_license() -> License {
    License {
        spdx: "CC0-1.0".into(),
        author: "Marco Hutter".into(),
        source_name: "Khronos glTF-Sample-Assets".into(),
        source_url: "https://github.com/KhronosGroup/glTF-Sample-Assets".into(),
    }
}

fn assert_near3(actual: [f32; 3], expected: [f32; 3], what: &str) {
    assert!(
        (Vec3::from_array(actual) - Vec3::from_array(expected))
            .abs()
            .max_element()
            <= EPS,
        "{what}: expected {expected:?}, got {actual:?}"
    );
}

fn entry<'a>(catalog: &'a Catalog, id: &str) -> &'a CatalogEntry {
    catalog
        .get(id)
        .unwrap_or_else(|| panic!("entry {id} missing from index"))
}

fn sorted(mut v: Vec<String>) -> Vec<String> {
    v.sort();
    v
}

// AC1 + AC2: the fixture pack (scale 2, forward -z) produces entries with the hand-derived
// fields; load_model bounds have their ground point at the origin and size equal to
// dimensions_m; verify() is clean; the box has dimensions_m [2, 2, 2].
#[test]
fn fixture_pack_entries_are_normalised_and_verify_clean() {
    let s = Setup::new();
    s.stage_box_and_triangle();
    let manifest = s.write_manifest(&fixture_manifest("CC0-1.0"));
    let report = s.ingest_ok(&manifest);
    assert_eq!(
        sorted(report.added.clone()),
        vec!["test/box".to_string(), "test/triangle".to_string()],
        "added"
    );
    assert!(report.updated.is_empty(), "updated: {:?}", report.updated);
    assert!(
        report.warnings.is_empty(),
        "warnings: {:?}",
        report.warnings
    );

    let catalog = s.load_catalog();
    assert_eq!(catalog.entries().len(), 2, "entry count");

    let cases = [
        (
            "test/box",
            "box.glb",
            BOX_SHA256,
            "Unit cube",
            [1.0, 0.0, 1.0],
            [2.0, 2.0, 2.0], // AC2: unit cube × scale 2
        ),
        (
            "test/triangle",
            "tri/Triangle.gltf",
            TRIANGLE_SHA256,
            "One triangle",
            [1.0, 0.0, 0.0],
            [2.0, 2.0, 0.0],
        ),
    ];
    for (id, path, sha, description, offset, dims) in cases {
        let e = entry(&catalog, id);
        assert_eq!(e.kind, EntryKind::Prop, "{id}: kind");
        assert_eq!(e.location, Location::Core, "{id}: location");
        assert_eq!(e.file, format!("{PACK_DIR}/{path}"), "{id}: file");
        assert_eq!(e.sha256, sha, "{id}: sha256 of the entry file");
        assert_eq!(e.license, expected_license(), "{id}: license");
        assert_eq!(e.tags, vec!["test".to_string(), "fixture".to_string()]);
        assert_eq!(e.description, description, "{id}: description");
        assert_eq!(e.normalize.scale, 2.0, "{id}: scale");
        assert_eq!(e.normalize.up, Axis::PosY, "{id}: up");
        assert_eq!(e.normalize.forward, Axis::NegZ, "{id}: forward");
        assert_near3(e.normalize.offset_m, offset, &format!("{id}: offset_m"));
        assert_near3(e.dimensions_m, dims, &format!("{id}: dimensions_m"));

        let model = match catalog.load_model(id) {
            Ok(m) => m,
            Err(err) => panic!("{id}: load_model failed: {err}"),
        };
        let bounds = model.bounds().expect("model has meshes");
        assert_near3(
            bounds.ground_point().to_array(),
            [0.0, 0.0, 0.0],
            &format!("{id}: ground point"),
        );
        assert_near3(
            bounds.size().to_array(),
            e.dimensions_m,
            &format!("{id}: size vs dimensions_m"),
        );
    }

    // The entry files and the triangle's external buffer were copied byte-for-byte.
    for (staged, copied) in [
        ("box.glb", "box.glb"),
        ("tri/Triangle.gltf", "tri/Triangle.gltf"),
        ("tri/Triangle.bin", "tri/Triangle.bin"),
    ] {
        let a = std::fs::read(s.staging.path().join(staged)).expect("read staged");
        let b = std::fs::read(s.catalog.path().join(PACK_DIR).join(copied))
            .unwrap_or_else(|e| panic!("{copied} not copied: {e}"));
        assert_eq!(a, b, "{copied}: copied bytes");
    }

    let issues = catalog.verify();
    assert!(issues.is_empty(), "verify issues: {issues:?}");
}

// AC3: re-running the same ingestion leaves index.json byte-identical. The index is
// sorted by ID, keeps an unrelated existing entry, is pretty JSON with a trailing
// newline. Choice: an unchanged re-run reports the entries as neither added nor updated.
#[test]
fn rerun_is_byte_identical_and_index_is_sorted_pretty_json() {
    let s = Setup::new();
    // An existing entry from another pack, sorting between the two new IDs.
    s.write_index(
        r#"{
  "format_version": 1,
  "entries": [
    {
      "id": "test/cone",
      "kind": "prop",
      "tags": ["cone"],
      "description": "Existing entry",
      "file": "core/other/pack/cone.glb",
      "location": "core",
      "normalize": { "scale": 1.0, "up": "+y", "forward": "+z", "offset_m": [0.0, 0.0, 0.0] },
      "dimensions_m": [1.0, 1.0, 1.0],
      "sha256": "0000000000000000000000000000000000000000000000000000000000000000",
      "license": {
        "spdx": "CC0-1.0",
        "author": "Someone",
        "source_name": "Other",
        "source_url": "https://example.org"
      }
    }
  ]
}
"#,
    );
    s.stage_box_and_triangle();
    let manifest = s.write_manifest(&fixture_manifest("CC0-1.0"));
    s.ingest_ok(&manifest);
    let first = s.index_bytes();

    let second_report = s.ingest_ok(&manifest);
    let second = s.index_bytes();
    assert!(first == second, "index.json changed on re-run");
    assert!(
        second_report.added.is_empty() && second_report.updated.is_empty(),
        "unchanged re-run reports nothing added/updated: {second_report:?}"
    );

    let text = String::from_utf8(first).expect("index.json is UTF-8");
    assert!(text.ends_with("}\n"), "trailing newline");
    let index: CatalogIndex = serde_json::from_str(&text).expect("index parses");
    let ids: Vec<&str> = index.entries.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(
        ids,
        ["test/box", "test/cone", "test/triangle"],
        "sorted IDs"
    );
    assert_eq!(index.entries[1].description, "Existing entry", "kept");
    let pretty = serde_json::to_string_pretty(&index).expect("serialise") + "\n";
    assert_eq!(text, pretty, "pretty JSON formatting");
}

// Scope (IngestReport): changing a manifest field of an existing entry reports it as
// updated, not added.
#[test]
fn changed_entry_is_reported_as_updated() {
    let s = Setup::new();
    s.stage_box_and_triangle();
    let manifest = s.write_manifest(&manifest_json("CC0-1.0", 2.0, "+y", "-z", &[BOX_FILE]));
    s.ingest_ok(&manifest);
    let changed = s.write_manifest(&manifest_json(
        "CC0-1.0",
        2.0,
        "+y",
        "-z",
        &[("box.glb", "test/box", "A changed description")],
    ));
    let report = s.ingest_ok(&changed);
    assert!(report.added.is_empty(), "added: {:?}", report.added);
    assert_eq!(report.updated, vec!["test/box".to_string()], "updated");
    let catalog = s.load_catalog();
    assert_eq!(
        entry(&catalog, "test/box").description,
        "A changed description"
    );
}

// AC4: a missing staging file fails with MissingSourceFile naming it; nothing on disk
// changes (the valid file listed first is not copied either).
#[test]
fn missing_source_file_changes_nothing() {
    let s = Setup::new();
    s.stage_box_and_triangle();
    let manifest = s.write_manifest(&manifest_json(
        "CC0-1.0",
        2.0,
        "+y",
        "-z",
        &[BOX_FILE, ("missing.glb", "test/missing", "Not there")],
    ));
    let before = s.snapshot();
    match s.ingest(&manifest) {
        Err(IngestError::MissingSourceFile { path }) => {
            assert!(path.ends_with("missing.glb"), "names the file: {path:?}");
        }
        other => panic!("expected MissingSourceFile, got {other:?}"),
    }
    assert!(s.snapshot() == before, "catalog dir changed");
}

// AC4: a disallowed license (CC-BY-4.0) fails with DisallowedLicense before copying.
#[test]
fn disallowed_license_changes_nothing() {
    let s = Setup::new();
    s.stage_box_and_triangle();
    let manifest = s.write_manifest(&fixture_manifest("CC-BY-4.0"));
    let before = s.snapshot();
    match s.ingest(&manifest) {
        Err(IngestError::DisallowedLicense { spdx }) => assert_eq!(spdx, "CC-BY-4.0"),
        other => panic!("expected DisallowedLicense, got {other:?}"),
    }
    assert!(s.snapshot() == before, "catalog dir changed");
}

// Interface: an unknown manifest field is a Manifest error (deny_unknown_fields).
#[test]
fn unknown_manifest_field_is_manifest_error() {
    let s = Setup::new();
    s.stage_box_and_triangle();
    let json = fixture_manifest("CC0-1.0").replacen('{', "{\n  \"bogus\": 1,", 1);
    let manifest = s.write_manifest(&json);
    let before = s.snapshot();
    match s.ingest(&manifest) {
        Err(IngestError::Manifest { message, .. }) => {
            assert!(message.contains("bogus"), "names the field: {message}");
        }
        other => panic!("expected Manifest error, got {other:?}"),
    }
    assert!(s.snapshot() == before, "catalog dir changed");
}

// AC6: a palette file without TEXCOORD_0 fails with TextureNotBaked naming the file,
// mesh 0, primitive 0; nothing is written (the valid box listed first included).
#[test]
fn texture_fallback_aborts_ingestion() {
    let s = Setup::new();
    s.stage_box_and_triangle();
    let palette = Palette {
        uvs: false,
        ..Palette::standard()
    };
    write_palette(&s.staging.path().join("models"), &palette);
    let manifest = s.write_manifest(&manifest_json(
        "CC0-1.0",
        1.0,
        "+y",
        "+z",
        &[
            BOX_FILE,
            ("models/palette.gltf", "test/palette", "Palette quads"),
        ],
    ));
    let before = s.snapshot();
    match s.ingest(&manifest) {
        Err(IngestError::TextureNotBaked {
            path,
            mesh,
            primitive,
            ..
        }) => {
            assert!(path.ends_with("palette.gltf"), "names the file: {path:?}");
            assert_eq!((mesh, primitive), (0, 0), "mesh and primitive");
        }
        other => panic!("expected TextureNotBaked, got {other:?}"),
    }
    assert!(s.snapshot() == before, "catalog dir changed");
}

// AC7: the external .bin and image of a .gltf source are copied with their relative
// paths, and the copied entry loads with the baked red and blue meshes. Palette with
// scale 1, +y, +z: x ∈ [0, 3], y ∈ [0, 1], z = 0 -> dimensions_m [3, 1, 0],
// offset_m (−1.5, 0, 0).
#[test]
fn gltf_dependencies_are_copied_and_entry_loads_baked() {
    let s = Setup::new();
    write_palette(&s.staging.path().join("models"), &Palette::standard());
    let manifest = s.write_manifest(&manifest_json(
        "CC0-1.0",
        1.0,
        "+y",
        "+z",
        &[("models/palette.gltf", "test/palette", "Palette quads")],
    ));
    s.ingest_ok(&manifest);

    for rel in [
        "models/palette.gltf",
        "models/palette.bin",
        "models/textures/palette_2x2.png",
    ] {
        let a = std::fs::read(s.staging.path().join(rel)).expect("read staged");
        let b = std::fs::read(s.catalog.path().join(PACK_DIR).join(rel))
            .unwrap_or_else(|e| panic!("{rel} not copied: {e}"));
        assert_eq!(a, b, "{rel}: copied bytes");
    }

    let catalog = s.load_catalog();
    let e = entry(&catalog, "test/palette");
    assert_eq!(e.file, format!("{PACK_DIR}/models/palette.gltf"), "file");
    assert_near3(e.dimensions_m, [3.0, 1.0, 0.0], "dimensions_m");
    assert_near3(e.normalize.offset_m, [-1.5, 0.0, 0.0], "offset_m");

    let model = match catalog.load_model("test/palette") {
        Ok(m) => m,
        Err(err) => panic!("load_model failed: {err}"),
    };
    assert_eq!(model.meshes.len(), 2, "baked meshes");
    let colours: Vec<[f32; 3]> = model
        .meshes
        .iter()
        .map(|m| {
            let c = m.base_color();
            [c.r, c.g, c.b]
        })
        .collect();
    assert_near3(colours[0], [1.0, 0.0, 0.0], "first mesh red");
    assert_near3(colours[1], [0.0, 0.0, 1.0], "second mesh blue");
    let issues = catalog.verify();
    assert!(issues.is_empty(), "verify issues: {issues:?}");
}
