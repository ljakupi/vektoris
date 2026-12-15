//! The bundled core set (issue #18): every model of the Kenney Furniture Kit and the
//! City Kit Suburban is in the catalog with IDs, tags, descriptions, licence,
//! real-world scale, +Z facing and colours that survive import.
//!
//! The per-pack checks are small helpers taking a [`PackSpec`], so the later catalog
//! issues (#114–#118) can copy the pattern into their own test files.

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

const FURNITURE_KIT: PackSpec = PackSpec {
    folder: "kenney_furniture_kit",
    models: 140,
    categories: &["furniture", "structure"],
    source_name: "Furniture Kit",
    source_url: "https://kenney.nl/assets/furniture-kit",
};

const SUBURBAN_KIT: PackSpec = PackSpec {
    folder: "kenney_city_kit_suburban",
    models: 40,
    categories: &["building", "structure", "street", "nature"],
    source_name: "City Kit Suburban",
    source_url: "https://kenney.nl/assets/city-kit-suburban",
};

fn bundled() -> Catalog {
    match Catalog::bundled() {
        Ok(c) => c,
        Err(e) => panic!("bundled catalog: {e}"),
    }
}

/// Entries whose `file` lies in the pack's folder under `core/kenney/`.
fn pack_entries<'a>(catalog: &'a Catalog, pack: &PackSpec) -> Vec<&'a CatalogEntry> {
    let prefix = format!("core/kenney/{}/", pack.folder);
    catalog
        .entries()
        .iter()
        .filter(|e| e.file.starts_with(&prefix))
        .collect()
}

/// AC2 helper: exactly `pack.models` entries, pairwise distinct `file` values.
fn check_pack_complete(catalog: &Catalog, pack: &PackSpec) {
    let entries = pack_entries(catalog, pack);
    assert_eq!(
        entries.len(),
        pack.models,
        "{}: number of entries with file under core/kenney/{}/",
        pack.folder,
        pack.folder
    );
    let files: BTreeSet<&str> = entries.iter().map(|e| e.file.as_str()).collect();
    assert_eq!(
        files.len(),
        entries.len(),
        "{}: entry `file` values are not pairwise distinct",
        pack.folder
    );
}

/// AC3 helper: categories, tags, description and licence of every entry of a pack.
fn check_pack_metadata(catalog: &Catalog, pack: &PackSpec) {
    let entries = pack_entries(catalog, pack);
    // Guard against a vacuous pass on an empty pack.
    assert_eq!(entries.len(), pack.models, "{}: entry count", pack.folder);
    let mut problems = Vec::new();
    for e in entries {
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
        if l.spdx != "CC0-1.0" {
            problems.push(format!("{}: license.spdx `{}`", e.id, l.spdx));
        }
        if l.author != "Kenney" {
            problems.push(format!("{}: license.author `{}`", e.id, l.author));
        }
        if l.source_name != pack.source_name {
            problems.push(format!("{}: license.source_name `{}`", e.id, l.source_name));
        }
        if l.source_url != pack.source_url {
            problems.push(format!("{}: license.source_url `{}`", e.id, l.source_url));
        }
    }
    assert!(
        problems.is_empty(),
        "{}: metadata problems:\n{}",
        pack.folder,
        problems.join("\n")
    );
}

/// AC5 helper: every entry of a pack has the same `normalize.scale`.
fn check_pack_single_scale(catalog: &Catalog, pack: &PackSpec) {
    let entries = pack_entries(catalog, pack);
    assert_eq!(entries.len(), pack.models, "{}: entry count", pack.folder);
    let first = entries[0].normalize.scale;
    let differing: Vec<String> = entries
        .iter()
        .filter(|e| e.normalize.scale != first)
        .map(|e| format!("{} ({})", e.id, e.normalize.scale))
        .collect();
    assert!(
        differing.is_empty(),
        "{}: scale differs from {first} ({}): {differing:?}",
        pack.folder,
        entries[0].id
    );
}

// AC1: the bundled catalog contains both packs and verifies clean (the 40 MiB budget
// itself is checked by `tests/catalog.rs`).
#[test]
fn bundled_core_set_verifies_clean() {
    let catalog = bundled();
    let kenney =
        pack_entries(&catalog, &FURNITURE_KIT).len() + pack_entries(&catalog, &SUBURBAN_KIT).len();
    assert_eq!(kenney, 140 + 40, "entries of the two #18 packs");
    let issues = catalog.verify();
    assert!(issues.is_empty(), "catalog integrity issues: {issues:#?}");
}

// AC2: every model of the Furniture Kit, once.
#[test]
fn furniture_kit_is_complete() {
    check_pack_complete(&bundled(), &FURNITURE_KIT);
}

// AC2: every model of the City Kit Suburban, once.
#[test]
fn suburban_kit_is_complete() {
    check_pack_complete(&bundled(), &SUBURBAN_KIT);
}

// AC2: the named IDs (renames and category rules from the issue) exist.
#[test]
fn named_ids_exist() {
    let catalog = bundled();
    let missing: Vec<&str> = [
        "furniture/chair",
        "furniture/table",
        "furniture/lounge_sofa",
        "furniture/bed_double",
        "furniture/bookcase_open",
        "furniture/lamp_round_floor",
        "furniture/bench",
        "furniture/teddy_bear",
        "structure/interior_doorway",
        "structure/interior_wall",
        "structure/interior_wall_corner_round",
        "building/house_a",
        "building/house_u",
        "structure/fence",
        "structure/fence_1x2",
        "street/path_long",
        "street/driveway_long",
        "street/planter",
        "nature/tree_poplar_large",
        "nature/tree_poplar_small",
    ]
    .into_iter()
    .filter(|id| catalog.get(id).is_none())
    .collect();
    assert!(missing.is_empty(), "missing IDs: {missing:?}");
}

// AC3: Furniture Kit metadata (categories, tags, description, licence).
#[test]
fn furniture_kit_metadata() {
    check_pack_metadata(&bundled(), &FURNITURE_KIT);
}

// AC3: City Kit Suburban metadata (categories, tags, description, licence).
#[test]
fn suburban_kit_metadata() {
    check_pack_metadata(&bundled(), &SUBURBAN_KIT);
}

/// AC4 helper: each word finds a hit in the category whose top hit scores >= 2.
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

// AC4: furniture words agents type.
#[test]
fn search_finds_furniture() {
    check_search(
        "furniture",
        &[
            "chair",
            "table",
            "sofa",
            "couch",
            "armchair",
            "bed",
            "shelf",
            "bookcase",
            "bookshelf",
            "cabinet",
            "lamp",
            "bench",
            "desk",
            "stool",
            "fridge",
            "refrigerator",
            "stove",
            "sink",
            "toilet",
            "bathtub",
            "shower",
            "rug",
            "carpet",
            "television",
            "tv",
            "computer",
            "laptop",
            "plant",
            "pillow",
            "washer",
            "mirror",
            "trash",
            "kitchen",
            "bathroom",
            "bedroom",
        ],
    );
}

// AC4: structure words.
#[test]
fn search_finds_structure() {
    check_search(
        "structure",
        &["door", "wall", "window", "floor", "stairs", "fence"],
    );
}

// AC4: building words.
#[test]
fn search_finds_building() {
    check_search("building", &["house", "home"]);
}

// AC4: street words.
#[test]
fn search_finds_street() {
    check_search("street", &["path", "driveway", "planter"]);
}

// AC4: nature words.
#[test]
fn search_finds_nature() {
    check_search("nature", &["tree"]);
}

// AC5: real-world dimensions of reference objects (ranges from the issue).
#[test]
fn reference_objects_have_real_world_size() {
    let catalog = bundled();
    // (id, axis index, axis name, min, max)
    let cases: [(&str, usize, &str, f32, f32); 6] = [
        ("furniture/chair", 1, "height", 0.7, 1.1),
        ("furniture/table", 1, "height", 0.65, 0.85),
        ("structure/interior_doorway", 1, "height", 1.9, 2.3),
        ("structure/fence", 1, "height", 1.0, 1.8),
        ("nature/tree_poplar_large", 1, "height", 4.0, 8.0),
        ("street/path_long", 0, "width (x)", 1.0, 1.5),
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

// AC5: one normalize.scale per pack (Furniture Kit).
#[test]
fn furniture_kit_uses_one_scale() {
    check_pack_single_scale(&bundled(), &FURNITURE_KIT);
}

// AC5: one normalize.scale per pack (City Kit Suburban).
#[test]
fn suburban_kit_uses_one_scale() {
    check_pack_single_scale(&bundled(), &SUBURBAN_KIT);
}

// AC6: the chair faces +Z — its backrest (vertices above 75 % of the height) lies
// behind the seat, at mean z < -0.05 m, in the normalised model.
#[test]
fn chair_faces_plus_z() {
    let catalog = bundled();
    let model = match catalog.load_model("furniture/chair") {
        Ok(m) => m,
        Err(e) => panic!("load furniture/chair: {e}"),
    };
    // World-space vertices: walk the node tree from the roots, composing transforms.
    let mut points = Vec::new();
    let mut stack: Vec<_> = model
        .roots
        .iter()
        .map(|&r| (r, model.nodes[r].local.to_mat4()))
        .collect();
    while let Some((index, world)) = stack.pop() {
        let node = &model.nodes[index];
        for &mesh in &node.meshes {
            for &p in model.meshes[mesh].positions() {
                points.push(world.transform_point3(p));
            }
        }
        for &child in &node.children {
            stack.push((child, world * model.nodes[child].local.to_mat4()));
        }
    }
    assert!(!points.is_empty(), "chair has no vertices");
    let min_y = points.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
    let max_y = points.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
    let threshold = min_y + 0.75 * (max_y - min_y);
    let top: Vec<f32> = points
        .iter()
        .filter(|p| p.y > threshold)
        .map(|p| p.z)
        .collect();
    assert!(!top.is_empty(), "no vertices above 75 % of the height");
    let mean_z = top.iter().sum::<f32>() / top.len() as f32;
    assert!(
        mean_z < -0.05,
        "mean z of the top quarter is {mean_z} m (expected < -0.05: backrest behind the seat)"
    );
}

// AC7: material / palette colours survive import (not all white).
#[test]
fn colours_survive_import() {
    let catalog = bundled();
    let mut problems = Vec::new();
    for id in [
        "furniture/chair",
        "furniture/table",
        "furniture/lounge_sofa",
        "furniture/bench",
        "nature/tree_poplar_large",
        "structure/fence",
        "building/house_a",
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

// AC8: catalog/LICENSES/kenney.md states CC0 and lists every Kenney source URL.
#[test]
fn kenney_licenses_file_lists_every_source() {
    let catalog = bundled();
    let kenney: Vec<&CatalogEntry> = catalog
        .entries()
        .iter()
        .filter(|e| e.license.author == "Kenney")
        .collect();
    assert!(
        kenney.len() >= 140 + 40,
        "only {} entries with license.author `Kenney`",
        kenney.len()
    );
    let path = workspace_root().join("catalog/LICENSES/kenney.md");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert!(
        text.contains("CC0"),
        "{} does not mention CC0",
        path.display()
    );
    let missing: BTreeSet<&str> = kenney
        .iter()
        .map(|e| e.license.source_url.as_str())
        .filter(|url| !text.contains(url))
        .collect();
    assert!(
        missing.is_empty(),
        "{} lacks source URLs: {missing:?}",
        path.display()
    );
}
