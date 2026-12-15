//! `build_scene` tags room parts with their roles (issue #121, AC3).
//!
//! Expected roles come from the issue: `{id}/wall_*` are walls, everything else a shot
//! builds (floor, groups, primitive, ground and catalog nodes) is `Object`.
//!
//! The catalog helper is copied from `build_scene_followups.rs` (test files cannot import
//! each other): `ingest_pack` into a temp dir from the CC0-1.0 conformance model
//! `BoxVertexColors.glb` (see `tests/conformance/LICENSES.md`).

use tempfile::TempDir;
use vektoris_assets::catalog::Catalog;
use vektoris_assets::ingest::ingest_pack;
use vektoris_scene::{BuiltScene, NodeRole, Wall, build_scene};
use vektoris_schema::load_json;

/// A fixture catalog in a temp dir with one entry, `furniture/crate_cube`.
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
    std::fs::copy(
        vektoris_testkit::paths::fixture("conformance/BoxVertexColors/BoxVertexColors.glb"),
        staging.path().join("crate.glb"),
    )
    .expect("stage box");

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
    { "path": "crate.glb", "id": "furniture/crate_cube", "tags": ["crate", "box"], "description": "Unit crate cube" }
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

/// Builds a shot with the given `set` array body (shot dir = an empty temp dir).
fn build_set(set: &str) -> BuiltScene {
    let text = format!(
        r#"{{
  "shot": "room_roles_test",
  "duration_s": 1.0,
  "fps": 24,
  "output": {{ "width_px": 320, "height_px": 240 }},
  "camera": {{ "position_m": [0, 1.6, 6], "look_at": [0, 1, 0] }},
  "set": [{set}]
}}"#
    );
    let shot = match load_json(&text) {
        Ok(shot) => shot,
        Err(e) => panic!("test shot is invalid: {e:?}\n{text}"),
    };
    let fc = fixture_catalog();
    let dir = tempfile::tempdir().expect("shot dir");
    match build_scene(&shot, &fc.catalog, dir.path()) {
        Ok(built) => built,
        Err(e) => panic!("build_scene failed: {e:?}"),
    }
}

fn role(built: &BuiltScene, name: &str) -> NodeRole {
    let id = built
        .scene
        .find_node(name)
        .unwrap_or_else(|| panic!("no node named `{name}`"));
    built.scene.node(id).role
}

// #121 AC3: the four walls of a room entry have their wall roles; the floor, the group
// nodes and a primitive's mesh node are `Object`. Scope: ground and catalog nodes too.
#[test]
fn build_scene_tags_room_parts() {
    let built = build_set(
        r#"{ "id": "room", "generator": "room", "size_m": [4, 2.5, 3] },
           { "id": "box", "primitive": "box", "size_m": [1, 1, 1] },
           { "id": "lawn", "generator": "ground", "size_m": [10, 0, 10], "position_m": [0, -0.2, 0] },
           { "id": "crate", "asset": "catalog:furniture/crate_cube", "position_m": [1.2, 0, 0] }"#,
    );
    let want = [
        ("room/wall_north", NodeRole::Wall(Wall::North)),
        ("room/wall_south", NodeRole::Wall(Wall::South)),
        ("room/wall_east", NodeRole::Wall(Wall::East)),
        ("room/wall_west", NodeRole::Wall(Wall::West)),
        ("room/floor", NodeRole::Object),
        ("room", NodeRole::Object),
        ("box", NodeRole::Object),
        ("box/mesh", NodeRole::Object),
        ("lawn", NodeRole::Object),
        ("lawn/mesh", NodeRole::Object),
        ("crate", NodeRole::Object),
    ];
    for (name, expected) in want {
        assert_eq!(role(&built, name), expected, "node `{name}`");
    }

    // Every drawn node other than the four walls is an object.
    let mut crate_meshes = 0;
    for item in built.scene.draw_list() {
        let node = built.scene.node(item.node);
        if !node.name.starts_with("room/wall_") {
            assert_eq!(node.role, NodeRole::Object, "drawn node `{}`", node.name);
        }
        crate_meshes += u32::from(node.name.starts_with("crate/"));
    }
    assert!(crate_meshes > 0, "test setup: the catalog asset is drawn");
}
