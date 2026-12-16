//! Scale-sanity validator on the bundled catalog (issue #31, acceptance criterion 3 of the
//! amendments). The validator is called directly, not through `validate_shot`, so these
//! tests do not depend on its registration. No GPU needed.

use std::path::Path;

use serde_json::{Value, json};
use vektoris::{Diagnostic, ValidShot, validation_input};
use vektoris_assets::catalog::Catalog;
use vektoris_core::transform::Transform;
use vektoris_scene::{BuiltScene, build_scene};
use vektoris_schema::load_json;
use vektoris_validate::{
    CatalogInfo, ObjectKind, ScaleSanity, SceneObject, ValidationContext, ValidationInput,
    Validator,
};

const SIZE: &str = "SCALE_IMPLAUSIBLE_SIZE";
const FACTOR: &str = "SCALE_UNUSUAL_FACTOR";

/// A shot with this `set`, and its scene.
fn build(set: &[Value], catalog: &Catalog) -> (ValidShot, BuiltScene) {
    let text = json!({
        "shot": "scale",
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
    let built = match build_scene(&shot, catalog, Path::new(".")) {
        Ok(built) => built,
        Err(e) => panic!("the test shot must build: {e}"),
    };
    (shot, built)
}

/// Runs the scale validator on `input`.
fn check(input: ValidationInput<'_>) -> Vec<Diagnostic> {
    let ctx = ValidationContext::new(input).expect("valid input");
    let mut out = Vec::new();
    ScaleSanity.check(&ctx, &mut out);
    out
}

/// Runs the validator on one prop per catalog entry, all at `scale`. The props have the
/// catalog ID as object ID and no geometry: the check needs only catalog facts.
fn check_whole_catalog(catalog: &Catalog, scale: f32) -> Vec<Diagnostic> {
    let ground = json!({ "id": "ground", "generator": "ground", "size_m": [20.0, 0.0, 20.0] });
    let (shot, mut built) = build(&[ground], catalog);
    let mut objects = Vec::new();
    for entry in catalog.entries() {
        let node = built
            .scene
            .add_node(entry.id.clone(), None, Transform::IDENTITY, None)
            .expect("root node");
        objects.push(SceneObject {
            id: entry.id.clone(),
            node,
            kind: ObjectKind::Prop,
            scale,
            catalog: Some(CatalogInfo {
                id: entry.id.clone(),
                tags: entry.tags.clone(),
                dimensions_m: entry.dimensions_m,
            }),
        });
    }
    assert!(objects.len() >= 1054, "only {} entries", objects.len());
    let mut input = validation_input(&shot, &built, catalog);
    input.objects = objects;
    check(input)
}

// New AC3: every entry of the bundled catalog at scale 1 gives nothing.
#[test]
fn bundled_catalog_at_scale_1_gives_no_diagnostics() {
    let catalog = Catalog::bundled().expect("bundled catalog");
    assert_eq!(check_whole_catalog(&catalog, 1.0), []);
}

// Second addition: nor does any entry at a usual factor, both limits included. Without that
// rule, walls with a doorway (tagged `door`) and fire engines (tagged `car`) are "too tall".
#[test]
fn bundled_catalog_at_usual_factors_gives_no_diagnostics() {
    let catalog = Catalog::bundled().expect("bundled catalog");
    for scale in [0.8, 1.1, 1.25] {
        assert_eq!(check_whole_catalog(&catalog, scale), [], "at {scale}");
    }
}

// Amendment 1: at scale 3 every entry gets the hint. Ordinary furniture, doors and cars are
// also too large. Models whose class comes from a word that does not describe them (a pillow
// tagged `sofa`, a keyboard tagged `desk`, a log named `tree_log`, a building tagged `door`)
// get no size warning.
#[test]
fn bundled_catalog_at_scale_3_reports_only_models_that_fit_their_class() {
    let catalog = Catalog::bundled().expect("bundled catalog");
    let found = check_whole_catalog(&catalog, 3.0);
    let with = |code: &str| -> Vec<&str> {
        let of_code = found.iter().filter(|d| d.code == code);
        of_code.map(|d| d.objects[0].as_str()).collect()
    };
    assert_eq!(with(FACTOR).len(), catalog.entries().len());

    let too_large = with(SIZE);
    for id in [
        "furniture/chair",
        "furniture/desk",
        "furniture/lounge_sofa",
        "furniture/table",
        "structure/door_rotate_square_a",
        "vehicle/sedan",
    ] {
        assert!(too_large.contains(&id), "{id} is not reported");
    }
    for id in [
        "building/commercial_c",
        "food/ginger_bread",
        "furniture/computer_keyboard",
        "furniture/pillow",
        "kitchenware/shaker_salt",
        "nature/tree_log",
        "prop/barrel",
    ] {
        assert!(catalog.get(id).is_some(), "fixture: {id}");
        assert!(!too_large.contains(&id), "{id} is reported");
    }
}

// AC2 / amendment 2 on a built shot: a catalog chair (0.987 m high) turned onto its back at
// scale 2 is reported with 1.974 m; the same chair at scale 1 is not reported.
#[test]
fn turned_catalog_chair_in_a_shot_is_measured_by_its_catalog_height() {
    let chair = |id: &str, x: f64, scale: f64| {
        json!({
            "id": id, "asset": "catalog:furniture/chair", "scale": scale,
            "position_m": [x, 0.0, 0.0], "rotation_deg": [90.0, 0.0, 0.0]
        })
    };
    let catalog = Catalog::bundled().expect("bundled catalog");
    let set = [chair("large", -2.0, 2.0), chair("normal", 2.0, 1.0)];
    let (shot, built) = build(&set, &catalog);
    let mut found = check(validation_input(&shot, &built, &catalog));
    found.sort_by_key(|d| d.code);
    let short: Vec<(&str, &str)> = found
        .iter()
        .map(|d| (d.code, d.objects[0].as_str()))
        .collect();
    assert_eq!(short, [(SIZE, "large"), (FACTOR, "large")]);
    let height_m = found[0].details["height_m"];
    assert!((height_m - 1.974).abs() <= 0.002, "{found:?}");
}
