//! Interpenetration validator on bundled catalog models (issue #30, additions and amendment:
//! "Correct scenes that must stay quiet").
//!
//! Most catalog models consist of open parts, so they test what the hand-made boxes of
//! `crates/vektoris-validate/tests/interpenetration.rs` cannot. The validator is called
//! directly, not through `validate_shot`, so these tests do not depend on its registration.
//! Positions come from guide §6 and from the models' `dimensions_m`. No GPU needed.

use std::path::Path;

use serde_json::{Value, json};
use vektoris::{Diagnostic, Severity, validation_input};
use vektoris_assets::catalog::Catalog;
use vektoris_scene::build_scene;
use vektoris_schema::load_json;
use vektoris_validate::{Interpenetration, ValidationContext, Validator};

/// Height of the top of `furniture/table`, `table_glass` and `table_cloth`.
const TABLE_TOP_M: f64 = 0.687;

/// A catalog object at `position_m`, turned by `yaw_deg`.
fn item(id: &str, asset: &str, position_m: [f64; 3], yaw_deg: f64) -> Value {
    json!({
        "id": id,
        "asset": format!("catalog:{asset}"),
        "position_m": position_m,
        "yaw_deg": yaw_deg
    })
}

/// Runs only the interpenetration validator on a shot with this `set`.
fn check(set: &[Value]) -> Vec<Diagnostic> {
    let text = json!({
        "shot": "interpenetration",
        "duration_s": 2.0,
        "fps": 24,
        "set": set,
        "camera": { "position_m": [0.0, 1.6, 8.0], "look_at": [0.0, 0.5, 0.0] }
    })
    .to_string();
    let shot = match load_json(&text) {
        Ok(shot) => shot,
        Err(e) => panic!("the test shot must be valid: {e:?}"),
    };
    let catalog = Catalog::bundled().expect("bundled catalog");
    let built = match build_scene(&shot, &catalog, Path::new(".")) {
        Ok(built) => built,
        Err(e) => panic!("the test shot must build: {e}"),
    };
    let ctx = ValidationContext::new(validation_input(&shot, &built, &catalog)).expect("input");
    let mut out = Vec::new();
    Interpenetration.check(&ctx, &mut out);
    out
}

/// Asserts exactly one error, about `objects`.
fn assert_error(set: &[Value], objects: [&str; 2]) -> f64 {
    let found = check(set);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].code, "OBJECTS_INTERPENETRATE");
    assert_eq!(found[0].severity, Severity::Error, "{found:?}");
    assert_eq!(found[0].objects, objects);
    found[0].details["depth_m"]
}

// Additions: a box on the floor of a bathtub (0.189 m high), books in an open carton.
#[test]
fn content_of_catalog_containers_gives_no_diagnostics() {
    let tub = item("tub", "furniture/bathtub", [0.0; 3], 0.0);
    let toy = json!({
        "id": "toy", "primitive": "box", "size_m": [0.3, 0.3, 0.3],
        "position_m": [0.0, 0.189, 0.0], "yaw_deg": 30.0
    });
    assert_eq!(check(&[tub, toy]), []);

    let carton = item("carton", "furniture/cardboard_box_open", [0.0; 3], 0.0);
    let books = item("books", "furniture/books", [0.0; 3], 0.0);
    assert_eq!(check(&[carton, books]), []);
}

// Additions / amendment: a chair pushed under a table, and a laptop on it.
#[test]
fn chair_under_a_table_gives_no_diagnostics() {
    for table in ["table", "table_glass", "table_cloth"] {
        let found = check(&[
            item("table", &format!("furniture/{table}"), [0.0; 3], 0.0),
            item("chair", "furniture/chair", [0.1, 0.0, -0.55], 0.0),
            item("laptop", "furniture/laptop", [0.1, TABLE_TOP_M, 0.02], 20.0),
        ]);
        assert_eq!(found, [], "{table}");
    }
}

// Additions: furniture on a rug (0.021 m thick) against the wall of a room. The sofa is
// 0.861 m deep: its back touches the north wall (z = −2).
#[test]
fn furnished_room_gives_no_diagnostics() {
    let room = json!({ "id": "room", "generator": "room", "size_m": [5.0, 2.7, 4.0] });
    let found = check(&[
        room,
        item("rug", "furniture/rug_rectangle", [0.0, 0.0, -0.9], 0.0),
        item("sofa", "furniture/lounge_sofa", [0.0, 0.021, -1.569], 0.0),
        item("coffee", "furniture/table_coffee", [0.0, 0.021, -0.4], 0.0),
        item("speaker", "furniture/speaker", [2.0, 0.0, -1.8], 0.0),
    ]);
    assert_eq!(found, []);
}

// Amendment: a cone on the lane (y = 0.06) of a road tile and a light on its sidewalk
// (y = 0.12); the barrier strip lies in the tile, as guide §6 says.
#[test]
fn street_scene_gives_no_diagnostics() {
    let found = check(&[
        item("road", "road/road_straight", [0.0; 3], 0.0),
        item("barrier", "road/road_straight_barrier", [0.0; 3], -90.0),
        item("cone", "street/construction_cone", [1.0, 0.06, 1.2], 0.0),
        item("light", "street/light_square", [-1.0, 0.12, 2.7], 0.0),
    ]);
    assert_eq!(found, []);
}

// Amendment: Building Kit pieces of guide §6: a door in its doorway, boards on a window, a
// corner beside a wall; and a barrel standing in front of them.
#[test]
fn building_kit_facade_gives_no_diagnostics() {
    let s = |id: &str, piece: &str, at: [f64; 3], yaw: f64| {
        item(id, &format!("structure/{piece}"), at, yaw)
    };
    let found = check(&[
        s("corner", "wall_corner", [-4.0, 0.0, -0.95], 0.0),
        s("doorway", "wall_doorway_square", [-2.0, 0.0, 0.0], 0.0),
        s("door", "door_rotate_square_a", [-2.0, 0.0, 0.0], 0.0),
        s("window", "wall_window_square", [0.0; 3], 0.0),
        s("boards", "barricade_window_a", [0.0, 0.82, 0.04], 180.0),
        item("barrel", "prop/barrel", [0.0, 0.0, 1.0], 0.0),
    ]);
    assert_eq!(found, []);
}

// Amendment: `structure` against `prop` is compared: a barrel in the middle of a wall (2 m
// wide, 2.4 m high).
#[test]
fn barrel_in_a_building_kit_wall_is_reported() {
    assert_error(
        &[
            item("wall", "structure/wall", [0.0; 3], 0.0),
            item("barrel", "prop/barrel", [0.0; 3], 0.0),
        ],
        ["barrel", "wall"],
    );
}

// Amendment: models without any closed part: books inside a sofa (no surfaces cross), and two
// sofas at the same position: the shortest way out is the sofa's depth, 0.861 m.
#[test]
fn overlaps_of_open_models_are_reported() {
    let sofa = |id: &str| item(id, "furniture/lounge_sofa", [0.0; 3], 0.0);
    let books = item("books", "furniture/books", [0.1, 0.2, 0.05], 0.0);
    assert_error(&[sofa("sofa"), books], ["books", "sofa"]);

    let depth = assert_error(&[sofa("a"), sofa("b")], ["a", "b"]);
    assert!((depth - 0.861).abs() <= 0.02, "depth {depth}");
}

// Context of the issue: a chair (0.987 m high) placed inside a table (0.686 m high).
#[test]
fn chair_inside_a_table_is_reported() {
    assert_error(
        &[
            item("table", "furniture/table", [0.0; 3], 0.0),
            item("chair", "furniture/chair", [0.0; 3], 0.0),
        ],
        ["chair", "table"],
    );
}
