//! Integration tests for issue #95: `build_scene` follow-ups to #21.
//!
//! - AC1: a room entry's `color` replaces the floor and all four wall colours; without
//!   `color` the room uses `RoomOptions::default()` (floor `#8a8a84`, walls `#c9c4b8`).
//! - AC2: a ground entry defaults to `#7d8a6a`; its `color` replaces that.
//! - AC3: the `Display` of `BuildError::AssetsMissing` lists every missing object as
//!   `"{object_id} ({reference})"` in shot order (set, then cast), joined by `", "`, after
//!   `"{n} catalog assets missing: "` (singular `"1 catalog asset missing: "`).
//!
//! Expected colours come from the issue and `docs/agent-guide.md` §4.2, converted with
//! `LinearRgb::from(Srgb8)` (the sRGB decode the scene applies to every shot colour).
//! Expected messages are written out by hand from the format in the issue.
//!
//! Helpers are copied from `build_scene.rs` (test files cannot import each other).
//! Fixture catalog: `ingest_pack` into a temp dir from the CC0-1.0 conformance model
//! `BoxVertexColors.glb` (see `tests/conformance/LICENSES.md`).

use std::path::PathBuf;

use tempfile::TempDir;
use vektoris_assets::catalog::Catalog;
use vektoris_assets::ingest::ingest_pack;
use vektoris_core::color::{LinearRgb, Srgb8};
use vektoris_scene::{BuildError, BuiltScene, NodeId, Scene, build_scene};
use vektoris_schema::{ValidShot, load_json};

// ---------------------------------------------------------------------------------------
// Fixtures and helpers
// ---------------------------------------------------------------------------------------

fn conformance(relative: &str) -> PathBuf {
    vektoris_testkit::paths::fixture(format!("conformance/{relative}"))
}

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
        conformance("BoxVertexColors/BoxVertexColors.glb"),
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

/// A valid shot JSON with the given `set` and `cast` array bodies.
fn shot_json(set: &str, cast: &str) -> String {
    format!(
        r#"{{
  "shot": "build_followups_test",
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

/// Builds a shot with no file assets (shot dir = an empty temp dir).
fn build_set(set: &str, cast: &str) -> BuiltScene {
    let fc = fixture_catalog();
    let dir = tempfile::tempdir().expect("shot dir");
    match build_scene(&load(set, cast), &fc.catalog, dir.path()) {
        Ok(built) => built,
        Err(e) => panic!("build_scene failed: {e:?}"),
    }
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

/// Base colour of the mesh on node `name`, which must be drawn below object `object_id`.
fn part_colour(built: &BuiltScene, object_id: &str, name: &str) -> LinearRgb {
    let group = *built
        .objects
        .get(object_id)
        .unwrap_or_else(|| panic!("objects has no entry for `{object_id}`"));
    let node = built
        .scene
        .find_node(name)
        .unwrap_or_else(|| panic!("no node named `{name}`"));
    assert!(
        descends_from(&built.scene, node, group),
        "`{name}` is not below object `{object_id}`"
    );
    let mesh = built
        .scene
        .node(node)
        .mesh
        .unwrap_or_else(|| panic!("node `{name}` has no mesh"));
    built.scene.mesh(mesh).base_color()
}

fn srgb(r: u8, g: u8, b: u8) -> LinearRgb {
    LinearRgb::from(Srgb8 { r, g, b })
}

const ROOM_PARTS: [&str; 5] = [
    "floor",
    "wall_north",
    "wall_south",
    "wall_east",
    "wall_west",
];

/// The `Display` text of the `AssetsMissing` error `build_scene` returns for `shot`.
fn assets_missing_message(set: &str, cast: &str) -> String {
    let fc = fixture_catalog();
    let shot_dir = tempfile::tempdir().expect("shot dir");
    let shot = load(set, cast);
    match build_scene(&shot, &fc.catalog, shot_dir.path()) {
        Err(e @ BuildError::AssetsMissing(_)) => e.to_string(),
        Err(other) => panic!("expected BuildError::AssetsMissing, got {other:?}"),
        Ok(_) => panic!("expected BuildError::AssetsMissing, got Ok"),
    }
}

// ---------------------------------------------------------------------------------------
// AC1: room colour override and defaults
// ---------------------------------------------------------------------------------------

// AC1: a room with "color": "#ff0000" has that colour on floor and all four walls; a room
// without `color` has floor #8a8a84 and walls #c9c4b8 (RoomOptions::default()).
#[test]
fn room_color_overrides_floor_and_walls_and_defaults_otherwise() {
    let built = build_set(
        r##"{ "id": "red_room", "generator": "room", "size_m": [4, 2.5, 3], "color": "#ff0000" },
            { "id": "plain_room", "generator": "room", "size_m": [4, 2.5, 3], "position_m": [10, 0, 0] }"##,
        "",
    );

    let red = srgb(255, 0, 0);
    for part in ROOM_PARTS {
        let name = format!("red_room/{part}");
        assert_eq!(
            part_colour(&built, "red_room", &name),
            red,
            "{name}: entry colour"
        );
    }

    let floor = srgb(0x8a, 0x8a, 0x84);
    let wall = srgb(0xc9, 0xc4, 0xb8);
    assert_eq!(
        part_colour(&built, "plain_room", "plain_room/floor"),
        floor,
        "plain_room/floor: default floor colour"
    );
    for part in &ROOM_PARTS[1..] {
        let name = format!("plain_room/{part}");
        assert_eq!(
            part_colour(&built, "plain_room", &name),
            wall,
            "{name}: default wall colour"
        );
    }
}

// ---------------------------------------------------------------------------------------
// AC2: ground default colour and entry colour
// ---------------------------------------------------------------------------------------

// AC2: a ground without `color` is #7d8a6a; with "color": "#336699" it is #336699.
#[test]
fn ground_default_colour_and_entry_colour() {
    let built = build_set(
        r##"{ "id": "lawn", "generator": "ground", "size_m": [10, 0, 8] },
            { "id": "tarmac", "generator": "ground", "size_m": [10, 0, 8], "position_m": [20, 0, 0], "color": "#336699" }"##,
        "",
    );
    assert_eq!(
        part_colour(&built, "lawn", "lawn/mesh"),
        srgb(0x7d, 0x8a, 0x6a),
        "default ground colour"
    );
    assert_eq!(
        part_colour(&built, "tarmac", "tarmac/mesh"),
        srgb(0x33, 0x66, 0x99),
        "entry colour"
    );
}

// ---------------------------------------------------------------------------------------
// AC3: AssetsMissing message
// ---------------------------------------------------------------------------------------

// AC3: two unknown catalog IDs (one set, one cast) — the message lists both object IDs and
// references as written, in shot order (set "shelf" before cast "lamp", which is the
// reverse of alphabetical order), after "2 catalog assets missing: ".
#[test]
fn assets_missing_display_lists_every_object_and_reference() {
    let message = assets_missing_message(
        r#"{ "id": "known", "asset": "catalog:furniture/crate_cube" },
           { "id": "shelf", "asset": "catalog:furniture/crate_wood_02", "position_m": [1, 0, 0] }"#,
        r#"{ "id": "lamp", "asset": "catalog:props/lamp_01", "position_m": [-1, 0, 0] }"#,
    );
    assert!(
        message.starts_with("2 catalog assets missing: "),
        "plural prefix: {message:?}"
    );
    let shelf = "shelf (catalog:furniture/crate_wood_02)";
    let lamp = "lamp (catalog:props/lamp_01)";
    let shelf_at = message
        .find(shelf)
        .unwrap_or_else(|| panic!("message lacks {shelf:?}: {message:?}"));
    let lamp_at = message
        .find(lamp)
        .unwrap_or_else(|| panic!("message lacks {lamp:?}: {message:?}"));
    assert!(
        shelf_at < lamp_at,
        "shot order (set, then cast): {message:?}"
    );
    assert!(
        !message.contains("known"),
        "existing assets are not listed: {message:?}"
    );
    assert_eq!(
        message,
        "2 catalog assets missing: shelf (catalog:furniture/crate_wood_02), lamp (catalog:props/lamp_01)",
        "exact format from the issue"
    );
}

// AC3: one unknown catalog ID uses the singular form.
#[test]
fn assets_missing_display_uses_singular_for_one_asset() {
    let message =
        assets_missing_message("", r#"{ "id": "lamp", "asset": "catalog:props/lamp_01" }"#);
    assert!(
        message.starts_with("1 catalog asset missing: "),
        "singular prefix: {message:?}"
    );
    assert_eq!(
        message, "1 catalog asset missing: lamp (catalog:props/lamp_01)",
        "exact format from the issue"
    );
}
