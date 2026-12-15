//! Per-render cache of uploaded meshes, keyed by [`MeshId`].

use std::collections::BTreeMap;

use vektoris_core::mesh::Mesh;
use vektoris_scene::{MeshId, Scene};
use wgpu::util::DeviceExt;

/// One interleaved vertex: position (m) and unit normal.
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Vertex {
    position: [f32; 3],
    normal: [f32; 3],
}

/// A mesh uploaded to the GPU with face normals (one vertex per triangle corner).
#[derive(Debug)]
pub(crate) struct GpuMesh {
    pub(crate) vertices: wgpu::Buffer,
    pub(crate) indices: wgpu::Buffer,
    pub(crate) index_count: u32,
}

/// Uploads each mesh of a scene at most once.
#[derive(Debug, Default)]
pub(crate) struct MeshCache {
    meshes: BTreeMap<MeshId, GpuMesh>,
}

impl MeshCache {
    /// Uploads `id` (flat shaded) unless it is already cached.
    pub(crate) fn ensure(&mut self, device: &wgpu::Device, scene: &Scene, id: MeshId) {
        self.meshes
            .entry(id)
            .or_insert_with(|| upload(device, &scene.mesh(id).to_flat_shaded()));
    }

    /// The uploaded mesh for `id`, if [`MeshCache::ensure`] was called for it.
    pub(crate) fn get(&self, id: MeshId) -> Option<&GpuMesh> {
        self.meshes.get(&id)
    }
}

fn upload(device: &wgpu::Device, mesh: &Mesh) -> GpuMesh {
    let vertices: Vec<Vertex> = mesh
        .positions()
        .iter()
        .zip(mesh.normals())
        .map(|(p, n)| Vertex {
            position: p.to_array(),
            normal: n.to_array(),
        })
        .collect();
    let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("mesh vertices"),
        contents: bytemuck::cast_slice(&vertices),
        usage: wgpu::BufferUsages::VERTEX,
    });
    let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("mesh indices"),
        contents: bytemuck::cast_slice(mesh.indices()),
        usage: wgpu::BufferUsages::INDEX,
    });
    GpuMesh {
        vertices: vertex_buffer,
        indices: index_buffer,
        index_count: u32::try_from(mesh.indices().len()).unwrap_or(u32::MAX),
    }
}
