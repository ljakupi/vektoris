//! A minimal glTF writer for geometry tests (issue #142), shared by `import_bounds.rs` and
//! `doubled_triangles.rs`.
//!
//! `write_gltf` writes `model.gltf` and `model.bin` into a directory. Meshes are given as
//! lists of primitives, nodes as glTF JSON. Every accessor has its own buffer view, so
//! nothing is shared or interleaved. All fixtures are authored here (CC0-1.0); textured
//! primitives use a copy of the committed `tests/fixtures/palette_2x2.png`.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

/// One TRIANGLES primitive with its own material.
#[derive(Debug, Clone, Default)]
pub struct Prim {
    /// Vertex positions.
    pub positions: Vec<[f32; 3]>,
    /// Optional `NORMAL` attribute, one per position.
    pub normals: Option<Vec<[f32; 3]>>,
    /// Optional `TEXCOORD_0`; with it the material uses the 2×2 palette texture.
    pub uvs: Option<Vec<[f32; 2]>>,
    /// Triangles as indices into `positions`.
    pub triangles: Vec<[u32; 3]>,
    /// Linear RGB `baseColorFactor` (alpha 1).
    pub color: [f32; 3],
}

/// The buffer and its accessors while writing.
#[derive(Default)]
struct Buffers {
    bin: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Buffers {
    /// Appends one accessor with its own buffer view; returns the accessor index.
    fn push(&mut self, bytes: &[u8], mut accessor: Value) -> usize {
        self.views.push(json!({
            "buffer": 0, "byteOffset": self.bin.len(), "byteLength": bytes.len()
        }));
        self.bin.extend_from_slice(bytes);
        accessor["bufferView"] = json!(self.views.len() - 1);
        self.accessors.push(accessor);
        self.accessors.len() - 1
    }

    fn floats<const N: usize>(&mut self, rows: &[[f32; N]], ty: &str, with_min_max: bool) -> usize {
        let bytes: Vec<u8> = rows
            .iter()
            .flatten()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let mut accessor = json!({ "componentType": 5126, "count": rows.len(), "type": ty });
        if with_min_max {
            let fold = |pick: fn(f32, f32) -> f32| -> Vec<f32> {
                (0..N)
                    .map(|k| {
                        rows.iter()
                            .map(|r| r[k])
                            .reduce(pick)
                            .expect("a primitive has vertices")
                    })
                    .collect()
            };
            accessor["min"] = json!(fold(f32::min));
            accessor["max"] = json!(fold(f32::max));
        }
        self.push(&bytes, accessor)
    }
}

/// Writes a glTF file with the given meshes and `nodes` (glTF JSON array); `roots` are the
/// node indices of the only scene. Returns the path of the `.gltf` file.
pub fn write_gltf(dir: &Path, meshes: &[Vec<Prim>], nodes: &Value, roots: &[usize]) -> PathBuf {
    let mut buffers = Buffers::default();
    let mut materials = Vec::new();
    let mut mesh_json = Vec::new();
    let mut textured = false;
    for mesh in meshes {
        let mut primitives = Vec::new();
        for prim in mesh {
            let mut attributes = json!({
                "POSITION": buffers.floats(&prim.positions, "VEC3", true)
            });
            if let Some(normals) = &prim.normals {
                attributes["NORMAL"] = json!(buffers.floats(normals, "VEC3", false));
            }
            let [r, g, b] = prim.color;
            let mut pbr = json!({ "baseColorFactor": [r, g, b, 1.0] });
            if let Some(uvs) = &prim.uvs {
                attributes["TEXCOORD_0"] = json!(buffers.floats(uvs, "VEC2", false));
                pbr["baseColorTexture"] = json!({ "index": 0 });
                textured = true;
            }
            materials.push(json!({ "pbrMetallicRoughness": pbr }));
            let bytes: Vec<u8> = prim
                .triangles
                .iter()
                .flatten()
                .flat_map(|i| i.to_le_bytes())
                .collect();
            let indices = buffers.push(
                &bytes,
                json!({
                    "componentType": 5125, "count": prim.triangles.len() * 3, "type": "SCALAR"
                }),
            );
            primitives.push(json!({
                "attributes": attributes, "indices": indices, "material": materials.len() - 1
            }));
        }
        mesh_json.push(json!({ "primitives": primitives }));
    }
    let mut document = json!({
        "asset": { "version": "2.0" },
        "scene": 0,
        "scenes": [{ "nodes": roots }],
        "nodes": nodes,
        "meshes": mesh_json,
        "materials": materials,
        "buffers": [{ "uri": "model.bin", "byteLength": buffers.bin.len() }],
        "bufferViews": buffers.views,
        "accessors": buffers.accessors
    });
    if textured {
        let png = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/palette_2x2.png");
        std::fs::copy(png, dir.join("palette_2x2.png")).expect("copy the palette");
        document["images"] = json!([{ "uri": "palette_2x2.png" }]);
        document["textures"] = json!([{ "source": 0 }]);
    }
    std::fs::write(dir.join("model.bin"), &buffers.bin).expect("write model.bin");
    let path = dir.join("model.gltf");
    std::fs::write(&path, document.to_string()).expect("write model.gltf");
    path
}
