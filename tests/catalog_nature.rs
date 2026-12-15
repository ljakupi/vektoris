//! The vegetation and prop part of the Kenney Nature Kit in the bundled core set (issue
//! #116): 184 of the kit's 329 models are in the catalog with IDs, tags, descriptions,
//! licence, one real-world scale, and colours that survive import.
//!
//! The helpers follow the pattern of `catalog_survival_building.rs`. Every test first
//! checks the exact number of this issue's entries, so none passes on an empty or partial
//! set. The count looks only at the file stems of this issue: the terrain models
//! (`cliff_*`, `ground_*`, `rock_*`, `stone_*`) join the same pack in issue #117. The size
//! budget and `verify()` (AC6) are covered by `catalog.rs` and `catalog_core_set.rs`.

use std::collections::BTreeSet;

use vektoris_assets::catalog::{Catalog, CatalogEntry};
use vektoris_assets::search::SearchQuery;
use vektoris_testkit::paths::workspace_root;

/// Folder of the pack's files in the catalog.
const PACK_PREFIX: &str = "core/kenney/kenney_nature_kit/";

const SOURCE_NAME: &str = "Nature Kit";
const SOURCE_URL: &str = "https://kenney.nl/assets/nature-kit";

/// The file stems of this issue: category, first `_`-separated words of the stem, and the
/// number of models (Scope; 184 in total).
const STEM_GROUPS: &[(&str, &[&str], usize)] = &[
    (
        "nature",
        &[
            "tree", "crop", "crops", "flower", "plant", "stump", "mushroom", "log", "grass",
            "lily", "cactus", "hanging",
        ],
        125,
    ),
    ("structure", &["fence", "bridge"], 28),
    ("terrain", &["path", "platform"], 10),
    (
        "prop",
        &["statue", "tent", "campfire", "pot", "canoe", "bed", "sign"],
        21,
    ),
];

/// The only file whose name is not its stem in `snake_case` (a typo in the kit).
const RENAMED: (&str, &str) = ("tree_fat_darkh", "tree_fat_dark");

fn bundled() -> Catalog {
    match Catalog::bundled() {
        Ok(c) => c,
        Err(e) => panic!("bundled catalog: {e}"),
    }
}

/// File name without folder and extension.
fn file_stem(entry: &CatalogEntry) -> &str {
    let name = entry.file.rsplit('/').next().unwrap_or(&entry.file);
    name.strip_suffix(".glb").unwrap_or(name)
}

/// The category the Scope gives to a file stem, `None` for stems of another issue.
fn expected_category(stem: &str) -> Option<&'static str> {
    let first_word = stem.split('_').next().unwrap_or(stem);
    STEM_GROUPS
        .iter()
        .find(|(_, words, _)| words.contains(&first_word))
        .map(|(category, _, _)| *category)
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

/// This issue's entries of the pack; fails unless there are exactly 184, so that no check
/// looping over them passes on an empty or partial set.
fn nature_entries(catalog: &Catalog) -> Vec<&CatalogEntry> {
    let entries: Vec<&CatalogEntry> = catalog
        .entries()
        .iter()
        .filter(|e| e.file.starts_with(PACK_PREFIX) && expected_category(file_stem(e)).is_some())
        .collect();
    assert_eq!(
        entries.len(),
        184,
        "number of vegetation and prop entries with file under {PACK_PREFIX}"
    );
    entries
}

/// The bundled catalog; fails unless this issue's entries are complete.
fn bundled_with_nature() -> Catalog {
    let catalog = bundled();
    nature_entries(&catalog);
    catalog
}

/// AC3 helper: each word finds a hit in the category whose top hit scores >= 2.
fn check_search(category: &str, words: &[&str]) {
    let catalog = bundled_with_nature();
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
fn base_colours(catalog: &Catalog, id: &str) -> Result<BTreeSet<[u32; 3]>, String> {
    let model = catalog
        .load_model(id)
        .map_err(|e| format!("{id}: load failed: {e}"))?;
    Ok(model
        .meshes
        .iter()
        .map(|m| {
            let c = m.base_color();
            [c.r.to_bits(), c.g.to_bits(), c.b.to_bits()]
        })
        .collect())
}

// AC1: every vegetation and prop model of the kit, once.
#[test]
fn vegetation_and_props_are_complete() {
    let catalog = bundled();
    let entries = nature_entries(&catalog);
    let files: BTreeSet<&str> = entries.iter().map(|e| e.file.as_str()).collect();
    assert_eq!(
        files.len(),
        entries.len(),
        "entry `file` values are not pairwise distinct"
    );
    for &(category, words, models) in STEM_GROUPS {
        let count = entries
            .iter()
            .filter(|e| expected_category(file_stem(e)) == Some(category))
            .count();
        assert_eq!(count, models, "models with a stem in {words:?}");
    }
}

// AC1: the IDs named in the issue exist and belong to this pack.
#[test]
fn named_ids_exist() {
    let catalog = bundled_with_nature();
    let mut problems = Vec::new();
    for id in [
        "nature/tree_default",
        "nature/tree_oak_fall",
        "nature/tree_fat_dark",
        "nature/tree_pine_tall_a_detailed",
        "nature/tree_palm",
        "nature/flower_red_a",
        "nature/plant_bush",
        "nature/mushroom_red",
        "nature/crops_corn_stage_d",
        "nature/cactus_tall",
        "nature/stump_old",
        "structure/fence_simple",
        "structure/fence_gate",
        "structure/bridge_wood",
        "terrain/path_stone",
        "prop/canoe",
        "prop/tent_detailed_closed",
        "prop/statue_obelisk",
        "prop/campfire_logs",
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

// AC1, AC2: every ID is the category of the Scope plus the file stem in snake_case, with
// the single rename `tree_fat_darkh` -> `tree_fat_dark`.
#[test]
fn ids_follow_the_naming_rule() {
    let catalog = bundled();
    let mut problems = Vec::new();
    for e in nature_entries(&catalog) {
        let stem = file_stem(e);
        let category = expected_category(stem).unwrap_or("");
        let name = if stem == RENAMED.0 {
            RENAMED.1.to_string()
        } else {
            snake_case(stem)
        };
        let expected = format!("{category}/{name}");
        if e.id != expected {
            problems.push(format!("{}: ID `{}`, expected `{expected}`", e.file, e.id));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

// AC2: categories, tags, description and licence of every entry.
#[test]
fn metadata() {
    const CATEGORIES: [&str; 4] = ["nature", "structure", "terrain", "prop"];
    let catalog = bundled();
    let mut problems = Vec::new();
    for e in nature_entries(&catalog) {
        let category = e.id.split('/').next().unwrap_or("");
        if !CATEGORIES.contains(&category) {
            problems.push(format!(
                "{}: category `{category}` not in {CATEGORIES:?}",
                e.id
            ));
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

// AC3: nature words.
#[test]
fn search_finds_nature() {
    check_search(
        "nature",
        &[
            "tree", "oak", "pine", "palm", "autumn", "bush", "flower", "plant", "grass",
            "mushroom", "cactus", "stump", "log", "crop", "corn", "wheat", "pumpkin", "lily",
        ],
    );
}

// AC3: structure words.
#[test]
fn search_finds_structure() {
    check_search("structure", &["fence", "gate", "bridge"]);
}

// AC3: terrain words.
#[test]
fn search_finds_terrain() {
    check_search("terrain", &["path"]);
}

// AC3: prop words.
#[test]
fn search_finds_prop() {
    check_search("prop", &["tent", "campfire", "canoe", "statue", "sign"]);
}

// AC4: one scale for the whole pack (including the terrain models once they are there).
#[test]
fn pack_shares_one_scale() {
    let catalog = bundled();
    let first = nature_entries(&catalog)[0];
    let expected = first.normalize.scale;
    let differing: Vec<String> = catalog
        .entries()
        .iter()
        .filter(|e| e.file.starts_with(PACK_PREFIX) && e.normalize.scale != expected)
        .map(|e| format!("{} ({})", e.id, e.normalize.scale))
        .collect();
    assert!(
        differing.is_empty(),
        "scale differs from {expected} of {}: {differing:?}",
        first.id
    );
}

// AC4: real-world sizes of reference objects (ranges from the issue).
#[test]
fn reference_objects_have_real_world_size() {
    let catalog = bundled_with_nature();
    let mut problems = Vec::new();
    for (id, axis, name, min, max) in [
        ("structure/fence_simple", 1, "height", 0.9_f32, 1.3_f32),
        ("prop/canoe", 2, "length (z)", 3.0, 5.0),
        ("prop/tent_detailed_closed", 1, "height", 1.2, 2.2),
        ("nature/tree_default", 1, "height", 4.0, 10.0),
    ] {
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

// AC5: material colours survive import (not all white).
#[test]
fn colours_survive_import() {
    let catalog = bundled_with_nature();
    let mut problems = Vec::new();
    for id in [
        "nature/tree_default",
        "nature/tree_oak_fall",
        "nature/flower_red_a",
        "structure/fence_simple",
        "prop/canoe",
        "prop/tent_detailed_closed",
    ] {
        match base_colours(&catalog, id) {
            Err(problem) => problems.push(problem),
            Ok(colours) => {
                let coloured = colours
                    .iter()
                    .flatten()
                    .any(|&bits| (f32::from_bits(bits) - 1.0).abs() > 0.05);
                if !coloured {
                    problems.push(format!("{id}: every mesh is white"));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

// AC5: the green and the autumn oak stay distinguishable.
#[test]
fn colour_variants_differ() {
    let catalog = bundled_with_nature();
    let green = base_colours(&catalog, "nature/tree_oak");
    let autumn = base_colours(&catalog, "nature/tree_oak_fall");
    assert!(green.is_ok(), "{green:?}");
    assert!(autumn.is_ok(), "{autumn:?}");
    assert_ne!(
        green, autumn,
        "tree_oak and tree_oak_fall share all colours"
    );
}

// AC6: catalog/LICENSES/kenney.md lists the source URL of the kit.
#[test]
fn kenney_licenses_file_lists_the_kit() {
    bundled_with_nature();
    let path = workspace_root().join("catalog/LICENSES/kenney.md");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert!(
        text.contains(SOURCE_URL),
        "{} lacks {SOURCE_URL}",
        path.display()
    );
}
