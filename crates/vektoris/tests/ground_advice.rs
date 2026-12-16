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
use vektoris_validate::{
    GroundContact, ValidationContext, Validator, default_validators, run_validators,
};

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

// ---------------------------------------------------------------------------------------
// Review round 3: following the advice comes to rest on the support
// ---------------------------------------------------------------------------------------

/// The height in the fix of a ground-contact diagnostic.
fn fix_height(d: &Diagnostic) -> f64 {
    d.fix
        .split("position_m[1] to ")
        .nth(1)
        .and_then(|rest| rest.split([' ', ';']).next())
        .and_then(|y| y.parse().ok())
        .unwrap_or_else(|| panic!("the fix has a height: {d:?}"))
}

/// Follows the ground-contact advice about `"item"` from height `start`, at most 5 times.
/// Returns the heights of the fixes and whether nothing is reported at the last one.
fn follow_advice(start: f64, mut found_at: impl FnMut(f64) -> Vec<Diagnostic>) -> (Vec<f64>, bool) {
    let (mut y, mut heights) = (start, Vec::new());
    for _ in 0..5 {
        let found = found_at(y);
        let Some(d) = ground_about(&found, "item").first().copied() else {
            return (heights, true);
        };
        y = fix_height(d);
        heights.push(y);
    }
    (heights, false)
}

// Issue #145, review round 3 (B1): a pie on a closed carton at equal x and z. The lid is two
// sloped flaps that meet above the middle without touching. Heights in the model file times
// its scale of 2.1: the left flap rises from 0.4641 to 0.281 * 2.1 = 0.5901 m, the right flap
// from 0.4641 to 0.251 * 2.1 = 0.5271 m. The pie (0.34 m wide) is sampled in the middle, at
// 0.59 or 0.53, and lower beside it (0.51 and 0.49 at x = ±0.136). The test accepts the edge
// of either flap, but the advice must come to rest there.
#[test]
fn pie_on_a_closed_carton_comes_to_rest_on_the_lid() {
    let mut wrong = Vec::new();
    for [x, z] in [[0.0, 0.0], [1.3, -0.7]] {
        // Above the carton, and at the two heights of the lid.
        for start in [1.2, 0.59, 0.53] {
            let (heights, rests) = follow_advice(start, |y| {
                check(&[
                    item("carton", "furniture/cardboard_box_closed", [x, 0.0, z], 0.0),
                    item("item", "food/pie", [x, y, z], 0.0),
                ])
            });
            let end = *heights.last().unwrap_or(&start);
            if !(rests && [0.53, 0.59].contains(&end)) {
                wrong.push(format!("at ({x}, {z}), from {start}: {heights:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Supports people put things on: cartons, tables, shelves, worktops, seats, beds, stairs,
/// crates and rocks.
const SUPPORTS: [&str; 22] = [
    "furniture/cardboard_box_closed",
    "furniture/cardboard_box_open",
    "furniture/table",
    "furniture/table_round",
    "furniture/table_coffee",
    "furniture/desk",
    "furniture/side_table",
    "furniture/bookcase_open_low",
    "furniture/bookcase_closed",
    "furniture/cabinet_television",
    "furniture/kitchen_cabinet",
    "furniture/kitchen_cabinet_drawer",
    "furniture/bed_single",
    "furniture/bed_double",
    "furniture/chair",
    "furniture/bench",
    "furniture/lounge_sofa",
    "structure/stairs_closed_short",
    "prop/box",
    "prop/cardboard_box",
    "prop/resource_stone_large",
    "nature/rock_small_flat_a",
];

/// Low items, 0.03 to 0.15 m high: their support rays start (at half the height) below a step
/// of the support that they are sunk into.
const LOW_ITEMS: [&str; 24] = [
    "food/apple",
    "food/bowl_broth",
    "food/bowl_cereal",
    "food/bowl_soup",
    "food/burger",
    "food/cake",
    "food/cheese",
    "food/croissant",
    "food/cup_coffee",
    "food/loaf_baguette",
    "food/pan_stew",
    "food/pancakes",
    "food/pie",
    "food/plate_dinner",
    "food/sandwich",
    "furniture/computer_keyboard",
    "kitchenware/bowl",
    "kitchenware/cup",
    "kitchenware/cutting_board_japanese",
    "kitchenware/frying_pan",
    "kitchenware/mug",
    "kitchenware/plate",
    "kitchenware/plate_deep",
    "kitchenware/plate_rectangle",
];

/// Items less than 0.01 m high: half their height is less than the rounding of a fix height
/// to 2 decimals.
const FLAT_ITEMS: [&str; 6] = [
    "food/cheese_cut",
    "kitchenware/chopstick",
    "kitchenware/chopstick_decorative",
    "kitchenware/cooking_spoon",
    "kitchenware/utensil_fork",
    "kitchenware/utensil_knife",
];

/// Yaws in degrees of the support and of the item.
const YAWS_DEG: [[f64; 2]; 3] = [[0.0, 0.0], [0.0, 90.0], [90.0, 0.0]];

// Issue #145, review round 3: items centred exactly on everyday supports, where seams and
// steps of the models lie under the samples. From 2 m (above every support) the first fix puts
// the item on the highest surface under it. Later fixes may raise it, but never put it below
// that surface again, and they come to an end.
//
// A debug build needs about 20 ms per pair, so the sweep does not take all 22 × 30 × 3
// combinations. All items are tried on the closed carton, the support with a step under its
// centre, at yaw 0 and at 90 degrees of the item; on each other support a quarter of the low
// items and half of the flat ones, so that neighbours in the list share no item. Yaws rotate.
#[test]
fn advice_comes_to_rest_for_items_centred_on_everyday_supports() {
    let mut pairs = Vec::new();
    for (s, support) in SUPPORTS.into_iter().enumerate() {
        let items = LOW_ITEMS.into_iter().enumerate().map(|i| (i, 4));
        let flat = FLAT_ITEMS.into_iter().enumerate().map(|i| (i, 2));
        for ((i, asset), every) in items.chain(flat) {
            if s == 0 {
                pairs.extend([(support, asset, YAWS_DEG[0]), (support, asset, YAWS_DEG[1])]);
            } else if (i + s) % every == 0 {
                pairs.push((support, asset, YAWS_DEG[(i / every + s) % 3]));
            }
        }
    }

    let catalog = Catalog::bundled().expect("bundled catalog");
    let mut wrong = Vec::new();
    for &(support, asset, [support_yaw, item_yaw]) in &pairs {
        let set = [
            item("support", support, [0.0; 3], support_yaw),
            item("item", asset, [0.0; 3], item_yaw),
        ];
        let shot = load_json(&shot_text(&set)).expect("a valid shot");
        let mut built = build_scene(&shot, &catalog, Path::new(".")).expect("the shot builds");
        let node = built.objects["item"];
        let (heights, rests) = follow_advice(2.0, |y| {
            #[expect(clippy::cast_possible_truncation, reason = "a height in metres")]
            let height_m = y as f32;
            built.scene.node_mut(node).local.translation.y = height_m;
            let input = validation_input(&shot, &built, &catalog);
            let ctx = ValidationContext::new(input).expect("valid input");
            let mut found = Vec::new();
            GroundContact.check(&ctx, &mut found);
            found
        });
        if !rests || heights.is_empty() || heights.iter().any(|y| *y < heights[0]) {
            wrong.push(format!(
                "{asset} (yaw {item_yaw}) on {support} (yaw {support_yaw}): {heights:?}"
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {} pairs do not come to rest on the support:\n{}",
        wrong.len(),
        pairs.len(),
        wrong.join("\n")
    );
}

// ---------------------------------------------------------------------------------------
// Review round 4: items sunk into supports with several layers
// ---------------------------------------------------------------------------------------

/// Follows the ground-contact advice about `"item"` from `start`, at most 5 times, and checks
/// every step: the item is reported as sunk into `"support"` and each fix is higher than the
/// height before it. `Ok`: the height at which nothing is reported; `Err`: the way until
/// something else happened.
fn rise_out_of_support(
    start: f64,
    mut found_at: impl FnMut(f64) -> Vec<Diagnostic>,
) -> Result<f64, String> {
    let (mut y, mut way) = (start, format!("{start:.3}"));
    for _ in 0..5 {
        let found = found_at(y);
        let about = ground_about(&found, "item");
        let Some(d) = about.first() else {
            if y > start {
                return Ok(y);
            }
            return Err(format!("{way}: not reported"));
        };
        let next = fix_height(d);
        way += &format!(" {} {:?} -> {next:.2}", d.code, d.objects);
        if about.len() != 1 || d.code != "GROUND_SUNK" || d.objects != ["item", "support"] {
            return Err(way);
        }
        if next <= y {
            return Err(way);
        }
        y = next;
    }
    Err(way)
}

// Issue #145 Scope (less than 0.25 m deep in a surface): items in models made of several
// layers, such as a table top above its frame. The upper layer must not hide the lower one:
// the item rises to the lower layer first, if that is the one it is in, and then to the top.
// The final heights are surfaces of the model file times its scale, under the item's samples:
// - side table: frame 0.35441 * 2.1 = 0.744, top 0.38441 * 2.1 = 0.807
// - double bed: mattress 0.225 * 2.1 = 0.473, cover (0.215 + 0.5 * 0.07) * 2.1 = 0.525, which
//   is 0.52 as f32 with 2 decimals
// - kitchen cabinet: carcass 0.39 * 2.1 = 0.819, worktop 0.42 * 2.1 = 0.882
// - campfire: upper logs 0.04466 * 3 = 0.134
// - pillow: a slope that reaches 0.1064 * 2.1 = 0.2235 under the highest sample
// - stove: burners at 0.43, 0.435 and 0.44 * 2.1 = 0.903, 0.914 and 0.924 are all within the
//   tolerance of the expected 0.91. That the advice gives the middle one was not derived, but
//   taken from the review of commit 4ef3e56, which reported these scenes correctly.
#[test]
fn items_sunk_into_layered_models_are_told_to_rise() {
    let mut wrong = Vec::new();
    for (asset, support, position_m, yaw_deg, expected) in [
        (
            "food/pot_stew",
            "furniture/side_table",
            [0.0, 0.61, 0.0],
            90.0,
            0.81,
        ),
        (
            "food/bowl_cereal",
            "furniture/bed_double",
            [0.0, 0.37, 0.0],
            90.0,
            0.52,
        ),
        (
            "food/broccoli",
            "furniture/kitchen_cabinet",
            [0.0, 0.68, 0.0],
            90.0,
            0.88,
        ),
        (
            "kitchenware/pot_lid",
            "prop/campfire_logs",
            [0.0, 0.05, 0.0],
            0.0,
            0.13,
        ),
        (
            "food/bowl_soup",
            "furniture/kitchen_stove",
            [0.0, 0.87, 0.0],
            90.0,
            0.91,
        ),
        (
            "food/sushi_salmon",
            "furniture/pillow_blue",
            [-0.15, 0.19, 0.04],
            0.0,
            0.22,
        ),
    ] {
        let [x, start, z] = position_m;
        let end = rise_out_of_support(start, |y| {
            check(&[
                item("support", support, [0.0; 3], 0.0),
                item("item", asset, [x, y, z], yaw_deg),
            ])
        });
        if end != Ok(expected) {
            wrong.push(format!(
                "{asset} in {support}, expected {expected}: {end:?}"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Supports with several layers and the height of their top at the centre: the height in the
/// model file times its scale of 2.1. The beds are solid below the mattress top, so that an item
/// of any height is in them.
const BEDS: [(&str, f64); 3] = [
    ("furniture/bed_single", 0.525),
    ("furniture/bed_double", 0.525),
    ("furniture/bed_bunk", 1.617),
];

/// As [`BEDS`], but hollow below the top.
const HOLLOW_SUPPORTS: [(&str, f64); 4] = [
    ("furniture/kitchen_cabinet", 0.882),
    ("furniture/kitchen_cabinet_drawer", 0.882),
    ("furniture/side_table_drawers", 0.807),
    ("furniture/kitchen_cabinet_upper_double", 0.819),
];

/// Items 0.15 to 0.22 m high, for all supports: 0.22 m deep they still reach into the top panel
/// of the hollow ones.
const TALL_SUNK_ITEMS: [&str; 4] = [
    "food/broccoli",
    "food/loaf",
    "food/pineapple",
    "furniture/books",
];

/// Items 0.03 to 0.13 m high, for the beds only.
const LOW_SUNK_ITEMS: [&str; 7] = [
    "food/cabbage",
    "food/cake",
    "food/pie",
    "food/bowl_soup",
    "food/pot_stew",
    "food/soda_can",
    "food/sushi_salmon",
];

/// How far below the top the items start, in metres.
const SUNK_M: [f64; 7] = [0.03, 0.05, 0.08, 0.12, 0.15, 0.18, 0.22];

// Issue #145, review round 4: an item sunk less than 0.25 m into a support is told to rise, in
// one or more steps, until it is on the top. It is never told to move down or onto the ground.
//
// Left out, because the property is not true there:
// - low items in hollow supports: below the top panel they touch nothing, and the advice to
//   stand on the shelf below is right. The stew pot (0.13 m) 0.22 m deep in a kitchen cabinet
//   (panel from 0.763 to 0.882) reaches only 0.03 m into it at its highest point.
// - open supports, such as tables and shelves, for the same reason.
// Left out for another reason: `food/bowl_cereal`, which is not reported 0.03 m deep at the
// exact centre of a support, but is when it is moved aside. That was so before this issue.
#[test]
fn items_sunk_into_everyday_supports_are_told_to_rise_to_the_top() {
    let beds = BEDS.map(|bed| (bed, [&TALL_SUNK_ITEMS[..], &LOW_SUNK_ITEMS].concat()));
    let hollow = HOLLOW_SUPPORTS.map(|support| (support, TALL_SUNK_ITEMS.to_vec()));

    let catalog = Catalog::bundled().expect("bundled catalog");
    let mut wrong = Vec::new();
    for ((support, top), assets) in beds.into_iter().chain(hollow) {
        for asset in assets {
            let set = [
                item("support", support, [0.0; 3], 0.0),
                item("item", asset, [0.0; 3], 0.0),
            ];
            let shot = load_json(&shot_text(&set)).expect("a valid shot");
            let mut built = build_scene(&shot, &catalog, Path::new(".")).expect("the shot builds");
            let node = built.objects["item"];
            for depth in SUNK_M {
                let end = rise_out_of_support(top - depth, |y| {
                    #[expect(clippy::cast_possible_truncation, reason = "a height in metres")]
                    let height_m = y as f32;
                    built.scene.node_mut(node).local.translation.y = height_m;
                    let input = validation_input(&shot, &built, &catalog);
                    let ctx = ValidationContext::new(input).expect("valid input");
                    let mut found = Vec::new();
                    GroundContact.check(&ctx, &mut found);
                    found
                });
                // A fix has 2 decimals, so it is up to 0.005 m from the top.
                if !end.as_ref().is_ok_and(|y| (y - top).abs() < 0.0055) {
                    wrong.push(format!("{asset} {depth} m deep in {support}: {end:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// ---------------------------------------------------------------------------------------
// Issue #152: advice that alternates without end
// ---------------------------------------------------------------------------------------

/// An item above a support that stands at the origin.
#[derive(Debug, Clone, Copy)]
struct Placement {
    support: &'static str,
    support_yaw_deg: f64,
    item: &'static str,
    /// The item's `position_m[0]` and `position_m[2]`.
    offset_m: [f64; 2],
    start_y_m: f64,
}

/// What following the ground advice about the item led to.
#[derive(Debug)]
struct Way {
    /// The start height and then the height of every fix.
    heights: Vec<f64>,
    /// Whether nothing is reported about the item at the last height.
    settled: bool,
    /// Heights of the support's surfaces on the vertical lines through the item's 9 samples.
    surfaces: Vec<f64>,
}

impl Way {
    /// How many fixes were followed.
    fn fixes(&self) -> usize {
        self.heights.len() - 1
    }

    /// Whether the item rests at a surface of the support, within the tolerance of 0.02 m.
    fn rests_on_support(&self) -> bool {
        let end = self.heights[self.fixes()];
        self.settled && self.surfaces.iter().any(|s| (s - end).abs() <= 0.02)
    }
}

/// World-space triangles, corners as `[x, y, z]`, of the nodes whose name starts with `prefix`.
fn world_triangles(scene: &vektoris_scene::Scene, prefix: &str) -> Vec<[[f64; 3]; 3]> {
    let mut triangles = Vec::new();
    for drawn in scene.draw_list() {
        if !scene.node(drawn.node).name.starts_with(prefix) {
            continue;
        }
        let mesh = scene.mesh(drawn.mesh);
        for corners in mesh.indices().as_chunks::<3>().0 {
            triangles.push(corners.map(|i| {
                let p = mesh.positions()[i as usize];
                drawn.world.transform_point3(p).to_array().map(f64::from)
            }));
        }
    }
    triangles
}

/// Height of the triangle `[a, b, c]` on the vertical line at `(x, z)`, if the line hits it.
/// Edges count, with a slack of 1e-5 of the triangle's size; edge-on triangles do not.
fn height_on([a, b, c]: &[[f64; 3]; 3], x: f64, z: f64) -> Option<f64> {
    let [ux, uz, vx, vz] = [b[0] - a[0], b[2] - a[2], c[0] - a[0], c[2] - a[2]];
    let [px, pz] = [x - a[0], z - a[2]];
    let doubled_area = ux * vz - uz * vx;
    if doubled_area.abs() < 1e-12 {
        return None;
    }
    let s = (px * vz - pz * vx) / doubled_area;
    let r = (ux * pz - uz * px) / doubled_area;
    (s.min(r).min(1.0 - s - r) >= -1e-5).then(|| a[1] + s * (b[1] - a[1]) + r * (c[1] - a[1]))
}

/// Heights of the support's surfaces under (or above) the item's 9 footprint samples, at 0.1,
/// 0.5 and 0.9 of its extent in x and z. Computed from the meshes, without the validator.
fn support_surfaces(scene: &vektoris_scene::Scene) -> Vec<f64> {
    let item = world_triangles(scene, "item/");
    let support = world_triangles(scene, "support/");
    let samples = [0, 2].map(|axis| {
        let along = || item.iter().flatten().map(|corner| corner[axis]);
        let (min, max) = (
            along().fold(f64::MAX, f64::min),
            along().fold(f64::MIN, f64::max),
        );
        [0.1, 0.5, 0.9].map(|f| min + (max - min) * f)
    });
    let mut surfaces = Vec::new();
    for x in samples[0] {
        for z in samples[1] {
            surfaces.extend(support.iter().filter_map(|t| height_on(t, x, z)));
        }
    }
    surfaces
}

/// Follows the ground advice about the item until nothing is reported, a height returns, or
/// `max_fixes` fixes were followed. Nothing but the height changes, so a height that returns
/// means that the advice never ends.
fn follow_to_the_end(catalog: &Catalog, placement: Placement, max_fixes: usize) -> Way {
    let [x, z] = placement.offset_m;
    let set = [
        item(
            "support",
            placement.support,
            [0.0; 3],
            placement.support_yaw_deg,
        ),
        item("item", placement.item, [x, 0.0, z], 0.0),
    ];
    let shot = load_json(&shot_text(&set)).expect("a valid shot");
    let mut built = build_scene(&shot, catalog, Path::new(".")).expect("the shot builds");
    let node = built.objects["item"];
    let surfaces = support_surfaces(&built.scene);

    let mut y = placement.start_y_m;
    let mut heights = vec![y];
    let settled = loop {
        #[expect(clippy::cast_possible_truncation, reason = "a height in metres")]
        let height_m = y as f32;
        built.scene.node_mut(node).local.translation.y = height_m;
        let input = validation_input(&shot, &built, catalog);
        let ctx = ValidationContext::new(input).expect("valid input");
        let mut found = Vec::new();
        GroundContact.check(&ctx, &mut found);
        let Some(d) = ground_about(&found, "item").first().copied() else {
            break true;
        };
        if heights.len() > max_fixes {
            break false;
        }
        y = fix_height(d);
        let returned = heights.contains(&y);
        heights.push(y);
        if returned {
            break false;
        }
    };
    Way {
        heights,
        settled,
        surfaces,
    }
}

/// Where the items start: above the five low supports, and in the window opening of the walls.
const ABOVE_M: f64 = 2.0;
const IN_WINDOW_M: f64 = 1.2;

// Issue #152, AC2: the first four placements of the issue's table. Their advice alternated
// because the support ray missed edges of triangles. Each item must come to rest within 3
// fixes at a surface of the support under one of its samples (see `support_surfaces`).
#[test]
fn advice_about_items_on_triangle_edges_settles_on_the_support() {
    let catalog = Catalog::bundled().expect("bundled catalog");
    let mut wrong = Vec::new();
    for (support, support_yaw_deg, item, start_y_m) in [
        (
            "structure/interior_wall_window",
            0.0,
            "furniture/books",
            IN_WINDOW_M,
        ),
        (
            "furniture/lamp_round_table",
            0.0,
            "kitchenware/pizza_box",
            ABOVE_M,
        ),
        ("nature/plant_flat_short", 90.0, "food/pie", ABOVE_M),
        ("nature/mushroom_tan", 0.0, "furniture/books", ABOVE_M),
    ] {
        let placement = Placement {
            support,
            support_yaw_deg,
            item,
            offset_m: [0.0; 2],
            start_y_m,
        };
        let way = follow_to_the_end(&catalog, placement, 3);
        if !((1..=3).contains(&way.fixes()) && way.rests_on_support()) {
            wrong.push(format!(
                "{item} on {support} (yaw {support_yaw_deg}): {:?}, settled: {}",
                way.heights, way.settled
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// Issue #152, AC3: the last three placements of the issue's table. The supports have steep,
// thin or nearly vertical faces under a sample. The advice must end within 8 fixes; where it
// ends is out of scope. If this cannot be reached for a model, see AC3 of the issue.
#[test]
fn advice_about_items_on_steep_supports_settles() {
    let catalog = Catalog::bundled().expect("bundled catalog");
    let mut wrong = Vec::new();
    for (support, support_yaw_deg, item, start_y_m) in [
        ("nature/lily_large", 0.0, "furniture/books", ABOVE_M),
        ("nature/plant_flat_tall", 30.0, "food/pie", ABOVE_M),
        (
            "structure/wall_window_wide_round_detailed",
            30.0,
            "food/pie",
            IN_WINDOW_M,
        ),
    ] {
        let placement = Placement {
            support,
            support_yaw_deg,
            item,
            offset_m: [0.0; 2],
            start_y_m,
        };
        let way = follow_to_the_end(&catalog, placement, 8);
        if !((1..=8).contains(&way.fixes()) && way.settled) {
            wrong.push(format!(
                "{item} on {support} (yaw {support_yaw_deg}): {:?}, settled: {}",
                way.heights, way.settled
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Items of the AC4 sweep: those of the issue's table and others, 0.01 to 0.32 m high.
const SWEEP_ITEMS: [&str; 10] = [
    "furniture/books",
    "kitchenware/pizza_box",
    "food/pie",
    "food/apple",
    "food/bowl_soup",
    "food/cake",
    "food/fish",
    "kitchenware/chopstick",
    "kitchenware/mug",
    "kitchenware/plate",
];

/// Issue #152, AC4: the advice about each of [`SWEEP_ITEMS`] on each `(support, start height)`
/// never returns to an earlier height and comes to an end. The support is turned by 0, 30 and
/// 90 degrees; the item is centred on it or 1 cm aside.
fn assert_advice_ends(supports: &[(&'static str, f64)]) {
    let catalog = Catalog::bundled().expect("bundled catalog");
    let (mut checked, mut wrong) = (0, Vec::new());
    for &(support, start_y_m) in supports {
        for support_yaw_deg in [0.0, 30.0, 90.0] {
            for item in SWEEP_ITEMS {
                for offset_m in [[0.0, 0.0], [0.01, 0.0]] {
                    let placement = Placement {
                        support,
                        support_yaw_deg,
                        item,
                        offset_m,
                        start_y_m,
                    };
                    checked += 1;
                    // The limit only keeps the test finite: fixes have 2 decimals, so advice
                    // that never ends returns to a height at some point.
                    let way = follow_to_the_end(&catalog, placement, 100);
                    if !way.settled {
                        wrong.push(format!(
                            "{item} at {offset_m:?} on {support} (yaw {support_yaw_deg}): {:?}",
                            way.heights
                        ));
                    }
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "the advice does not end for {} of {checked} placements:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

// Issue #152, AC4, supports of AC2.
#[test]
fn advice_never_returns_to_a_height_on_supports_with_edges_under_the_samples() {
    assert_advice_ends(&[
        ("structure/interior_wall_window", IN_WINDOW_M),
        ("furniture/lamp_round_table", ABOVE_M),
        ("nature/plant_flat_short", ABOVE_M),
        ("nature/mushroom_tan", ABOVE_M),
    ]);
}

// Issue #152, AC4, supports of AC3 (only these may be excepted, under the terms of AC3).
#[test]
fn advice_never_returns_to_a_height_on_steep_supports() {
    assert_advice_ends(&[
        ("nature/lily_large", ABOVE_M),
        ("nature/plant_flat_tall", ABOVE_M),
        ("structure/wall_window_wide_round_detailed", IN_WINDOW_M),
    ]);
}
