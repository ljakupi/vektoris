//! Ground-contact advice on bundled catalog models (issue #145, AC1, AC4 and AC5).
//!
//! The shots go through `validate_shot`, so all registered validators run on them. Only AC1
//! with a real room ceiling needs another way: a shot file cannot request a ceiling (guide
//! §4.2), so that test adds the generator's ceiling part to the built scene.
//! Positions are computed from the models' `dimensions_m`: the table top is at 0.6861 m and
//! the ceiling lamp is 0.483 m high. Primitives and tolerances are covered by
//! `crates/vektoris-validate/tests/ground_contact.rs`. No GPU needed.

use std::path::Path;

use serde_json::{Value, json};
use vektoris::{Diagnostic, ValidateOptions, validate_shot, validation_input};
use vektoris_assets::catalog::Catalog;
use vektoris_core::glam::Vec3;
use vektoris_core::transform::Transform;
use vektoris_scene::{RoomOptions, build_scene, room};
use vektoris_schema::load_json;
use vektoris_validate::{ValidationContext, default_validators, run_validators};

/// Height of the top of `furniture/table`, `table_glass` and `table_cloth`.
const TABLE_TOP_M: f64 = 0.6861;

/// Interior size of the test room: the ceiling's underside is at y = 2.7.
const ROOM_M: [f32; 3] = [5.0, 2.7, 4.0];

/// Ground point of `furniture/lamp_square_ceiling` (0.483 m high) with its top at 2.7.
const LAMP_Y_M: f64 = 2.7 - 0.483;

// ---------------------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------------------

/// A catalog object at `position_m`, turned by `yaw_deg`.
fn item(id: &str, asset: &str, position_m: [f64; 3], yaw_deg: f64) -> Value {
    json!({
        "id": id,
        "asset": format!("catalog:{asset}"),
        "position_m": position_m,
        "yaw_deg": yaw_deg
    })
}

/// A primitive at `position_m`.
fn primitive(id: &str, kind: &str, size_m: [f64; 3], position_m: [f64; 3]) -> Value {
    json!({ "id": id, "primitive": kind, "size_m": size_m, "position_m": position_m })
}

/// The test room, without a ceiling.
fn test_room() -> Value {
    json!({ "id": "room", "generator": "room", "size_m": [5.0, 2.7, 4.0] })
}

/// The shot file with this `set`.
fn shot_text(set: &[Value]) -> String {
    json!({
        "shot": "ground_advice",
        "duration_s": 2.0,
        "fps": 24,
        "set": set,
        "camera": { "position_m": [0.0, 1.6, 8.0], "look_at": [0.0, 0.5, 0.0] }
    })
    .to_string()
}

/// The ground-contact and interpenetration diagnostics of `validate_shot` for this `set`.
fn check(set: &[Value]) -> Vec<Diagnostic> {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("shot.json");
    std::fs::write(&path, shot_text(set)).expect("write the shot");
    let report = match validate_shot(&path, &ValidateOptions::default()) {
        Ok(report) => report,
        Err(e) => panic!("the test shot must load and build: {e}"),
    };
    contacts(report.diagnostics())
}

/// The ground-contact and interpenetration diagnostics among `all`.
fn contacts(all: &[Diagnostic]) -> Vec<Diagnostic> {
    all.iter()
        .filter(|d| d.code.starts_with("GROUND_") || d.code == "OBJECTS_INTERPENETRATE")
        .cloned()
        .collect()
}

/// The ground-contact diagnostics about `id` among `found`.
fn ground_about<'a>(found: &'a [Diagnostic], id: &str) -> Vec<&'a Diagnostic> {
    found
        .iter()
        .filter(|d| d.code.starts_with("GROUND_") && d.objects[0] == id)
        .collect()
}

// ---------------------------------------------------------------------------------------
// AC1: hanging from a ceiling
// ---------------------------------------------------------------------------------------

/// The diagnostics for the ceiling lamp at height `y` in the test room with a ceiling.
fn lamp_in_a_room_with_a_ceiling(y: f64) -> Vec<Diagnostic> {
    let lamp = item("lamp", "furniture/lamp_square_ceiling", [0.5, y, 0.3], 0.0);
    let shot = load_json(&shot_text(&[test_room(), lamp])).expect("a valid shot");
    let catalog = Catalog::bundled().expect("bundled catalog");
    let mut built = build_scene(&shot, &catalog, Path::new(".")).expect("the shot builds");

    let options = RoomOptions {
        ceiling: true,
        ..RoomOptions::default()
    };
    let (_, ceiling) = room(Vec3::from_array(ROOM_M), &[], &options)
        .expect("room size")
        .into_iter()
        .find(|(name, _)| name == "ceiling")
        .expect("a ceiling part");
    let mesh = built.scene.add_mesh(ceiling);
    built
        .scene
        .add_node(
            "room/ceiling",
            Some(built.objects["room"]),
            Transform::IDENTITY,
            Some(mesh),
        )
        .expect("ceiling under the room");

    let ctx = ValidationContext::new(validation_input(&shot, &built, &catalog)).expect("input");
    contacts(run_validators(&ctx, &default_validators()).diagnostics())
}

// AC1: the lamp's top at the ceiling's underside; 0.10 m lower it floats 2.117 m above the
// floor.
#[test]
fn lamp_at_the_ceiling_is_not_floating() {
    assert_eq!(lamp_in_a_room_with_a_ceiling(LAMP_Y_M), []);

    let found = lamp_in_a_room_with_a_ceiling(LAMP_Y_M - 0.10);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].code, "GROUND_FLOATING");
    assert_eq!(found[0].objects, ["lamp", "room"]);
    assert!(
        (found[0].details["gap_m"] - 2.117).abs() <= 0.002,
        "{found:?}"
    );
}

// AC1: the same with the only ceiling a shot file can have: a slab on the walls of the room.
// The walls are below the rim of the slab, where no support ray of the slab goes; what is
// reported about the slab itself is not part of this issue.
#[test]
fn lamp_under_a_slab_on_the_walls_is_not_floating() {
    let found = |y: f64| {
        check(&[
            test_room(),
            primitive("slab", "box", [5.2, 0.1, 4.2], [0.0, 2.7, 0.0]),
            item("lamp", "furniture/lamp_square_ceiling", [0.5, y, 0.3], 0.0),
        ])
    };
    let hanging = found(LAMP_Y_M);
    assert!(ground_about(&hanging, "lamp").is_empty(), "{hanging:?}");

    let lower = found(LAMP_Y_M - 0.10);
    let lamp = ground_about(&lower, "lamp");
    assert_eq!(lamp.len(), 1, "{lower:?}");
    assert_eq!(lamp[0].code, "GROUND_FLOATING");
}

// ---------------------------------------------------------------------------------------
// AC4: thin sunk objects
// ---------------------------------------------------------------------------------------

// AC4: plates 0.02, 0.03 and 0.04 m thick, 0.03 m deep in the table top. The fix height is
// the table top, rounded to 0.69; there the shot is clean.
#[test]
fn thin_plate_in_a_table_top_is_sunk() {
    for thickness in [0.02, 0.03, 0.04] {
        let scene = |y: f64| {
            [
                item("table", "furniture/table", [0.0; 3], 0.0),
                primitive("plate", "box", [0.3, thickness, 0.2], [0.2, y, 0.1]),
            ]
        };
        let found = check(&scene(TABLE_TOP_M - 0.03));
        let plate = ground_about(&found, "plate");
        assert_eq!(plate.len(), 1, "{thickness} m thick: {found:?}");
        assert_eq!(plate[0].code, "GROUND_SUNK", "{thickness} m: {found:?}");
        assert_eq!(plate[0].objects, ["plate", "table"]);
        assert!(
            (plate[0].details["depth_m"] - 0.03).abs() <= 0.002,
            "{thickness} m thick: {found:?}"
        );
        assert!(ground_about(&found, "table").is_empty(), "{found:?}");

        let y = plate[0]
            .fix
            .strip_prefix("raise plate's position_m[1] to ")
            .and_then(|y| y.parse::<f64>().ok())
            .expect("the fix is a height");
        assert_eq!(check(&scene(y)), [], "{thickness} m thick, after the fix");
    }
}

// ---------------------------------------------------------------------------------------
// AC5: correct scenes (regression guards)
// ---------------------------------------------------------------------------------------

// AC5: a plate on the low board (0.273) of a bookcase. The 0.05 m gap to the next board needs
// a hand-made shelf: `ground_contact.rs::thin_plate_under_a_close_board_gives_no_diagnostics`.
#[test]
fn plate_on_a_low_shelf_gives_no_diagnostics() {
    for shelf in ["bookcase_open_low", "bookcase_open"] {
        let found = check(&[
            item("shelf", &format!("furniture/{shelf}"), [0.0; 3], 0.0),
            item("plate", "kitchenware/plate", [0.0, 0.273, 0.05], 0.0),
        ]);
        assert_eq!(found, [], "{shelf}");
    }
}

// AC5: a storage box and a chair under a table. The box stands beside the beam that joins the
// table's legs in the middle (z = 0, up to 0.204 m high).
#[test]
fn things_under_a_table_give_no_diagnostics() {
    for table in ["table", "table_glass", "table_cloth"] {
        let table_item = item("table", &format!("furniture/{table}"), [0.0; 3], 0.0);
        let storage = primitive("storage", "box", [0.4, 0.15, 0.25], [0.1, 0.0, 0.25]);
        let chair = item("chair", "furniture/chair", [0.1, 0.0, -0.55], 0.0);
        assert_eq!(check(&[table_item.clone(), storage]), [], "box, {table}");
        assert_eq!(check(&[table_item, chair]), [], "chair, {table}");
    }
}

// AC5: balls and a thin piece of soap on the floor (0.189) of a bathtub, whose sides rise
// beside them.
#[test]
fn things_in_a_bathtub_give_no_diagnostics() {
    let tub = item("tub", "furniture/bathtub", [0.0; 3], 0.0);
    for d in [0.1, 0.2, 0.3] {
        let ball = primitive("ball", "sphere", [d; 3], [0.1, 0.189, 0.05]);
        assert_eq!(check(&[tub.clone(), ball]), [], "ball of {d} m");
    }
    let soap = primitive("soap", "box", [0.1, 0.03, 0.06], [0.1, 0.189, 0.05]);
    assert_eq!(check(&[tub, soap]), [], "soap");
}

// AC5: books, and one thin book, in an open carton on the floor and on a table. Only ground
// contact is checked: the carton is modelled with doubled faces, and issue #142, which
// removes them, may change what the interpenetration validator says about its inside.
#[test]
fn books_in_an_open_carton_give_no_ground_diagnostics() {
    let table = item("table", "furniture/table", [0.0; 3], 0.0);
    for y in [0.0, TABLE_TOP_M] {
        let carton = item("carton", "furniture/cardboard_box_open", [0.0, y, 0.0], 0.0);
        for books in [
            item("books", "furniture/books", [0.0, y, 0.0], 0.0),
            primitive("books", "box", [0.2, 0.03, 0.15], [0.0, y, 0.0]),
        ] {
            let mut set = vec![carton.clone(), books];
            if y > 0.0 {
                set.push(table.clone());
            }
            let mut found = check(&set);
            found.retain(|d| d.code.starts_with("GROUND_"));
            assert_eq!(found, [], "carton at {y}");
        }
    }
}

// AC5: a person on a step of the catalog stairs (tread at y = 1.0 around x = 1), and on the
// first tread (1/6 m) of primitive stairs, whose next step is only 1/6 m higher.
#[test]
fn person_on_a_stair_step_gives_no_diagnostics() {
    let stairs = item("stairs", "structure/stairs_closed", [0.0; 3], 0.0);
    let person = primitive("person", "box", [0.2, 1.7, 0.4], [1.0, 1.0, 0.0]);
    assert_eq!(check(&[stairs, person]), [], "catalog stairs");

    let stairs = primitive("stairs", "stairs", [1.2, 1.0, 1.5], [0.0; 3]);
    let person = primitive("person", "box", [0.5, 1.7, 0.2], [0.02, 1.0 / 6.0, 0.62]);
    assert_eq!(check(&[stairs, person]), [], "primitive stairs");
}

// AC5: furniture on a rug 0.021 m thick in a room.
#[test]
fn furniture_on_a_rug_gives_no_diagnostics() {
    let found = check(&[
        test_room(),
        item("rug", "furniture/rug_rectangle", [0.0, 0.0, -0.9], 0.0),
        item("sofa", "furniture/lounge_sofa", [0.0, 0.021, -1.569], 0.0),
        item("coffee", "furniture/table_coffee", [0.0, 0.021, -0.4], 0.0),
        item("chair", "furniture/chair", [1.2, 0.021, -0.3], 200.0),
    ]);
    assert_eq!(found, []);
}
