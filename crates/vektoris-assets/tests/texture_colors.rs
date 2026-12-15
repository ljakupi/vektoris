//! Integration tests for issue #17: texture colours baked per triangle in `import_gltf`.
//!
//! The palette fixture (see `common/palette.rs`) is written into a temp dir next to a
//! copy of the committed `tests/fixtures/palette_2x2.png`. Expected colours are the
//! texels named in the issue converted with sRGB 255 → linear 1.0 and 0 → 0.0 (exact
//! endpoints of the sRGB transfer function), multiplied by `baseColorFactor`.

#[path = "common/palette.rs"]
mod palette;

use palette::{Palette, write_palette};
use vektoris_assets::gltf_import::{ImportedModel, import_gltf};
use vektoris_core::color::LinearRgb;
use vektoris_core::glam::Vec3;
use vektoris_core::mesh::Mesh;

const COLOR_EPS: f32 = 1e-6;
const EPS: f32 = 1e-5;

fn import(path: &std::path::Path) -> ImportedModel {
    match import_gltf(path) {
        Ok(model) => model,
        Err(e) => panic!("importing {} failed: {e}", path.display()),
    }
}

fn assert_color(actual: LinearRgb, expected: [f32; 3], what: &str) {
    let got = [actual.r, actual.g, actual.b];
    assert!(
        got.iter()
            .zip(expected.iter())
            .all(|(a, e)| (a - e).abs() <= COLOR_EPS),
        "{what}: expected colour {expected:?}, got {got:?}"
    );
}

fn assert_positions(mesh: &Mesh, expected: &[[f32; 3]], what: &str) {
    let got: Vec<Vec3> = mesh.positions().to_vec();
    assert_eq!(got.len(), expected.len(), "{what}: vertex count");
    for (i, (g, e)) in got.iter().zip(expected.iter()).enumerate() {
        assert!(
            (*g - Vec3::from_array(*e)).abs().max_element() <= EPS,
            "{what}: vertex {i}: expected {e:?}, got {g:?}"
        );
    }
}

const QUAD_A: [[f32; 3]; 4] = [
    [0.0, 0.0, 0.0],
    [1.0, 0.0, 0.0],
    [1.0, 1.0, 0.0],
    [0.0, 1.0, 0.0],
];
const QUAD_B: [[f32; 3]; 4] = [
    [2.0, 0.0, 0.0],
    [3.0, 0.0, 0.0],
    [3.0, 1.0, 0.0],
    [2.0, 1.0, 0.0],
];

/// Checks the two baked meshes: red (quad A) then blue (quad B), with the given colours.
fn assert_two_baked_meshes(model: &ImportedModel, red: [f32; 3], blue: [f32; 3]) {
    assert_eq!(model.nodes.len(), 1, "node count");
    assert_eq!(
        model.meshes.len(),
        2,
        "one mesh per distinct texel colour, got {} meshes",
        model.meshes.len()
    );
    assert_eq!(model.nodes[0].meshes, vec![0, 1], "node 0 meshes in order");
    let (a, b) = (&model.meshes[0], &model.meshes[1]);
    assert_color(a.base_color(), red, "first mesh (red quad A)");
    assert_color(b.base_color(), blue, "second mesh (blue quad B)");
    for (mesh, quad, what) in [(a, &QUAD_A, "quad A"), (b, &QUAD_B, "quad B")] {
        assert_eq!(mesh.triangle_count(), 2, "{what}: triangle count");
        // Only the vertices its triangles use, in original order; triangles keep their
        // corners: (0 1 2), (0 2 3) relative to the quad.
        assert_positions(mesh, quad, what);
        assert_eq!(mesh.indices(), &[0, 1, 2, 0, 2, 3], "{what}: indices");
        for (i, n) in mesh.normals().iter().enumerate() {
            assert!(
                (*n - Vec3::Z).abs().max_element() <= EPS,
                "{what}: given normal {i} is (0,0,1), got {n:?}"
            );
        }
    }
}

// AC5: factor [1,1,1,1] -> two meshes on the node, red (1,0,0) then blue (0,0,1), each
// with 2 triangles and 4 vertices.
#[test]
fn palette_bakes_red_then_blue() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = write_palette(dir.path(), &Palette::standard());
    let model = import(&path);
    assert_two_baked_meshes(&model, [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
    assert!(model.warnings.is_empty(), "warnings: {:?}", model.warnings);
}

// AC5: factor [0.5,1,1,1] multiplies per channel: red (0.5,0,0), blue (0,0,1).
#[test]
fn palette_colour_is_multiplied_by_factor() {
    let dir = tempfile::tempdir().expect("temp dir");
    let palette = Palette {
        factor: [0.5, 1.0, 1.0, 1.0],
        ..Palette::standard()
    };
    let model = import(&write_palette(dir.path(), &palette));
    assert_two_baked_meshes(&model, [0.5, 0.0, 0.0], [0.0, 0.0, 1.0]);
}

// AC5 (scope: UV wrapping): quad B's u shifted by -1 (mean u = -0.25) wraps with
// rem_euclid to 0.75 -> texel x = floor(0.75 * 2) = 1 -> still blue.
#[test]
fn uvs_outside_unit_range_wrap() {
    let dir = tempfile::tempdir().expect("temp dir");
    let palette = Palette {
        quad_b_u_offset: -1.0,
        ..Palette::standard()
    };
    let model = import(&write_palette(dir.path(), &palette));
    assert_two_baked_meshes(&model, [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
}

// AC5 (scope: a glTF mesh used by several nodes is still imported once): both nodes
// reference the same two baked meshes.
#[test]
fn shared_mesh_is_baked_once() {
    let dir = tempfile::tempdir().expect("temp dir");
    let palette = Palette {
        two_nodes: true,
        ..Palette::standard()
    };
    let model = import(&write_palette(dir.path(), &palette));
    assert_eq!(model.nodes.len(), 2, "node count");
    assert_eq!(model.meshes.len(), 2, "meshes imported once");
    assert_eq!(model.nodes[0].meshes, vec![0, 1], "node 0 meshes");
    assert_eq!(model.nodes[1].meshes, vec![0, 1], "node 1 meshes");
    assert_color(model.meshes[0].base_color(), [1.0, 0.0, 0.0], "mesh 0");
    assert_color(model.meshes[1].base_color(), [0.0, 0.0, 1.0], "mesh 1");
}

// AC5 (regression guard named in the issue): existing untextured imports are unchanged;
// BoxVertexColors.glb stays one white mesh with 12 triangles.
#[test]
fn untextured_box_vertex_colors_stays_one_white_mesh() {
    let path = vektoris_testkit::paths::fixture("conformance/BoxVertexColors/BoxVertexColors.glb");
    let model = import(&path);
    assert_eq!(model.meshes.len(), 1, "mesh count");
    assert_eq!(model.meshes[0].triangle_count(), 12, "triangle count");
    assert_color(model.meshes[0].base_color(), [1.0, 1.0, 1.0], "base colour");
}

fn assert_fallback(model: &ImportedModel, factor_rgb: [f32; 3]) {
    assert_eq!(
        model.meshes.len(),
        1,
        "fallback: one mesh for the primitive"
    );
    assert_eq!(model.nodes[0].meshes, vec![0], "node 0 meshes");
    assert_eq!(
        model.meshes[0].triangle_count(),
        4,
        "all four triangles kept"
    );
    assert_eq!(
        model.meshes[0].positions().len(),
        8,
        "all eight vertices kept"
    );
    assert_color(model.meshes[0].base_color(), factor_rgb, "factor colour");
    assert!(
        model
            .warnings
            .iter()
            .any(|w| w.contains("mesh 0") && w.contains("primitive 0")),
        "a warning names mesh 0 primitive 0, got {:?}",
        model.warnings
    );
}

// AC6: without TEXCOORD_0 the primitive imports as one mesh with the factor colour and a
// warning naming mesh 0 primitive 0.
#[test]
fn missing_uvs_fall_back_to_factor_with_warning() {
    let dir = tempfile::tempdir().expect("temp dir");
    let palette = Palette {
        factor: [0.25, 0.5, 0.75, 1.0],
        uvs: false,
        ..Palette::standard()
    };
    let model = import(&write_palette(dir.path(), &palette));
    assert_fallback(&model, [0.25, 0.5, 0.75]);
}

// AC6 (scope: unreadable image is a fallback, not an error): the PNG is removed after
// writing the fixture.
#[test]
fn missing_image_falls_back_to_factor_with_warning() {
    let dir = tempfile::tempdir().expect("temp dir");
    let palette = Palette {
        factor: [0.25, 0.5, 0.75, 1.0],
        ..Palette::standard()
    };
    let path = write_palette(dir.path(), &palette);
    std::fs::remove_file(dir.path().join("textures/palette_2x2.png")).expect("remove png");
    let model = import(&path);
    assert_fallback(&model, [0.25, 0.5, 0.75]);
}
