//! Sampling of base-colour textures for the per-triangle colour baking of `import_gltf`.

use vektoris_core::glam::Vec3;

/// Triangles of one primitive that sample the same 8-bit sRGB texel value.
pub(super) struct TriangleGroup {
    /// The sRGB texel value.
    pub(super) texel: [u8; 3],
    /// Triangle numbers (index into the primitive's index list divided by three).
    pub(super) triangles: Vec<usize>,
}

/// Samples the texel at `uv` (nearest texel, wrapped into [0, 1] only if outside it, UV
/// origin top-left). Alpha is ignored; grey formats replicate the red channel.
pub(super) fn sample(image: &gltf::image::Data, uv: [f32; 2]) -> Result<[u8; 3], String> {
    use gltf::image::Format;
    let channels = match image.format {
        Format::R8 => 1,
        Format::R8G8 => 2,
        Format::R8G8B8 => 3,
        Format::R8G8B8A8 => 4,
        other => return Err(format!("unsupported image format {other:?}")),
    };
    let (w, h) = (image.width as usize, image.height as usize);
    if w == 0 || h == 0 {
        return Err("image has no pixels".to_owned());
    }
    let x = texel_coordinate(uv[0], w);
    let y = texel_coordinate(uv[1], h);
    let start = (y * w + x) * channels;
    let px = image
        .pixels
        .get(start..start + channels)
        .ok_or_else(|| "image data is shorter than its dimensions".to_owned())?;
    Ok(match channels {
        1 | 2 => [px[0], px[0], px[0]],
        _ => [px[0], px[1], px[2]],
    })
}

fn texel_coordinate(value: f32, size: usize) -> usize {
    let wrapped = if (0.0..=1.0).contains(&value) {
        value
    } else {
        value.rem_euclid(1.0)
    };
    // Truncation is the floor for non-negative values; NaN becomes 0.
    let scaled = (wrapped * size as f32) as usize;
    scaled.min(size - 1)
}

/// Groups the triangles by the texel sampled at the mean of their three UVs, in order of
/// first occurrence. `indices` must hold valid indices into `uvs`.
pub(super) fn group_triangles(
    image: &gltf::image::Data,
    uvs: &[[f32; 2]],
    indices: &[u32],
) -> Result<Vec<TriangleGroup>, String> {
    let mut groups: Vec<TriangleGroup> = Vec::new();
    for (number, tri) in indices.as_chunks::<3>().0.iter().enumerate() {
        let [a, b, c] = tri.map(|i| uvs[i as usize]);
        let mean = [(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0];
        let texel = sample(image, mean)?;
        match groups.iter_mut().find(|g| g.texel == texel) {
            Some(group) => group.triangles.push(number),
            None => groups.push(TriangleGroup {
                texel,
                triangles: vec![number],
            }),
        }
    }
    Ok(groups)
}

/// Geometry of a sub-mesh: positions, optional normals and indices.
pub(super) type SubMesh = (Vec<Vec3>, Option<Vec<Vec3>>, Vec<u32>);

/// Extracts the given triangles with only the vertices they use (original order).
/// `normals`, if given, must be as long as `positions`.
pub(super) fn sub_mesh(
    positions: &[Vec3],
    normals: Option<&[Vec3]>,
    indices: &[u32],
    triangles: &[usize],
) -> SubMesh {
    let mut used = vec![false; positions.len()];
    for &t in triangles {
        for &i in &indices[t * 3..t * 3 + 3] {
            used[i as usize] = true;
        }
    }
    let mut remap = vec![0_u32; positions.len()];
    let mut out_positions = Vec::new();
    let mut out_normals = normals.map(|_| Vec::new());
    for (old, _) in used.iter().enumerate().filter(|(_, u)| **u) {
        remap[old] = u32::try_from(out_positions.len()).unwrap_or(u32::MAX);
        out_positions.push(positions[old]);
        if let (Some(out), Some(src)) = (out_normals.as_mut(), normals) {
            out.push(src[old]);
        }
    }
    let out_indices = triangles
        .iter()
        .flat_map(|&t| indices[t * 3..t * 3 + 3].iter().map(|&i| remap[i as usize]))
        .collect();
    (out_positions, out_normals, out_indices)
}
