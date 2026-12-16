//! The e2e cases built from real catalog assets, `kitchen_static` and `street_static`
//! (issue #103): which sources the shots use, what their images show, and that the kitchen
//! is the same shot in the case, in `examples/shots/` and in section 11 of the agent guide.
//!
//! The harness in `main.rs` renders both cases and compares the goldens. The checks here
//! are plain functions that list problems, so the `check_rejects_*` tests can prove that
//! they find something in a wrong variant of the same shot.

use std::path::{Path, PathBuf};

use vektoris::{RgbaImage, ShotStillOptions, render_shot_still};
use vektoris_assets::catalog::Catalog;
use vektoris_schema::{AssetRef, GeneratorKind, LookAt, OpeningKind, SetEntry, Shot};
use vektoris_testkit::paths::{fixture, workspace_root};

/// The shots built from catalog assets.
const CATALOG_CASES: [&str; 2] = ["kitchen_static", "street_static"];

/// The shot format's default background (guide section 4.6), used when a shot names none.
const DEFAULT_BACKGROUND: &str = "#9aa4ad";

/// AC3: a pixel differs from the background if some channel is further away than this.
const CHANNEL_DELTA: u8 = 8;
/// AC3: the smallest share of pixels that must differ from the background.
const MIN_COVERAGE: f64 = 0.25;

fn case_file(case: &str, file: &str) -> PathBuf {
    fixture(format!("e2e/cases/{case}/{file}"))
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

fn parse_shot(text: &str) -> Shot {
    vektoris_schema::load_json(text)
        .unwrap_or_else(|e| panic!("the shot does not load: {e}"))
        .shot()
        .clone()
}

fn case_shot(case: &str) -> Shot {
    parse_shot(&read(&case_file(case, "shot.json")))
}

fn parse_json(text: &str) -> serde_json::Value {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("invalid JSON: {e}"))
}

fn catalog() -> Catalog {
    Catalog::load(&workspace_root().join("catalog")).expect("the bundled catalog loads")
}

/// `<category>/<name>` of a catalog entry of the set, else `None`.
fn catalog_id(entry: &SetEntry) -> Option<String> {
    match &entry.asset {
        Some(AssetRef::Catalog { category, name }) => Some(format!("{category}/{name}")),
        _ => None,
    }
}

/// How many entries use one of the catalog assets `ids`.
fn count_of(shot: &Shot, ids: &[&str]) -> usize {
    shot.set
        .iter()
        .filter_map(catalog_id)
        .filter(|id| ids.contains(&id.as_str()))
        .count()
}

/// AC2: every source must be a generator or an existing catalog ID, and there must be at
/// least one catalog asset.
fn source_problems(shot: &Shot, catalog: &Catalog) -> Vec<String> {
    let mut problems = Vec::new();
    let mut assets: Vec<(&str, &AssetRef)> = Vec::new();
    for entry in &shot.set {
        if entry.primitive.is_some() {
            problems.push(format!("{}: is a primitive", entry.id));
        }
        if let Some(asset) = &entry.asset {
            assets.push((&entry.id, asset));
        }
    }
    assets.extend(shot.cast.iter().map(|c| (c.id.as_str(), &c.asset)));
    if assets.is_empty() {
        problems.push("the shot has no catalog asset".to_owned());
    }
    for (object, asset) in assets {
        match asset {
            AssetRef::Catalog { category, name } => {
                let id = format!("{category}/{name}");
                if catalog.get(&id).is_none() {
                    problems.push(format!("{object}: {id} is not in the catalog"));
                }
            }
            AssetRef::File(path) => problems.push(format!("{object}: is the file {path}")),
        }
    }
    problems
}

/// The sRGB bytes of `"#rrggbb"`.
fn rgb(hex: &str) -> [u8; 3] {
    let digits = hex.strip_prefix('#').expect("a colour starts with #");
    assert_eq!(digits.len(), 6, "a colour has six digits: {hex}");
    [0, 2, 4].map(|i| u8::from_str_radix(&digits[i..i + 2], 16).expect("hex digits"))
}

fn background(shot: &Shot) -> [u8; 3] {
    rgb(shot.background.as_deref().unwrap_or(DEFAULT_BACKGROUND))
}

fn differs(pixel: [u8; 4], background: [u8; 3]) -> bool {
    (0..3).any(|c| pixel[c].abs_diff(background[c]) > CHANNEL_DELTA)
}

/// Share of the pixels that differ from `background`, 0 to 1.
fn coverage(image: &RgbaImage, background: [u8; 3]) -> f64 {
    let count = image.pixels().filter(|p| differs(p.0, background)).count();
    count as f64 / (f64::from(image.width()) * f64::from(image.height()))
}

fn render(path: &Path) -> RgbaImage {
    render_shot_still(path, &ShotStillOptions::default())
        .unwrap_or_else(|e| panic!("{} does not render: {e}", path.display()))
}

// AC2: both shots use generators and existing catalog IDs only.
#[test]
fn catalog_shots_use_only_existing_catalog_assets() {
    let catalog = catalog();
    for case in CATALOG_CASES {
        let problems = source_problems(&case_shot(case), &catalog);
        assert!(problems.is_empty(), "{case}: {problems:#?}");
    }
}

// AC2: the check above finds a primitive, a file, an unknown ID and an empty scene.
#[test]
fn check_rejects_other_sources_and_an_empty_scene() {
    let catalog = catalog();
    let problems_with = |source: &str| {
        source_problems(
            &parse_shot(&format!(
                r#"{{ "shot": "wrong", "duration_s": 1.0, "fps": 24,
                     "set": [
                       {{ "id": "ground", "generator": "ground", "size_m": [4.0, 0.0, 4.0] }}
                       {source}
                     ],
                     "camera": {{ "position_m": [0.0, 1.5, 4.0], "look_at": [0.0, 0.5, 0.0] }} }}"#
            )),
            &catalog,
        )
    };
    let chair = r#", { "id": "chair", "asset": "catalog:furniture/chair" }"#;
    assert!(
        problems_with(chair).is_empty(),
        "an existing catalog asset beside a generator is fine"
    );
    for (extra, expected) in [
        (
            r#", { "id": "crate", "primitive": "box", "size_m": [0.5, 0.5, 0.5] }"#,
            "crate: is a primitive",
        ),
        (
            r#", { "id": "own", "asset": "file:own.glb" }"#,
            "own: is the file own.glb",
        ),
        (
            r#", { "id": "ghost", "asset": "catalog:furniture/does_not_exist_x" }"#,
            "ghost: furniture/does_not_exist_x is not in the catalog",
        ),
    ] {
        assert_eq!(problems_with(&format!("{chair}{extra}")), [expected]);
    }
    assert_eq!(problems_with(""), ["the shot has no catalog asset"]);
}

// Scope: the kitchen is a room with one door and one window, a table, at least two chairs,
// a shelf and a lamp, seen from eye height with the camera aimed at the table object.
#[test]
fn kitchen_has_the_required_objects_and_camera() {
    let shot = case_shot("kitchen_static");
    let rooms: Vec<&SetEntry> = shot
        .set
        .iter()
        .filter(|e| e.generator == Some(GeneratorKind::Room))
        .collect();
    let [room] = rooms.as_slice() else {
        panic!("expected one room, got {}", rooms.len());
    };
    let openings = |kind| room.openings.iter().filter(|o| o.kind == kind).count();
    assert_eq!(openings(OpeningKind::Door), 1, "doors");
    assert_eq!(openings(OpeningKind::Window), 1, "windows");

    assert!(count_of(&shot, &["furniture/chair"]) >= 2, "two chairs");
    assert_eq!(
        count_of(&shot, &["furniture/bookcase_open_low"]),
        1,
        "shelf"
    );
    assert_eq!(count_of(&shot, &["furniture/lamp_square_table"]), 1, "lamp");
    let table = shot
        .set
        .iter()
        .find(|e| catalog_id(e).as_deref() == Some("furniture/table"))
        .expect("a table");

    assert_eq!(shot.camera.look_at, LookAt::Object(table.id.clone()));
    let eye_m = shot.camera.position_m[1];
    assert!((1.5..=1.7).contains(&eye_m), "eye height is {eye_m} m");
}

// Scope: the street is a ground with a bench, a street light, a tree and at least two
// fence segments.
#[test]
fn street_has_the_required_objects() {
    let shot = case_shot("street_static");
    let grounds = shot
        .set
        .iter()
        .filter(|e| e.generator == Some(GeneratorKind::Ground))
        .count();
    assert_eq!(grounds, 1, "ground");
    assert!(count_of(&shot, &["furniture/bench"]) >= 1, "bench");
    assert!(count_of(&shot, &["street/light_square"]) >= 1, "light");
    assert!(
        count_of(&shot, &["nature/tree_poplar_large"]) >= 1,
        "a tree"
    );
    assert!(count_of(&shot, &["structure/fence"]) >= 2, "two fences");
}

// Scope, AC4: the harness compares a golden only if `expected.json` names it, and the
// images stay small.
#[test]
fn phase2_cases_name_their_goldens_and_stay_small() {
    for case in ["kitchen_static", "street_static", "primitives_only"] {
        let expected = parse_json(&read(&case_file(case, "expected.json")));
        assert_eq!(
            expected,
            serde_json::json!({ "outcome": "ok", "golden": format!("phase2/{case}") }),
            "{case}"
        );
        let output = case_shot(case).output;
        assert!(
            output.width_px <= 640 && output.height_px <= 360,
            "{case}: {}x{} is larger than 640x360",
            output.width_px,
            output.height_px
        );
    }
}

// AC1, AC3: both shots render at their output size and fill at least a quarter of the
// image; the kitchen camera is inside the room, so the centre is not background either.
#[test]
fn catalog_shots_fill_the_image() {
    for case in CATALOG_CASES {
        let shot = case_shot(case);
        let image = render(&case_file(case, "shot.json"));
        assert_eq!(
            image.dimensions(),
            (shot.output.width_px, shot.output.height_px),
            "{case}"
        );
        let background = background(&shot);
        let share = coverage(&image, background);
        assert!(
            share >= MIN_COVERAGE,
            "{case}: only {share:.3} of the pixels differ from the background"
        );
        if case == "kitchen_static" {
            let centre = image.get_pixel(image.width() / 2, image.height() / 2).0;
            assert!(
                differs(centre, background),
                "{case}: the centre pixel {centre:?} is background"
            );
        }
    }
}

// AC3: the same shots without their set show nothing but background, so the coverage check
// fails for them. This also proves that `background` is the colour that is really drawn.
#[test]
fn check_rejects_an_image_without_a_scene() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("e2e_catalog_shots");
    std::fs::create_dir_all(&dir).expect("create the scratch directory");
    for case in CATALOG_CASES {
        let mut json = parse_json(&read(&case_file(case, "shot.json")));
        json["set"] = serde_json::json!([]);
        json["camera"]["look_at"] = serde_json::json!([0.0, 0.5, 0.0]);
        let path = dir.join(format!("{case}_empty.json"));
        std::fs::write(&path, json.to_string()).expect("write the empty shot");

        let background = background(&parse_shot(&json.to_string()));
        let image = render(&path);
        assert_eq!(coverage(&image, background), 0.0, "{case}");
        let centre = image.get_pixel(image.width() / 2, image.height() / 2).0;
        assert!(!differs(centre, background), "{case}: centre {centre:?}");
    }
}

/// The kitchen shot that users read and copy.
fn example_path() -> PathBuf {
    workspace_root().join("examples/shots/kitchen_static.json")
}

// AC5: the e2e case is a byte copy of the example file.
#[test]
fn kitchen_case_is_a_byte_copy_of_the_example() {
    let example = read(&example_path());
    let case = read(&case_file("kitchen_static", "shot.json"));
    assert!(
        example == case,
        "examples/shots/kitchen_static.json and tests/e2e/cases/kitchen_static/shot.json \
         must be byte-equal"
    );
}

// AC5: section 11 of the guide shows the same shot as the example file.
#[test]
fn guide_worked_example_is_the_example_file() {
    let guide = read(&workspace_root().join("docs/agent-guide.md"));
    let section: Vec<&str> = guide
        .lines()
        .skip_while(|line| !line.starts_with("## 11."))
        .enumerate()
        .take_while(|(i, line)| *i == 0 || !line.starts_with("## "))
        .map(|(_, line)| line)
        .collect();
    assert!(!section.is_empty(), "the guide has no section 11");

    let kitchens: Vec<serde_json::Value> = vektoris_tests::extract_examples(&section.join("\n"))
        .iter()
        .filter(|e| e.format == "json" && e.kind == "shot")
        .map(|e| parse_json(&e.text))
        .filter(|shot| shot["shot"] == "kitchen_static")
        .collect();
    assert_eq!(
        kitchens.len(),
        1,
        "section 11 of the guide needs one `json shot` block with the shot `kitchen_static`"
    );
    assert!(
        kitchens[0] == parse_json(&read(&example_path())),
        "the shot in section 11 of the guide differs from examples/shots/kitchen_static.json"
    );
}
