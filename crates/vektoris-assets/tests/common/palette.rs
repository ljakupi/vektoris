//! The palette fixture of issue #17, shared by `texture_colors.rs` and `ingest.rs`.
//!
//! One mesh with one TRIANGLES primitive made of two quads in the z = 0 plane, with
//! given normals (0, 0, 1) and `TEXCOORD_0`, textured with the committed 2×2 PNG
//! `tests/fixtures/palette_2x2.png` (8-bit RGB, authored for this crate, CC0-1.0):
//! texel (0,0) `#ff0000`, (1,0) `#0000ff`, (0,1) `#00ff00`, (1,1) `#ffffff`.
//!
//! - Quad A: vertices 0..4 at (0,0,0), (1,0,0), (1,1,0), (0,1,0); UVs inside
//!   [0.05, 0.45]², mean (0.25, 0.25) → texel (0, 0), red.
//! - Quad B: vertices 4..8 at (2,0,0), (3,0,0), (3,1,0), (2,1,0); UVs inside
//!   [0.55, 0.95] × [0.05, 0.45], mean (0.75, 0.25) → texel (1, 0), blue.
//! - Indices (u16): A = 0 1 2, 0 2 3; B = 4 5 6, 4 6 7.
//!
//! Files written into `dir`: `palette.gltf`, `palette.bin` and
//! `textures/palette_2x2.png` (image URI `textures/palette_2x2.png`).

use std::path::{Path, PathBuf};

/// The committed palette PNG.
pub fn palette_png() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/palette_2x2.png")
}

/// Variants of the palette fixture.
pub struct Palette {
    /// `baseColorFactor`.
    pub factor: [f32; 4],
    /// Whether the primitive has a `TEXCOORD_0` attribute.
    pub uvs: bool,
    /// Added to the u coordinate of quad B's UVs (e.g. -1.0 to test wrapping).
    pub quad_b_u_offset: f32,
    /// Whether a second node also uses mesh 0 (translated by (0, 0, 5)).
    pub two_nodes: bool,
}

impl Palette {
    /// The fixture as described in AC5: factor [1, 1, 1, 1], UVs, one node.
    pub fn standard() -> Self {
        Self {
            factor: [1.0, 1.0, 1.0, 1.0],
            uvs: true,
            quad_b_u_offset: 0.0,
            two_nodes: false,
        }
    }
}

/// Byte layout of `palette.bin`.
const POS_OFFSET: usize = 0; // 8 × VEC3 f32 = 96 bytes
const NORMAL_OFFSET: usize = 96; // 8 × VEC3 f32 = 96 bytes
const UV_OFFSET: usize = 192; // 8 × VEC2 f32 = 64 bytes
const INDEX_OFFSET: usize = 256; // 12 × u16 = 24 bytes
const BIN_LEN: usize = 280;

/// Writes the fixture into `dir` (created if needed); returns the `.gltf` path.
pub fn write_palette(dir: &Path, palette: &Palette) -> PathBuf {
    std::fs::create_dir_all(dir.join("textures")).expect("create textures dir");
    std::fs::copy(palette_png(), dir.join("textures/palette_2x2.png")).expect("copy png");

    let positions: [[f32; 3]; 8] = [
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
        [2.0, 0.0, 0.0],
        [3.0, 0.0, 0.0],
        [3.0, 1.0, 0.0],
        [2.0, 1.0, 0.0],
    ];
    let o = palette.quad_b_u_offset;
    let uvs: [[f32; 2]; 8] = [
        [0.05, 0.05],
        [0.45, 0.05],
        [0.45, 0.45],
        [0.05, 0.45],
        [0.55 + o, 0.05],
        [0.95 + o, 0.05],
        [0.95 + o, 0.45],
        [0.55 + o, 0.45],
    ];
    let indices: [u16; 12] = [0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7];

    let mut bin = Vec::with_capacity(BIN_LEN);
    for p in positions {
        for c in p {
            bin.extend_from_slice(&c.to_le_bytes());
        }
    }
    for _ in 0..8 {
        for c in [0.0_f32, 0.0, 1.0] {
            bin.extend_from_slice(&c.to_le_bytes());
        }
    }
    for uv in uvs {
        for c in uv {
            bin.extend_from_slice(&c.to_le_bytes());
        }
    }
    for i in indices {
        bin.extend_from_slice(&i.to_le_bytes());
    }
    assert_eq!(bin.len(), BIN_LEN, "palette.bin layout");
    std::fs::write(dir.join("palette.bin"), &bin).expect("write palette.bin");

    let [fr, fg, fb, fa] = palette.factor;
    let texcoord = if palette.uvs {
        r#", "TEXCOORD_0": 2"#
    } else {
        ""
    };
    let (scene_nodes, nodes) = if palette.two_nodes {
        (
            "[0, 1]",
            r#"[ { "mesh": 0 }, { "mesh": 0, "translation": [0.0, 0.0, 5.0] } ]"#,
        )
    } else {
        ("[0]", r#"[ { "mesh": 0 } ]"#)
    };
    let json = format!(
        r#"{{
  "asset": {{ "version": "2.0" }},
  "scene": 0,
  "scenes": [ {{ "nodes": {scene_nodes} }} ],
  "nodes": {nodes},
  "meshes": [ {{ "primitives": [ {{
    "attributes": {{ "POSITION": 0, "NORMAL": 1{texcoord} }},
    "indices": 3,
    "material": 0
  }} ] }} ],
  "materials": [ {{ "pbrMetallicRoughness": {{
    "baseColorFactor": [{fr:?}, {fg:?}, {fb:?}, {fa:?}],
    "baseColorTexture": {{ "index": 0 }}
  }} }} ],
  "textures": [ {{ "source": 0 }} ],
  "images": [ {{ "uri": "textures/palette_2x2.png" }} ],
  "buffers": [ {{ "uri": "palette.bin", "byteLength": {BIN_LEN} }} ],
  "bufferViews": [
    {{ "buffer": 0, "byteOffset": {POS_OFFSET}, "byteLength": 96 }},
    {{ "buffer": 0, "byteOffset": {NORMAL_OFFSET}, "byteLength": 96 }},
    {{ "buffer": 0, "byteOffset": {UV_OFFSET}, "byteLength": 64 }},
    {{ "buffer": 0, "byteOffset": {INDEX_OFFSET}, "byteLength": 24 }}
  ],
  "accessors": [
    {{ "bufferView": 0, "componentType": 5126, "count": 8, "type": "VEC3",
       "min": [0.0, 0.0, 0.0], "max": [3.0, 1.0, 0.0] }},
    {{ "bufferView": 1, "componentType": 5126, "count": 8, "type": "VEC3" }},
    {{ "bufferView": 2, "componentType": 5126, "count": 8, "type": "VEC2" }},
    {{ "bufferView": 3, "componentType": 5123, "count": 12, "type": "SCALAR" }}
  ]
}}
"#
    );
    let path = dir.join("palette.gltf");
    std::fs::write(&path, json).expect("write palette.gltf");
    path
}
