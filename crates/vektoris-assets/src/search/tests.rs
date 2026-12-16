//! Unit tests for issue #16: tokeniser and scoring rule.
//!
//! Resolved choices (the issue is silent on them):
//! - Tokenisation keeps order and duplicates; "wooden" does not match "wood" (no stemming,
//!   only one trailing `s` is stripped from tokens longer than 3 characters).
//! - Per distinct query token: +3 if it equals any token of the ID name part, +2 if it
//!   equals any token of any tag (tags are tokenised like other text), +1 if it equals any
//!   description token. Fields add up (max 6 per token); each field counts at most once
//!   per query token; duplicate query tokens count once. The category part never scores.
//! - `matched_tokens`: distinct tokenised query tokens that scored, in query order.

use super::{SearchHit, SearchQuery, search_index, tokenize};
use crate::catalog::{CatalogEntry, CatalogIndex, EntryKind, License, Location};
use crate::gltf_import::ColorEncoding;
use crate::normalize::{Axis, Normalization};

fn entry(id: &str, tags: &[&str], description: &str) -> CatalogEntry {
    CatalogEntry {
        id: id.into(),
        kind: EntryKind::Prop,
        tags: tags.iter().map(|t| (*t).to_string()).collect(),
        description: description.into(),
        file: "core/test/x.glb".into(),
        location: Location::Core,
        normalize: Normalization {
            scale: 1.0,
            up: Axis::PosY,
            forward: Axis::PosZ,
            offset_m: [0.0, 0.0, 0.0],
        },
        dimensions_m: [1.0, 2.0, 3.0],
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

fn index(entries: Vec<CatalogEntry>) -> CatalogIndex {
    CatalogIndex {
        format_version: 1,
        entries,
    }
}

fn text(text: &str) -> SearchQuery {
    SearchQuery {
        text: text.into(),
        ..SearchQuery::default()
    }
}

/// Searches a one-entry index and returns the single hit's score, or `None` if no hit.
fn score_of(e: CatalogEntry, query: &str) -> Option<u32> {
    let hits = search_index(&index(vec![e]), &text(query));
    assert!(hits.len() <= 1, "one entry gives at most one hit: {hits:?}");
    hits.first().map(|h| h.score)
}

fn toks(text: &str) -> Vec<String> {
    tokenize(text)
}

fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| (*s).to_string()).collect()
}

// --- Tokeniser -------------------------------------------------------------------------

// Scope: lowercase, split on non-alphanumerics.
#[test]
fn tokenize_lowercases_and_splits_on_non_alphanumerics() {
    assert_eq!(
        toks("Wooden-Chair, oak_TABLE!lamp"),
        strings(&["wooden", "chair", "oak", "table", "lamp"])
    );
    assert_eq!(toks("chair_wood_01"), strings(&["chair", "wood", "01"]));
}

// Scope: drop tokens shorter than 2 characters; 2-character tokens are kept.
#[test]
fn tokenize_drops_tokens_shorter_than_two_characters() {
    assert_eq!(toks("a x1 b 7 tv"), strings(&["x1", "tv"]));
    assert_eq!(toks(""), Vec::<String>::new());
    assert_eq!(toks("  - _ / a "), Vec::<String>::new());
}

// Scope: strip one trailing `s` from tokens longer than 3 characters (after lowercasing).
#[test]
fn tokenize_strips_one_trailing_s_from_long_tokens() {
    assert_eq!(toks("chairs"), strings(&["chair"]));
    assert_eq!(toks("CHAIRS"), strings(&["chair"]));
    // Exactly 4 characters: stripped.
    assert_eq!(toks("cars"), strings(&["car"]));
    // 3 characters or fewer: kept.
    assert_eq!(toks("bus is"), strings(&["bus", "is"]));
    // Only one `s`.
    assert_eq!(toks("glass"), strings(&["glas"]));
    // No stemming beyond that.
    assert_eq!(toks("wooden"), strings(&["wooden"]));
}

// Tokenisation keeps order and duplicates (deduplication happens in scoring).
#[test]
fn tokenize_keeps_order_and_duplicates() {
    assert_eq!(
        toks("chair Chairs table"),
        strings(&["chair", "chair", "table"])
    );
}

// --- Scoring (AC2) ---------------------------------------------------------------------

// AC2: ID name match scores 3.
#[test]
fn name_match_scores_3() {
    assert_eq!(score_of(entry("test/lamp_01", &[], ""), "lamp"), Some(3));
}

// AC2: tag match scores 2.
#[test]
fn tag_match_scores_2() {
    assert_eq!(
        score_of(entry("test/light_01", &["lamp"], ""), "lamp"),
        Some(2)
    );
}

// AC2: description match scores 1.
#[test]
fn description_match_scores_1() {
    assert_eq!(
        score_of(entry("test/light_01", &[], "A desk lamp"), "lamp"),
        Some(1)
    );
}

// AC2: one token matching name, tag and description scores 3 + 2 + 1 = 6.
#[test]
fn fields_add_up_for_one_token() {
    assert_eq!(
        score_of(entry("test/lamp_01", &["lamp"], "Small lamp"), "lamp"),
        Some(6)
    );
}

// AC2: scores are summed over query tokens: lamp 3 (name) + desk 3 (name) + 2 (tag)
// + 1 (description) = 9; "zebra" matches nothing and adds 0.
#[test]
fn scores_sum_over_query_tokens() {
    let e = entry("test/lamp_desk", &["desk"], "For a desk");
    assert_eq!(score_of(e, "zebra desk lamp"), Some(9));
}

// AC2 (choice): a field counts at most once per query token, even with several equal
// tokens in it: name "lamp_lamp" 3, tags ["room", "living_room"] 2, description
// "lamp lamp" 1 → "lamp" 3 + 1 = 4, "room" 2.
#[test]
fn each_field_counts_once_per_query_token() {
    let e = entry("test/lamp_lamp", &["room", "living_room"], "lamp lamp");
    assert_eq!(score_of(e.clone(), "lamp"), Some(4));
    assert_eq!(score_of(e, "room"), Some(2));
}

// AC2 (choice): duplicate query tokens count once ("lamps" tokenises to "lamp").
#[test]
fn duplicate_query_tokens_count_once() {
    let hits = search_index(
        &index(vec![entry("test/lamp_01", &[], "")]),
        &text("lamp Lamp lamps"),
    );
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].score, 3);
    assert_eq!(hits[0].matched_tokens, strings(&["lamp"]));
}

// AC2 (choice): tags are tokenised: "living_room" matches query "room" (tag, +2).
#[test]
fn multi_word_tags_are_tokenised() {
    assert_eq!(
        score_of(entry("test/sofa_01", &["living_room"], ""), "room"),
        Some(2)
    );
}

// AC2: the category part of the ID does not score; an entry matching nothing is excluded.
#[test]
fn category_part_does_not_score() {
    assert_eq!(score_of(entry("lamp/stand_01", &[], ""), "lamp"), None);
}

// AC2: whole tokens only, no substring or stem matching.
#[test]
fn matches_whole_tokens_only() {
    assert_eq!(score_of(entry("test/armchair_01", &[], ""), "chair"), None);
    assert_eq!(
        score_of(entry("test/chair_wood_01", &[], ""), "wooden"),
        None
    );
}

// AC2: plural stripping applies to both sides: query "lamps" matches name "lamp";
// description "Two lamps" matches query "lamp".
#[test]
fn plural_stripping_applies_to_query_and_entry() {
    assert_eq!(score_of(entry("test/lamp_01", &[], ""), "lamps"), Some(3));
    assert_eq!(
        score_of(entry("test/light_01", &[], "Two lamps"), "lamp"),
        Some(1)
    );
}

// AC2: the hit carries the entry data and the matched tokens in query order.
#[test]
fn hit_carries_entry_data_and_matched_tokens_in_query_order() {
    let e = entry("test/lamp_desk", &["desk", "office"], "For a desk");
    let hits = search_index(&index(vec![e]), &text("Zebra DESK lamps"));
    assert_eq!(
        hits,
        vec![SearchHit {
            id: "test/lamp_desk".into(),
            score: 9,
            dimensions_m: [1.0, 2.0, 3.0],
            description: "For a desk".into(),
            tags: strings(&["desk", "office"]),
            matched_tokens: strings(&["desk", "lamp"]),
        }]
    );
}

// AC2: ranking is by score descending: tag-only 2 < name-only 3 < all fields 6.
#[test]
fn hits_ranked_by_score_descending() {
    let idx = index(vec![
        entry("a/tag_only", &["lamp"], ""),
        entry("b/lamp_only", &[], ""),
        entry("c/lamp_all", &["lamp"], "lamp"),
        entry("d/desc_only", &[], "lamp"),
    ]);
    let hits = search_index(&idx, &text("lamp"));
    let got: Vec<(&str, u32)> = hits.iter().map(|h| (h.id.as_str(), h.score)).collect();
    assert_eq!(
        got,
        vec![
            ("c/lamp_all", 6),
            ("b/lamp_only", 3),
            ("a/tag_only", 2),
            ("d/desc_only", 1),
        ]
    );
}
