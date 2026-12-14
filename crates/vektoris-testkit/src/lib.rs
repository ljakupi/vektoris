//! Test support for the Vektoris workspace. Use it only as a dev-dependency.
//!
//! - [`golden`]: compare rendered images against human-approved reference images
//!   with a tolerance, writing candidates and diff images for review.
//! - [`paths`]: locate the workspace root, fixtures and the per-worktree target dir.
//!
//! Golden references live in `tests/golden/`. A missing or changed reference is never
//! accepted automatically: the failing test writes a candidate under
//! `target/golden-candidates/`, and a human approves it with
//! `scripts/approve-golden.sh <name>`.

pub mod golden;
pub mod paths;

pub use golden::{
    GoldenFailure, GoldenStore, PENDING_ENV, Tolerance, assert_golden, compare, golden_verdict,
};
