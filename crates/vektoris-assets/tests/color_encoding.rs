//! Integration tests for issue #146: the pack setting `base_color_encoding`, stored in the
//! catalog entry and applied by `Catalog::load_model` (AC1–AC3).
//!
//! Staging packs, manifests and indexes are written by hand into temp dirs; the JSON formats
//! are part of the spec. All fixtures are authored here (CC0-1.0).
//!
//! Expected colours are computed by hand with the IEC 61966-2-1 transfer function, never
//! with the project's own conversion:
//! `decode(c) = c / 12.92` for `c <= 0.04045`, else `((c + 0.055) / 1.055)^2.4`.
//!
//! | c       | decode(c) |   | texel | decode(texel / 255) |
//! |---------|-----------|---|-------|---------------------|
//! | 0.161   | 0.0222271 |   | 128   | 0.2158605           |
//! | 0.788   | 0.5836873 |   | 64    | 0.0512695           |
//! | 0.671   | 0.4077951 |   | 200   | 0.5775804           |
//! | 0.02    | 0.0015480 |   | 40    | 0.0212190           |
//! | 0.5     | 0.2140411 |   | 180   | 0.4564110           |
//! | 0.25    | 0.0508761 |   | 90    | 0.1022417           |
//! | 0.75    | 0.5225216 |   |       |                     |
//! | 0.8     | 0.6038273 |   |       |                     |

#[path = "common/gltf_writer.rs"]
mod gltf_writer;

use std::path::PathBuf;

use gltf_writer::{Prim, write_gltf};
use serde_json::json;
use tempfile::TempDir;
use vektoris_assets::catalog::{Catalog, CatalogError};
use vektoris_assets::gltf_import::{ColorEncoding, import_gltf};
use vektoris_assets::ingest::{IngestError, IngestReport, PackManifest, ingest_pack};

const EPS: f32 = 1e-6;
const ID: &str = "test/panel";
const FIELD: &str = "base_color_encoding";

/// The setting as a manifest or index line; empty for "not given".
const UNSET: &str = "";
const LINEAR: &str = r#""base_color_encoding": "linear","#;
const SRGB: &str = r#""base_color_encoding": "srgb","#;
const GAMMA: &str = r#""base_color_encoding": "gamma","#;

/// The factor of AC1: sRGB bytes 0.161 × 255 = 41.1, 0.788 × 255 = 200.9 and
/// 0.671 × 255 = 171.1, i.e. `#29c9ab`.
const TEAL: [f32; 3] = [0.161, 0.788, 0.671];
const TEAL_DECODED: [f32; 3] = [0.022_227_1, 0.583_687_3, 0.407_795_1];

/// A 2×2 8-bit RGB PNG with mid-range texels: (0,0) `#8040c8`, (1,0) `#28b45a`,
/// (0,1) white, (1,1) black. Written with Python's `zlib`.
const MID_TEXELS_PNG: [u8; 79] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x02, 0x08, 0x02, 0x00, 0x00, 0x00, 0xfd, 0xd4, 0x9a,
    0x73, 0x00, 0x00, 0x00, 0x16, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0x68, 0x70, 0x38, 0xa1,
    0xb1, 0x25, 0x8a, 0xe1, 0xff, 0xff, 0xff, 0x0c, 0x0c, 0x0c, 0x00, 0x2b, 0xcb, 0x05, 0xbc, 0x0e,
    0x44, 0x45, 0xda, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

/// Temp dirs for one ingestion: staging pack, manifest dir and catalog root.
struct Setup {
    staging: TempDir,
    manifests: TempDir,
    catalog: TempDir,
}

impl Setup {
    /// Staging with one model made of `prims`; an empty catalog.
    fn new(prims: Vec<Prim>) -> Self {
        let s = Self {
            staging: tempfile::tempdir().expect("staging dir"),
            manifests: tempfile::tempdir().expect("manifest dir"),
            catalog: tempfile::tempdir().expect("catalog dir"),
        };
        let textured = prims.iter().any(|p| p.uvs.is_some());
        write_gltf(
            s.staging.path(),
            &[prims],
            &json!([{ "name": "panel", "mesh": 0 }]),
            &[0],
        );
        if textured {
            std::fs::write(s.staging.path().join("palette_2x2.png"), MID_TEXELS_PNG)
                .expect("write the palette");
        }
        std::fs::write(
            s.index_path(),
            "{\n  \"format_version\": 1,\n  \"entries\": []\n}\n",
        )
        .expect("write index");
        s
    }

    fn index_path(&self) -> PathBuf {
        self.catalog.path().join("index.json")
    }

    fn index_text(&self) -> String {
        std::fs::read_to_string(self.index_path()).expect("read index.json")
    }

    /// Ingests the model with the given setting line in the manifest.
    fn ingest(&self, setting: &str) -> Result<IngestReport, IngestError> {
        let path = self.manifests.path().join("fixture_pack.json");
        std::fs::write(&path, manifest_json(setting)).expect("write manifest");
        ingest_pack(&path, self.staging.path(), self.catalog.path())
    }

    fn ingest_ok(&self, setting: &str) -> IngestReport {
        match self.ingest(setting) {
            Ok(report) => report,
            Err(e) => panic!("ingest with `{setting}` failed: {e}"),
        }
    }

    fn load(&self) -> Catalog {
        match Catalog::load(self.catalog.path()) {
            Ok(c) => c,
            Err(e) => panic!("loading the catalog failed: {e}"),
        }
    }

    /// Linear colours of the meshes of the loaded entry, in order.
    fn colors(&self) -> Vec<[f32; 3]> {
        match self.load().load_model(ID) {
            Ok(m) => rgb(&m.meshes),
            Err(e) => panic!("load_model failed: {e}"),
        }
    }

    fn encoding(&self) -> ColorEncoding {
        let catalog = self.load();
        let entry = catalog.get(ID).expect("the entry is in the index");
        entry.base_color_encoding
    }
}

fn rgb(meshes: &[vektoris_core::mesh::Mesh]) -> Vec<[f32; 3]> {
    meshes
        .iter()
        .map(|m| {
            let c = m.base_color();
            [c.r, c.g, c.b]
        })
        .collect()
}

fn manifest_json(setting: &str) -> String {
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
  "normalize": {{ "scale": 1.0, "up": "+y", "forward": "+z" }},
  {setting}
  "files": [
    {{ "path": "model.gltf", "id": "{ID}", "tags": ["panel"], "description": "Panel" }}
  ]
}}
"#
    )
}

/// A quad in the plane z = 0, 1 m wide and high, starting at `x`; `uv` is shared by all
/// four corners, so it selects one texel.
fn quad(x: f32, color: [f32; 3], uv: Option<[f32; 2]>) -> Prim {
    Prim {
        positions: vec![
            [x, 0.0, 0.0],
            [x + 1.0, 0.0, 0.0],
            [x + 1.0, 1.0, 0.0],
            [x, 1.0, 0.0],
        ],
        normals: None,
        uvs: uv.map(|uv| vec![uv; 4]),
        triangles: vec![[0, 1, 2], [0, 2, 3]],
        color,
    }
}

/// Two textured quads with this factor: texels `#8040c8` and `#28b45a`.
fn textured(factor: [f32; 3]) -> Vec<Prim> {
    vec![
        quad(0.0, factor, Some([0.25, 0.25])),
        quad(2.0, factor, Some([0.75, 0.25])),
    ]
}

fn assert_colors(actual: &[[f32; 3]], expected: &[[f32; 3]], what: &str) {
    let near = actual.len() == expected.len()
        && actual
            .iter()
            .flatten()
            .zip(expected.iter().flatten())
            .all(|(a, e)| (a - e).abs() <= EPS);
    assert!(near, "{what}: expected {expected:?}, got {actual:?}");
}

// AC1: without the setting the linear colour is the factor itself; with `srgb` the mesh has
// the sRGB colour #29c9ab (41, 201, 171), ±1 per channel.
#[test]
fn srgb_factor_becomes_the_srgb_colour_of_the_mesh() {
    let s = Setup::new(vec![quad(0.0, TEAL, None)]);
    s.ingest_ok(UNSET);
    assert_colors(&s.colors(), &[TEAL], "without the setting");

    s.ingest_ok(SRGB);
    let model = s.load().load_model(ID).expect("load the model");
    assert_eq!(model.meshes.len(), 1, "one mesh");
    let c = model.meshes[0].base_color().to_srgb8();
    let near = [(c.r, 41_u8), (c.g, 201), (c.b, 171)]
        .iter()
        .all(|(a, e)| a.abs_diff(*e) <= 1);
    assert!(near, "with srgb: expected #29c9ab (±1), got {c}");
}

// AC1: the factors are decoded with the sRGB transfer function, including its linear part
// near black (0.02), and each primitive has its own factor. The setting belongs to the
// catalog entry: `import_gltf` on the very same file still reads linear values.
#[test]
fn srgb_factors_are_decoded_with_the_transfer_function() {
    const DARK: [f32; 3] = [0.02, 0.5, 0.8];
    const DARK_DECODED: [f32; 3] = [0.001_548_0, 0.214_041_1, 0.603_827_3];
    let s = Setup::new(vec![quad(0.0, TEAL, None), quad(2.0, DARK, None)]);
    s.ingest_ok(SRGB);

    let catalog = s.load();
    let path = catalog.entry_path(catalog.get(ID).expect("the entry is in the index"));
    match import_gltf(&path) {
        Ok(m) => assert_colors(&rgb(&m.meshes), &[TEAL, DARK], "import_gltf"),
        Err(e) => panic!("import_gltf failed: {e}"),
    }

    assert_colors(&s.colors(), &[TEAL_DECODED, DARK_DECODED], "load_model");
}

// AC2: with a texture the colour is decoded texel × decoded factor (products of the table in
// the module doc); the texel is not decoded twice. With factor (1, 1, 1) the setting changes
// nothing.
#[test]
fn textured_colour_is_decoded_texel_times_decoded_factor() {
    const TEXELS: [[f32; 3]; 2] = [
        [0.215_860_5, 0.051_269_5, 0.577_580_4],
        [0.021_219_0, 0.456_411, 0.102_241_7],
    ];
    let white = Setup::new(textured([1.0; 3]));
    white.ingest_ok(UNSET);
    let before = white.colors();
    assert_colors(&before, &TEXELS, "factor 1, without the setting");
    white.ingest_ok(SRGB);
    assert_colors(&white.colors(), &before, "factor 1, with srgb");

    let tinted = Setup::new(textured([0.5, 0.25, 0.75]));
    tinted.ingest_ok(SRGB);
    let expected = [
        [0.046_203_0, 0.002_608_4, 0.301_798_2],
        [0.004_541_7, 0.023_220_4, 0.053_423_5],
    ];
    assert_colors(&tinted.colors(), &expected, "factor (0.5, 0.25, 0.75)");
}

// AC3: a manifest without the field, or with `linear`, means linear and writes no field to
// the index; `srgb` is written to the entry, and changing it is an update. `gamma` is a
// manifest error that names the value and leaves the index alone.
#[test]
fn manifest_setting_is_stored_in_the_index() {
    let s = Setup::new(vec![quad(0.0, TEAL, None)]);
    s.ingest_ok(UNSET);
    let linear_index = s.index_text();
    assert!(!linear_index.contains(FIELD), "index: {linear_index}");
    assert_eq!(s.encoding(), ColorEncoding::Linear, "missing field");
    s.ingest_ok(LINEAR);
    assert_eq!(s.index_text(), linear_index, "explicit linear");

    match s.ingest(GAMMA) {
        Err(IngestError::Manifest { message, .. }) => {
            assert!(message.contains("gamma"), "names the value: {message}");
        }
        other => panic!("expected a Manifest error for gamma, got {other:?}"),
    }
    assert_eq!(s.index_text(), linear_index, "after the rejected manifest");

    let report = s.ingest_ok(SRGB);
    assert_eq!(s.encoding(), ColorEncoding::Srgb, "srgb in the manifest");
    assert_eq!(report.updated, [ID], "changing the setting is an update");
    let srgb_index = s.index_text();
    assert_eq!(
        srgb_index
            .matches(r#""base_color_encoding": "srgb""#)
            .count(),
        1,
        "index: {srgb_index}"
    );
    assert_eq!(s.ingest_ok(SRGB), IngestReport::default(), "unchanged");
}

// AC3: the same for a hand-written index: a missing field loads as linear, `gamma` is a Parse
// error that names the value, and `srgb` is honoured by `load_model`.
#[test]
fn index_setting_is_read_from_the_entry() {
    let s = Setup::new(vec![quad(0.0, TEAL, None)]);
    let file = std::fs::read(s.staging.path().join("model.gltf")).expect("read model.gltf");
    let buffer = std::fs::read(s.staging.path().join("model.bin")).expect("read model.bin");
    std::fs::write(s.catalog.path().join("model.gltf"), file).expect("write model.gltf");
    std::fs::write(s.catalog.path().join("model.bin"), buffer).expect("write model.bin");
    // `load` does not check hashes; only `verify` does.
    let write_index = |setting: &str| {
        let text = format!(
            r#"{{ "format_version": 1, "entries": [ {{
  "id": "{ID}", "kind": "prop", "tags": ["panel"], "description": "Panel",
  "file": "model.gltf", "location": "core", {setting}
  "normalize": {{ "scale": 1.0, "up": "+y", "forward": "+z", "offset_m": [-0.5, 0.0, 0.0] }},
  "dimensions_m": [1.0, 1.0, 0.0],
  "sha256": "{}",
  "license": {{ "spdx": "CC0-1.0", "author": "Vektoris", "source_name": "Test fixture",
    "source_url": "https://example.org" }}
}} ] }}"#,
            "0".repeat(64)
        );
        std::fs::write(s.index_path(), text).expect("write index.json");
    };

    for setting in [UNSET, LINEAR] {
        write_index(setting);
        assert_eq!(s.encoding(), ColorEncoding::Linear, "setting `{setting}`");
        assert_colors(&s.colors(), &[TEAL], "linear index");
    }

    write_index(GAMMA);
    match Catalog::load(s.catalog.path()) {
        Err(CatalogError::Parse { message, .. }) => {
            assert!(message.contains("gamma"), "names the value: {message}");
        }
        other => panic!("expected a Parse error for gamma, got {other:?}"),
    }

    write_index(SRGB);
    assert_eq!(s.encoding(), ColorEncoding::Srgb, "srgb in the index");
    assert_colors(&s.colors(), &[TEAL_DECODED], "srgb index");
}

// AC3: the manifest type has the same default and the same rule for writing the field.
#[test]
fn manifest_type_omits_the_default() {
    for (setting, encoding, written) in [
        (UNSET, ColorEncoding::Linear, None),
        (LINEAR, ColorEncoding::Linear, None),
        (SRGB, ColorEncoding::Srgb, Some("srgb")),
    ] {
        let manifest: PackManifest =
            serde_json::from_str(&manifest_json(setting)).expect("a valid manifest");
        assert_eq!(manifest.base_color_encoding, encoding, "`{setting}`");
        let value = serde_json::to_value(&manifest).expect("serialise the manifest");
        assert_eq!(value.get(FIELD).and_then(|v| v.as_str()), written);
    }
}
