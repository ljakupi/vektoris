//! Scale-sanity validator (issue #31 with its amendments) at crate level.
//!
//! The height of an object is its catalog height times its scale. It is compared with the
//! range of the object's class only if the catalog height itself lies in that range and, except
//! for characters, only if the scale is outside the usual factors 0.8 to 1.25.
//! All expected values are hand-computed. Limits are tested with the factors 0.5 and 2,
//! which are exact in `f32`.
//!
//! The bundled catalog is tested in `crates/vektoris/tests/scale.rs`, the shot-level case is
//! `tests/validators/cases/scale_giant_chair`.

#[expect(dead_code, reason = "the scale tests need only boxes")]
mod common;

use common::TestScene;
use vektoris_core::glam::{Quat, Vec3};
use vektoris_validate::scale::{MAX_FACTOR, MIN_FACTOR, REFERENCE_SIZES, classify};
use vektoris_validate::{
    CatalogInfo, Diagnostic, ObjectKind, Report, ScaleSanity, SceneObject, Severity, TimeRange,
    ValidationContext, ValidationInput, Validator, default_validators, run_validators,
};

const SIZE: &str = "SCALE_IMPLAUSIBLE_SIZE";
const FACTOR: &str = "SCALE_UNUSUAL_FACTOR";
const NOTHING: [&str; 0] = [];
const SIZE_FIX: &str = "use scale 1 (catalog assets are real-world size) or pick a different asset";
const FACTOR_FIX: &str =
    "catalog assets are already real-world size; use scale 1 unless you need a different size";

const PROP: ObjectKind = ObjectKind::Prop;
const CHARACTER: ObjectKind = ObjectKind::Character;

// ---------------------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------------------

/// One object of a test scene: a box of the catalog dimensions times the scale.
struct Item {
    id: &'static str,
    kind: ObjectKind,
    catalog_id: &'static str,
    dimensions_m: [f32; 3],
    scale: f32,
}

fn item(kind: ObjectKind, catalog_id: &'static str, height_m: f32, scale: f32) -> Item {
    Item {
        id: "thing",
        kind,
        catalog_id,
        dimensions_m: [0.5, height_m, 0.5],
        scale,
    }
}

fn info(catalog_id: &str, tags: &[&str], dimensions_m: [f32; 3]) -> CatalogInfo {
    CatalogInfo {
        id: catalog_id.to_owned(),
        tags: tags.iter().map(|t| (*t).to_owned()).collect(),
        dimensions_m,
    }
}

fn empty_scene() -> TestScene {
    TestScene::new([0.0, 1.5, 6.0], [0.0, 1.0, 0.0])
}

/// Runs the scale validator on `input`.
fn check_input(input: ValidationInput<'_>) -> Vec<Diagnostic> {
    let ctx = ValidationContext::new(input).expect("valid input");
    let mut out = Vec::new();
    ScaleSanity.check(&ctx, &mut out);
    out
}

/// Runs the validator on `items`, each turned by `rotation` about its ground point.
fn check_turned(items: &[Item], rotation: Quat) -> Vec<Diagnostic> {
    let mut ts = empty_scene();
    for (i, it) in items.iter().enumerate() {
        let size_m = it.dimensions_m.map(|d| d * it.scale);
        let node = ts.add_box(it.id, it.kind, size_m, [4.0 * i as f32, 0.0, 0.0], 0.0);
        ts.scene_mut().node_mut(node).local.rotation = rotation;
    }
    let mut input = ts.input(&[]);
    for (object, it) in input.objects.iter_mut().zip(items) {
        object.scale = it.scale;
        object.catalog = Some(info(it.catalog_id, &[], it.dimensions_m));
    }
    check_input(input)
}

fn check(items: &[Item]) -> Vec<Diagnostic> {
    check_turned(items, Quat::IDENTITY)
}

fn sorted_codes(found: &[Diagnostic]) -> Vec<&'static str> {
    let mut codes: Vec<&str> = found.iter().map(|d| d.code).collect();
    codes.sort_unstable();
    codes
}

/// The sorted codes for one object of `kind` with this catalog height and scale.
fn codes(
    kind: ObjectKind,
    catalog_id: &'static str,
    height_m: f32,
    scale: f32,
) -> Vec<&'static str> {
    sorted_codes(&check(&[item(kind, catalog_id, height_m, scale)]))
}

/// The one diagnostic with this code.
fn only<'a>(found: &'a [Diagnostic], code: &str) -> &'a Diagnostic {
    let matching: Vec<&Diagnostic> = found.iter().filter(|d| d.code == code).collect();
    assert_eq!(matching.len(), 1, "exactly one {code} in {found:?}");
    matching[0]
}

/// Asserts that the details are exactly `expected`, sorted by key (± 1e-3).
fn assert_details(d: &Diagnostic, expected: &[(&str, f64)]) {
    let keys: Vec<&str> = d.details.keys().copied().collect();
    let expected_keys: Vec<&str> = expected.iter().map(|(k, _)| *k).collect();
    assert_eq!(keys, expected_keys, "{d:?}");
    for (key, value) in expected {
        let actual = d.details[key];
        assert!((actual - value).abs() <= 1e-3, "{key} = {value}: {d:?}");
    }
}

/// An object of `kind` with these catalog facts, for [`classify`].
fn object(kind: ObjectKind, catalog: Option<CatalogInfo>) -> SceneObject {
    let mut ts = empty_scene();
    ts.add_box("thing", kind, [1.0; 3], [0.0; 3], 0.0);
    let mut object = ts.input(&[]).objects.remove(0);
    object.catalog = catalog;
    object
}

/// The class of an object with this catalog ID and these tags.
fn class_of(kind: ObjectKind, catalog_id: &str, tags: &[&str]) -> Option<&'static str> {
    classify(&object(kind, Some(info(catalog_id, tags, [1.0; 3])))).map(|c| c.class)
}

// ---------------------------------------------------------------------------------------
// Scope: the reference table and the factor limits
// ---------------------------------------------------------------------------------------

// Scope: the table of the issue, in its order.
#[test]
fn reference_table_is_the_table_of_the_issue() {
    let expected: [(&str, &[&str], f32, f32); 13] = [
        (
            "person",
            &["person", "character", "human", "man", "woman"],
            1.0,
            2.2,
        ),
        ("door", &["door"], 1.9, 2.6),
        ("lamp", &["lamp", "streetlight", "lantern"], 0.2, 6.0),
        ("chair", &["chair", "armchair"], 0.6, 1.3),
        ("stool", &["stool"], 0.4, 0.9),
        ("sofa", &["sofa", "couch"], 0.6, 1.1),
        ("bed", &["bed"], 0.3, 1.5),
        ("desk", &["desk"], 0.65, 0.9),
        ("bench", &["bench"], 0.35, 1.0),
        ("shelf", &["shelf", "bookcase", "bookshelf"], 0.2, 2.5),
        ("table", &["table"], 0.35, 1.2),
        ("tree", &["tree"], 1.5, 30.0),
        ("car", &["car"], 1.2, 2.2),
    ];
    let actual: Vec<_> = REFERENCE_SIZES
        .iter()
        .map(|r| (r.class, r.keywords, r.min_height_m, r.max_height_m))
        .collect();
    assert_eq!(actual, expected);
    assert_eq!([MIN_FACTOR, MAX_FACTOR], [0.8, 1.25]);
}

// ---------------------------------------------------------------------------------------
// AC1: classification
// ---------------------------------------------------------------------------------------

// AC1: the examples of the issue.
#[test]
fn classify_examples_of_the_issue() {
    let cases: [(ObjectKind, &str, &[&str], Option<&str>); 6] = [
        (PROP, "furniture/chair_wood_01", &[], Some("chair")),
        (PROP, "furniture/lamp_table", &[], Some("lamp")),
        (PROP, "furniture/table_dining", &["kitchen"], Some("table")),
        (
            PROP,
            "furniture/seat_large",
            &["sofa", "living room"],
            Some("sofa"),
        ),
        (CHARACTER, "characters/base_01", &[], Some("person")),
        (PROP, "props/crate", &[], None),
    ];
    for (kind, id, tags, class) in cases {
        assert_eq!(class_of(kind, id, tags), class, "{id}");
    }
}

// AC1: an object without catalog facts has no class, whatever its kind.
#[test]
fn objects_without_catalog_facts_have_no_class() {
    for kind in [PROP, CHARACTER, ObjectKind::Primitive, ObjectKind::Room] {
        assert_eq!(classify(&object(kind, None)), None, "{kind:?}");
    }
}

// Scope: the first class in table order wins, not the first word of the name or tag list.
#[test]
fn table_order_decides_between_classes() {
    assert_eq!(class_of(PROP, "furniture/desk_chair", &[]), Some("chair"));
    assert_eq!(class_of(PROP, "furniture/table_lamp", &[]), Some("lamp"));
    let tags = ["table", "bench", "bed"];
    assert_eq!(class_of(PROP, "props/thing", &tags), Some("bed"));
}

// Scope: the tags count only if no word of the name matches, also when the class of the tag
// comes earlier in the table. For a character, both come before `person`.
#[test]
fn name_comes_before_tags_and_tags_before_the_kind() {
    let tags = ["lamp", "door"];
    assert_eq!(class_of(PROP, "furniture/table_oak", &tags), Some("table"));
    let robot = |tag| class_of(CHARACTER, "characters/robot", &[tag]);
    assert_eq!(robot("lamp"), Some("lamp"));
    assert_eq!(robot("metal"), Some("person"));
}

// Scope: only whole words count; the category is not part of the name; tags are split on
// everything that is not alphanumeric and compared in lowercase.
#[test]
fn only_whole_words_of_name_and_tags_count() {
    let tags = ["carpet", "bedding"];
    assert_eq!(class_of(PROP, "props/cardboard_stable", &tags), None);
    assert_eq!(class_of(PROP, "car/wheel", &[]), None);
    let tags = ["Garden-Couch/XL"];
    assert_eq!(class_of(PROP, "props/seat_2", &tags), Some("sofa"));
}

// ---------------------------------------------------------------------------------------
// AC2: implausible size
// ---------------------------------------------------------------------------------------

fn chair(scale: f32) -> Item {
    item(PROP, "furniture/chair_wood", 0.9, scale)
}

// AC2: a chair of 0.9 m at scale 2.5 is 2.25 m tall.
#[test]
fn giant_chair_gets_both_codes() {
    let found = check(&[chair(2.5)]);
    assert_eq!(found.len(), 2, "{found:?}");
    let whole_shot = TimeRange {
        from_s: 0.0,
        to_s: 2.0,
    };

    let size = only(&found, SIZE);
    assert_eq!(size.severity, Severity::Warning);
    assert_eq!(size.objects, ["thing"]);
    assert_eq!(size.time_range, whole_shot);
    assert_details(
        size,
        &[
            ("height_m", 2.25),
            ("max_m", 1.3),
            ("min_m", 0.6),
            ("scale", 2.5),
        ],
    );
    for part in ["chair is 2.25 m tall", "0.6", "1.3"] {
        assert!(size.message.contains(part), "{part:?} in {size:?}");
    }
    assert_eq!(size.fix, SIZE_FIX);

    let factor = only(&found, FACTOR);
    assert_eq!(factor.severity, Severity::Info);
    assert_eq!(factor.objects, ["thing"]);
    assert_eq!(factor.time_range, whole_shot);
    assert_details(factor, &[("scale", 2.5)]);
    assert!(factor.message.contains("2.5"), "{factor:?}");
    assert_eq!(factor.fix, FACTOR_FIX);
}

// AC2: the same chair at scale 1.
#[test]
fn chair_at_scale_1_gives_nothing() {
    assert_eq!(check(&[chair(1.0)]), []);
}

// Scope: messages have rounded numbers, not the digits of an `f32` widened to `f64` (0.65 is
// 0.6499999761581421). A desk of 0.807 m at 0.3 is 0.2421 m tall.
#[test]
fn messages_have_rounded_numbers() {
    let found = check(&[item(PROP, "furniture/desk", 0.807, 0.3)]);
    let size = only(&found, SIZE);
    for part in ["desk is 0.24 m tall", "0.65", "0.9"] {
        assert!(size.message.contains(part), "{part:?} in {size:?}");
    }
    let factor = only(&found, FACTOR);
    assert!(factor.message.contains("0.3"), "{factor:?}");
    for message in [&size.message, &factor.message] {
        for digits in ["000", "999"] {
            assert!(!message.contains(digits), "{message:?}");
        }
    }
}

// Scope: both ends of the class range are plausible. 0.65 × 2 = 1.3, 1.2 × 0.5 = 0.6.
#[test]
fn class_range_is_inclusive() {
    let chair = |height_m, scale| codes(PROP, "furniture/chair", height_m, scale);
    assert_eq!(chair(0.65, 2.0), [FACTOR], "1.3 m");
    assert_eq!(chair(0.651, 2.0), [SIZE, FACTOR], "1.302 m");
    assert_eq!(chair(1.2, 0.5), [FACTOR], "0.6 m");
    assert_eq!(chair(1.198, 0.5), [SIZE, FACTOR], "0.599 m");
}

// ---------------------------------------------------------------------------------------
// Amendment 1: the check needs a plausible catalog height
// ---------------------------------------------------------------------------------------

// Amendment 1: a "door" that is 0.6 m high is not a door: no size check.
#[test]
fn object_that_does_not_fit_its_class_gets_no_size_check() {
    assert_eq!(codes(PROP, "props/cabinet_door", 0.6, 1.0), NOTHING);
    assert_eq!(codes(PROP, "props/cabinet_door", 0.6, 2.0), [FACTOR]);
}

// Amendment 1: the bounds are inclusive for the catalog height too (door: 1.9–2.6 m).
#[test]
fn catalog_height_at_the_class_limits_is_checked() {
    let door = |height_m, scale| codes(PROP, "props/door", height_m, scale);
    assert_eq!(door(1.9, 0.5), [SIZE, FACTOR]);
    assert_eq!(door(1.899, 0.5), [FACTOR]);
    assert_eq!(door(2.6, 2.0), [SIZE, FACTOR]);
    assert_eq!(door(2.601, 2.0), [FACTOR]);
}

// ---------------------------------------------------------------------------------------
// Second addition: usual factors give no size warning, except for characters
// ---------------------------------------------------------------------------------------

// Second addition: a chair of 1.276 m is 1.595 m tall at 1.25 (chairs: up to 1.3 m), a desk
// of 0.807 m is 0.646 m tall at 0.8 (desks: from 0.65 m). Both factors are usual (inclusive).
#[test]
fn props_at_usual_factors_get_no_size_warning() {
    let chair = |scale| codes(PROP, "furniture/chair_desk", 1.276, scale);
    assert_eq!(chair(1.1), NOTHING);
    assert_eq!(chair(1.25), NOTHING);
    assert_eq!(chair(1.251), [SIZE, FACTOR]);

    let desk = |scale| codes(PROP, "furniture/desk", 0.807, scale);
    assert_eq!(desk(0.8), NOTHING);
    assert_eq!(desk(0.799), [SIZE, FACTOR]);
}

// Second addition: characters are always checked: 1.2 m at 0.8 is 0.96 m (people: from 1 m),
// 2.0 m at 1.25 is 2.5 m (up to 2.2 m). The kind decides: a statue is a prop.
#[test]
fn characters_at_usual_factors_get_the_size_warning() {
    let character = |height_m, scale| codes(CHARACTER, "characters/teen", height_m, scale);
    assert_eq!(character(1.2, 0.8), [SIZE]);
    assert_eq!(character(2.0, 1.25), [SIZE]);
    assert_eq!(codes(PROP, "props/statue_man", 1.2, 0.8), NOTHING);
}

// ---------------------------------------------------------------------------------------
// Amendment 2: the height is the catalog height times the scale
// ---------------------------------------------------------------------------------------

// Amendment 2: a chair that lies on its back is 0.5 m high in the world (below 0.6 m) at
// scale 1, and 1.25 m (plausible) at scale 2.5.
#[test]
fn turned_chair_is_measured_by_its_catalog_height() {
    let quarter_turn = Quat::from_axis_angle(Vec3::X, std::f32::consts::FRAC_PI_2);
    assert_eq!(check_turned(&[chair(1.0)], quarter_turn), []);

    let found = check_turned(&[chair(2.5)], quarter_turn);
    assert_eq!(sorted_codes(&found), [SIZE, FACTOR]);
    let height_m = only(&found, SIZE).details["height_m"];
    assert!((height_m - 2.25).abs() <= 1e-3, "{found:?}");
}

// Amendment 2: only catalog facts are needed, so an object without visible geometry counts.
#[test]
fn object_without_visible_geometry_is_checked() {
    let mut ts = empty_scene();
    let node = ts.add_box("thing", PROP, [1.0; 3], [0.0; 3], 0.0);
    ts.scene_mut().node_mut(node).visible = false;
    let mut input = ts.input(&[]);
    input.objects[0].scale = 2.5;
    input.objects[0].catalog = Some(info("furniture/chair", &[], [0.5, 0.9, 0.5]));
    assert_eq!(sorted_codes(&check_input(input)), [SIZE, FACTOR]);
}

// ---------------------------------------------------------------------------------------
// AC4: unclassified objects and the factor limits
// ---------------------------------------------------------------------------------------

// AC4: an unclassified prop at scale 3 gets only the hint.
#[test]
fn unclassified_prop_gets_only_the_factor_hint() {
    assert_eq!(codes(PROP, "props/crate", 0.5, 3.0), [FACTOR]);
    assert_eq!(codes(PROP, "props/crate", 0.5, 1.0), NOTHING);
}

// Scope: 0.8 and 1.25 are usual factors.
#[test]
fn factor_range_is_inclusive() {
    let at = |scale| codes(PROP, "props/crate", 0.5, scale);
    assert_eq!(at(0.8), NOTHING);
    assert_eq!(at(1.25), NOTHING);
    assert_eq!(at(0.799), [FACTOR]);
    assert_eq!(at(1.251), [FACTOR]);
}

// AC4 / Scope: primitives, generators, `file:` props and `file:` characters have no catalog
// facts and are never checked, even if their shot ID sounds like a class.
#[test]
fn objects_without_catalog_facts_are_never_checked() {
    for kind in [
        ObjectKind::Primitive,
        ObjectKind::Room,
        ObjectKind::Ground,
        PROP,
        CHARACTER,
    ] {
        for scale in [0.1, 3.0] {
            let mut ts = empty_scene();
            ts.add_box("chair", kind, [0.9 * scale; 3], [0.0; 3], 0.0);
            let mut input = ts.input(&[]);
            input.objects[0].scale = scale;
            assert_eq!(check_input(input), [], "{kind:?} at {scale}");
        }
    }
}

// ---------------------------------------------------------------------------------------
// AC5: characters
// ---------------------------------------------------------------------------------------

// AC5: a teen of 1.643 m at 0.7 is 1.15 m tall: plausible, and no factor hint.
#[test]
fn scaled_teen_gives_nothing() {
    assert_eq!(codes(CHARACTER, "characters/teen", 1.643, 0.7), NOTHING);
}

// AC5: at 0.8 m (1.6 × 0.5) only the size is reported.
#[test]
fn too_small_character_is_reported() {
    let found = check(&[item(CHARACTER, "characters/teen", 1.6, 0.5)]);
    assert_eq!(found.len(), 1, "{found:?}");
    let size = only(&found, SIZE);
    assert_eq!(size.severity, Severity::Warning);
    assert_details(
        size,
        &[
            ("height_m", 0.8),
            ("max_m", 2.2),
            ("min_m", 1.0),
            ("scale", 0.5),
        ],
    );
    assert!(size.message.contains("person is 0.80 m tall"), "{size:?}");
}

// Scope: the exemption is for the kind `Character`, not for the class `person`: a statue of
// 1.8 m at 0.7 (1.26 m) gets the hint.
#[test]
fn prop_of_class_person_gets_the_factor_hint() {
    assert_eq!(codes(PROP, "props/statue_man", 1.8, 0.7), [FACTOR]);
}

// ---------------------------------------------------------------------------------------
// Determinism
// ---------------------------------------------------------------------------------------

// `CLAUDE.md`: the report is the same for every order of the objects, and every object is
// reported on its own.
#[test]
fn report_does_not_depend_on_the_order_of_the_objects() {
    let named = |id, it: Item| Item { id, ..it };
    let mut items = vec![
        named("c", chair(2.5)),
        named("a", item(PROP, "props/crate", 0.5, 3.0)),
        named("d", chair(1.0)),
        named("b", item(CHARACTER, "characters/teen", 1.6, 0.5)),
    ];
    let first = Report::new(check(&items));
    items.reverse();
    let second = Report::new(check(&items));

    let json = |report: &Report| serde_json::to_string(report).expect("report serialises");
    assert_eq!(json(&first), json(&second));
    let found: Vec<(&str, &str)> = first
        .diagnostics()
        .iter()
        .map(|d| (d.code, d.objects[0].as_str()))
        .collect();
    let expected = [(SIZE, "b"), (SIZE, "c"), (FACTOR, "a"), (FACTOR, "c")];
    assert_eq!(found, expected);
}

// ---------------------------------------------------------------------------------------
// AC6: registry
// ---------------------------------------------------------------------------------------

// AC6: `default_validators()` contains the scale validator exactly once.
#[test]
fn scale_is_registered() {
    let names: Vec<&str> = default_validators().iter().map(|v| v.name()).collect();
    assert_eq!(
        names.iter().filter(|n| **n == "scale").count(),
        1,
        "registered validators: {names:?}"
    );
}

// Scope: the name is `"scale"` and `codes()` lists exactly the two codes.
#[test]
fn name_and_codes() {
    assert_eq!(ScaleSanity.name(), "scale");
    let mut codes = ScaleSanity.codes().to_vec();
    codes.sort_unstable();
    assert_eq!(codes, [SIZE, FACTOR]);
}

// AC6: run through `run_validators`, the giant chair gives the warning before the hint.
#[test]
fn runs_as_a_boxed_validator() {
    let mut ts = empty_scene();
    ts.add_box("chair", PROP, [1.25, 2.25, 1.25], [0.0; 3], 0.0);
    let mut input = ts.input(&[]);
    input.objects[0].scale = 2.5;
    input.objects[0].catalog = Some(info("furniture/chair_wood", &[], [0.5, 0.9, 0.5]));
    let ctx = ValidationContext::new(input).expect("valid input");
    let validators: [Box<dyn Validator>; 1] = [Box::new(ScaleSanity)];
    let report = run_validators(&ctx, &validators);
    let codes: Vec<&str> = report.diagnostics().iter().map(|d| d.code).collect();
    assert_eq!(codes, [SIZE, FACTOR]);
}
