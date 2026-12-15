//! Integration tests for issue #21: `build_scene` places set and cast entries of a shot.
//!
//! Expected values are hand-computed from the placement rule of the issue:
//! root = T(position_m) · R · S(scale), where R comes from `yaw_deg` (CCW about +Y seen
//! from above) or `rotation_deg` (intrinsic XYZ), and the mesh/model ground point (centre
//! of the bounds' bottom face) sits at the local origin.
//!
//! Fixture catalog: built in a temp dir with `ingest_pack` (scale 1, up `+y`, forward
//! `+z`) from the CC0-1.0 conformance models (see `tests/conformance/LICENSES.md`):
//! - `furniture/crate_cube` ← `BoxVertexColors.glb`: a unit cube spanning [0, 1]³.
//! - `furniture/crate_panel` ← `Triangle.gltf`: one triangle (0,0,0), (1,0,0), (0,1,0).
//! - `props/simple_meshes` ← `SimpleMeshes.gltf`: two triangles, the second shifted +1 x.
//!
//! After normalisation every catalog model has its ground point at the origin, so the
//! crate occupies x, z ∈ [−0.5, 0.5], y ∈ [0, 1] before placement.
//!
//! World bounds of one object are the union of the transformed mesh bounds of every
//! `draw_list` item whose parent chain reaches the object's group node.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use tempfile::TempDir;
use vektoris_assets::catalog::Catalog;
use vektoris_assets::ingest::ingest_pack;
use vektoris_core::color::{LinearRgb, Srgb8};
use vektoris_core::geometry::Aabb;
use vektoris_core::glam::Vec3;
use vektoris_scene::generators::GeneratorError;
use vektoris_scene::primitives::PrimitiveError;
use vektoris_scene::{BuildError, BuiltScene, NodeId, Scene, build_scene};
use vektoris_schema::{ValidShot, load_json};

const EPS: f32 = 1e-4;

// ---------------------------------------------------------------------------------------
// Fixtures and helpers
// ---------------------------------------------------------------------------------------

fn conformance(relative: &str) -> PathBuf {
    vektoris_testkit::paths::fixture(format!("conformance/{relative}"))
}

/// A fixture catalog in a temp dir, ingested from the CC0 conformance models.
struct FixtureCatalog {
    _staging: TempDir,
    _manifests: TempDir,
    _root: TempDir,
    catalog: Catalog,
}

fn fixture_catalog() -> FixtureCatalog {
    let staging = tempfile::tempdir().expect("staging dir");
    let manifests = tempfile::tempdir().expect("manifest dir");
    let root = tempfile::tempdir().expect("catalog dir");
    std::fs::create_dir_all(root.path().join("core")).expect("create core");
    std::fs::write(
        root.path().join("index.json"),
        "{\n  \"format_version\": 1,\n  \"entries\": []\n}\n",
    )
    .expect("write index");

    let s = staging.path();
    std::fs::copy(
        conformance("BoxVertexColors/BoxVertexColors.glb"),
        s.join("crate.glb"),
    )
    .expect("stage box");
    for (dir, files) in [
        ("tri", ["Triangle/Triangle.gltf", "Triangle/Triangle.bin"]),
        (
            "simple",
            [
                "SimpleMeshes/SimpleMeshes.gltf",
                "SimpleMeshes/SimpleMeshes.bin",
            ],
        ),
    ] {
        std::fs::create_dir_all(s.join(dir)).expect("create staging subdir");
        for f in files {
            let name = Path::new(f).file_name().expect("file name");
            std::fs::copy(conformance(f), s.join(dir).join(name)).expect("stage file");
        }
    }

    let manifest = manifests.path().join("fixture_pack.json");
    std::fs::write(
        &manifest,
        r##"{
  "pack": "fixture_pack",
  "source": "khronos",
  "license": {
    "spdx": "CC0-1.0",
    "author": "Marco Hutter",
    "source_name": "Khronos glTF-Sample-Assets",
    "source_url": "https://github.com/KhronosGroup/glTF-Sample-Assets"
  },
  "normalize": { "scale": 1.0, "up": "+y", "forward": "+z" },
  "files": [
    { "path": "crate.glb", "id": "furniture/crate_cube", "tags": ["crate", "box"], "description": "Unit crate cube" },
    { "path": "tri/Triangle.gltf", "id": "furniture/crate_panel", "tags": ["panel"], "description": "Flat triangle panel" },
    { "path": "simple/SimpleMeshes.gltf", "id": "props/simple_meshes", "tags": ["simple"], "description": "Two triangles" }
  ]
}
"##,
    )
    .expect("write manifest");
    if let Err(e) = ingest_pack(&manifest, staging.path(), root.path()) {
        panic!("ingesting the fixture pack failed: {e}");
    }
    let catalog = match Catalog::load(root.path()) {
        Ok(c) => c,
        Err(e) => panic!("loading the fixture catalog failed: {e}"),
    };
    FixtureCatalog {
        _staging: staging,
        _manifests: manifests,
        _root: root,
        catalog,
    }
}

/// A valid shot JSON with the given `set` and `cast` array bodies.
fn shot_json(set: &str, cast: &str) -> String {
    format!(
        r#"{{
  "shot": "build_test",
  "duration_s": 1.0,
  "fps": 24,
  "output": {{ "width_px": 320, "height_px": 240 }},
  "camera": {{ "position_m": [0, 1.6, 6], "look_at": [0, 1, 0] }},
  "set": [{set}],
  "cast": [{cast}]
}}"#
    )
}

fn load(set: &str, cast: &str) -> ValidShot {
    let text = shot_json(set, cast);
    match load_json(&text) {
        Ok(shot) => shot,
        Err(e) => panic!("test shot is invalid: {e:?}\n{text}"),
    }
}

fn build_ok(shot: &ValidShot, catalog: &Catalog, shot_dir: &Path) -> BuiltScene {
    match build_scene(shot, catalog, shot_dir) {
        Ok(built) => built,
        Err(e) => panic!("build_scene failed: {e:?}"),
    }
}

/// Builds a shot with no file assets (shot dir = an empty temp dir).
fn build_set(set: &str, cast: &str) -> BuiltScene {
    let fc = fixture_catalog();
    let dir = tempfile::tempdir().expect("shot dir");
    build_ok(&load(set, cast), &fc.catalog, dir.path())
}

fn group(built: &BuiltScene, id: &str) -> NodeId {
    *built
        .objects
        .get(id)
        .unwrap_or_else(|| panic!("objects has no entry for `{id}`: {:?}", built.objects))
}

/// Whether `node`'s parent chain (including `node` itself) reaches `ancestor`.
fn descends_from(scene: &Scene, node: NodeId, ancestor: NodeId) -> bool {
    let mut current = Some(node);
    let mut steps = 0;
    while let Some(n) = current {
        if n == ancestor {
            return true;
        }
        steps += 1;
        assert!(steps < 10_000, "parent chain too long (cycle?)");
        current = scene.node(n).parent;
    }
    false
}

/// World bounds of everything drawn below `ancestor`.
fn subtree_bounds(scene: &Scene, ancestor: NodeId) -> Aabb {
    let mut out: Option<Aabb> = None;
    for item in scene.draw_list() {
        if !descends_from(scene, item.node, ancestor) {
            continue;
        }
        let b = scene.mesh(item.mesh).bounds().transformed(&item.world);
        out = Some(match out {
            Some(acc) => acc.union(&b),
            None => b,
        });
    }
    out.unwrap_or_else(|| panic!("nothing drawn below node {ancestor:?}"))
}

fn object_bounds(built: &BuiltScene, id: &str) -> Aabb {
    subtree_bounds(&built.scene, group(built, id))
}

fn assert_vec_near(actual: Vec3, expected: [f32; 3], what: &str) {
    let e = Vec3::from_array(expected);
    assert!(
        (actual - e).abs().max_element() <= EPS,
        "{what}: expected {e:?}, got {actual:?}"
    );
}

fn assert_bounds(b: Aabb, min: [f32; 3], max: [f32; 3], what: &str) {
    assert_vec_near(b.min, min, &format!("{what}: bounds min"));
    assert_vec_near(b.max, max, &format!("{what}: bounds max"));
}

/// The node named `name` (panics with the name when there is none).
fn node_named(scene: &Scene, name: &str) -> NodeId {
    scene
        .find_node(name)
        .unwrap_or_else(|| panic!("no node named `{name}`"))
}

// ---------------------------------------------------------------------------------------
// AC1: box primitive placed by its ground point
// ---------------------------------------------------------------------------------------

// AC1: a box with size_m [1, 2, 1] at position_m [3, 0, 0] has world bounds x 2.5–3.5,
// y 0–2 (and z −0.5–0.5).
#[test]
fn box_primitive_is_placed_by_its_ground_point() {
    let built = build_set(
        r#"{ "id": "crate", "primitive": "box", "size_m": [1, 2, 1], "position_m": [3, 0, 0] }"#,
        "",
    );
    let b = object_bounds(&built, "crate");
    assert_bounds(b, [2.5, 0.0, -0.5], [3.5, 2.0, 0.5], "crate");
}

// ---------------------------------------------------------------------------------------
// AC2: yaw and rotation
// ---------------------------------------------------------------------------------------

// AC2: yaw_deg 90 on a 2 × 1 × 1 box swaps its x/z extents; rotation_deg [0, 90, 0]
// gives the same bounds.
#[test]
fn yaw_90_and_rotation_y_90_swap_x_and_z_extents() {
    let built = build_set(
        r#"{ "id": "by_yaw", "primitive": "box", "size_m": [2, 1, 1], "yaw_deg": 90 },
           { "id": "by_rotation", "primitive": "box", "size_m": [2, 1, 1], "position_m": [10, 0, 0], "rotation_deg": [0, 90, 0] },
           { "id": "unrotated", "primitive": "box", "size_m": [2, 1, 1], "position_m": [-10, 0, 0] }"#,
        "",
    );
    // Unrotated: x extent 2, z extent 1 (guards against a placement that ignores size).
    assert_bounds(
        object_bounds(&built, "unrotated"),
        [-11.0, 0.0, -0.5],
        [-9.0, 1.0, 0.5],
        "unrotated",
    );
    // Rotated 90° about +Y about the ground point: x extent 1, z extent 2.
    assert_bounds(
        object_bounds(&built, "by_yaw"),
        [-0.5, 0.0, -1.0],
        [0.5, 1.0, 1.0],
        "by_yaw",
    );
    assert_bounds(
        object_bounds(&built, "by_rotation"),
        [9.5, 0.0, -1.0],
        [10.5, 1.0, 1.0],
        "by_rotation",
    );
}

// AC2: yaw_deg 90 and rotation_deg [0, 90, 0] produce the same world matrices (not only
// the same bounds), so both use the same rotation convention.
#[test]
fn yaw_and_equivalent_rotation_give_identical_world_matrices() {
    let by_yaw = build_set(
        r#"{ "id": "wedge", "primitive": "wedge", "size_m": [2, 1, 1], "position_m": [1, 0, 2], "yaw_deg": 90 }"#,
        "",
    );
    let by_rot = build_set(
        r#"{ "id": "wedge", "primitive": "wedge", "size_m": [2, 1, 1], "position_m": [1, 0, 2], "rotation_deg": [0, 90, 0] }"#,
        "",
    );
    let a = by_yaw.scene.draw_list();
    let b = by_rot.scene.draw_list();
    assert!(!a.is_empty(), "wedge draws nothing");
    assert_eq!(a.len(), b.len(), "draw list lengths");
    for (x, y) in a.iter().zip(&b) {
        let diff = (x.world - y.world).to_cols_array();
        assert!(
            diff.iter().all(|d| d.abs() <= EPS),
            "world matrices differ: {:?} vs {:?}",
            x.world,
            y.world
        );
    }
    // Yaw +90° (CCW seen from above) turns the wedge's tall end from −Z to −X: the
    // wedge's highest point (full height 1 at local z = −0.5) now lies at world x = 1 − 0.5.
    let item = &a[0];
    let mesh = by_yaw.scene.mesh(item.mesh);
    let top = mesh
        .positions()
        .iter()
        .map(|p| item.world.transform_point3(*p))
        .filter(|p| (p.y - 1.0).abs() <= EPS)
        .collect::<Vec<_>>();
    assert!(!top.is_empty(), "no vertex at the wedge's full height");
    for p in top {
        assert!(
            (p.x - 0.5).abs() <= EPS,
            "tall edge of the yawed wedge should be at world x = 0.5, got {p:?}"
        );
    }
}

// AC2: rotation_deg uses intrinsic XYZ about the ground point: [90, 0, 0] on a
// 2 × 1 × 1 box maps local y ∈ [0, 1] to z ∈ [0, 1] and local z ∈ [−0.5, 0.5] to
// y ∈ [−0.5, 0.5] (Rx(90°): y' = −z, z' = y); x is unchanged.
#[test]
fn rotation_about_x_turns_the_box_about_its_ground_point() {
    let built = build_set(
        r#"{ "id": "tilted", "primitive": "box", "size_m": [2, 1, 1], "position_m": [0, 1, 0], "rotation_deg": [90, 0, 0] }"#,
        "",
    );
    assert_bounds(
        object_bounds(&built, "tilted"),
        [-1.0, 0.5, 0.0],
        [1.0, 1.5, 1.0],
        "tilted",
    );
}

// ---------------------------------------------------------------------------------------
// AC3: catalog assets
// ---------------------------------------------------------------------------------------

// AC3: a catalog asset placed at [1, 0, 1] has world bounds min y = 0 and bounds centre
// x/z = (1, 1); its model nodes are named "{id}/…" below the group node named by the ID.
#[test]
fn catalog_asset_is_placed_by_its_ground_point() {
    let built = build_set(
        r#"{ "id": "crate", "asset": "catalog:furniture/crate_cube", "position_m": [1, 0, 1] }"#,
        r#"{ "id": "props", "asset": "catalog:props/simple_meshes", "position_m": [1, 0, 1] }"#,
    );
    for id in ["crate", "props"] {
        let b = object_bounds(&built, id);
        assert!(b.min.y.abs() <= EPS, "{id}: min y = {}", b.min.y);
        let c = b.center();
        assert!(
            (c.x - 1.0).abs() <= EPS && (c.z - 1.0).abs() <= EPS,
            "{id}: bounds centre x/z should be (1, 1), got {c:?}"
        );
    }
    // The unit crate keeps its size.
    assert_bounds(
        object_bounds(&built, "crate"),
        [0.5, 0.0, 0.5],
        [1.5, 1.0, 1.5],
        "crate",
    );

    // Group node named by the ID; every node below it is named "{id}/…".
    for id in ["crate", "props"] {
        let g = group(&built, id);
        assert_eq!(built.scene.node(g).name, id, "group node name");
        let prefix = format!("{id}/");
        let mut below = 0;
        for item in built.scene.draw_list() {
            if item.node != g && descends_from(&built.scene, item.node, g) {
                below += 1;
                let name = &built.scene.node(item.node).name;
                assert!(
                    name.starts_with(&prefix),
                    "{id}: drawn node `{name}` is not named `{prefix}…`"
                );
            }
        }
        assert!(below > 0, "{id}: no drawn nodes below the group node");
    }
}

// ---------------------------------------------------------------------------------------
// AC4: scale
// ---------------------------------------------------------------------------------------

// AC4: scale 2 doubles the world bounds size, keeping the ground point at position_m
// (T · R · S: the position itself is not scaled).
#[test]
fn scale_two_doubles_the_world_bounds_size() {
    let built = build_set(
        r#"{ "id": "box_1", "primitive": "box", "size_m": [1, 2, 1], "position_m": [3, 0, 0] },
           { "id": "box_2", "primitive": "box", "size_m": [1, 2, 1], "position_m": [3, 0, 0], "scale": 2 },
           { "id": "crate_2", "asset": "catalog:furniture/crate_cube", "position_m": [1, 0, 1], "scale": 2 }"#,
        "",
    );
    let s1 = object_bounds(&built, "box_1").size();
    let s2 = object_bounds(&built, "box_2").size();
    assert_vec_near(s1, [1.0, 2.0, 1.0], "box_1 size");
    assert_vec_near(s2, [2.0, 4.0, 2.0], "box_2 size");
    assert_bounds(
        object_bounds(&built, "box_2"),
        [2.0, 0.0, -1.0],
        [4.0, 4.0, 1.0],
        "box_2",
    );
    assert_bounds(
        object_bounds(&built, "crate_2"),
        [0.0, 0.0, 0.0],
        [2.0, 2.0, 2.0],
        "crate_2",
    );
}

// ---------------------------------------------------------------------------------------
// AC5: file assets
// ---------------------------------------------------------------------------------------

// AC5: a `file:` asset resolves relative to shot_dir and is placed by its ground point.
// BoxVertexColors spans [0, 1]³ in its file (ground point (0.5, 0, 0.5)); placed at
// [2, 0, −1] it spans x 1.5–2.5, y 0–1, z −1.5 to −0.5. (Placing the file origin instead
// of the ground point would give x 2–3.)
#[test]
fn file_asset_resolves_relative_to_shot_dir_and_is_ground_placed() {
    let fc = fixture_catalog();
    let shot_dir = tempfile::tempdir().expect("shot dir");
    std::fs::create_dir_all(shot_dir.path().join("models")).expect("create models dir");
    std::fs::copy(
        conformance("BoxVertexColors/BoxVertexColors.glb"),
        shot_dir.path().join("models/crate.glb"),
    )
    .expect("copy model");
    let shot = load(
        "",
        r#"{ "id": "local_crate", "asset": "file:models/crate.glb", "position_m": [2, 0, -1] }"#,
    );
    let built = build_ok(&shot, &fc.catalog, shot_dir.path());
    assert_bounds(
        object_bounds(&built, "local_crate"),
        [1.5, 0.0, -1.5],
        [2.5, 1.0, -0.5],
        "local_crate",
    );
    let g = group(&built, "local_crate");
    assert_eq!(built.scene.node(g).name, "local_crate", "group node name");
}

// AC5: a missing file gives BuildError::FileAsset naming the object ID and the path
// below shot_dir.
#[test]
fn missing_file_asset_gives_file_asset_error_with_object_id() {
    let fc = fixture_catalog();
    let shot_dir = tempfile::tempdir().expect("shot dir");
    let shot = load(
        r#"{ "id": "floor_box", "primitive": "box", "size_m": [1, 1, 1] }"#,
        r#"{ "id": "lost_prop", "asset": "file:models/missing.glb", "position_m": [0, 0, 0] }"#,
    );
    match build_scene(&shot, &fc.catalog, shot_dir.path()) {
        Err(BuildError::FileAsset {
            object_id, path, ..
        }) => {
            assert_eq!(object_id, "lost_prop", "object ID");
            assert!(
                path.ends_with(Path::new("models").join("missing.glb")),
                "path should end with models/missing.glb, got {}",
                path.display()
            );
            assert!(
                path.starts_with(shot_dir.path()),
                "path should be resolved below shot_dir {}, got {}",
                shot_dir.path().display(),
                path.display()
            );
        }
        Err(other) => panic!("expected BuildError::FileAsset, got {other:?}"),
        Ok(_) => panic!("expected BuildError::FileAsset, got Ok"),
    }
}

// ---------------------------------------------------------------------------------------
// AC6: missing catalog IDs
// ---------------------------------------------------------------------------------------

// AC6: two unknown catalog IDs give one AssetsMissing with two entries, each with
// candidates from the fixture catalog.
//
// Candidates by hand, from the #16 search rules (category filter; per token +3 ID name,
// +2 tag, +1 description; ranked by score, then ID):
// - furniture/crate_wood_02 → text "crate wood 02", category "furniture":
//   crate_cube scores 3 + 2 + 1 = 6 ("crate" in name, tags, description),
//   crate_panel scores 3 ("crate" in name) → [crate_cube, crate_panel].
// - props/simple_lamp → text "simple lamp", category "props":
//   simple_meshes scores 3 + 2 = 5 → [simple_meshes].
#[test]
fn unknown_catalog_ids_are_all_reported_with_candidates() {
    let fc = fixture_catalog();
    let shot_dir = tempfile::tempdir().expect("shot dir");
    let shot = load(
        r#"{ "id": "known", "asset": "catalog:furniture/crate_cube" },
           { "id": "shelf", "asset": "catalog:furniture/crate_wood_02", "position_m": [1, 0, 0] },
           { "id": "table", "primitive": "box", "size_m": [1, 1, 1], "position_m": [3, 0, 0] }"#,
        r#"{ "id": "lamp", "asset": "catalog:props/simple_lamp", "position_m": [-1, 0, 0] }"#,
    );
    let missing = match build_scene(&shot, &fc.catalog, shot_dir.path()) {
        Err(BuildError::AssetsMissing(m)) => m,
        Err(other) => panic!("expected BuildError::AssetsMissing, got {other:?}"),
        Ok(_) => panic!("expected BuildError::AssetsMissing, got Ok"),
    };
    assert_eq!(missing.len(), 2, "missing entries: {missing:?}");

    let cases = [
        (
            "shelf",
            "catalog:furniture/crate_wood_02",
            vec!["furniture/crate_cube", "furniture/crate_panel"],
        ),
        (
            "lamp",
            "catalog:props/simple_lamp",
            vec!["props/simple_meshes"],
        ),
    ];
    for (object_id, reference, expected) in cases {
        let entry = missing
            .iter()
            .find(|m| m.object_id == object_id)
            .unwrap_or_else(|| panic!("no missing entry for `{object_id}`: {missing:?}"));
        assert_eq!(entry.reference, reference, "{object_id}: reference");
        let ids: Vec<&str> = entry.candidates.iter().map(|h| h.id.as_str()).collect();
        assert_eq!(ids, expected, "{object_id}: candidate IDs");
        assert!(entry.candidates.len() <= 5, "at most 5 candidates");
    }
    // The fixture catalog really contains the IDs used above (guards the fixture).
    assert!(fc.catalog.get("furniture/crate_cube").is_some());
}

// ---------------------------------------------------------------------------------------
// AC7: generators and the objects map
// ---------------------------------------------------------------------------------------

// AC7: a room produces one child node per part ("room/floor", "room/wall_north", ...)
// under the room's group node; no ceiling; `objects` maps every set and cast ID.
#[test]
fn room_parts_are_children_of_the_room_group_and_objects_maps_every_id() {
    let built = build_set(
        r#"{ "id": "room", "generator": "room", "size_m": [4, 2.5, 3], "position_m": [1, 0, 2],
             "openings": [ { "wall": "south", "kind": "door", "width_m": 0.9, "height_m": 2.0 } ] },
           { "id": "lawn", "generator": "ground", "size_m": [10, 0, 8] },
           { "id": "table", "primitive": "box", "size_m": [1, 0.75, 0.6], "position_m": [1, 0, 2] }"#,
        r#"{ "id": "hero_crate", "asset": "catalog:furniture/crate_cube", "position_m": [2, 0, 2] }"#,
    );

    let ids: BTreeSet<&str> = built.objects.keys().map(String::as_str).collect();
    let expected: BTreeSet<&str> = ["room", "lawn", "table", "hero_crate"].into();
    assert_eq!(ids, expected, "objects keys");
    for (id, &node) in &built.objects {
        assert_eq!(
            &built.scene.node(node).name,
            id,
            "group node name of `{id}`"
        );
    }

    let room = group(&built, "room");
    assert!(
        built.scene.node(room).mesh.is_none(),
        "room group has no mesh"
    );
    for part in [
        "floor",
        "wall_north",
        "wall_south",
        "wall_east",
        "wall_west",
    ] {
        let n = node_named(&built.scene, &format!("room/{part}"));
        assert_eq!(
            built.scene.node(n).parent,
            Some(room),
            "room/{part} is a child of the room group"
        );
        assert!(built.scene.node(n).mesh.is_some(), "room/{part} has a mesh");
    }
    assert!(
        built.scene.find_node("room/ceiling").is_none(),
        "rooms have no ceiling"
    );

    // The floor slab (0.1 m thick, outer footprint 4.2 × 3.2) is centred on position_m.
    let floor = subtree_bounds(&built.scene, node_named(&built.scene, "room/floor"));
    assert_bounds(floor, [-1.1, -0.1, 0.4], [3.1, 0.0, 3.6], "room/floor");

    // Ground size_m [10, 0, 8] maps to a 10 × 8 plane centred on the origin at y = 0.
    assert_bounds(
        object_bounds(&built, "lawn"),
        [-5.0, 0.0, -4.0],
        [5.0, 0.0, 4.0],
        "lawn",
    );
}

// Scope (#21): default primitive colour #b9b2a6 and the entry's colour, sRGB → linear.
#[test]
fn primitive_colours_default_to_clay_and_follow_the_entry() {
    let built = build_set(
        r##"{ "id": "plain", "primitive": "box", "size_m": [1, 1, 1] },
            { "id": "red", "primitive": "sphere", "size_m": [1, 1, 1], "position_m": [2, 0, 0], "color": "#ff0000" }"##,
        "",
    );
    let colour_of = |id: &str| {
        let g = group(&built, id);
        let items: Vec<_> = built
            .scene
            .draw_list()
            .into_iter()
            .filter(|i| descends_from(&built.scene, i.node, g))
            .collect();
        assert_eq!(items.len(), 1, "{id}: one mesh");
        assert_ne!(items[0].node, g, "{id}: the mesh sits on a child node");
        built.scene.mesh(items[0].mesh).base_color()
    };
    let clay = LinearRgb::from(Srgb8 {
        r: 0xb9,
        g: 0xb2,
        b: 0xa6,
    });
    let red = LinearRgb::from(Srgb8 { r: 255, g: 0, b: 0 });
    assert_eq!(colour_of("plain"), clay, "default primitive colour");
    assert_eq!(colour_of("red"), red, "entry colour");
}

// Scope (#21): overlapping openings (not checked by `validate`) surface as a generator
// error carrying the room's object ID.
#[test]
fn overlapping_openings_give_a_generator_error_with_the_object_id() {
    let fc = fixture_catalog();
    let shot_dir = tempfile::tempdir().expect("shot dir");
    let shot = load(
        r#"{ "id": "studio", "generator": "room", "size_m": [4, 2.5, 3], "openings": [
             { "wall": "north", "kind": "door", "offset_m": 0.0, "width_m": 1.0, "height_m": 2.0 },
             { "wall": "north", "kind": "door", "offset_m": 0.5, "width_m": 1.0, "height_m": 2.0 } ] }"#,
        "",
    );
    match build_scene(&shot, &fc.catalog, shot_dir.path()) {
        Err(BuildError::Generator { object_id, source }) => {
            assert_eq!(object_id, "studio");
            assert_eq!(source, GeneratorError::OverlappingOpenings { a: 0, b: 1 });
        }
        Err(other) => panic!("expected BuildError::Generator, got {other:?}"),
        Ok(_) => panic!("expected BuildError::Generator, got Ok"),
    }
}

// Scope (#21): a capsule shorter than its diameter (not checked by `validate`) surfaces
// as a primitive error carrying the object ID.
#[test]
fn invalid_capsule_gives_a_primitive_error_with_the_object_id() {
    let fc = fixture_catalog();
    let shot_dir = tempfile::tempdir().expect("shot dir");
    let shot = load(
        r#"{ "id": "pill", "primitive": "capsule", "size_m": [1, 0.5, 1] }"#,
        "",
    );
    match build_scene(&shot, &fc.catalog, shot_dir.path()) {
        Err(BuildError::Primitive { object_id, source }) => {
            assert_eq!(object_id, "pill");
            assert!(
                matches!(source, PrimitiveError::InvalidSize { .. }),
                "source: {source:?}"
            );
        }
        Err(other) => panic!("expected BuildError::Primitive, got {other:?}"),
        Ok(_) => panic!("expected BuildError::Primitive, got Ok"),
    }
}

// ---------------------------------------------------------------------------------------
// AC8: determinism
// ---------------------------------------------------------------------------------------

// AC8: building the same shot twice gives identical draw lists, bounds and objects.
#[test]
fn building_twice_gives_identical_draw_lists_and_bounds() {
    let fc = fixture_catalog();
    let shot_dir = tempfile::tempdir().expect("shot dir");
    std::fs::copy(
        conformance("BoxVertexColors/BoxVertexColors.glb"),
        shot_dir.path().join("crate.glb"),
    )
    .expect("copy model");
    let shot = load(
        r#"{ "id": "room", "generator": "room", "size_m": [5, 2.6, 4],
             "openings": [ { "wall": "east", "kind": "window", "width_m": 1.2, "height_m": 1.0 } ] },
           { "id": "lawn", "generator": "ground", "size_m": [20, 0, 20] },
           { "id": "stairs", "primitive": "stairs", "size_m": [1, 1.8, 3], "position_m": [-1.5, 0, 0], "yaw_deg": 30 },
           { "id": "shelf", "asset": "catalog:props/simple_meshes", "position_m": [1, 0, -1], "rotation_deg": [0, 45, 10] }"#,
        r#"{ "id": "hero", "asset": "catalog:furniture/crate_cube", "position_m": [0.5, 0, 0.5], "scale": 1.5 },
           { "id": "local", "asset": "file:crate.glb", "position_m": [-0.5, 0, 1], "yaw_deg": -20 }"#,
    );
    let a = build_ok(&shot, &fc.catalog, shot_dir.path());
    let b = build_ok(&shot, &fc.catalog, shot_dir.path());

    let da = a.scene.draw_list();
    assert!(!da.is_empty(), "draw list is empty");
    assert_eq!(da, b.scene.draw_list(), "draw lists");
    assert!(a.scene.bounds().is_some(), "scene has bounds");
    assert_eq!(a.scene.bounds(), b.scene.bounds(), "scene bounds");
    assert_eq!(a.objects, b.objects, "objects");
    for item in &da {
        assert_eq!(
            a.scene.node(item.node).name,
            b.scene.node(item.node).name,
            "node names"
        );
        assert_eq!(
            a.scene.mesh(item.mesh).positions(),
            b.scene.mesh(item.mesh).positions(),
            "mesh positions"
        );
    }
}
