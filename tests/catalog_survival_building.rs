//! The survival and building part of the bundled core set (issue #115): every model of
//! the Kenney Survival Kit and Building Kit is in the catalog with IDs, tags,
//! descriptions, licence, real-world scales, the Building Kit turned so that its pieces
//! run along X, and colours that survive import.
//!
//! The helpers follow the pattern of `catalog_core_set.rs`. Every test first checks the
//! exact number of entries, so none passes on an empty or partial set. The size budget
//! and `verify()` (AC7) are covered by `catalog.rs` and `catalog_core_set.rs`.

use std::collections::BTreeSet;

use vektoris_assets::catalog::{Catalog, CatalogEntry};
use vektoris_assets::search::SearchQuery;
use vektoris_testkit::paths::workspace_root;

/// What a staged Kenney kit must look like once ingested.
struct PackSpec {
    /// Staging folder name = `pack` in the manifest.
    folder: &'static str,
    /// Number of `.glb` files in the kit's GLB folder.
    models: usize,
    /// ID categories allowed for this pack.
    categories: &'static [&'static str],
    /// `license.source_name`.
    source_name: &'static str,
    /// `license.source_url`.
    source_url: &'static str,
}

const SURVIVAL_KIT: PackSpec = PackSpec {
    folder: "kenney_survival_kit",
    models: 80,
    categories: &["structure", "nature", "terrain", "prop"],
    source_name: "Survival Kit",
    source_url: "https://kenney.nl/assets/survival-kit",
};

const BUILDING_KIT: PackSpec = PackSpec {
    folder: "kenney_building_kit",
    models: 79,
    categories: &["structure"],
    source_name: "Building Kit",
    source_url: "https://kenney.nl/assets/building-kit",
};

fn bundled() -> Catalog {
    match Catalog::bundled() {
        Ok(c) => c,
        Err(e) => panic!("bundled catalog: {e}"),
    }
}

/// Entries whose `file` lies in the given folder under `core/kenney/`.
fn folder_entries<'a>(catalog: &'a Catalog, folder: &str) -> Vec<&'a CatalogEntry> {
    let prefix = format!("core/kenney/{folder}/");
    catalog
        .entries()
        .iter()
        .filter(|e| e.file.starts_with(&prefix))
        .collect()
}

/// Entries of a pack; fails unless there are exactly `pack.models`, so that no check
/// looping over them passes on an empty or partial pack.
fn complete_pack_entries<'a>(catalog: &'a Catalog, pack: &PackSpec) -> Vec<&'a CatalogEntry> {
    let entries = folder_entries(catalog, pack.folder);
    assert_eq!(
        entries.len(),
        pack.models,
        "number of entries with file under core/kenney/{}/",
        pack.folder
    );
    entries
}

/// The bundled catalog; fails unless both packs are complete.
fn bundled_with_both_packs() -> Catalog {
    let catalog = bundled();
    for pack in [&SURVIVAL_KIT, &BUILDING_KIT] {
        complete_pack_entries(&catalog, pack);
    }
    catalog
}

/// AC1 helper: exactly `pack.models` entries, pairwise distinct `file` values.
fn check_pack_complete(pack: &PackSpec) {
    let catalog = bundled();
    let entries = complete_pack_entries(&catalog, pack);
    let files: BTreeSet<&str> = entries.iter().map(|e| e.file.as_str()).collect();
    assert_eq!(
        files.len(),
        entries.len(),
        "{}: entry `file` values are not pairwise distinct",
        pack.folder
    );
}

/// AC2 helper: categories, tags, description and licence of every entry of a pack.
fn check_pack_metadata(pack: &PackSpec) {
    let catalog = bundled();
    let mut problems = Vec::new();
    for e in complete_pack_entries(&catalog, pack) {
        let category = e.id.split('/').next().unwrap_or("");
        if !pack.categories.contains(&category) {
            problems.push(format!(
                "{}: category `{category}` not in {:?}",
                e.id, pack.categories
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
            ("source_name", &l.source_name, pack.source_name),
            ("source_url", &l.source_url, pack.source_url),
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
        "{}: metadata problems:\n{}",
        pack.folder,
        problems.join("\n")
    );
}

/// AC3 helper: each word finds a hit in the category whose top hit scores >= 2.
fn check_search(category: &str, words: &[&str]) {
    let catalog = bundled_with_both_packs();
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

/// AC4 helper: all entries of the pack share one `normalize.scale`.
fn check_pack_shares_one_scale(pack: &PackSpec) {
    let catalog = bundled();
    let entries = complete_pack_entries(&catalog, pack);
    let expected = entries[0].normalize.scale;
    let differing: Vec<String> = entries
        .iter()
        .filter(|e| e.normalize.scale != expected)
        .map(|e| format!("{} ({})", e.id, e.normalize.scale))
        .collect();
    assert!(
        differing.is_empty(),
        "{}: scale differs from {expected} of {}: {differing:?}",
        pack.folder,
        entries[0].id
    );
}

/// AC4/AC5 helper: `(id, axis index, axis name, min, max)` against `dimensions_m`.
fn check_dimensions(cases: &[(&str, usize, &str, f32, f32)]) {
    let catalog = bundled_with_both_packs();
    let mut problems = Vec::new();
    for &(id, axis, name, min, max) in cases {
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

// AC1: every model of the Survival Kit, once.
#[test]
fn survival_kit_is_complete() {
    check_pack_complete(&SURVIVAL_KIT);
}

// AC1: every model of the Building Kit, once.
#[test]
fn building_kit_is_complete() {
    check_pack_complete(&BUILDING_KIT);
}

// AC1: the named IDs (renames and category rules from the issue) exist and belong to
// the right pack.
#[test]
fn named_ids_exist() {
    let catalog = bundled_with_both_packs();
    let mut problems = Vec::new();
    for (pack, ids) in [
        (
            &SURVIVAL_KIT,
            &[
                "structure/camp_fence",
                "structure/camp_shelter",
                "structure/camp_shelter_metal_wall",
                "nature/grass_clump",
                "nature/tree_pine",
                "nature/tree_pine_tall",
                "terrain/patch_grass",
                "prop/box",
                "prop/barrel",
                "prop/tent",
                "prop/tool_axe",
                "prop/campfire_pit",
                "prop/chest",
            ][..],
        ),
        (
            &BUILDING_KIT,
            &[
                "structure/wall",
                "structure/wall_window_square",
                "structure/door_rotate_square_a",
                "structure/stairs_open",
                "structure/floor",
                "structure/roof_flat_center",
            ][..],
        ),
    ] {
        let prefix = format!("core/kenney/{}/", pack.folder);
        for id in ids {
            match catalog.get(id) {
                None => problems.push(format!("{id}: missing")),
                Some(e) if !e.file.starts_with(&prefix) => {
                    problems.push(format!("{id}: file {} not under {prefix}", e.file));
                }
                Some(_) => {}
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

// AC2: Survival Kit metadata (categories, tags, description, licence).
#[test]
fn survival_kit_metadata() {
    check_pack_metadata(&SURVIVAL_KIT);
}

// AC2: Building Kit metadata (category, tags, description, licence).
#[test]
fn building_kit_metadata() {
    check_pack_metadata(&BUILDING_KIT);
}

// AC3: prop words.
#[test]
fn search_finds_prop() {
    check_search(
        "prop",
        &[
            "barrel",
            "box",
            "crate",
            "tent",
            "campfire",
            "chest",
            "axe",
            "hammer",
            "shovel",
            "pickaxe",
            "bucket",
            "bottle",
            "workbench",
            "signpost",
            "bedroll",
        ],
    );
}

// AC3: structure words.
#[test]
fn search_finds_structure() {
    check_search(
        "structure",
        &[
            "wall", "door", "window", "floor", "stairs", "roof", "column", "gutter", "shelter",
        ],
    );
}

// AC3: nature words.
#[test]
fn search_finds_nature() {
    check_search("nature", &["tree", "pine", "rock", "grass"]);
}

// AC4: one scale for the whole Survival Kit.
#[test]
fn survival_kit_shares_one_scale() {
    check_pack_shares_one_scale(&SURVIVAL_KIT);
}

// AC4: one scale for the whole Building Kit.
#[test]
fn building_kit_shares_one_scale() {
    check_pack_shares_one_scale(&BUILDING_KIT);
}

// AC4: real-world heights of reference objects (ranges from the issue).
#[test]
fn reference_objects_have_real_world_height() {
    check_dimensions(&[
        ("structure/camp_fence", 1, "height", 1.0, 1.8),
        ("prop/tent", 1, "height", 1.2, 2.2),
        ("prop/barrel", 1, "height", 0.7, 1.0),
        ("prop/tool_axe", 1, "height", 0.5, 0.9),
        ("structure/wall", 1, "height", 2.3, 3.2),
        ("structure/door_rotate_square_a", 1, "height", 1.9, 2.3),
    ]);
}

// AC5: the Building Kit is turned: walls and doors run along X and are thin along Z
// (in the source files they run along Z).
#[test]
fn building_kit_runs_along_x() {
    check_dimensions(&[
        ("structure/wall", 0, "width (x)", 1.5, f32::INFINITY),
        ("structure/wall", 2, "depth (z)", 0.0, 0.3),
        (
            "structure/door_rotate_square_a",
            0,
            "width (x)",
            0.7,
            f32::INFINITY,
        ),
        ("structure/door_rotate_square_a", 2, "depth (z)", 0.0, 0.4),
    ]);
}

// AC6: palette colours survive import (not all white).
#[test]
fn colours_survive_import() {
    let catalog = bundled_with_both_packs();
    let mut problems = Vec::new();
    for id in [
        "prop/barrel",
        "prop/tent",
        "nature/tree_pine",
        "structure/camp_fence",
        "structure/wall",
        "structure/door_rotate_square_a",
    ] {
        match catalog.load_model(id) {
            Err(e) => problems.push(format!("{id}: load failed: {e}")),
            Ok(model) => {
                let coloured = model.meshes.iter().any(|m| {
                    let c = m.base_color();
                    [c.r, c.g, c.b].iter().any(|&v| (v - 1.0).abs() > 0.05)
                });
                if !coloured {
                    problems.push(format!("{id}: every mesh is white"));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

// AC7: catalog/LICENSES/kenney.md lists the source URLs of the two kits.
#[test]
fn kenney_licenses_file_lists_both_kits() {
    bundled_with_both_packs();
    let path = workspace_root().join("catalog/LICENSES/kenney.md");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let missing: Vec<&str> = [&SURVIVAL_KIT, &BUILDING_KIT]
        .into_iter()
        .map(|pack| pack.source_url)
        .filter(|url| !text.contains(url))
        .collect();
    assert!(
        missing.is_empty(),
        "{} lacks source URLs: {missing:?}",
        path.display()
    );
}
