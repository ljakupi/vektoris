//! The city part of the bundled core set (issue #114): every model of the Kenney City
//! Kit Commercial, City Kit Roads and Car Kit is in the catalog with IDs, tags,
//! descriptions, licence, scales that fit the City Kit Suburban (#18), and colours that
//! survive import.
//!
//! The helpers follow the pattern of `catalog_core_set.rs`. The size budget and
//! `verify()` (AC7) are covered by `catalog.rs` and `catalog_core_set.rs`.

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

const COMMERCIAL_KIT: PackSpec = PackSpec {
    folder: "kenney_city_kit_commercial",
    models: 41,
    categories: &["building", "street", "structure"],
    source_name: "City Kit Commercial",
    source_url: "https://kenney.nl/assets/city-kit-commercial",
};

const ROADS_KIT: PackSpec = PackSpec {
    folder: "kenney_city_kit_roads",
    models: 95,
    categories: &["road", "street"],
    source_name: "City Kit Roads",
    source_url: "https://kenney.nl/assets/city-kit-roads",
};

const CAR_KIT: PackSpec = PackSpec {
    folder: "kenney_car_kit",
    models: 50,
    categories: &["vehicle", "street", "prop"],
    source_name: "Car Kit",
    source_url: "https://kenney.nl/assets/car-kit",
};

/// Folder of the #18 pack whose scale the commercial and roads kits share.
const SUBURBAN_FOLDER: &str = "kenney_city_kit_suburban";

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
    let catalog = bundled();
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

/// AC4 helper: every entry of the pack has the `normalize.scale` of the suburban kit.
fn check_pack_has_suburban_scale(pack: &PackSpec) {
    let catalog = bundled();
    let suburban = folder_entries(&catalog, SUBURBAN_FOLDER);
    assert!(!suburban.is_empty(), "no {SUBURBAN_FOLDER} entries (#18)");
    let expected = suburban[0].normalize.scale;
    let differing: Vec<String> = suburban
        .into_iter()
        .chain(complete_pack_entries(&catalog, pack))
        .filter(|e| e.normalize.scale != expected)
        .map(|e| format!("{} ({})", e.id, e.normalize.scale))
        .collect();
    assert!(
        differing.is_empty(),
        "{}: scale differs from the suburban scale {expected}: {differing:?}",
        pack.folder
    );
}

// AC1: every model of the City Kit Commercial, once.
#[test]
fn commercial_kit_is_complete() {
    check_pack_complete(&COMMERCIAL_KIT);
}

// AC1: every model of the City Kit Roads, once.
#[test]
fn roads_kit_is_complete() {
    check_pack_complete(&ROADS_KIT);
}

// AC1: every model of the Car Kit, once.
#[test]
fn car_kit_is_complete() {
    check_pack_complete(&CAR_KIT);
}

// AC1: the named IDs (renames and category rules from the issue) exist.
#[test]
fn named_ids_exist() {
    let catalog = bundled();
    let missing: Vec<&str> = [
        "building/commercial_a",
        "building/skyscraper_a",
        "building/low_detail_a",
        "road/road_straight",
        "road/road_crossroad",
        "street/light_square",
        "street/traffic_light",
        "street/construction_cone",
        "street/road_sign_stop",
        "vehicle/sedan",
        "vehicle/police",
        "vehicle/wheel_default",
        "street/traffic_cone",
        "prop/cardboard_box",
    ]
    .into_iter()
    .filter(|id| catalog.get(id).is_none())
    .collect();
    assert!(missing.is_empty(), "missing IDs: {missing:?}");
}

// AC2: City Kit Commercial metadata (categories, tags, description, licence).
#[test]
fn commercial_kit_metadata() {
    check_pack_metadata(&COMMERCIAL_KIT);
}

// AC2: City Kit Roads metadata (categories, tags, description, licence).
#[test]
fn roads_kit_metadata() {
    check_pack_metadata(&ROADS_KIT);
}

// AC2: Car Kit metadata (categories, tags, description, licence).
#[test]
fn car_kit_metadata() {
    check_pack_metadata(&CAR_KIT);
}

// AC3: building words.
#[test]
fn search_finds_building() {
    check_search("building", &["building", "skyscraper", "shop", "office"]);
}

// AC3: road words.
#[test]
fn search_finds_road() {
    check_search(
        "road",
        &[
            "road",
            "intersection",
            "crossing",
            "roundabout",
            "bridge",
            "curve",
        ],
    );
}

// AC3: street words.
#[test]
fn search_finds_street() {
    check_search(
        "street",
        &[
            "streetlight",
            "lamp",
            "sign",
            "stop",
            "traffic",
            "cone",
            "barrier",
            "dumpster",
            "pole",
            "parasol",
        ],
    );
}

// AC3: structure words.
#[test]
fn search_finds_structure() {
    check_search("structure", &["awning"]);
}

// AC3: vehicle words.
#[test]
fn search_finds_vehicle() {
    check_search(
        "vehicle",
        &[
            "car",
            "truck",
            "police",
            "ambulance",
            "taxi",
            "firetruck",
            "van",
            "tractor",
            "kart",
            "wheel",
        ],
    );
}

// AC4: the City Kit Commercial shares the suburban scale.
#[test]
fn commercial_kit_has_suburban_scale() {
    check_pack_has_suburban_scale(&COMMERCIAL_KIT);
}

// AC4: the City Kit Roads shares the suburban scale.
#[test]
fn roads_kit_has_suburban_scale() {
    check_pack_has_suburban_scale(&ROADS_KIT);
}

// AC5: real-world dimensions of reference objects (ranges from the issue).
#[test]
fn reference_objects_have_real_world_size() {
    let catalog = bundled();
    // (id, axis index, axis name, min, max)
    let cases: [(&str, usize, &str, f32, f32); 9] = [
        ("road/road_straight", 0, "width (x)", 5.0, 9.0),
        ("street/light_square", 1, "height", 3.0, 8.0),
        ("street/traffic_light", 1, "height", 2.5, 6.0),
        ("street/construction_cone", 1, "height", 0.3, 0.9),
        ("street/dumpster", 1, "height", 1.0, 1.6),
        ("building/commercial_a", 1, "height", 6.0, 12.0),
        ("vehicle/sedan", 0, "width (x)", 1.6, 2.0),
        ("vehicle/sedan", 2, "length (z)", 3.0, f32::INFINITY),
        ("vehicle/wheel_default", 1, "height", 0.55, 0.8),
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

// AC5: the sedan is aligned with Z; its front is at +Z (issue Context: front wheel
// nodes at z = +0.66, back wheels at −0.66; `docs/conventions.md`: assets face +Z).
#[test]
fn sedan_faces_plus_z() {
    let catalog = bundled();
    let model = match catalog.load_model("vehicle/sedan") {
        Ok(m) => m,
        Err(e) => panic!("load vehicle/sedan: {e}"),
    };
    // World-space origins of the wheel nodes, composing transforms from the roots.
    let (mut front, mut back) = (Vec::new(), Vec::new());
    let mut stack: Vec<_> = model
        .roots
        .iter()
        .map(|&r| (r, model.nodes[r].local.to_mat4()))
        .collect();
    while let Some((index, world)) = stack.pop() {
        let node = &model.nodes[index];
        let name = node.name.as_deref().unwrap_or("");
        if name.starts_with("wheel-front") {
            front.push(world.w_axis.z);
        } else if name.starts_with("wheel-back") {
            back.push(world.w_axis.z);
        }
        for &child in &node.children {
            stack.push((child, world * model.nodes[child].local.to_mat4()));
        }
    }
    assert_eq!((front.len(), back.len()), (2, 2), "front and back wheels");
    assert!(
        front.iter().all(|&z| z > 0.5) && back.iter().all(|&z| z < -0.5),
        "front wheels at z = {front:?} (expected > 0.5 m), back wheels at {back:?} (< -0.5 m)"
    );
}

// AC6: palette colours survive import (not all white).
#[test]
fn colours_survive_import() {
    let catalog = bundled();
    let mut problems = Vec::new();
    for id in [
        "building/commercial_a",
        "road/road_straight",
        "street/light_square",
        "vehicle/sedan",
        "vehicle/taxi",
        "street/traffic_cone",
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

// AC7: catalog/LICENSES/kenney.md lists the source URLs of the three kits.
#[test]
fn kenney_licenses_file_lists_the_city_kits() {
    let path = workspace_root().join("catalog/LICENSES/kenney.md");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let missing: Vec<&str> = [&COMMERCIAL_KIT, &ROADS_KIT, &CAR_KIT]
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
