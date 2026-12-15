//! The terrain part of the Kenney Nature Kit in the bundled core set (issue #117): the 145
//! models `cliff_*`, `ground_*`, `rock_*` and `stone_*` complete the kit's 329 models, with
//! IDs, tags, descriptions, licence, the pack's one scale, and colours that survive import.
//!
//! The helpers follow the pattern of `catalog_nature.rs`, which covers the other 184 models
//! of the pack. Every test first checks the exact number of this issue's entries, so none
//! passes on an empty or partial set. The size budget, `verify()` and the older kits (AC6)
//! are covered by the existing catalog tests.

use std::collections::{BTreeMap, BTreeSet};

use vektoris_assets::catalog::{Catalog, CatalogEntry};
use vektoris_assets::search::SearchQuery;

/// Folder of the pack's files in the catalog.
const PACK_PREFIX: &str = "core/kenney/kenney_nature_kit/";

const SOURCE_NAME: &str = "Nature Kit";
const SOURCE_URL: &str = "https://kenney.nl/assets/nature-kit";

/// First words of the file stems of this issue and the number of models of each (Context).
const STEM_PREFIXES: [(&str, usize); 4] =
    [("cliff", 56), ("ground", 29), ("rock", 30), ("stone", 30)];

/// Shapes of the cliff pieces; each exists as `cliff_<shape>_rock` and `_stone`. The plain
/// wall has no shape word (`cliff_rock`, `cliff_stone`).
const CLIFF_SHAPES: [&str; 28] = [
    "",
    "block",
    "blockCave",
    "blockDiagonal",
    "blockHalf",
    "blockQuarter",
    "blockSlope",
    "blockSlopeHalfWalls",
    "blockSlopeWalls",
    "cave",
    "corner",
    "cornerInner",
    "cornerInnerLarge",
    "cornerInnerTop",
    "cornerLarge",
    "cornerTop",
    "diagonal",
    "half",
    "halfCorner",
    "halfCornerInner",
    "large",
    "steps",
    "stepsCorner",
    "stepsCornerInner",
    "top",
    "topDiagonal",
    "waterfall",
    "waterfallTop",
];

/// Shapes that exist as `ground_path<shape>` and as `ground_river<shape>`; the remaining
/// ground tile is `ground_grass`.
const GROUND_SHAPES: [&str; 14] = [
    "Bend",
    "BendBank",
    "Corner",
    "CornerSmall",
    "Cross",
    "End",
    "EndClosed",
    "Open",
    "Rocks",
    "Side",
    "SideOpen",
    "Split",
    "Straight",
    "Tile",
];

/// Shapes that exist as `rock_<shape>` and as `stone_<shape>`.
const ROCK_SHAPES: [&str; 30] = [
    "largeA",
    "largeB",
    "largeC",
    "largeD",
    "largeE",
    "largeF",
    "smallA",
    "smallB",
    "smallC",
    "smallD",
    "smallE",
    "smallF",
    "smallFlatA",
    "smallFlatB",
    "smallFlatC",
    "smallG",
    "smallH",
    "smallI",
    "smallTopA",
    "smallTopB",
    "tallA",
    "tallB",
    "tallC",
    "tallD",
    "tallE",
    "tallF",
    "tallG",
    "tallH",
    "tallI",
    "tallJ",
];

fn bundled() -> Catalog {
    match Catalog::bundled() {
        Ok(c) => c,
        Err(e) => panic!("bundled catalog: {e}"),
    }
}

/// The 145 file stems of this issue, from the shape lists above.
fn expected_stems() -> BTreeSet<String> {
    let mut stems = BTreeSet::from(["ground_grass".to_string()]);
    for material in ["rock", "stone"] {
        for shape in CLIFF_SHAPES {
            stems.insert(if shape.is_empty() {
                format!("cliff_{material}")
            } else {
                format!("cliff_{shape}_{material}")
            });
        }
        for shape in ROCK_SHAPES {
            stems.insert(format!("{material}_{shape}"));
        }
    }
    for surface in ["path", "river"] {
        for shape in GROUND_SHAPES {
            stems.insert(format!("ground_{surface}{shape}"));
        }
    }
    stems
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

/// The part of a stem or name before the first `_`.
fn first_word(stem: &str) -> &str {
    stem.split('_').next().unwrap_or(stem)
}

/// The category the Scope gives to a file stem of this issue.
fn expected_category(stem: &str) -> &'static str {
    match first_word(stem) {
        "cliff" | "ground" => "terrain",
        _ => "nature",
    }
}

/// File name without folder and extension.
fn file_stem(entry: &CatalogEntry) -> &str {
    let name = entry.file.rsplit('/').next().unwrap_or(&entry.file);
    name.strip_suffix(".glb").unwrap_or(name)
}

/// All entries of the Nature Kit, from #116 and from this issue.
fn pack_entries(catalog: &Catalog) -> Vec<&CatalogEntry> {
    catalog
        .entries()
        .iter()
        .filter(|e| e.file.starts_with(PACK_PREFIX))
        .collect()
}

/// This issue's entries of the pack; fails unless there are exactly 145, so that no check
/// looping over them passes on an empty or partial set.
fn terrain_entries(catalog: &Catalog) -> Vec<&CatalogEntry> {
    let entries: Vec<&CatalogEntry> = pack_entries(catalog)
        .into_iter()
        .filter(|e| {
            STEM_PREFIXES
                .iter()
                .any(|(word, _)| file_stem(e).starts_with(&format!("{word}_")))
        })
        .collect();
    assert_eq!(
        entries.len(),
        145,
        "number of cliff, ground, rock and stone entries with file under {PACK_PREFIX}"
    );
    entries
}

/// The bundled catalog; fails unless this issue's entries are complete.
fn bundled_with_terrain() -> Catalog {
    let catalog = bundled();
    terrain_entries(&catalog);
    catalog
}

/// AC3 helper: each word finds a hit in the category whose top hit scores >= 2.
fn check_search(category: &str, words: &[&str]) {
    let catalog = bundled_with_terrain();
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

/// The size of an entry on one axis (0 = x, 1 = y, 2 = z) in metres.
fn dimension_m(catalog: &Catalog, id: &str, axis: usize) -> f32 {
    match catalog.get(id) {
        Some(e) => e.dimensions_m[axis],
        None => panic!("{id}: missing"),
    }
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

/// AC5 helper: some colour differs from white by more than 0.05 in some channel.
fn has_non_white(colours: &BTreeSet<[u32; 3]>) -> bool {
    colours
        .iter()
        .flatten()
        .any(|&bits| (f32::from_bits(bits) - 1.0).abs() > 0.05)
}

// AC1: every terrain model of the kit, once, and the kit is complete with 329 models.
#[test]
fn terrain_is_complete() {
    let catalog = bundled();
    let entries = terrain_entries(&catalog);
    for (word, models) in STEM_PREFIXES {
        let count = entries
            .iter()
            .filter(|e| first_word(file_stem(e)) == word)
            .count();
        assert_eq!(count, models, "models with a stem `{word}_*`");
    }
    let pack = pack_entries(&catalog);
    assert_eq!(pack.len(), 329, "entries with file under {PACK_PREFIX}");
    let files: BTreeSet<&str> = pack.iter().map(|e| e.file.as_str()).collect();
    assert_eq!(
        files.len(),
        pack.len(),
        "entry `file` values are not pairwise distinct"
    );
}

// AC1: the IDs named in the issue exist and belong to this pack.
#[test]
fn named_ids_exist() {
    let catalog = bundled_with_terrain();
    let mut problems = Vec::new();
    for id in [
        "terrain/cliff_block_rock",
        "terrain/cliff_block_stone",
        "terrain/cliff_waterfall_rock",
        "terrain/cliff_steps_corner_stone",
        "terrain/ground_grass",
        "terrain/ground_river_straight",
        "terrain/ground_path_straight",
        "nature/rock_large_a",
        "nature/rock_small_flat_a",
        "nature/stone_large_a",
        "nature/stone_tall_j",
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

// AC1, AC2: each of the 145 models has the ID `<category>/<stem in snake_case>`: `terrain`
// for cliffs and ground tiles, `nature` for rocks and stones. Lists missing, misnamed and
// unexpected models.
#[test]
fn every_model_has_its_id() {
    let catalog = bundled();
    let actual: BTreeMap<String, &str> = terrain_entries(&catalog)
        .into_iter()
        .map(|e| (file_stem(e).to_string(), e.id.as_str()))
        .collect();
    let stems = expected_stems();
    assert_eq!(stems.len(), 145, "stems listed in this test");
    let mut problems = Vec::new();
    for stem in &stems {
        let expected = format!("{}/{}", expected_category(stem), snake_case(stem));
        match actual.get(stem) {
            None => problems.push(format!("{stem}.glb: no entry, expected `{expected}`")),
            Some(id) if *id != expected => {
                problems.push(format!("{stem}.glb: ID `{id}`, expected `{expected}`"));
            }
            Some(_) => {}
        }
    }
    for (stem, id) in &actual {
        if !stems.contains(stem) {
            problems.push(format!("{stem}.glb: unexpected file of entry `{id}`"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

// AC2: tags, description and licence of every entry (the category is checked with the ID).
#[test]
fn metadata() {
    let catalog = bundled();
    let mut problems = Vec::new();
    for e in terrain_entries(&catalog) {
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

// AC3: terrain words.
#[test]
fn search_finds_terrain() {
    check_search(
        "terrain",
        &[
            "cliff",
            "ground",
            "tile",
            "river",
            "water",
            "waterfall",
            "cave",
            "slope",
            "steps",
        ],
    );
}

// AC3: nature words.
#[test]
fn search_finds_nature() {
    check_search("nature", &["rock", "stone", "boulder"]);
}

// AC4: one scale for all 329 entries of the pack.
#[test]
fn pack_shares_one_scale() {
    let catalog = bundled_with_terrain();
    let pack = pack_entries(&catalog);
    assert_eq!(pack.len(), 329, "entries with file under {PACK_PREFIX}");
    let expected = pack[0].normalize.scale;
    let differing: Vec<String> = pack
        .iter()
        .filter(|e| e.normalize.scale != expected)
        .map(|e| format!("{} ({})", e.id, e.normalize.scale))
        .collect();
    assert!(
        differing.is_empty(),
        "scale differs from {expected} of {}: {differing:?}",
        pack[0].id
    );
}

// AC4: cliff blocks are cubes and share one square grid with the ground tiles.
#[test]
fn cliff_blocks_and_ground_tiles_share_a_grid() {
    const TOLERANCE_M: f32 = 0.001;
    let catalog = bundled_with_terrain();
    let block_width = dimension_m(&catalog, "terrain/cliff_block_rock", 0);
    let block_height = dimension_m(&catalog, "terrain/cliff_block_rock", 1);
    let tile_width = dimension_m(&catalog, "terrain/ground_grass", 0);
    for (name, width) in [("cliff block", block_width), ("ground tile", tile_width)] {
        assert!(
            (2.5..=4.0).contains(&width),
            "{name} width {width} m not in [2.5, 4.0]"
        );
    }
    assert!(
        (block_width - tile_width).abs() <= TOLERANCE_M,
        "cliff block width {block_width} m, ground tile width {tile_width} m"
    );
    assert!(
        (block_height - block_width).abs() <= TOLERANCE_M,
        "cliff block height {block_height} m, width {block_width} m"
    );
}

// AC5: the earth and the grey stone variants keep their own colours.
#[test]
fn rock_and_stone_variants_have_different_colours() {
    let catalog = bundled_with_terrain();
    for (rock, stone) in [
        ("nature/rock_large_a", "nature/stone_large_a"),
        ("terrain/cliff_block_rock", "terrain/cliff_block_stone"),
    ] {
        let rock_colours = base_colours(&catalog, rock);
        let stone_colours = base_colours(&catalog, stone);
        assert!(has_non_white(&rock_colours), "{rock}: every mesh is white");
        assert!(
            has_non_white(&stone_colours),
            "{stone}: every mesh is white"
        );
        assert_ne!(
            rock_colours, stone_colours,
            "{rock} and {stone} have the same colours"
        );
    }
}

// AC5: the flat grass tile (height 0) loads with its colour.
#[test]
fn grass_tile_is_coloured() {
    let catalog = bundled_with_terrain();
    let colours = base_colours(&catalog, "terrain/ground_grass");
    assert!(
        has_non_white(&colours),
        "terrain/ground_grass: every mesh is white"
    );
}
