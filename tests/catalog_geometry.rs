//! Geometry of the bundled catalog after import (issue #142): recorded sizes and ground
//! points match the vertices (AC3), models whose triangles were all doubled are found by the
//! interpenetration validator, and open containers do not count as filled (AC5).
//!
//! AC6: `Catalog::verify()` on the bundled index is covered by `catalog.rs` and
//! `catalog_core_set.rs`.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use vektoris::{Diagnostic, Severity, ValidateOptions, validate_shot};
use vektoris_assets::catalog::Catalog;

/// Width and depth of the top of `furniture/table` are 1.767 m and 0.939 m, its top is at
/// 0.686 m (guide §6, `dimensions_m`).
const TABLE_HALF_WIDTH_M: f64 = 0.8835;
const TABLE_TOP_M: f64 = 0.686;

fn bundled() -> Catalog {
    match Catalog::bundled() {
        Ok(c) => c,
        Err(e) => panic!("Catalog::bundled() failed: {e}"),
    }
}

/// Minimum and maximum of all drawn vertices of the loaded model, in metres. Computed here
/// through the node hierarchy, without `ImportedModel::bounds`.
fn vertex_min_max(catalog: &Catalog, id: &str) -> ([f32; 3], [f32; 3]) {
    let model = match catalog.load_model(id) {
        Ok(m) => m,
        Err(e) => panic!("load {id}: {e}"),
    };
    let (mut min, mut max) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    let mut stack: Vec<_> = model
        .roots
        .iter()
        .map(|&r| (r, model.nodes[r].local.to_mat4()))
        .collect();
    while let Some((index, world)) = stack.pop() {
        let node = &model.nodes[index];
        for &mesh in &node.meshes {
            for &p in model.meshes[mesh].positions() {
                let p = world.transform_point3(p).to_array();
                for k in 0..3 {
                    min[k] = min[k].min(p[k]);
                    max[k] = max[k].max(p[k]);
                }
            }
        }
        for &child in &node.children {
            stack.push((child, world * model.nodes[child].local.to_mat4()));
        }
    }
    (min, max)
}

// AC3: for every entry `dimensions_m` is the size of the vertex bounds of the loaded model
// and the ground point (bottom centre) is the origin, both ± 1 mm.
#[test]
fn sizes_and_ground_points_match_the_vertices() {
    const TOLERANCE_M: f32 = 1e-3;
    let catalog = bundled();
    assert_eq!(catalog.entries().len(), 1054, "bundled entries");
    let mut problems = Vec::new();
    for entry in catalog.entries() {
        let (min, max) = vertex_min_max(&catalog, &entry.id);
        let size: [f32; 3] = std::array::from_fn(|k| max[k] - min[k]);
        let ground = [(min[0] + max[0]) / 2.0, min[1], (min[2] + max[2]) / 2.0];
        let size_ok = (0..3).all(|k| (size[k] - entry.dimensions_m[k]).abs() <= TOLERANCE_M);
        if !size_ok {
            problems.push(format!(
                "{}: dimensions_m {:?}, vertices {size:?}",
                entry.id, entry.dimensions_m
            ));
        }
        if !ground.iter().all(|v| v.abs() <= TOLERANCE_M) {
            problems.push(format!("{}: ground point {ground:?}", entry.id));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

// AC3: the two palms that were listed 4.39 m wide and deep are 3.10 m wide and deep. (The
// heights are not affected.)
#[test]
fn detailed_palms_are_listed_with_their_real_width() {
    let catalog = bundled();
    let wrong: Vec<String> = ["detailed_short", "detailed_tall"]
        .iter()
        .map(|name| format!("nature/tree_palm_{name}"))
        .filter_map(|id| {
            let entry = catalog.get(&id).unwrap_or_else(|| panic!("no entry {id}"));
            let [width, _, depth] = entry.dimensions_m;
            let ok = (width - 3.10).abs() <= 0.01 && (depth - 3.10).abs() <= 0.01;
            (!ok).then(|| format!("{id}: {width} x {depth} m"))
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A fresh directory below Cargo's per-test temp dir.
fn scratch_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("catalog_geometry")
        .join(name);
    std::fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

/// The overlaps `validate_shot` reports for a shot with this `set`; `name` is the file name.
fn overlaps(name: &str, set: &Value) -> Vec<Diagnostic> {
    let shot = json!({
        "shot": "doubled_triangles",
        "duration_s": 1.0,
        "fps": 24,
        "set": set,
        "camera": { "position_m": [0.0, 1.6, 8.0], "look_at": [0.0, 0.5, 0.0] }
    });
    let path = scratch_dir("overlaps").join(format!("{}.json", name.replace('/', "_")));
    std::fs::write(&path, shot.to_string()).expect("write shot");
    match validate_shot(&path, &ValidateOptions { catalog: None }) {
        Ok(report) => report
            .diagnostics()
            .iter()
            .filter(|d| d.code == "OBJECTS_INTERPENETRATE")
            .cloned()
            .collect(),
        Err(e) => panic!("{name}: {e}"),
    }
}

// AC5: every triangle of these models is stored twice with opposite winding, and they are
// closed once the doubles are dropped. Placed halfway into a table, from the side (standing
// under the middle of its short edge) and from above (half the height below the table top),
// each is reported as an error.
#[test]
fn models_with_doubled_triangles_are_found_inside_a_table() {
    let catalog = bundled();
    let mut missed = Vec::new();
    for asset in [
        "nature/log",
        "structure/camp_metal_panel",
        "terrain/cliff_corner_large_stone",
    ] {
        let entry = catalog
            .get(asset)
            .unwrap_or_else(|| panic!("no entry {asset}"));
        let half_height = f64::from(entry.dimensions_m[1]) / 2.0;
        for (place, position_m) in [
            ("side", [TABLE_HALF_WIDTH_M, 0.0, 0.0]),
            ("top", [0.0, TABLE_TOP_M - half_height, 0.0]),
        ] {
            let set = json!([
                { "id": "table", "asset": "catalog:furniture/table", "position_m": [0.0, 0.0, 0.0] },
                { "id": "model", "asset": format!("catalog:{asset}"), "position_m": position_m }
            ]);
            let found = overlaps(&format!("{asset}_{place}"), &set);
            let ok = found.len() == 1
                && found[0].objects == ["model", "table"]
                && found[0].severity == Severity::Error;
            if !ok {
                missed.push(format!("{asset} from the {place}: {found:?}"));
            }
        }
    }
    assert!(missed.is_empty(), "{}", missed.join("\n"));
}

// AC5 (regression guard, passes before the clean-up exists): the walls of these containers
// are doubled sheets and stay open after a clean-up. If one layer were dropped, they would
// count as filled. A small box, about a quarter of the container's size, stands free inside,
// 0.02 m above the bottom.
#[test]
fn small_boxes_inside_open_containers_are_not_reported() {
    let mut reported = Vec::new();
    for (container, size_m) in [
        ("furniture/cardboard_box_open", 0.12),
        ("prop/bucket", 0.1),
        ("prop/tent_detailed_open", 0.4),
    ] {
        let found = overlaps(
            container,
            &json!([
                { "id": "container", "asset": format!("catalog:{container}"),
                  "position_m": [0.0, 0.0, 0.0] },
                { "id": "box", "primitive": "box", "size_m": [size_m, size_m, size_m],
                  "position_m": [0.0, 0.02, 0.0] }
            ]),
        );
        if !found.is_empty() {
            reported.push(format!("{container}: {found:?}"));
        }
    }
    assert!(reported.is_empty(), "{}", reported.join("\n"));
}
