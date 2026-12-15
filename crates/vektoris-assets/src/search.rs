//! Catalog search: deterministic token and tag scoring over entry IDs, tags and
//! descriptions, with `kind`, `category` and `tags` filters.

use serde::Serialize;

use crate::catalog::{Catalog, CatalogIndex, EntryKind};

/// A catalog search request.
#[derive(Debug, Clone, Default)]
pub struct SearchQuery {
    /// Free text, e.g. `"wooden chair"`; tokenised like the entry fields.
    pub text: String,
    /// Keep only entries of this kind.
    pub kind: Option<EntryKind>,
    /// Keep only entries whose ID category (the part before `/`) equals this.
    pub category: Option<String>,
    /// Keep only entries that have all of these tags.
    pub tags: Vec<String>,
    /// Maximum number of hits; default 10, capped at 100.
    pub limit: Option<usize>,
}

/// One search result.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SearchHit {
    /// The entry ID, `"<category>/<name>"`.
    pub id: String,
    /// Sum over distinct query tokens: +3 ID name match, +2 tag match, +1 description match.
    pub score: u32,
    /// Size of the normalised bounds in metres (x, y, z), from the index.
    pub dimensions_m: [f32; 3],
    /// The entry description.
    pub description: String,
    /// The entry tags.
    pub tags: Vec<String>,
    /// The distinct (tokenised) query tokens that matched, in query order.
    pub matched_tokens: Vec<String>,
}

impl Catalog {
    /// Searches this catalog's index; see [`search_index`].
    pub fn search(&self, query: &SearchQuery) -> Vec<SearchHit> {
        search_index(self.index(), query)
    }
}

/// Searches an index: filters, scores and ranks entries (score descending, then ID
/// ascending), truncated to the query limit.
pub fn search_index(index: &CatalogIndex, query: &SearchQuery) -> Vec<SearchHit> {
    let limit = query.limit.unwrap_or(DEFAULT_LIMIT).min(MAX_LIMIT);
    let mut query_tokens: Vec<String> = Vec::new();
    for token in tokenize(&query.text) {
        if !query_tokens.contains(&token) {
            query_tokens.push(token);
        }
    }
    let has_filter = query.kind.is_some() || query.category.is_some() || !query.tags.is_empty();
    if query_tokens.is_empty() && !has_filter {
        return Vec::new();
    }

    let mut hits: Vec<SearchHit> = Vec::new();
    for entry in &index.entries {
        if query.kind.is_some_and(|k| k != entry.kind) {
            continue;
        }
        let (category, name) = entry.id.split_once('/').unwrap_or(("", &entry.id));
        if query.category.as_deref().is_some_and(|c| c != category) {
            continue;
        }
        if !query.tags.iter().all(|t| entry.tags.contains(t)) {
            continue;
        }
        let name_tokens = tokenize(name);
        let tag_tokens: Vec<String> = entry.tags.iter().flat_map(|t| tokenize(t)).collect();
        let desc_tokens = tokenize(&entry.description);

        let mut score = 0;
        let mut matched_tokens = Vec::new();
        for token in &query_tokens {
            let mut s = 0;
            if name_tokens.contains(token) {
                s += 3;
            }
            if tag_tokens.contains(token) {
                s += 2;
            }
            if desc_tokens.contains(token) {
                s += 1;
            }
            if s > 0 {
                score += s;
                matched_tokens.push(token.clone());
            }
        }
        if !query_tokens.is_empty() && score == 0 {
            continue;
        }
        hits.push(SearchHit {
            id: entry.id.clone(),
            score,
            dimensions_m: entry.dimensions_m,
            description: entry.description.clone(),
            tags: entry.tags.clone(),
            matched_tokens,
        });
    }
    hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.id.cmp(&b.id)));
    hits.truncate(limit);
    hits
}

/// Default number of hits.
const DEFAULT_LIMIT: usize = 10;
/// Maximum number of hits.
const MAX_LIMIT: usize = 100;

/// Lowercases, splits on non-alphanumerics, drops tokens shorter than 2 characters and
/// strips one trailing `s` from tokens longer than 3 characters. Keeps order and
/// duplicates.
fn tokenize(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.chars().count() >= 2)
        .map(|t| {
            if t.chars().count() > 3 {
                t.strip_suffix('s').unwrap_or(t).to_string()
            } else {
                t.to_string()
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;
