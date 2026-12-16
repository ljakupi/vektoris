//! The Kenney Food Kit in the bundled core set (issue #118): all 200 models with IDs, tags,
//! descriptions, licence, one real-world scale and colours that survive import. It is the
//! last of the nine Kenney kits, so the total of 1054 Kenney models is checked here too.
//!
//! The helpers follow the pattern of `catalog_core_set.rs`. Every check that loops over the
//! pack first checks that it has exactly 200 entries, so none passes on an empty or partial
//! set. The size budget, `verify()` and the older kits (AC6) are covered by the existing
//! catalog tests.

use std::collections::{BTreeMap, BTreeSet};

use vektoris_assets::catalog::{Catalog, CatalogEntry};
use vektoris_assets::search::SearchQuery;
use vektoris_testkit::paths::workspace_root;

/// Folder of the pack's files in the catalog.
const PACK_PREFIX: &str = "core/kenney/kenney_food_kit/";
/// Number of `.glb` files in the kit.
const MODELS: usize = 200;

const SOURCE_NAME: &str = "Food Kit";
const SOURCE_URL: &str = "https://kenney.nl/assets/food-kit";

/// File stems whose name in the ID is not the stem in snake_case: typos in the source.
const RENAMES: [(&str, &str); 5] = [
    ("advocado-half", "avocado_half"),
    ("bottle-musterd", "bottle_mustard"),
    ("chopstic-decorative", "chopstick_decorative"),
    ("ice-cream-cne", "ice_cream_cone"),
    ("wholer-ham", "whole_ham_long"),
];

/// File stems of food and drinks, including containers shown with food or drink: `food/...`.
const FOOD: [&str; 147] = [
    "advocado-half",
    "apple",
    "apple-half",
    "avocado",
    "bacon",
    "bacon-raw",
    "banana",
    "beet",
    "bottle-ketchup",
    "bottle-musterd",
    "bottle-oil",
    "bowl-broth",
    "bowl-cereal",
    "bowl-soup",
    "bread",
    "broccoli",
    "burger",
    "burger-cheese",
    "burger-cheese-double",
    "burger-double",
    "cabbage",
    "cake",
    "cake-birthday",
    "can",
    "can-open",
    "can-small",
    "candy-bar",
    "candy-bar-wrapper",
    "carrot",
    "carton",
    "carton-small",
    "cauliflower",
    "celery-stick",
    "cheese",
    "cheese-cut",
    "cherries",
    "chinese",
    "chocolate",
    "chocolate-wrapper",
    "cocktail",
    "coconut",
    "coconut-half",
    "cookie",
    "cookie-chocolate",
    "corn",
    "corn-dog",
    "croissant",
    "cup-coffee",
    "cup-tea",
    "cupcake",
    "dim-sum",
    "donut",
    "donut-chocolate",
    "donut-sprinkles",
    "egg",
    "egg-cooked",
    "egg-half",
    "eggplant",
    "fish",
    "fish-bones",
    "frappe",
    "fries",
    "frikandel-speciaal",
    "ginger-bread",
    "grapes",
    "honey",
    "hot-dog",
    "hot-dog-raw",
    "ice-cream",
    "ice-cream-cne",
    "ice-cream-cup",
    "ice-cream-scoop-chocolate",
    "ice-cream-scoop-mint",
    "leek",
    "lemon",
    "lemon-half",
    "loaf",
    "loaf-baguette",
    "loaf-round",
    "lollypop",
    "maki-roe",
    "maki-salmon",
    "maki-vegetable",
    "meat-cooked",
    "meat-patty",
    "meat-raw",
    "meat-ribs",
    "meat-sausage",
    "mincemeat-pie",
    "muffin",
    "mushroom",
    "mushroom-half",
    "mussel",
    "mussel-open",
    "onion",
    "onion-half",
    "orange",
    "pan-stew",
    "pancakes",
    "paprika",
    "paprika-slice",
    "peanut-butter",
    "pear",
    "pear-half",
    "pepper",
    "pie",
    "pineapple",
    "pizza",
    "plate-dinner",
    "plate-sauerkraut",
    "popsicle",
    "popsicle-chocolate",
    "pot-stew",
    "pudding",
    "pumpkin",
    "pumpkin-basic",
    "radish",
    "rice-ball",
    "salad",
    "sandwich",
    "sausage",
    "sausage-half",
    "skewer",
    "skewer-vegetables",
    "soda",
    "soda-bottle",
    "soda-can",
    "soda-can-crushed",
    "soda-glass",
    "soy",
    "strawberry",
    "styrofoam-dinner",
    "sub",
    "sundae",
    "sushi-egg",
    "sushi-salmon",
    "taco",
    "tomato",
    "tomato-slice",
    "turkey",
    "waffle",
    "watermelon",
    "whipped-cream",
    "whole-ham",
    "wholer-ham",
    "wine-red",
    "wine-white",
];

/// File stems of empty cookware, tableware, utensils and tools: `kitchenware/...`.
const KITCHENWARE: [&str; 45] = [
    "bowl",
    "cake-slicer",
    "cheese-slicer",
    "chopstic-decorative",
    "chopstick",
    "cooking-fork",
    "cooking-knife",
    "cooking-knife-chopping",
    "cooking-spatula",
    "cooking-spoon",
    "cup",
    "cup-saucer",
    "cutting-board",
    "cutting-board-japanese",
    "cutting-board-round",
    "egg-cup",
    "frying-pan",
    "frying-pan-lid",
    "ginger-bread-cutter",
    "glass",
    "glass-wine",
    "knife-block",
    "meat-tenderizer",
    "mortar",
    "mortar-pestle",
    "mug",
    "pan",
    "pepper-mill",
    "pizza-cutter",
    "plate",
    "plate-broken",
    "plate-deep",
    "plate-rectangle",
    "pot",
    "pot-lid",
    "pot-stew-lid",
    "rollingPin",
    "shaker-pepper",
    "shaker-salt",
    "tajine",
    "tajine-lid",
    "utensil-fork",
    "utensil-knife",
    "utensil-spoon",
    "whisk",
];

/// Borderline files: packaging without visible food, the barrel, the steamer. The issue
/// leaves the category open (the decision is documented in `catalog/packs/README.md`), so
/// both `food/...` and `kitchenware/...` are accepted; the name is fixed.
const EITHER: [&str; 8] = [
    "bag",
    "bag-flat",
    "barrel",
    "fries-empty",
    "pizza-box",
    "popsicle-stick",
    "steamer",
    "styrofoam",
];

fn bundled() -> Catalog {
    match Catalog::bundled() {
        Ok(c) => c,
        Err(e) => panic!("bundled catalog: {e}"),
    }
}

/// All entries of the Food Kit; fails unless there are exactly 200, so that no check
/// looping over them passes on an empty or partial set.
fn pack_entries(catalog: &Catalog) -> Vec<&CatalogEntry> {
    let entries: Vec<&CatalogEntry> = catalog
        .entries()
        .iter()
        .filter(|e| e.file.starts_with(PACK_PREFIX))
        .collect();
    assert_eq!(
        entries.len(),
        MODELS,
        "number of entries with file under {PACK_PREFIX}"
    );
    entries
}

/// The bundled catalog; fails unless the Food Kit is complete.
fn bundled_with_food() -> Catalog {
    let catalog = bundled();
    pack_entries(&catalog);
    catalog
}

/// Name rule of `catalog/packs/README.md`: `-` becomes `_`, `_` goes before an uppercase
/// letter that follows a lowercase letter or digit, then everything is lowercase.
fn snake_case(stem: &str) -> String {
    let mut name = String::new();
    let mut previous = '_';
    for c in stem.chars() {
        if c.is_ascii_uppercase() && (previous.is_ascii_lowercase() || previous.is_ascii_digit()) {
            name.push('_');
        }
        name.push(if c == '-' {
            '_'
        } else {
            c.to_ascii_lowercase()
        });
        previous = c;
    }
    name
}

/// The part after `/` of the ID of a file stem: a rename, else the snake_case rule.
fn expected_name(stem: &str) -> String {
    RENAMES
        .iter()
        .find(|(source, _)| *source == stem)
        .map_or_else(|| snake_case(stem), |(_, name)| (*name).to_string())
}

/// For each file stem of the kit, the IDs it may have.
fn expected_ids() -> BTreeMap<&'static str, Vec<String>> {
    let mut ids = BTreeMap::new();
    for (stems, categories) in [
        (&FOOD[..], &["food"][..]),
        (&KITCHENWARE[..], &["kitchenware"][..]),
        (&EITHER[..], &["food", "kitchenware"][..]),
    ] {
        for &stem in stems {
            let name = expected_name(stem);
            let allowed = categories.iter().map(|c| format!("{c}/{name}")).collect();
            assert!(ids.insert(stem, allowed).is_none(), "{stem} listed twice");
        }
    }
    ids
}

/// File name without folder and extension.
fn file_stem(entry: &CatalogEntry) -> &str {
    let name = entry.file.rsplit('/').next().unwrap_or(&entry.file);
    name.strip_suffix(".glb").unwrap_or(name)
}

/// AC3 helper: each word finds a hit in the category whose top hit scores >= 2.
fn check_search(category: &str, words: &[&str]) {
    let catalog = bundled_with_food();
    let mut problems = Vec::new();
    for word in words {
        let hits = catalog.search(&SearchQuery {
            text: (*word).to_string(),
            category: Some(category.to_string()),
            ..SearchQuery::default()
        });
        match hits.first() {
            None => problems.push(format!("`{word}`: no hit")),
            Some(top) if top.score < 2 => problems.push(format!(
                "`{word}`: top hit {} has score {} < 2",
                top.id, top.score
            )),
            Some(_) => {}
        }
    }
    assert!(
        problems.is_empty(),
        "search in category `{category}`:\n{}",
        problems.join("\n")
    );
}

/// AC5 helper: the distinct mesh base colours of a model as `[r, g, b]` bit patterns.
fn base_colours(catalog: &Catalog, id: &str) -> BTreeSet<[u32; 3]> {
    let model = match catalog.load_model(id) {
        Ok(m) => m,
        Err(e) => panic!("{id}: load failed: {e}"),
    };
    model
        .meshes
        .iter()
        .map(|m| {
            let c = m.base_color();
            [c.r.to_bits(), c.g.to_bits(), c.b.to_bits()]
        })
        .collect()
}

// AC1: every model of the kit, once.
#[test]
fn food_kit_is_complete() {
    let catalog = bundled();
    let entries = pack_entries(&catalog);
    let files: BTreeSet<&str> = entries.iter().map(|e| e.file.as_str()).collect();
    assert_eq!(
        files.len(),
        entries.len(),
        "entry `file` values are not pairwise distinct"
    );
}

// AC1: the IDs named in the issue exist and belong to this pack.
#[test]
fn named_ids_exist() {
    let catalog = bundled_with_food();
    let mut problems = Vec::new();
    for id in [
        "food/apple",
        "food/banana",
        "food/burger",
        "food/pizza",
        "food/cake_birthday",
        "food/wine_red",
        "food/avocado_half",
        "food/bottle_mustard",
        "food/ice_cream_cone",
        "food/whole_ham_long",
        "kitchenware/plate",
        "kitchenware/frying_pan",
        "kitchenware/pot",
        "kitchenware/cutting_board",
        "kitchenware/utensil_fork",
        "kitchenware/rolling_pin",
        "kitchenware/chopstick_decorative",
    ] {
        match catalog.get(id) {
            None => problems.push(format!("{id}: missing")),
            Some(e) if !e.file.starts_with(PACK_PREFIX) => {
                problems.push(format!("{id}: file {} not under {PACK_PREFIX}", e.file));
            }
            Some(_) => {}
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

// AC1: the typos of the source file names do not reach the IDs.
#[test]
fn source_typos_are_not_in_ids() {
    let catalog = bundled();
    let typos: Vec<&str> = pack_entries(&catalog)
        .into_iter()
        .map(|e| e.id.as_str())
        .filter(|id| {
            ["advocado", "musterd", "chopstic_", "cne"]
                .iter()
                .any(|typo| id.contains(typo))
        })
        .collect();
    assert!(typos.is_empty(), "IDs with a source typo: {typos:?}");
}

// AC1, AC2: each of the 200 models has the ID `<category>/<name>` of the Scope. Lists
// missing, misnamed and unexpected models.
#[test]
fn every_model_has_its_id() {
    let catalog = bundled();
    let actual: BTreeMap<&str, &str> = pack_entries(&catalog)
        .into_iter()
        .map(|e| (file_stem(e), e.id.as_str()))
        .collect();
    let expected = expected_ids();
    assert_eq!(expected.len(), MODELS, "stems listed in this test");
    let mut problems = Vec::new();
    for (stem, allowed) in &expected {
        match actual.get(stem) {
            None => problems.push(format!("{stem}.glb: no entry, expected {allowed:?}")),
            Some(id) if !allowed.iter().any(|a| a == id) => {
                problems.push(format!("{stem}.glb: ID `{id}`, expected {allowed:?}"));
            }
            Some(_) => {}
        }
    }
    for (stem, id) in &actual {
        if !expected.contains_key(stem) {
            problems.push(format!("{stem}.glb: unexpected file of entry `{id}`"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

// AC2: category, tags, description and licence of every entry.
#[test]
fn metadata() {
    let catalog = bundled();
    let mut problems = Vec::new();
    for e in pack_entries(&catalog) {
        let category = e.id.split('/').next().unwrap_or("");
        if !["food", "kitchenware"].contains(&category) {
            problems.push(format!("{}: category `{category}`", e.id));
        }
        if e.tags.len() < 3 {
            problems.push(format!("{}: {} tags, need at least 3", e.id, e.tags.len()));
        }
        for tag in &e.tags {
            let ok = !tag.is_empty()
                && tag
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
            if !ok {
                problems.push(format!("{}: tag `{tag}` does not match ^[a-z0-9]+$", e.id));
            }
        }
        let distinct: BTreeSet<&str> = e.tags.iter().map(String::as_str).collect();
        if distinct.len() != e.tags.len() {
            problems.push(format!("{}: duplicate tags {:?}", e.id, e.tags));
        }
        let len = e.description.chars().count();
        if !(10..=120).contains(&len) {
            problems.push(format!(
                "{}: description has {len} characters, need 10–120",
                e.id
            ));
        }
        let l = &e.license;
        for (field, actual, expected) in [
            ("spdx", &l.spdx, "CC0-1.0"),
            ("author", &l.author, "Kenney"),
            ("source_name", &l.source_name, SOURCE_NAME),
            ("source_url", &l.source_url, SOURCE_URL),
        ] {
            if actual != expected {
                problems.push(format!(
                    "{}: license.{field} `{actual}`, expected `{expected}`",
                    e.id
                ));
            }
        }
    }
    assert!(
        problems.is_empty(),
        "metadata problems:\n{}",
        problems.join("\n")
    );
}

// AC3: food and drink words, synonyms and food groups.
#[test]
fn search_finds_food() {
    check_search(
        "food",
        &[
            "apple",
            "banana",
            "orange",
            "bread",
            "burger",
            "hamburger",
            "fries",
            "pizza",
            "cake",
            "cheese",
            "egg",
            "fish",
            "meat",
            "sausage",
            "carrot",
            "tomato",
            "sushi",
            "donut",
            "doughnut",
            "icecream",
            "wine",
            "soda",
            "coffee",
            "sandwich",
            "fruit",
            "vegetable",
            "dessert",
            "drink",
        ],
    );
}

// AC3: kitchenware words.
#[test]
fn search_finds_kitchenware() {
    check_search(
        "kitchenware",
        &[
            "plate",
            "bowl",
            "pan",
            "pot",
            "knife",
            "fork",
            "spoon",
            "spatula",
            "whisk",
            "board",
            "chopstick",
            "mortar",
        ],
    );
}

// AC4: real-world dimensions of reference objects (ranges from the issue). The mug is
// empty, so it is `kitchenware/mug` (see `every_model_has_its_id`).
#[test]
fn reference_objects_have_real_world_size() {
    let catalog = bundled_with_food();
    // (id, axis index, axis name, min, max)
    let cases: [(&str, usize, &str, f32, f32); 4] = [
        ("kitchenware/plate", 0, "width (x)", 0.24, 0.34),
        ("food/wine_red", 1, "height", 0.24, 0.36),
        ("food/apple", 1, "height", 0.06, 0.11),
        ("kitchenware/mug", 1, "height", 0.08, 0.13),
    ];
    let mut problems = Vec::new();
    for (id, axis, name, min, max) in cases {
        match catalog.get(id) {
            None => problems.push(format!("{id}: missing")),
            Some(e) => {
                let v = e.dimensions_m[axis];
                if !(min..=max).contains(&v) {
                    problems.push(format!("{id}: {name} {v} m not in [{min}, {max}]"));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

// AC4: one normalize.scale for the whole pack.
#[test]
fn pack_shares_one_scale() {
    let catalog = bundled();
    let entries = pack_entries(&catalog);
    let expected = entries[0].normalize.scale;
    let differing: Vec<String> = entries
        .iter()
        .filter(|e| e.normalize.scale != expected)
        .map(|e| format!("{} ({})", e.id, e.normalize.scale))
        .collect();
    assert!(
        differing.is_empty(),
        "scale differs from {expected} of {}: {differing:?}",
        entries[0].id
    );
}

// AC5: palette colours survive import (some mesh differs from white by more than 0.05).
#[test]
fn colours_survive_import() {
    let catalog = bundled_with_food();
    let white: Vec<&str> = [
        "food/apple",
        "food/banana",
        "food/pizza",
        "food/wine_red",
        "kitchenware/plate",
        "kitchenware/frying_pan",
    ]
    .into_iter()
    .filter(|id| {
        !base_colours(&catalog, id)
            .iter()
            .flatten()
            .any(|&bits| (f32::from_bits(bits) - 1.0).abs() > 0.05)
    })
    .collect();
    assert!(white.is_empty(), "every mesh is white: {white:?}");
}

// AC5: two models take different colours from the shared palette.
#[test]
fn apple_and_banana_have_different_colours() {
    let catalog = bundled_with_food();
    assert_ne!(
        base_colours(&catalog, "food/apple"),
        base_colours(&catalog, "food/banana"),
        "food/apple and food/banana have the same colours"
    );
}

// AC6: all nine Kenney kits are in the catalog.
#[test]
fn all_kenney_kits_are_complete() {
    let catalog = bundled();
    let kenney = catalog
        .entries()
        .iter()
        .filter(|e| e.file.starts_with("core/kenney/"))
        .count();
    assert_eq!(kenney, 1054, "entries with file under core/kenney/");
}

// AC6: the licence file has a row for the kit with its source URL.
#[test]
fn licenses_file_has_a_food_kit_row() {
    let path = workspace_root().join("catalog/LICENSES/kenney.md");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert!(
        text.lines()
            .any(|line| line.starts_with('|') && line.contains(SOURCE_URL)),
        "{} has no table row with {SOURCE_URL}",
        path.display()
    );
}
