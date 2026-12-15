//! Asset catalog index and search, glTF import into core mesh types, normalisation, hashing, and (behind the `fetch` feature) approved downloads.
//!
//! See `CLAUDE.md` for crate boundaries and `docs/PLAN.md` for the roadmap.

pub mod catalog;
pub mod gltf_import;
pub mod ingest;
pub mod normalize;
pub mod search;
