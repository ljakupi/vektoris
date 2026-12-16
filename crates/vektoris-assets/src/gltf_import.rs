//! Import of static glTF 2.0 models (`.gltf` with external buffers, `.glb`) into
//! `vektoris-core` meshes and a node hierarchy.
//!
//! Only the default scene (or scene 0) is imported. Each triangle primitive becomes one
//! [`Mesh`] with the material's `baseColorFactor` RGB as linear base colour (glTF default
//! white without a material); a pack can declare the factors sRGB-encoded
//! ([`ColorEncoding::Srgb`]), which are then decoded to linear first. Vertex colours and extensions are ignored. Skins and
//! animations are not imported here.
//!
//! # Texture colours
//! The renderer has one base colour per draw, so a primitive whose material has a
//! `baseColorTexture` is baked at import time: for every triangle the texel at the mean
//! of its three UVs (nearest texel, UV origin top-left, coordinates wrapped only if
//! outside [0, 1]; sampler settings and `KHR_texture_transform` are ignored; 8-bit
//! `R8`, `R8G8` (grey), `R8G8B8`, `R8G8B8A8`, alpha ignored) is multiplied by the
//! `baseColorFactor` and the triangles are grouped by texel value. Each group becomes one
//! [`Mesh`] with only the vertices it uses, in order of first occurrence. This suits
//! palette textures (Kenney kits). If a primitive has no UV set or its image cannot be
//! read or decoded, the factor colour is used and a warning is added to
//! [`ImportedModel::warnings`].

use std::path::{Path, PathBuf};

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use vektoris_core::Transform;
use vektoris_core::color::{LinearRgb, Srgb8};
use vektoris_core::geometry::Aabb;
use vektoris_core::glam::{Mat4, Quat, Vec3};
use vektoris_core::mesh::{Mesh, MeshError};

mod doubled;
mod texture;

/// How `baseColorFactor` values are encoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorEncoding {
    /// Linear values, as the glTF specification requires.
    #[default]
    Linear,
    /// sRGB-encoded values, written by some exporters against the specification.
    Srgb,
}

impl ColorEncoding {
    /// Whether this is [`ColorEncoding::Linear`], the default that is not written to files.
    pub fn is_linear(&self) -> bool {
        matches!(self, Self::Linear)
    }
}

/// A primitive whose base-colour texture could not be baked and fell back to the factor
/// colour; crate-internal data for ingestion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TextureFallback {
    /// glTF mesh index.
    pub(crate) mesh: usize,
    /// Primitive index within the mesh.
    pub(crate) primitive: usize,
    /// Why the texture could not be baked.
    pub(crate) reason: String,
}

/// A static model imported from a glTF file.
#[derive(Debug, Clone)]
pub struct ImportedModel {
    /// One mesh per imported triangle primitive.
    pub meshes: Vec<Mesh>,
    /// Nodes of the imported scene; `parent`, `children` and `roots` index into this list.
    pub nodes: Vec<ImportedNode>,
    /// Indices of the scene's root nodes, in scene order.
    pub roots: Vec<usize>,
    /// Non-fatal problems, such as skipped non-triangle primitives.
    pub warnings: Vec<String>,
}

/// One node of an imported glTF scene.
#[derive(Debug, Clone)]
pub struct ImportedNode {
    /// The glTF node name, if any.
    pub name: Option<String>,
    /// Index of the parent node in [`ImportedModel::nodes`], `None` for roots.
    pub parent: Option<usize>,
    /// Indices of the child nodes in [`ImportedModel::nodes`].
    pub children: Vec<usize>,
    /// Transform relative to the parent node.
    pub local: Transform,
    /// Indices into [`ImportedModel::meshes`] drawn at this node.
    pub meshes: Vec<usize>,
}

impl ImportedModel {
    /// World-space bounds of all meshes through the node hierarchy; `None` if no meshes.
    pub fn bounds(&self) -> Option<Aabb> {
        let mut result: Option<Aabb> = None;
        let mut stack: Vec<(usize, Mat4)> = self
            .roots
            .iter()
            .rev()
            .map(|&root| (root, Mat4::IDENTITY))
            .collect();
        while let Some((index, parent_world)) = stack.pop() {
            let Some(node) = self.nodes.get(index) else {
                continue;
            };
            let world = parent_world * node.local.to_mat4();
            for mesh in node.meshes.iter().filter_map(|&m| self.meshes.get(m)) {
                let b = mesh.transformed_bounds(&world);
                result = Some(result.map_or(b, |r| r.union(&b)));
            }
            stack.extend(node.children.iter().rev().map(|&c| (c, world)));
        }
        result
    }
}

/// Imports the default scene (or scene 0) of a `.gltf` or `.glb` file.
///
/// # Errors
/// Returns an [`ImportError`] if the file cannot be read or parsed, has no scene, a
/// primitive has no positions, a required extension is unsupported, or mesh data is
/// invalid.
pub fn import_gltf(path: &Path) -> Result<ImportedModel, ImportError> {
    import_gltf_encoded(path, ColorEncoding::Linear)
}

/// As [`import_gltf`], reading `baseColorFactor` with the given encoding.
pub(crate) fn import_gltf_encoded(
    path: &Path,
    encoding: ColorEncoding,
) -> Result<ImportedModel, ImportError> {
    import_gltf_with_report(path, encoding).map(|(model, _)| model)
}

/// As [`import_gltf_encoded`], also returning the texture fallbacks as data.
pub(crate) fn import_gltf_with_report(
    path: &Path,
    encoding: ColorEncoding,
) -> Result<(ImportedModel, Vec<TextureFallback>), ImportError> {
    let io_error = |e: std::io::Error| ImportError::Io {
        path: path.to_path_buf(),
        message: e.to_string(),
    };
    let convert = |e: gltf::Error| match e {
        gltf::Error::Io(io) => io_error(io),
        other => ImportError::Gltf(other.to_string()),
    };
    let gltf::Gltf { document, blob } = gltf::Gltf::open(path).map_err(convert)?;
    for ext in document.extensions_required() {
        if UNSUPPORTED_EXTENSIONS.contains(&ext) {
            return Err(ImportError::RequiredExtension(ext.to_owned()));
        }
    }
    for buffer in document.buffers() {
        if let gltf::buffer::Source::Uri(uri) = buffer.source() {
            validate_uri(uri)?;
        }
    }
    for image in document.images() {
        if let gltf::image::Source::Uri { uri, .. } = image.source() {
            validate_uri(uri)?;
        }
    }
    let base = path.parent();
    let buffers = gltf::import_buffers(&document, base, blob).map_err(convert)?;
    let scene = document
        .default_scene()
        .or_else(|| document.scenes().next())
        .ok_or(ImportError::NoScene)?;

    let mut importer = Importer {
        buffers: &buffers,
        base,
        encoding,
        transform_extension_used: document
            .extensions_used()
            .any(|e| e == "KHR_texture_transform"),
        images: BTreeMap::new(),
        fallbacks: Vec::new(),
        model: ImportedModel {
            meshes: Vec::new(),
            nodes: Vec::new(),
            roots: Vec::new(),
            warnings: Vec::new(),
        },
        mesh_map: BTreeMap::new(),
        visited: vec![false; document.nodes().len()],
    };
    for root in scene.nodes() {
        let index = importer.add_node(&root, None)?;
        importer.model.roots.push(index);
    }
    Ok((importer.model, importer.fallbacks))
}

/// The sRGB transfer function, decoding a float channel value to linear.
fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Ok if `uri` is a `data:` URI or percent-decodes to valid UTF-8.
///
/// # Errors
/// Returns [`ImportError::InvalidUri`] for a malformed `%` escape or percent-decoded
/// bytes that are not UTF-8.
pub(crate) fn validate_uri(uri: &str) -> Result<(), ImportError> {
    if uri.starts_with("data:") {
        return Ok(());
    }
    decode_uri(uri).map(|_| ())
}

/// Percent-decodes a relative file URI.
///
/// # Errors
/// Returns [`ImportError::InvalidUri`] for a malformed `%` escape or percent-decoded
/// bytes that are not UTF-8.
pub(crate) fn decode_uri(uri: &str) -> Result<String, ImportError> {
    let invalid = || ImportError::InvalidUri {
        uri: uri.to_owned(),
    };
    let bytes = uri.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hi = bytes.get(i + 1).copied().ok_or_else(invalid)?;
            let lo = bytes.get(i + 2).copied().ok_or_else(invalid)?;
            if !hi.is_ascii_hexdigit() || !lo.is_ascii_hexdigit() {
                return Err(invalid());
            }
            decoded.push((hex_value(hi) << 4) | hex_value(lo));
            i += 3;
        } else {
            decoded.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(decoded).map_err(|_| invalid())
}

/// Value of an ASCII hex digit; the caller has checked `is_ascii_hexdigit`.
fn hex_value(b: u8) -> u8 {
    match b {
        b'0'..=b'9' => b - b'0',
        b'a'..=b'f' => b - b'a' + 10,
        _ => b - b'A' + 10,
    }
}

/// Required extensions that change how geometry is encoded, which we cannot decode.
const UNSUPPORTED_EXTENSIONS: &[&str] = &[
    "KHR_draco_mesh_compression",
    "EXT_meshopt_compression",
    "KHR_mesh_quantization",
];

struct Importer<'a> {
    buffers: &'a [gltf::buffer::Data],
    /// Directory of the glTF file, for external images.
    base: Option<&'a Path>,
    /// Encoding of `baseColorFactor`.
    encoding: ColorEncoding,
    transform_extension_used: bool,
    /// Decoded images by glTF image index (decoded at most once).
    images: BTreeMap<usize, Result<gltf::image::Data, String>>,
    fallbacks: Vec<TextureFallback>,
    model: ImportedModel,
    /// glTF mesh index to the imported mesh indices (one per triangle primitive).
    mesh_map: BTreeMap<usize, Vec<usize>>,
    visited: Vec<bool>,
}

impl Importer<'_> {
    fn add_node(
        &mut self,
        node: &gltf::Node<'_>,
        parent: Option<usize>,
    ) -> Result<usize, ImportError> {
        if std::mem::replace(&mut self.visited[node.index()], true) {
            return Err(ImportError::Gltf(format!(
                "node {} is reachable more than once in the scene",
                node.index()
            )));
        }
        let local = local_transform(node)?;
        let meshes = match node.mesh() {
            Some(mesh) => self.import_mesh(&mesh)?,
            None => Vec::new(),
        };
        let index = self.model.nodes.len();
        self.model.nodes.push(ImportedNode {
            name: node.name().map(str::to_owned),
            parent,
            children: Vec::new(),
            local,
            meshes,
        });
        for child in node.children() {
            let child_index = self.add_node(&child, Some(index))?;
            self.model.nodes[index].children.push(child_index);
        }
        Ok(index)
    }

    fn import_mesh(&mut self, mesh: &gltf::Mesh<'_>) -> Result<Vec<usize>, ImportError> {
        if let Some(done) = self.mesh_map.get(&mesh.index()) {
            return Ok(done.clone());
        }
        let mut pieces: Vec<doubled::Piece> = Vec::new();
        for primitive in mesh.primitives() {
            if primitive.mode() != gltf::mesh::Mode::Triangles {
                self.model.warnings.push(format!(
                    "mesh {} primitive {} skipped: mode {:?} is not TRIANGLES",
                    mesh.index(),
                    primitive.index(),
                    primitive.mode()
                ));
                continue;
            }
            let buffers = self.buffers;
            let reader = primitive.reader(|b| Some(&buffers[b.index()].0[..]));
            let positions: Vec<Vec3> = reader
                .read_positions()
                .ok_or(ImportError::MissingPositions {
                    mesh: mesh.index(),
                    primitive: primitive.index(),
                })?
                .map(Vec3::from)
                .collect();
            let indices: Vec<u32> = match reader.read_indices() {
                Some(i) => i.into_u32().collect(),
                None => (0..u32::try_from(positions.len()).map_err(|_| {
                    ImportError::Gltf(format!("mesh {} has too many vertices", mesh.index()))
                })?)
                    .collect(),
            };
            let normals: Option<Vec<Vec3>> =
                reader.read_normals().map(|n| n.map(Vec3::from).collect());
            let pbr = primitive.material().pbr_metallic_roughness();
            let [r, g, b, _] = pbr.base_color_factor();
            let factor = match self.encoding {
                ColorEncoding::Linear => [r, g, b],
                ColorEncoding::Srgb => [srgb_to_linear(r), srgb_to_linear(g), srgb_to_linear(b)],
            };

            let groups = match pbr.base_color_texture() {
                Some(info) if geometry_is_valid(&positions, normals.as_deref(), &indices) => {
                    let uvs: Option<Vec<[f32; 2]>> = reader
                        .read_tex_coords(info.tex_coord())
                        .map(|t| t.into_f32().collect());
                    self.bake(
                        mesh.index(),
                        primitive.index(),
                        &info,
                        uvs,
                        positions.len(),
                        &indices,
                    )
                }
                _ => None,
            };
            match groups {
                Some(groups) => {
                    for group in groups {
                        let [tr, tg, tb] = group.texel;
                        let texel = LinearRgb::from(Srgb8 {
                            r: tr,
                            g: tg,
                            b: tb,
                        });
                        let color = LinearRgb {
                            r: texel.r * factor[0],
                            g: texel.g * factor[1],
                            b: texel.b * factor[2],
                        };
                        let (p, n, i) = texture::sub_mesh(
                            &positions,
                            normals.as_deref(),
                            &indices,
                            &group.triangles,
                        );
                        pieces.push(doubled::Piece {
                            positions: p,
                            normals: n,
                            indices: i,
                            color,
                        });
                    }
                }
                None => {
                    let color = LinearRgb {
                        r: factor[0],
                        g: factor[1],
                        b: factor[2],
                    };
                    pieces.push(doubled::Piece {
                        positions,
                        normals,
                        indices,
                        color,
                    });
                }
            }
        }
        // Before the meshes are built, so that computed normals see one layer only.
        let mut imported = Vec::new();
        for piece in doubled::remove_doubled(pieces) {
            let built = build_mesh(piece.positions, piece.normals, piece.indices, piece.color)
                .map_err(ImportError::InvalidMesh)?;
            self.model.meshes.push(built);
            imported.push(self.model.meshes.len() - 1);
        }
        self.mesh_map.insert(mesh.index(), imported.clone());
        Ok(imported)
    }
}

impl Importer<'_> {
    /// Groups the triangles of a textured primitive by sampled texel. On failure records
    /// a fallback and a warning and returns `None`.
    fn bake(
        &mut self,
        mesh: usize,
        primitive: usize,
        info: &gltf::texture::Info<'_>,
        uvs: Option<Vec<[f32; 2]>>,
        vertex_count: usize,
        indices: &[u32],
    ) -> Option<Vec<texture::TriangleGroup>> {
        let result = self.try_bake(info, uvs, vertex_count, indices);
        match result {
            Ok(groups) => {
                if self.transform_extension_used {
                    self.model.warnings.push(format!(
                        "mesh {mesh} primitive {primitive}: KHR_texture_transform is ignored when baking the texture colour"
                    ));
                }
                Some(groups)
            }
            Err(reason) => {
                self.model.warnings.push(format!(
                    "mesh {mesh} primitive {primitive}: texture colour not baked ({reason}); using baseColorFactor"
                ));
                self.fallbacks.push(TextureFallback {
                    mesh,
                    primitive,
                    reason,
                });
                None
            }
        }
    }

    fn try_bake(
        &mut self,
        info: &gltf::texture::Info<'_>,
        uvs: Option<Vec<[f32; 2]>>,
        vertex_count: usize,
        indices: &[u32],
    ) -> Result<Vec<texture::TriangleGroup>, String> {
        let uvs = uvs.ok_or_else(|| format!("no TEXCOORD_{} attribute", info.tex_coord()))?;
        let image = info.texture().source();
        let loaded = match self.images.entry(image.index()) {
            std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::btree_map::Entry::Vacant(e) => {
                let source = image.source();
                let decoded = match &source {
                    gltf::image::Source::Uri { uri, .. } => {
                        validate_uri(uri).map_err(|err| err.to_string())
                    }
                    gltf::image::Source::View { .. } => Ok(()),
                }
                .and_then(|()| {
                    gltf::image::Data::from_source(source, self.base, self.buffers)
                        .map_err(|err| format!("image cannot be read or decoded: {err}"))
                });
                e.insert(decoded)
            }
        };
        let data = loaded.as_ref().map_err(Clone::clone)?;
        if uvs.len() != vertex_count {
            return Err(format!(
                "TEXCOORD_{} has {} entries for {vertex_count} vertices",
                info.tex_coord(),
                uvs.len()
            ));
        }
        texture::group_triangles(data, &uvs, indices)
    }
}

/// Builds a mesh, with the given normals if present.
fn build_mesh(
    positions: Vec<Vec3>,
    normals: Option<Vec<Vec3>>,
    indices: Vec<u32>,
    color: LinearRgb,
) -> Result<Mesh, MeshError> {
    match normals {
        Some(n) => Mesh::with_normals(positions, n, indices, color),
        None => Mesh::new(positions, indices, color),
    }
}

/// Whether the geometry satisfies the mesh invariants the baking code relies on
/// (otherwise mesh construction reports the precise error).
fn geometry_is_valid(positions: &[Vec3], normals: Option<&[Vec3]>, indices: &[u32]) -> bool {
    !indices.is_empty()
        && indices.len().is_multiple_of(3)
        && indices.iter().all(|&i| (i as usize) < positions.len())
        && normals.is_none_or(|n| n.len() == positions.len())
}

fn local_transform(node: &gltf::Node<'_>) -> Result<Transform, ImportError> {
    match node.transform() {
        gltf::scene::Transform::Decomposed {
            translation,
            rotation,
            scale,
        } => Ok(Transform::new(
            Vec3::from(translation),
            Quat::from_xyzw(rotation[0], rotation[1], rotation[2], rotation[3]).normalize(),
            Vec3::from(scale),
        )),
        gltf::scene::Transform::Matrix { matrix } => {
            Transform::from_mat4(Mat4::from_cols_array_2d(&matrix)).ok_or_else(|| {
                ImportError::Gltf(format!(
                    "node {} has a mirrored or sheared matrix that cannot be decomposed into translation, rotation and scale",
                    node.index()
                ))
            })
        }
    }
}

/// Why a glTF file could not be imported.
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    /// The file (or one of its buffers) could not be read.
    #[error("cannot read {path}: {message}")]
    Io {
        /// The path that failed.
        path: PathBuf,
        /// The underlying I/O error message.
        message: String,
    },
    /// The file is not valid glTF.
    #[error("invalid glTF: {0}")]
    Gltf(String),
    /// The file contains no scene.
    #[error("glTF file has no scene")]
    NoScene,
    /// A primitive has no `POSITION` attribute.
    #[error("mesh {mesh} primitive {primitive} has no POSITION attribute")]
    MissingPositions {
        /// glTF mesh index.
        mesh: usize,
        /// Primitive index within the mesh.
        primitive: usize,
    },
    /// The file requires an extension that is not supported (e.g. Draco compression).
    #[error("glTF file requires unsupported extension {0}")]
    RequiredExtension(String),
    /// Mesh data was rejected by core mesh validation.
    #[error("invalid mesh data: {0}")]
    InvalidMesh(MeshError),
    /// An external buffer or image URI is not valid: a malformed `%` escape, or
    /// percent-decoded bytes that are not UTF-8.
    #[error("invalid URI {uri:?}: malformed percent escape or not UTF-8 after decoding")]
    InvalidUri {
        /// The URI exactly as written in the file.
        uri: String,
    },
}

#[cfg(test)]
mod tests;
