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
use vektoris_validate::{
    Interpenetration, ValidationContext, Validator, default_validators, run_validators,
};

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
    run(set, &[Box::new(Interpenetration)])
}

/// Runs `validators` on a shot with this `set`.
fn run(set: &[Value], validators: &[Box<dyn Validator>]) -> Vec<Diagnostic> {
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
    run_validators(&ctx, validators).diagnostics().to_vec()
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

/// Asserts exactly one diagnostic of `severity` with `depth_m` (± 0.01) and this fix.
fn assert_overlap(set: &[Value], severity: Severity, depth_m: f64, fix: &str) {
    let found = check(set);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].severity, severity, "{found:?}");
    let depth = found[0].details["depth_m"];
    assert!((depth - depth_m).abs() <= 0.01, "{found:?}");
    assert_eq!(found[0].fix, fix);
}

/// A box platform 0.5 m high and `size_m` wide.
fn platform(size_m: f64) -> Value {
    json!({ "id": "platform", "primitive": "box", "size_m": [size_m, 0.5, size_m] })
}

// Second amendment: an ambulance 5 mm below the lane (y = 0.06) only touches the road; at
// y = 0 it is 0.06 m deep. Seen from above, the model has a few open places.
#[test]
fn vehicle_slightly_below_the_lane_gives_no_error() {
    let scene = |y: f64| {
        [
            item("road", "road/road_straight", [0.0; 3], 0.0),
            item("van", "vehicle/ambulance", [0.2, y, 0.9], 90.0),
        ]
    };
    assert_eq!(check(&scene(0.055)), []);
    assert_overlap(
        &scene(0.0),
        Severity::Warning,
        0.06,
        "move van by +0.06 m along Y",
    );
}

// Second amendment: a pillow on a bed (mattress top at 0.525), 0.01 and 0.05 m deep. Every
// vertical line through the pillow is unreliable (it has an extra sheet inside).
#[test]
fn pillow_sunk_into_a_bed_has_the_depth_of_the_dent() {
    let scene = |depth_m: f64| {
        [
            item("bed", "furniture/bed_double", [0.0; 3], 0.0),
            item(
                "pillow",
                "furniture/pillow",
                [0.1, 0.525 - depth_m, 0.1],
                0.0,
            ),
        ]
    };
    assert_eq!(check(&scene(0.01)), []);
    assert_overlap(
        &scene(0.05),
        Severity::Warning,
        0.05,
        "move pillow by +0.05 m along Y",
    );
}

// Second amendment: `table_glass` 0.4 m deep in a platform, whatever the platform's size.
#[test]
fn sunk_table_has_the_same_depth_on_every_platform() {
    for size_m in [2.0, 4.0] {
        let table = item("table", "furniture/table_glass", [0.0, 0.1, 0.0], 0.0);
        assert_overlap(
            &[platform(size_m), table],
            Severity::Error,
            0.4,
            "move table by +0.40 m along Y",
        );
    }
}

// Second amendment: a cupboard 0.015 m deep in the west wall only touches it, and a kitchen
// cabinet 0.05 m deep in a platform gives a warning of that depth.
#[test]
fn open_cabinets_in_shallow_contact_give_no_error() {
    let room = json!({ "id": "room", "generator": "room", "size_m": [8.0, 2.9, 8.0] });
    // 0.4515 m wide.
    let x = -4.0 + 0.4515 / 2.0 - 0.015;
    let cupboard = item(
        "cupboard",
        "furniture/kitchen_cabinet_upper_corner",
        [x, 0.0, 0.0],
        0.0,
    );
    assert_eq!(check(&[room, cupboard]), []);

    let cabinet = item(
        "cabinet",
        "furniture/kitchen_cabinet",
        [0.0, 0.45, 0.0],
        0.0,
    );
    assert_overlap(
        &[platform(4.0), cabinet],
        Severity::Warning,
        0.05,
        "move cabinet by +0.05 m along Y",
    );
}

// Second amendment: lines that meet an open place must not be dropped either, or the depth of
// real overlaps shrinks: two cabinets, 0.903 m wide, overlap by 0.3 m.
#[test]
fn overlap_of_two_open_cabinets_keeps_its_depth() {
    let cabinet = |id: &str, x: f64| item(id, "furniture/kitchen_cabinet", [x, 0.0, 0.0], 0.0);
    assert_overlap(
        &[cabinet("a", 0.0), cabinet("b", 0.603)],
        Severity::Error,
        0.3,
        "move b by +0.30 m along X",
    );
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

/// Follows `fix` (`move <id> by <distance> m along <axis>`): the changed set.
fn follow(set: &[Value], fix: &str) -> Vec<Value> {
    let words: Vec<&str> = fix.split(' ').collect();
    let ["move", id, "by", distance, "m", "along", axis] = words[..] else {
        panic!("not one move: {fix:?}");
    };
    let distance: f64 = distance.parse().expect("a distance");
    let axis = ["X", "Y", "Z"]
        .iter()
        .position(|name| *name == axis)
        .expect("an axis");
    let mut set = set.to_vec();
    let object = set
        .iter_mut()
        .find(|object| object["id"] == id)
        .expect("the fix names an object of the shot");
    let old = object["position_m"][axis].as_f64().expect("a position");
    object["position_m"][axis] = json!(old + distance);
    set
}

/// Asserts that after following `fix` no validator reports an overlap or a wrong height, so
/// that nothing leads back to the first error.
fn assert_fix_separates(set: &[Value], fix: &str) {
    let found: Vec<Diagnostic> = run(&follow(set, fix), &default_validators())
        .into_iter()
        .filter(|d| d.code == "OBJECTS_INTERPENETRATE" || d.code.starts_with("GROUND_"))
        .collect();
    assert_eq!(found, [], "after {fix:?}");
}

/// Bounds volume of a catalog model, m³.
fn volume_m3(id: &str) -> f32 {
    let catalog = Catalog::bundled().expect("bundled catalog");
    let entry = catalog.get(id).expect("catalog entry");
    entry.dimensions_m.iter().product()
}

// Third amendment: a car or a chair in a house, all on the ground: the small object moves
// sideways. It is neither pushed into the ground nor is the house lifted.
#[test]
fn object_in_a_building_moves_out_sideways() {
    for (id, asset) in [("car", "vehicle/sedan"), ("seat", "furniture/chair")] {
        let set = [
            item("house", "building/house_a", [0.0; 3], 0.0),
            item(id, asset, [1.0, 0.0, 0.0], 0.0),
        ];
        assert_error(
            &set,
            if id == "car" {
                [id, "house"]
            } else {
                ["house", id]
            },
        );
        let fix = check(&set)[0].fix.clone();
        assert!(fix.starts_with(&format!("move {id} by ")), "{fix:?}");
        assert!(!fix.ends_with('Y'), "sideways: {fix:?}");
        assert_fix_separates(&set, &fix);
    }
}

// Third amendment: vehicles on the ground are lifted onto the lane (y = 0.06), also the truck
// whose bounds have a larger volume than those of the flat tile.
#[test]
fn vehicles_are_lifted_onto_the_road() {
    let tile_m3 = volume_m3("road/road_straight");
    assert!(volume_m3("vehicle/garbage_truck") > tile_m3, "fixture");
    for (asset, id) in [("sedan", "car"), ("garbage_truck", "truck")] {
        let set = [
            item("road", "road/road_straight", [0.0; 3], 0.0),
            item(id, &format!("vehicle/{asset}"), [0.2, 0.0, 0.9], 90.0),
        ];
        let fix = format!("move {id} by +0.06 m along Y");
        assert_overlap(&set, Severity::Warning, 0.06, &fix);
        assert_fix_separates(&set, &fix);
    }
}

// Third amendment: a building on a road tile: neither is lifted, one of them moves sideways.
#[test]
fn building_on_a_road_is_not_lifted() {
    let set = [
        item("road", "road/road_straight", [0.0; 3], 0.0),
        item("shop", "building/commercial_c", [0.0; 3], 0.0),
    ];
    let found = check(&set);
    assert_eq!(found.len(), 1, "{found:?}");
    let fix = &found[0].fix;
    assert!(!fix.ends_with('Y'), "sideways: {fix:?}");
    follow(&set, fix);
}

// Third amendment: an object sunk into what it stands on moves up onto it.
#[test]
fn sunk_furniture_stands_on_its_support_after_the_fix() {
    let table = item("table", "furniture/table", [0.1, 0.1, 0.1], 0.0);
    let sunk = [platform(4.0), table];
    assert_overlap(&sunk, Severity::Error, 0.4, "move table by +0.40 m along Y");
    assert_fix_separates(&sunk, "move table by +0.40 m along Y");

    let bed = item("bed", "furniture/bed_double", [0.0; 3], 0.0);
    let pillow = item("pillow", "furniture/pillow", [0.1, 0.475, 0.1], 0.0);
    assert_fix_separates(&[bed, pillow], "move pillow by +0.05 m along Y");
}

// Third amendment: two kitchen cabinets, 0.903 m wide and both turned by 30°, overlap by 0.2 m
// along their own width. Along X that is 0.2 / cos 30° = 0.231 m.
#[test]
fn overlap_of_turned_cabinets_is_measured_along_the_world_axes() {
    let (sin, cos) = 30.0_f64.to_radians().sin_cos();
    let step = 0.903 - 0.2;
    let set = [
        item("a", "furniture/kitchen_cabinet", [0.0; 3], 30.0),
        item(
            "b",
            "furniture/kitchen_cabinet",
            [step * cos, 0.0, -step * sin],
            30.0,
        ),
    ];
    let fix = "move b by +0.24 m along X";
    assert_overlap(&set, Severity::Error, 0.231, fix);
    assert_fix_separates(&set, fix);
}

/// Applies `fix`: a move of the interpenetration validator or a new height of the ground
/// contact validator (`set <id>'s position_m[1] to <y> …`, `raise <id>'s position_m[1] to <y>`).
fn apply(set: &[Value], fix: &str) -> Vec<Value> {
    if fix.starts_with("move ") {
        return follow(set, fix);
    }
    let words: Vec<&str> = fix.split(' ').collect();
    let ["set" | "raise", id, "position_m[1]", "to", y, ..] = words[..] else {
        panic!("unknown fix: {fix:?}");
    };
    let id = id.strip_suffix("'s").expect("an object");
    let mut set = set.to_vec();
    let object = set
        .iter_mut()
        .find(|object| object["id"] == id)
        .expect("the fix names an object of the shot");
    object["position_m"][1] = json!(y.parse::<f64>().expect("a height"));
    set
}

/// Follows the fixes of all validators, overlaps before heights, until there is no overlap and
/// no wrong height. Returns the fixes of the overlaps.
fn follow_until_clean(set: &[Value]) -> Vec<String> {
    let mut set = set.to_vec();
    let mut moves = Vec::new();
    for _ in 0..6 {
        let found = run(&set, &default_validators());
        let of = |code: &str| found.iter().find(|d| d.code.starts_with(code));
        let Some(next) = of("OBJECTS_INTERPENETRATE").or_else(|| of("GROUND_")) else {
            return moves;
        };
        if next.code == "OBJECTS_INTERPENETRATE" {
            moves.push(next.fix.clone());
        }
        set = apply(&set, &next.fix);
    }
    panic!("still not clean after {moves:?}");
}

/// Asserts that the overlap of the larger object with `small` is fixed by moving `small`
/// sideways, that no later fix moves the larger object, and that following the fixes of all
/// validators ends without an overlap.
fn assert_small_object_gives_way(set: &[Value], small: &str) {
    let moves = follow_until_clean(set);
    let first = moves.first().expect("an overlap");
    assert!(!first.ends_with('Y'), "sideways: {first:?}");
    for fix in &moves {
        assert!(fix.starts_with(&format!("move {small} by ")), "{moves:?}");
    }
}

// Fourth amendment: a house on a sidewalk (y = 0.12) around a car in the lane (y = 0.06), a chair
// on the ground or a flat box that reaches only 0.03 m into it. The house is not lifted.
#[test]
fn raised_building_is_not_lifted_off_a_smaller_object() {
    let house = item("house", "building/house_a", [0.0, 0.12, 0.0], 0.0);
    let flat = json!({
        "id": "flat", "primitive": "box", "size_m": [1.5, 0.15, 1.0],
        "position_m": [1.0, 0.0, 0.5]
    });
    for (id, small) in [
        ("car", item("car", "vehicle/sedan", [1.0, 0.06, 0.0], 0.0)),
        (
            "seat",
            item("seat", "furniture/chair", [1.0, 0.0, 0.0], 0.0),
        ),
        ("flat", flat),
    ] {
        assert_small_object_gives_way(&[house.clone(), small], id);
    }
}

// Fourth amendment: a truck on the lane over a cone on the ground, and a table on a rug
// (y = 0.021) over a box: the larger object is not lifted.
#[test]
fn raised_vehicle_or_table_is_not_lifted_off_a_smaller_object() {
    assert_small_object_gives_way(
        &[
            item("road", "road/road_straight", [0.0; 3], 0.0),
            item("truck", "vehicle/truck", [0.0, 0.06, 0.0], 90.0),
            item("cone", "street/traffic_cone", [0.0; 3], 0.0),
        ],
        "cone",
    );
    assert_small_object_gives_way(
        &[
            item("table", "furniture/table", [0.0, 0.021, 0.0], 0.0),
            item("box", "prop/box", [0.3, 0.0, 0.0], 0.0),
        ],
        "box",
    );
}

// Fourth amendment: a house 0.05 m deep in a lawn slab of smaller volume stands on it and is
// lifted.
#[test]
fn building_sunk_into_a_lawn_is_lifted() {
    let lawn = json!({ "id": "lawn", "primitive": "box", "size_m": [14.0, 0.1, 14.0] });
    assert!(
        volume_m3("building/house_a") > 14.0 * 0.1 * 14.0,
        "fixture: the house is larger"
    );
    let set = [
        lawn,
        item("house", "building/house_a", [0.0, 0.05, 0.0], 0.0),
    ];
    let fix = "move house by +0.05 m along Y";
    assert_overlap(&set, Severity::Warning, 0.05, fix);
    assert_fix_separates(&set, fix);
}
