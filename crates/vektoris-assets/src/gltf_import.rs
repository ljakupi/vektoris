//! Import of static glTF 2.0 models (`.gltf` with external buffers, `.glb`) into
//! `vektoris-core` meshes and a node hierarchy.
//!
//! Only the default scene (or scene 0) is imported. Each triangle primitive becomes one
//! [`Mesh`] with the material's `baseColorFactor` RGB as linear base colour (glTF default
//! white without a material); textures, vertex colours and extensions are ignored.
//! Skins and animations are not imported here.

use std::path::{Path, PathBuf};

use std::collections::BTreeMap;

use vektoris_core::Transform;
use vektoris_core::color::LinearRgb;
use vektoris_core::geometry::Aabb;
use vektoris_core::glam::{Mat4, Quat, Vec3};
use vektoris_core::mesh::{Mesh, MeshError};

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
                let b = mesh.bounds().transformed(&world);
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
    Ok(importer.model)
}

/// Ok if `uri` is a `data:` URI or percent-decodes to valid UTF-8.
///
/// # Errors
/// Returns [`ImportError::InvalidUri`] for a malformed `%` escape or percent-decoded
/// bytes that are not UTF-8.
pub(crate) fn validate_uri(uri: &str) -> Result<(), ImportError> {
    let invalid = || ImportError::InvalidUri {
        uri: uri.to_owned(),
    };
    if uri.starts_with("data:") {
        return Ok(());
    }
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
    std::str::from_utf8(&decoded).map_err(|_| invalid())?;
    Ok(())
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
        let mut imported = Vec::new();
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
            let reader = primitive.reader(|b| Some(&self.buffers[b.index()].0[..]));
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
            let [r, g, b, _] = primitive
                .material()
                .pbr_metallic_roughness()
                .base_color_factor();
            let color = LinearRgb { r, g, b };
            let built = match reader.read_normals() {
                Some(n) => {
                    Mesh::with_normals(positions, n.map(Vec3::from).collect(), indices, color)
                }
                None => Mesh::new(positions, indices, color),
            };
            self.model
                .meshes
                .push(built.map_err(ImportError::InvalidMesh)?);
            imported.push(self.model.meshes.len() - 1);
        }
        self.mesh_map.insert(mesh.index(), imported.clone());
        Ok(imported)
    }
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
