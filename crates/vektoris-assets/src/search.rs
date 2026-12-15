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
    let _ = (index, tokenize(&query.text));
    todo!("search_index")
}

/// Lowercases, splits on non-alphanumerics, drops tokens shorter than 2 characters and
/// strips one trailing `s` from tokens longer than 3 characters. Keeps order and
/// duplicates.
fn tokenize(text: &str) -> Vec<String> {
    let _ = text;
    todo!("tokenize")
}

#[cfg(test)]
mod tests;
