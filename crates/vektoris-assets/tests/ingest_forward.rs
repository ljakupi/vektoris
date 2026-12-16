//! Integration tests for issue #131: the optional per-file `forward` of a pack manifest.
//!
//! Staging packs, manifests and catalogs are built by hand in temp dirs, in the style of
//! `ingest.rs`; the manifest JSON format is part of the spec, so it is written as text.
//!
//! Fixture ("post"), asymmetric in x and z, two nodes with one box mesh each, +Y up:
//! - `body`: x ∈ [0, 2], y ∈ [0, 1], z ∈ [0, 5];
//! - `nose`: x ∈ [−1, 0], y ∈ [0, 0.5], z ∈ [0, 1], sticking out of the body to −X.
//!
//! Together: x ∈ [−1, 2], y ∈ [0, 1], z ∈ [0, 5].
//!
//! Hand derivation (scale 2, up `+y`):
//! - forward `+z` (no rotation): x ∈ [−2, 4], y ∈ [0, 2], z ∈ [0, 10]; ground point
//!   (1, 0, 5); `offset_m` (−1, 0, −5); `dimensions_m` [6, 2, 10]. After the offset the
//!   nose spans x ∈ [−3, −1], y ∈ [0, 1], z ∈ [−5, −3].
//! - forward `-x`: −X → +Z and +Y → +Y, so +Z → +X (right-handed), (x, y, z) → (z, y, −x):
//!   x ∈ [0, 10], y ∈ [0, 2], z ∈ [−4, 2]; ground point (5, 0, −1); `offset_m` (−5, 0, 1);
//!   `dimensions_m` [10, 2, 6]. After the offset the nose spans x ∈ [−5, −3],
//!   y ∈ [0, 1], z ∈ [1, 3].

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use tempfile::TempDir;
use vektoris_assets::catalog::{Catalog, CatalogEntry, CatalogError};
use vektoris_assets::gltf_import::ImportedModel;
use vektoris_assets::ingest::{IngestError, IngestReport, PackManifest, ingest_pack};
use vektoris_assets::normalize::Axis;
use vektoris_core::glam::Vec3;

/// Tolerance of AC1 and AC2.
const EPS: f32 = 1e-4;

const PLAIN: &str = "test/post_plain";
const TURNED: &str = "test/post_turned";

/// `offset_m`, `dimensions_m` and the nose's (min, max) for one forward axis.
struct Expected {
    forward: Axis,
    offset: [f32; 3],
    dims: [f32; 3],
    nose: ([f32; 3], [f32; 3]),
}

const FACING_POS_Z: Expected = Expected {
    forward: Axis::PosZ,
    offset: [-1.0, 0.0, -5.0],
    dims: [6.0, 2.0, 10.0],
    nose: ([-3.0, 0.0, -5.0], [-1.0, 1.0, -3.0]),
};

const FACING_NEG_X: Expected = Expected {
    forward: Axis::NegX,
    offset: [-5.0, 0.0, 1.0],
    dims: [10.0, 2.0, 6.0],
    nose: ([-5.0, 0.0, 1.0], [-3.0, 1.0, 3.0]),
};

/// Temp dirs for one ingestion: staging pack, manifest dir and catalog root.
struct Setup {
    staging: TempDir,
    manifests: TempDir,
    catalog: TempDir,
}

impl Setup {
    /// Two copies of the fixture in staging (`plain/` and `turned/`); an empty catalog.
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
        for dir in ["plain", "turned"] {
            write_post(&s.staging.path().join(dir));
        }
        s
    }

    /// Ingests both copies. `plain` and `turned` are extra JSON fields of the two file
    /// entries, each either empty or ending in a comma.
    fn ingest(
        &self,
        pack_forward: &str,
        plain: &str,
        turned: &str,
    ) -> Result<IngestReport, IngestError> {
        let path = self.manifests.path().join("fixture_pack.json");
        std::fs::write(&path, manifest_json(pack_forward, plain, turned)).expect("write manifest");
        ingest_pack(&path, self.staging.path(), self.catalog.path())
    }

    fn ingest_ok(&self, pack_forward: &str, plain: &str, turned: &str) -> Catalog {
        if let Err(e) = self.ingest(pack_forward, plain, turned) {
            panic!("ingest failed: {e}");
        }
        match Catalog::load(self.catalog.path()) {
            Ok(c) => c,
            Err(e) => panic!("loading catalog failed: {e}"),
        }
    }

    /// Every file and directory below the catalog root with file bytes.
    fn snapshot(&self) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
        let mut out = BTreeMap::new();
        walk(self.catalog.path(), &mut out);
        out
    }
}

fn walk(dir: &Path, out: &mut BTreeMap<PathBuf, Option<Vec<u8>>>) {
    for e in std::fs::read_dir(dir).expect("read dir") {
        let path = e.expect("dir entry").path();
        if path.is_dir() {
            out.insert(path.clone(), None);
            walk(&path, out);
        } else {
            let bytes = std::fs::read(&path).expect("read file");
            out.insert(path, Some(bytes));
        }
    }
}

fn manifest_json(pack_forward: &str, plain: &str, turned: &str) -> String {
    format!(
        r#"{{
  "pack": "fixture_pack",
  "source": "fixtures",
  "license": {{
    "spdx": "CC0-1.0",
    "author": "Vektoris",
    "source_name": "Test fixture",
    "source_url": "https://example.org"
  }},
  "normalize": {{ "scale": 2.0, "up": "+y", "forward": "{pack_forward}" }},
  "files": [
    {{ "path": "plain/post.gltf", "id": "{PLAIN}", {plain}
       "tags": ["post"], "description": "Post without an override" }},
    {{ "path": "turned/post.gltf", "id": "{TURNED}", {turned}
       "tags": ["post"], "description": "Post with an override" }}
  ]
}}
"#
    )
}

/// The eight corners of a box: bit 0 of the index selects x, bit 1 y, bit 2 z.
fn corners(min: [f32; 3], max: [f32; 3]) -> [[f32; 3]; 8] {
    std::array::from_fn(|i| {
        std::array::from_fn(|axis| {
            if i >> axis & 1 == 1 {
                max[axis]
            } else {
                min[axis]
            }
        })
    })
}

/// Writes the fixture of the module doc as `post.gltf` + `post.bin` into `dir`.
fn write_post(dir: &Path) {
    /// Two outward triangles per box side, for the corner order of [`corners`].
    const INDICES: [u16; 36] = [
        0, 4, 6, 0, 6, 2, // -x
        1, 3, 7, 1, 7, 5, // +x
        0, 1, 5, 0, 5, 4, // -y
        2, 6, 7, 2, 7, 3, // +y
        0, 2, 3, 0, 3, 1, // -z
        4, 5, 7, 4, 7, 6, // +z
    ];
    let mut bin = Vec::new();
    for corner in corners([0.0, 0.0, 0.0], [2.0, 1.0, 5.0])
        .into_iter()
        .chain(corners([-1.0, 0.0, 0.0], [0.0, 0.5, 1.0]))
    {
        for c in corner {
            bin.extend_from_slice(&c.to_le_bytes());
        }
    }
    for i in INDICES {
        bin.extend_from_slice(&i.to_le_bytes());
    }
    assert_eq!(bin.len(), 264, "post.bin layout: 2 × 96 + 72 bytes");
    std::fs::create_dir_all(dir).expect("create fixture dir");
    std::fs::write(dir.join("post.bin"), &bin).expect("write post.bin");
    let json = r#"{
  "asset": { "version": "2.0" },
  "scene": 0,
  "scenes": [ { "nodes": [0, 1] } ],
  "nodes": [ { "name": "body", "mesh": 0 }, { "name": "nose", "mesh": 1 } ],
  "meshes": [
    { "primitives": [ { "attributes": { "POSITION": 0 }, "indices": 2 } ] },
    { "primitives": [ { "attributes": { "POSITION": 1 }, "indices": 2 } ] }
  ],
  "buffers": [ { "uri": "post.bin", "byteLength": 264 } ],
  "bufferViews": [
    { "buffer": 0, "byteOffset": 0, "byteLength": 96 },
    { "buffer": 0, "byteOffset": 96, "byteLength": 96 },
    { "buffer": 0, "byteOffset": 192, "byteLength": 72 }
  ],
  "accessors": [
    { "bufferView": 0, "componentType": 5126, "count": 8, "type": "VEC3",
      "min": [0.0, 0.0, 0.0], "max": [2.0, 1.0, 5.0] },
    { "bufferView": 1, "componentType": 5126, "count": 8, "type": "VEC3",
      "min": [-1.0, 0.0, 0.0], "max": [0.0, 0.5, 1.0] },
    { "bufferView": 2, "componentType": 5123, "count": 36, "type": "SCALAR" }
  ]
}
"#;
    std::fs::write(dir.join("post.gltf"), json).expect("write post.gltf");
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

fn check_entry(catalog: &Catalog, id: &str, expected: &Expected) {
    let e = entry(catalog, id);
    assert_eq!(e.normalize.forward, expected.forward, "{id}: forward");
    assert_eq!(e.normalize.up, Axis::PosY, "{id}: up");
    assert_eq!(e.normalize.scale, 2.0, "{id}: scale");
    assert_near3(e.dimensions_m, expected.dims, &format!("{id}: dimensions"));
    assert_near3(
        e.normalize.offset_m,
        expected.offset,
        &format!("{id}: offset_m"),
    );
}

fn assert_verifies(catalog: &Catalog) {
    let issues = catalog.verify();
    assert!(issues.is_empty(), "verify issues: {issues:?}");
}

/// World-space (min, max) of the vertices of the node `name`, which must exist.
fn node_extent(model: &ImportedModel, name: &str) -> ([f32; 3], [f32; 3]) {
    let mut min = Vec3::INFINITY;
    let mut max = Vec3::NEG_INFINITY;
    let mut stack: Vec<_> = model
        .roots
        .iter()
        .map(|&r| (r, model.nodes[r].local.to_mat4()))
        .collect();
    while let Some((index, world)) = stack.pop() {
        let node = &model.nodes[index];
        if node.name.as_deref() == Some(name) {
            for &mesh in &node.meshes {
                for &p in model.meshes[mesh].positions() {
                    let p = world.transform_point3(p);
                    min = min.min(p);
                    max = max.max(p);
                }
            }
        }
        for &child in &node.children {
            stack.push((child, world * model.nodes[child].local.to_mat4()));
        }
    }
    assert!(min.x <= max.x, "no vertices below a node named {name:?}");
    (min.to_array(), max.to_array())
}

// AC1: the per-file `-x` replaces the pack's `+z` for that file only; dimensions (x and z
// swapped) and offset follow the effective axis, and both entries verify.
#[test]
fn file_forward_overrides_the_pack_axis() {
    let s = Setup::new();
    let catalog = s.ingest_ok("+z", "", r#""forward": "-x","#);
    check_entry(&catalog, PLAIN, &FACING_POS_Z);
    check_entry(&catalog, TURNED, &FACING_NEG_X);
    assert_verifies(&catalog);
}

// AC1: the override also works the other way round, back to `+z` in a pack that uses
// `-x`: an explicit default axis is not the same as an omitted field.
#[test]
fn file_forward_can_restore_plus_z_in_a_turned_pack() {
    let s = Setup::new();
    let catalog = s.ingest_ok("-x", "", r#""forward": "+z","#);
    check_entry(&catalog, PLAIN, &FACING_NEG_X);
    check_entry(&catalog, TURNED, &FACING_POS_Z);
    assert_verifies(&catalog);
}

// AC2: in the loaded models the nose, at −X in the source, is at +Z in the overridden
// entry and still at −X in the other one; both ground points are at the origin.
#[test]
fn loaded_geometry_turns_with_the_file_forward() {
    let s = Setup::new();
    let catalog = s.ingest_ok("+z", "", r#""forward": "-x","#);
    for (id, expected) in [(PLAIN, &FACING_POS_Z), (TURNED, &FACING_NEG_X)] {
        let model = match catalog.load_model(id) {
            Ok(m) => m,
            Err(e) => panic!("{id}: load_model failed: {e}"),
        };
        let bounds = model.bounds().expect("model has meshes");
        assert_near3(
            bounds.ground_point().to_array(),
            [0.0; 3],
            &format!("{id}: ground point"),
        );
        let (min, max) = node_extent(&model, "nose");
        assert_near3(min, expected.nose.0, &format!("{id}: nose minimum"));
        assert_near3(max, expected.nose.1, &format!("{id}: nose maximum"));
    }
}

// AC3 (regression guard): without any per-file `forward` both entries take the pack's
// axis, and such a manifest serialises back without the new field.
#[test]
fn manifest_without_file_forward_uses_the_pack_axis() {
    for (pack_forward, expected) in [("+z", &FACING_POS_Z), ("-x", &FACING_NEG_X)] {
        let s = Setup::new();
        let catalog = s.ingest_ok(pack_forward, "", "");
        check_entry(&catalog, PLAIN, expected);
        check_entry(&catalog, TURNED, expected);
        assert_verifies(&catalog);
    }

    let pack: PackManifest =
        serde_json::from_str(&manifest_json("+z", "", "")).expect("manifest parses");
    let json = serde_json::to_value(&pack).expect("manifest serialises");
    let files = json["files"].as_array().expect("files array");
    assert_eq!(files.len(), 2, "files");
    for file in files {
        assert!(
            file.get("forward").is_none(),
            "omitted `forward` must stay omitted: {file}"
        );
    }
}

// AC3 (regression guard): an unknown per-file field and an invalid axis are manifest
// errors that name the offender, and nothing is written.
#[test]
fn unknown_file_field_or_axis_is_a_manifest_error() {
    for (field, named) in [
        (r#""facing": "-x","#, "facing"),
        (r#""forward": "north","#, "north"),
    ] {
        let s = Setup::new();
        let before = s.snapshot();
        match s.ingest("+z", "", field) {
            Err(IngestError::Manifest { message, .. }) => {
                assert!(message.contains(named), "{field} names it: {message}");
            }
            other => panic!("{field}: expected Manifest error, got {other:?}"),
        }
        assert!(s.snapshot() == before, "{field}: catalog dir changed");
    }
}

// AC3: a per-file `forward` parallel to the pack's `up` is an invalid normalisation of
// that ID; nothing is written, not even the valid file listed first.
#[test]
fn file_forward_parallel_to_up_is_invalid_normalization() {
    for field in [r#""forward": "+y","#, r#""forward": "-y","#] {
        let s = Setup::new();
        let before = s.snapshot();
        match s.ingest("+z", "", field) {
            Err(IngestError::Catalog(CatalogError::InvalidNormalization { id })) => {
                assert_eq!(id, TURNED, "{field}: names the entry");
            }
            other => panic!("{field}: expected InvalidNormalization, got {other:?}"),
        }
        assert!(s.snapshot() == before, "{field}: catalog dir changed");
    }
}
