//! Doubled triangles (issue #142, AC4): the importer drops one triangle of each pair with
//! the same three positions (rounded to 1e-5 m in mesh space) and opposite winding, across
//! all primitives of one glTF mesh, and keeps the one drawn first. It does so only if what
//! remains of the glTF mesh is closed; otherwise the mesh is imported unchanged.
//!
//! Draw order is the order of `ImportedModel::meshes` and, inside a mesh, of its triangles.
//! Fixtures are written by the tests; expected values follow from the issue by hand.

#[path = "common/gltf_writer.rs"]
mod gltf_writer;

use std::collections::BTreeMap;

use gltf_writer::{Prim, write_gltf};
use serde_json::{Value, json};
use vektoris_assets::gltf_import::{ImportedModel, import_gltf};
use vektoris_core::color::LinearRgb;
use vektoris_core::glam::Vec3;
use vektoris_core::mesh::Mesh;

const GREEN: [f32; 3] = [0.0, 1.0, 0.0];
const BROWN: [f32; 3] = [0.5, 0.25, 0.125];
const RED: [f32; 3] = [1.0, 0.0, 0.0];
const EPS: f32 = 1e-5;

/// Imports a file with these meshes; node `i` draws mesh `node_meshes[i]`.
fn import(meshes: &[Vec<Prim>], node_meshes: &[usize]) -> ImportedModel {
    let nodes: Vec<Value> = node_meshes.iter().map(|m| json!({ "mesh": m })).collect();
    let roots: Vec<usize> = (0..nodes.len()).collect();
    let dir = tempfile::tempdir().expect("temp dir");
    let path = write_gltf(dir.path(), meshes, &json!(nodes), &roots);
    match import_gltf(&path) {
        Ok(model) => model,
        Err(e) => panic!("import failed: {e}"),
    }
}

/// Corner `i` of the cube `[-0.5, 0.5]³`: bits 0, 1, 2 of `i` select the maximum of x, y, z.
fn cube_positions() -> Vec<[f32; 3]> {
    (0..8u8)
        .map(|i| [0, 1, 2].map(|k| f32::from((i >> k) & 1) - 0.5))
        .collect()
}

/// 12 triangles, counter-clockwise seen from outside.
fn cube_triangles() -> Vec<[u32; 3]> {
    let quads: [[u32; 4]; 6] = [
        [0, 4, 6, 2], // -X
        [5, 1, 3, 7], // +X
        [0, 1, 5, 4], // -Y
        [2, 6, 7, 3], // +Y
        [0, 2, 3, 1], // -Z
        [4, 5, 7, 6], // +Z
    ];
    quads
        .iter()
        .flat_map(|&[a, b, c, d]| [[a, b, c], [a, c, d]])
        .collect()
}

/// The same triangles with opposite winding, each starting at another corner.
fn reversed(triangles: &[[u32; 3]]) -> Vec<[u32; 3]> {
    triangles.iter().map(|&[a, b, c]| [b, a, c]).collect()
}

fn cube(color: [f32; 3]) -> Prim {
    Prim {
        positions: cube_positions(),
        triangles: cube_triangles(),
        color,
        ..Prim::default()
    }
}

fn inner_cube(color: [f32; 3]) -> Prim {
    Prim {
        triangles: reversed(&cube_triangles()),
        ..cube(color)
    }
}

/// The cube's triangles without the two of its +Y face.
fn without_top(triangles: &[[u32; 3]]) -> Vec<[u32; 3]> {
    [&triangles[..6], &triangles[8..]].concat()
}

/// A cube without its top face, every triangle doubled, in one primitive (20 triangles).
fn doubled_open_cube(color: [f32; 3]) -> Prim {
    let outer = without_top(&cube_triangles());
    Prim {
        triangles: [outer.clone(), reversed(&outer)].concat(),
        ..cube(color)
    }
}

/// Corner positions of every triangle, in order.
fn corners(mesh: &Mesh) -> Vec<[Vec3; 3]> {
    let p = mesh.positions();
    mesh.indices()
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| t.map(|i| p[i as usize]))
        .collect()
}

/// Whether every directed edge (by position, 1e-4) has exactly one opposite edge.
fn is_closed(mesh: &Mesh) -> bool {
    let key = |p: Vec3| p.to_array().map(|v| (v * 1e4).round() as i32);
    let mut edges: BTreeMap<_, u32> = BTreeMap::new();
    for [a, b, c] in corners(mesh) {
        for (from, to) in [(a, b), (b, c), (c, a)] {
            *edges.entry((key(from), key(to))).or_insert(0) += 1;
        }
    }
    edges
        .iter()
        .all(|(&(from, to), &n)| n == 1 && edges.get(&(to, from)) == Some(&1))
}

fn assert_color(mesh: &Mesh, [r, g, b]: [f32; 3], what: &str) {
    assert_eq!(mesh.base_color(), LinearRgb { r, g, b }, "{what}: colour");
}

/// The mesh is the outward-facing cube: 12 triangles, closed, face normals pointing out.
fn assert_outward_cube(mesh: &Mesh, what: &str) {
    assert_eq!(mesh.triangle_count(), 12, "{what}: triangle count");
    assert!(is_closed(mesh), "{what}: not closed");
    for [a, b, c] in corners(mesh) {
        let outward = (b - a).cross(c - a).dot(a + b + c);
        assert!(outward > 0.0, "{what}: triangle {a:?} {b:?} {c:?} faces in");
    }
}

// AC4: a cube without doubles is unchanged. With all triangles doubled (shared vertices,
// first each triangle followed by its double, then all doubles at the end) the import has
// the 12 outward triangles in their order. The file has no normals: the computed ones are
// those of the plain cube (normals summed over both layers would cancel out).
#[test]
fn doubled_cube_is_imported_once() {
    let plain = import(&[vec![cube(GREEN)]], &[0]);
    assert_eq!(plain.meshes.len(), 1);
    let plain = &plain.meshes[0];
    assert_outward_cube(plain, "plain cube");
    let expected: Vec<Vec3> = cube_positions().into_iter().map(Vec3::from).collect();
    assert_eq!(plain.positions(), expected, "plain cube: positions");
    assert_eq!(
        plain.indices(),
        cube_triangles().as_flattened(),
        "plain cube: indices"
    );

    let (outer, inner) = (cube_triangles(), reversed(&cube_triangles()));
    let interleaved = outer.iter().zip(&inner).flat_map(|(&a, &b)| [a, b]);
    for (what, triangles) in [
        ("interleaved", interleaved.collect::<Vec<_>>()),
        ("appended", [outer.clone(), inner.clone()].concat()),
    ] {
        assert_eq!(triangles.len(), 24, "{what}: fixture");
        let model = import(
            &[vec![Prim {
                triangles,
                ..cube(GREEN)
            }]],
            &[0],
        );
        assert_eq!(model.meshes.len(), 1, "{what}: mesh count");
        let mesh = &model.meshes[0];
        assert_outward_cube(mesh, what);
        assert_color(mesh, GREEN, what);
        assert_eq!(corners(mesh), corners(plain), "{what}: triangles");
        for (p, n) in mesh.positions().iter().zip(mesh.normals()) {
            let i = plain.positions().iter().position(|q| q == p);
            let want = plain.normals()[i.expect("a corner of the cube")];
            assert!(
                (*n - want).abs().max_element() <= EPS,
                "{what}: normal at {p:?} is {n:?}, expected {want:?}"
            );
        }
    }
}

// AC4 (scope: "rounded to 1e-5 m"): the doubles have their own vertices, 2e-6 m off, and
// given normals that point inwards. Only the first layer remains, with its normals. The
// inner wall of a hollow box, 1 mm behind the faces, is closed itself, is not a double and
// stays.
#[test]
fn doubles_with_their_own_vertices_are_matched_by_rounded_position() {
    let outer = cube_positions();
    let normals: Vec<[f32; 3]> = outer.iter().map(|p| p.map(|v| v * 2.0)).collect();
    let moved = outer.iter().map(|p| p.map(|v| v + 2e-6));
    let wall = outer.iter().map(|p| p.map(|v| v * 0.998));
    let inward = reversed(&cube_triangles());
    let mut triangles = cube_triangles();
    triangles.extend(inward.iter().map(|t| t.map(|i| i + 8)));
    triangles.extend(inward.iter().map(|t| t.map(|i| i + 16)));
    let inward_normals = normals.iter().map(|n| n.map(|v| -v));
    let prim = Prim {
        positions: outer.iter().copied().chain(moved).chain(wall).collect(),
        normals: Some(
            normals
                .iter()
                .copied()
                .chain(inward_normals.clone())
                .chain(inward_normals)
                .collect(),
        ),
        triangles,
        color: GREEN,
        ..Prim::default()
    };
    let model = import(&[vec![prim]], &[0]);
    assert_eq!(model.meshes.len(), 1);
    let mesh = &model.meshes[0];
    assert_eq!(mesh.triangle_count(), 24, "outer layer and inner wall");
    let found = corners(mesh);
    let p: Vec<Vec3> = outer.iter().copied().map(Vec3::from).collect();
    for (t, want) in found.iter().zip(cube_triangles()) {
        assert_eq!(*t, want.map(|i| p[i as usize]), "first layer kept");
    }
    for t in &found[12..] {
        assert!(
            t.iter()
                .all(|v| (v.abs() - Vec3::splat(0.499)).abs().max_element() <= EPS),
            "inner wall kept, got {t:?}"
        );
    }
    for tri in &mesh.indices().as_chunks::<3>().0[..12] {
        for &i in tri {
            let (p, n) = (mesh.positions()[i as usize], mesh.normals()[i as usize]);
            assert!(n.dot(p) > 0.8, "normal {n:?} at {p:?} belongs to layer 1");
        }
    }
}

// AC4: two layers of different colours in two primitives: only the first one remains, also
// when that is the inward-facing one. The second primitive produces no mesh.
#[test]
fn only_the_colour_of_the_first_layer_remains() {
    for (what, first, second, outward) in [
        ("outer first", cube(GREEN), inner_cube(BROWN), 1.0),
        ("inner first", inner_cube(BROWN), cube(GREEN), -1.0),
    ] {
        let color = first.color;
        let model = import(&[vec![first, second]], &[0]);
        assert_eq!(model.meshes.len(), 1, "{what}: mesh count");
        assert_eq!(model.nodes[0].meshes, [0], "{what}: meshes of the node");
        let mesh = &model.meshes[0];
        assert_eq!(mesh.triangle_count(), 12, "{what}: triangle count");
        assert!(is_closed(mesh), "{what}: not closed");
        assert_color(mesh, color, what);
        for [a, b, c] in corners(mesh) {
            let side = (b - a).cross(c - a).dot(a + b + c) * outward;
            assert!(side > 0.0, "{what}: triangle of the other layer");
        }
    }
}

// Scope: the second primitive doubles only the −X and +X faces and has a closed cube of its
// own, 3 m away: it keeps that cube and loses the four doubles. A third primitive that
// repeats the first one with the same winding is not touched.
#[test]
fn only_the_doubled_triangles_of_a_primitive_are_dropped() {
    let away = cube_positions()
        .into_iter()
        .map(|[x, y, z]| [x + 3.0, y, z]);
    let positions: Vec<[f32; 3]> = cube_positions().into_iter().chain(away).collect();
    let mut triangles = reversed(&cube_triangles()[..4]);
    triangles.extend(cube_triangles().iter().map(|t| t.map(|i| i + 8)));
    let second = Prim {
        positions: positions.clone(),
        triangles,
        color: BROWN,
        ..Prim::default()
    };
    let model = import(&[vec![cube(GREEN), second, cube(RED)]], &[0]);
    assert_eq!(model.meshes.len(), 3, "mesh count");
    assert_eq!(model.nodes[0].meshes, [0, 1, 2]);
    assert_outward_cube(&model.meshes[0], "first primitive");
    assert_color(&model.meshes[0], GREEN, "first primitive");
    let own: Vec<[Vec3; 3]> = cube_triangles()
        .iter()
        .map(|t| t.map(|i| Vec3::from(positions[i as usize + 8])))
        .collect();
    assert_eq!(corners(&model.meshes[1]), own, "second: only its own cube");
    assert_color(&model.meshes[1], BROWN, "second primitive");
    assert_outward_cube(&model.meshes[2], "same winding: not touched");
    assert_color(&model.meshes[2], RED, "third primitive");
}

// Scope: pairs are searched, and closedness is decided, within one glTF mesh. Mesh 1 is the
// reverse of mesh 0 and stays; mesh 2 is open after a clean-up and stays doubled; the doubles
// inside mesh 0 are dropped, and both nodes that use mesh 0 draw the same result.
#[test]
fn each_mesh_is_cleaned_on_its_own() {
    let doubled = vec![cube(GREEN), inner_cube(BROWN)];
    let meshes = [
        doubled,
        vec![inner_cube(BROWN)],
        vec![doubled_open_cube(RED)],
    ];
    let model = import(&meshes, &[0, 1, 0, 2]);
    assert_eq!(model.meshes.len(), 3, "mesh count");
    let drawn: Vec<&[usize]> = model.nodes.iter().map(|n| n.meshes.as_slice()).collect();
    assert_eq!(drawn, [&[0][..], &[1], &[0], &[2]], "meshes per node");
    assert_outward_cube(&model.meshes[0], "mesh 0");
    assert_color(&model.meshes[0], GREEN, "mesh 0");
    assert_eq!(model.meshes[1].triangle_count(), 12, "mesh 1");
    assert_color(&model.meshes[1], BROWN, "mesh 1");
    assert_eq!(model.meshes[2].triangle_count(), 20, "mesh 2");
}

/// Asserts that mesh `index` of `model` has exactly the vertices, triangles and colour of
/// `prim`.
fn assert_unchanged(model: &ImportedModel, index: usize, prim: &Prim, what: &str) {
    let mesh = &model.meshes[index];
    let positions: Vec<Vec3> = prim.positions.iter().copied().map(Vec3::from).collect();
    assert_eq!(mesh.positions(), positions, "{what}: positions");
    assert_eq!(
        mesh.indices(),
        prim.triangles.as_flattened(),
        "{what}: indices"
    );
    assert_color(mesh, prim.color, what);
}

// AC4: a doubled cube without its top face is open after a clean-up, so it is imported
// unchanged, with both layers: in one primitive, and in two of different colours. The same
// holds for a closed doubled cube in one glTF mesh with a doubled sheet: what remains of
// the whole mesh would be open. (Guard: passes before the clean-up exists.)
#[test]
fn doubled_meshes_that_stay_open_are_unchanged() {
    let one = doubled_open_cube(GREEN);
    let model = import(&[vec![one.clone()]], &[0]);
    assert_eq!(model.meshes.len(), 1, "one primitive: mesh count");
    assert_unchanged(&model, 0, &one, "one primitive");

    let outer = Prim {
        triangles: without_top(&cube_triangles()),
        ..cube(GREEN)
    };
    let inner = Prim {
        triangles: reversed(&outer.triangles),
        ..cube(BROWN)
    };
    let model = import(&[vec![outer.clone(), inner.clone()]], &[0]);
    assert_eq!(model.meshes.len(), 2, "two primitives: mesh count");
    assert_eq!(model.nodes[0].meshes, [0, 1]);
    assert_unchanged(&model, 0, &outer, "outer layer");
    assert_unchanged(&model, 1, &inner, "inner layer");

    let sheet = Prim {
        positions: vec![[2.0, 0.0, 0.0], [3.0, 0.0, 0.0], [2.0, 1.0, 0.0]],
        triangles: vec![[0, 1, 2], [1, 0, 2]],
        color: RED,
        ..Prim::default()
    };
    let prims = [cube(GREEN), inner_cube(BROWN), sheet];
    let model = import(&[prims.to_vec()], &[0]);
    assert_eq!(model.meshes.len(), 3, "cube and sheet: mesh count");
    for (i, prim) in prims.iter().enumerate() {
        assert_unchanged(&model, i, prim, &format!("cube and sheet, primitive {i}"));
    }
}

// Scope ("keeps the one that is drawn first"): in a textured primitive the triangles are
// grouped by texel, so the draw order is not the file order. File: one red triangle of the
// outer layer, the whole blue inner layer, the other red ones. The red mesh is drawn before
// the blue one, so the outer layer stays and no blue mesh is left.
#[test]
fn the_first_drawn_of_two_texture_colours_remains() {
    let inner = reversed(&cube_triangles());
    let mut triangles = cube_triangles();
    triangles.splice(1..1, inner.iter().map(|t| t.map(|i| i + 8)));
    assert_eq!(triangles.len(), 24, "fixture");
    // Texel centres of the palette: red (0.25, 0.25), blue (0.75, 0.25).
    let prim = Prim {
        positions: [cube_positions(), cube_positions()].concat(),
        uvs: Some([[[0.25, 0.25]; 8], [[0.75, 0.25]; 8]].concat()),
        triangles,
        color: [1.0; 3],
        ..Prim::default()
    };
    let model = import(&[vec![prim]], &[0]);
    assert!(model.warnings.is_empty(), "{:?}", model.warnings);
    assert_eq!(model.meshes.len(), 1, "only the red mesh remains");
    assert_color(&model.meshes[0], RED, "red mesh");
    assert_outward_cube(&model.meshes[0], "red mesh");
}
