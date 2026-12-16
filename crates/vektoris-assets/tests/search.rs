//! Integration tests for issue #16: catalog search (acceptance criteria 1, 3, 4 and 5).
//!
//! Expected rankings are hand-computed from the scoring rule (per distinct query token:
//! +3 ID name part, +2 tag, +1 description; fields add up; category part never scores;
//! no stemming, so "wooden" does not match "wood").
//!
//! Hand-computed scores for the fixture below:
//!
//! | entry                       | "wooden"        | "chair"           | total "wooden chair" |
//! |-----------------------------|-----------------|-------------------|----------------------|
//! | furniture/chair_wood_01     | tag 2 + desc 1  | name 3+tag 2+desc 1 | 9                  |
//! | furniture/chair_metal_01    | 0               | name 3+tag 2+desc 1 | 6                  |
//! | furniture/bench_park_01     | tag 2 + desc 1  | 0                 | 3                    |
//! | furniture/table_wood_01     | tag 2 + desc 1  | 0                 | 3                    |
//! | props/crate_wood_01         | tag 2 + desc 1  | 0                 | 3                    |
//! | props/cushion_01            | 0               | desc 1            | 1                    |
//! | furniture/armchair_01       | 0 ("armchair" is not "chair")       | 0  | excluded   |
//! | chair/stool_01              | 0 (category part does not score)    | 0  | excluded   |
//! | nature/tree_oak_01, nature/rock_01 | 0        | 0                 | excluded             |

use tempfile::TempDir;
use vektoris_assets::catalog::{Catalog, CatalogEntry, CatalogIndex, EntryKind, License, Location};
use vektoris_assets::gltf_import::ColorEncoding;
use vektoris_assets::normalize::{Axis, Normalization};
use vektoris_assets::search::{SearchHit, SearchQuery, search_index};

fn entry(id: &str, tags: &[&str], description: &str, dimensions_m: [f32; 3]) -> CatalogEntry {
    CatalogEntry {
        id: id.into(),
        kind: EntryKind::Prop,
        tags: tags.iter().map(|t| (*t).to_string()).collect(),
        description: description.into(),
        file: format!("core/{id}.glb"),
        location: Location::Core,
        normalize: Normalization {
            scale: 1.0,
            up: Axis::PosY,
            forward: Axis::PosZ,
            offset_m: [0.0, 0.0, 0.0],
        },
        dimensions_m,
        sha256: "0".repeat(64),
        license: License {
            spdx: "CC0-1.0".into(),
            author: "test".into(),
            source_name: "test".into(),
            source_url: "https://example.invalid".into(),
        },
        dependencies: Vec::new(),
        base_color_encoding: ColorEncoding::Linear,
    }
}

/// Ten entries, deliberately not in ID order.
fn fixture_entries() -> Vec<CatalogEntry> {
    vec![
        entry(
            "nature/tree_oak_01",
            &["tree", "outdoor", "plant"],
            "Large oak tree",
            [4.0, 8.0, 4.0],
        ),
        entry(
            "furniture/chair_metal_01",
            &["chair", "metal", "outdoor"],
            "Folding metal chair",
            [0.45, 0.8, 0.5],
        ),
        entry(
            "props/crate_wood_01",
            &["crate", "wooden", "container"],
            "Wooden shipping crate",
            [1.0, 1.0, 1.0],
        ),
        entry(
            "furniture/chair_wood_01",
            &["chair", "wooden", "indoor"],
            "Wooden dining chair with four legs",
            [0.5, 0.9, 0.55],
        ),
        entry(
            "furniture/armchair_01",
            &["armchair", "living_room"],
            "Upholstered armchair",
            [0.9, 1.0, 0.85],
        ),
        entry(
            "props/cushion_01",
            &["cushion", "textile"],
            "Soft cushion for a chair",
            [0.4, 0.1, 0.4],
        ),
        entry(
            "furniture/table_wood_01",
            &["table", "wooden", "indoor"],
            "Wooden kitchen table",
            [1.6, 0.75, 0.9],
        ),
        entry(
            "nature/rock_01",
            &["rock", "outdoor"],
            "Mossy boulder",
            [1.2, 0.7, 1.0],
        ),
        entry(
            "furniture/bench_park_01",
            &["bench", "outdoor", "wooden"],
            "Park bench with wooden slats",
            [1.8, 0.85, 0.6],
        ),
        entry("chair/stool_01", &["stool"], "Bar stool", [0.4, 0.75, 0.4]),
    ]
}

fn fixture() -> CatalogIndex {
    CatalogIndex {
        format_version: 1,
        entries: fixture_entries(),
    }
}

fn query(text: &str) -> SearchQuery {
    SearchQuery {
        text: text.into(),
        ..SearchQuery::default()
    }
}

fn ids_scores(hits: &[SearchHit]) -> Vec<(&str, u32)> {
    hits.iter().map(|h| (h.id.as_str(), h.score)).collect()
}

fn ids(hits: &[SearchHit]) -> Vec<&str> {
    hits.iter().map(|h| h.id.as_str()).collect()
}

// --- AC1 -------------------------------------------------------------------------------

// AC1: "wooden chair" ranks furniture/chair_wood_01 first (full hand-computed ranking).
#[test]
fn wooden_chair_ranks_chair_wood_01_first() {
    let hits = search_index(&fixture(), &query("wooden chair"));
    assert_eq!(
        ids_scores(&hits),
        vec![
            ("furniture/chair_wood_01", 9),
            ("furniture/chair_metal_01", 6),
            ("furniture/bench_park_01", 3),
            ("furniture/table_wood_01", 3),
            ("props/crate_wood_01", 3),
            ("props/cushion_01", 1),
        ]
    );
}

// AC1: the top hit carries dimensions, description, tags and matched tokens.
#[test]
fn wooden_chair_top_hit_carries_entry_data() {
    let hits = search_index(&fixture(), &query("wooden chair"));
    assert_eq!(
        hits.first(),
        Some(&SearchHit {
            id: "furniture/chair_wood_01".into(),
            score: 9,
            dimensions_m: [0.5, 0.9, 0.55],
            description: "Wooden dining chair with four legs".into(),
            tags: vec!["chair".into(), "wooden".into(), "indoor".into()],
            matched_tokens: vec!["wooden".into(), "chair".into()],
        })
    );
}

// AC1: "chairs" (plural) matches the chair entries: both chairs 3+2+1 = 6, cushion 1
// (description); armchair and the "chair/" category are not matches.
#[test]
fn plural_chairs_matches_chair_entries() {
    let hits = search_index(&fixture(), &query("chairs"));
    assert_eq!(
        ids_scores(&hits),
        vec![
            ("furniture/chair_metal_01", 6),
            ("furniture/chair_wood_01", 6),
            ("props/cushion_01", 1),
        ]
    );
    assert!(
        hits.iter()
            .all(|h| h.matched_tokens == vec!["chair".to_string()])
    );
}

// AC1: Catalog::search on a loaded catalog gives the same ranking as on the index.
#[test]
fn catalog_search_matches_index_search() {
    let dir = TempDir::new().expect("temp dir");
    let json = serde_json::to_string_pretty(&fixture()).expect("serialise fixture index");
    std::fs::write(dir.path().join("index.json"), json).expect("write index.json");
    let catalog = Catalog::load(dir.path()).expect("load fixture catalog");
    let hits = catalog.search(&query("wooden chair"));
    assert_eq!(
        ids(&hits),
        vec![
            "furniture/chair_wood_01",
            "furniture/chair_metal_01",
            "furniture/bench_park_01",
            "furniture/table_wood_01",
            "props/crate_wood_01",
            "props/cushion_01",
        ]
    );
}

// --- AC3 -------------------------------------------------------------------------------

// AC3: category "furniture" excludes non-furniture (the cushion, score 1, is dropped).
#[test]
fn category_filter_excludes_other_categories() {
    let q = SearchQuery {
        category: Some("furniture".into()),
        ..query("chair")
    };
    let hits = search_index(&fixture(), &q);
    assert_eq!(
        ids_scores(&hits),
        vec![
            ("furniture/chair_metal_01", 6),
            ("furniture/chair_wood_01", 6),
        ]
    );
}

// AC3 (choice): the category must equal the ID part before `/`; a raw prefix does not
// match.
#[test]
fn category_filter_is_not_a_raw_string_prefix() {
    let q = SearchQuery {
        category: Some("furn".into()),
        ..SearchQuery::default()
    };
    assert_eq!(search_index(&fixture(), &q), Vec::<SearchHit>::new());
}

// AC3: tags ["outdoor"] keeps only entries having that tag; empty text returns all of
// them sorted by ID, with score 0 and no matched tokens.
#[test]
fn tag_filter_with_empty_text_returns_all_tagged_entries_by_id() {
    let q = SearchQuery {
        tags: vec!["outdoor".into()],
        ..SearchQuery::default()
    };
    let hits = search_index(&fixture(), &q);
    assert_eq!(
        ids_scores(&hits),
        vec![
            ("furniture/bench_park_01", 0),
            ("furniture/chair_metal_01", 0),
            ("nature/rock_01", 0),
            ("nature/tree_oak_01", 0),
        ]
    );
    assert!(hits.iter().all(|h| h.matched_tokens.is_empty()));
}

// AC3: all filter tags are required.
#[test]
fn tag_filter_requires_all_tags() {
    let q = SearchQuery {
        tags: vec!["outdoor".into(), "wooden".into()],
        ..SearchQuery::default()
    };
    assert_eq!(
        ids(&search_index(&fixture(), &q)),
        vec!["furniture/bench_park_01"]
    );
}

// AC3: tag filter combined with text: only outdoor entries that match "chair".
#[test]
fn tag_filter_combined_with_text() {
    let q = SearchQuery {
        tags: vec!["outdoor".into()],
        ..query("chair")
    };
    assert_eq!(
        ids_scores(&search_index(&fixture(), &q)),
        vec![("furniture/chair_metal_01", 6)]
    );
}

// AC3: category filter with empty text returns every furniture entry sorted by ID.
#[test]
fn category_filter_with_empty_text_returns_all_by_id() {
    let q = SearchQuery {
        category: Some("furniture".into()),
        ..SearchQuery::default()
    };
    assert_eq!(
        ids(&search_index(&fixture(), &q)),
        vec![
            "furniture/armchair_01",
            "furniture/bench_park_01",
            "furniture/chair_metal_01",
            "furniture/chair_wood_01",
            "furniture/table_wood_01",
        ]
    );
}

// AC3: kind filter with empty text returns all entries of that kind sorted by ID (all ten
// fixture entries are props; ten is also the default limit).
#[test]
fn kind_filter_with_empty_text_returns_all_props_by_id() {
    let q = SearchQuery {
        kind: Some(EntryKind::Prop),
        ..SearchQuery::default()
    };
    let mut expected: Vec<String> = fixture_entries().into_iter().map(|e| e.id).collect();
    expected.sort();
    let got: Vec<String> = search_index(&fixture(), &q)
        .into_iter()
        .map(|h| h.id)
        .collect();
    assert_eq!(got, expected);
}

// AC3 (choice): text with no tokens and no filters matches nothing (an entry must match
// at least one token unless filters are given). Text that tokenises to nothing counts as
// empty.
#[test]
fn empty_text_without_filters_returns_nothing() {
    assert_eq!(
        search_index(&fixture(), &query("")),
        Vec::<SearchHit>::new()
    );
    assert_eq!(
        search_index(&fixture(), &query(" a - ")),
        Vec::<SearchHit>::new()
    );
    let q = SearchQuery {
        tags: vec!["outdoor".into()],
        ..query(" a - ")
    };
    assert_eq!(search_index(&fixture(), &q).len(), 4);
}

// --- AC4 -------------------------------------------------------------------------------

// AC4: equal scores are ordered by ID ascending, independent of index order; repeated
// searches give identical results.
#[test]
fn ties_ordered_by_id_and_results_deterministic() {
    let forward = fixture();
    let mut reversed = fixture();
    reversed.entries.reverse();
    let q = query("wooden");
    let a = search_index(&forward, &q);
    let b = search_index(&reversed, &q);
    let c = search_index(&forward, &q);
    // All four "wooden" entries score tag 2 + description 1 = 3.
    assert_eq!(
        ids_scores(&a),
        vec![
            ("furniture/bench_park_01", 3),
            ("furniture/chair_wood_01", 3),
            ("furniture/table_wood_01", 3),
            ("props/crate_wood_01", 3),
        ]
    );
    assert_eq!(a, b);
    assert_eq!(a, c);
}

// AC4: "wood" matches the ID name part only (no stemming of "wooden"): three ties at 3.
#[test]
fn wood_name_ties_ordered_by_id() {
    let mut reversed = fixture();
    reversed.entries.reverse();
    assert_eq!(
        ids_scores(&search_index(&reversed, &query("wood"))),
        vec![
            ("furniture/chair_wood_01", 3),
            ("furniture/table_wood_01", 3),
            ("props/crate_wood_01", 3),
        ]
    );
}

// --- AC5 -------------------------------------------------------------------------------

/// 150 crates `props/crate_000` .. `props/crate_149`, in reverse ID order; each scores
/// 3 (name) + 2 (tag) = 5 for "crate".
fn many_crates() -> CatalogIndex {
    CatalogIndex {
        format_version: 1,
        entries: (0..150)
            .rev()
            .map(|i| entry(&format!("props/crate_{i:03}"), &["crate"], "Box", [1.0; 3]))
            .collect(),
    }
}

fn crate_ids(range: std::ops::Range<usize>) -> Vec<String> {
    range.map(|i| format!("props/crate_{i:03}")).collect()
}

fn hit_ids(hits: Vec<SearchHit>) -> Vec<String> {
    hits.into_iter().map(|h| h.id).collect()
}

// AC5: default limit is 10.
#[test]
fn default_limit_is_10() {
    let hits = search_index(&many_crates(), &query("crate"));
    assert!(hits.iter().all(|h| h.score == 5));
    assert_eq!(hit_ids(hits), crate_ids(0..10));
}

// AC5: an explicit limit is respected.
#[test]
fn explicit_limit_is_respected() {
    let q = SearchQuery {
        limit: Some(5),
        ..query("crate")
    };
    assert_eq!(hit_ids(search_index(&many_crates(), &q)), crate_ids(0..5));
    let q = SearchQuery {
        limit: Some(1),
        ..query("wooden chair")
    };
    assert_eq!(
        ids(&search_index(&fixture(), &q)),
        vec!["furniture/chair_wood_01"]
    );
}

// AC5: the limit is capped at 100.
#[test]
fn limit_is_capped_at_100() {
    for limit in [100, 101, 1000, usize::MAX] {
        let q = SearchQuery {
            limit: Some(limit),
            ..query("crate")
        };
        assert_eq!(
            hit_ids(search_index(&many_crates(), &q)),
            crate_ids(0..100),
            "limit {limit}"
        );
    }
}

// AC5 (choice): limit 0 returns an empty list.
#[test]
fn limit_zero_returns_empty() {
    let q = SearchQuery {
        limit: Some(0),
        ..query("crate")
    };
    assert_eq!(search_index(&many_crates(), &q), Vec::<SearchHit>::new());
}

// AC5: a query with no matches returns an empty list.
#[test]
fn no_matches_returns_empty() {
    assert_eq!(
        search_index(&fixture(), &query("spaceship")),
        Vec::<SearchHit>::new()
    );
    let q = SearchQuery {
        category: Some("vehicles".into()),
        ..SearchQuery::default()
    };
    assert_eq!(search_index(&fixture(), &q), Vec::<SearchHit>::new());
}
