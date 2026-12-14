---
name: rust-conventions
description: Rust coding conventions for the Vektoris workspace — error handling (thiserror/anyhow), public API design, lints and #[expect], determinism, docs, dependencies and crate boundaries, test layout. Use when writing, testing or reviewing any Rust code in this repository.
---

# Rust conventions for Vektoris

Rule IDs in brackets refer to the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/checklist.html)
(`C-*`) and Microsoft's [Pragmatic Rust Guidelines](https://microsoft.github.io/rust-guidelines) (`M-*`);
reviewers cite them in findings.

## Errors
- Library crates: one `thiserror` enum per module or crate, variants carry the data an
  agent or caller needs (paths, IDs, values), messages are lowercase and specific
  [`C-GOOD-ERR`]. Wrap lower errors with `#[from]` or a context field, don't stringify
  them early.
- `anyhow` only in the binaries (`vektoris-cli`, `vektoris-mcp`) and in test helpers.
- Panics are for programmer bugs only (violated internal invariants) [`M-PANIC-ON-BUG`];
  user input, files and GPU failures return errors. No `unwrap()` in library code (lint);
  `expect("why this cannot fail")` only for true invariants.
- Document `# Errors` and `# Panics` on public functions where relevant [`C-FAILURE`].

## Public API
- Plain data structs may have public fields; types with invariants (meshes, validated
  shots, IDs) keep fields private and validate in constructors.
- Derive `Debug` on every public type [`C-DEBUG`]; `Clone`, `Copy`, `PartialEq`, `Eq`,
  `Hash`, `Default` where they make sense [`C-COMMON-TRAITS`]. Public types should be
  `Send + Sync` unless there is a reason [`C-SEND-SYNC`].
- No `bool`/`Option` parameters that obscure meaning at the call site; use enums or
  option structs [`C-CUSTOM-TYPE`]. Newtypes for validated values [`C-NEWTYPE`].
- Don't expose dependency types in public APIs unless intended (glam via
  `vektoris_core::glam` and `image::RgbaImage` are intended; wgpu types are not, outside
  `vektoris-render` internals).
- Units in names: `_m`, `_s`, `_deg`, `_mm`, `_px` (see `docs/conventions.md`).

## Lints
- The gate runs clippy with `-D warnings`; lint levels live in the root `Cargo.toml`
  and must not be weakened.
- Need to silence a lint locally? Use `#[expect(clippy::lint_name, reason = "...")]`,
  never `#[allow]` (the `allow_attributes` lints enforce this) [`M-LINT-OVERRIDE-EXPECT`].
- `unsafe` is denied. If an issue explicitly justifies it, use `#[expect(unsafe_code, reason)]`
  on the smallest scope with a `// SAFETY:` comment [`M-UNSAFE`].

## Determinism
- Same input → same output, bit-exact for everything except rendered pixels.
- Use `BTreeMap`/`BTreeSet` or sort explicitly for anything that reaches output;
  no `HashMap` iteration order, wall-clock time or unseeded randomness.
- Floating point: avoid order-dependent accumulation in parallel code.

## Dependencies and boundaries
- Declare external dependencies once in the root `[workspace.dependencies]`, use
  `name.workspace = true`; add them only when used (Cargo denies unused ones).
- Versions: `docs/PLAN.md` "Library versions". glam stays on 0.33 (parry3d).
- Only the crates allowed by `tests/boundaries.rs` (see `CLAUDE.md`). Other crates use
  glam through `vektoris_core::glam`.

## Tests
- Separate files only: `src/<module>/tests.rs` with `#[cfg(test)] mod tests;`, or
  `crates/<crate>/tests/*.rs`, or the `tests/` package. Never inline `mod tests { ... }`.
- Expected values come from the spec or hand computation, never from running the code
  under test [`M-TAUTOLOGICAL-TESTS`]. Use explicit tolerances for floats.
- Tests are deterministic, fast, offline. GPU tests run on the dev machine (Metal).
- Fixtures: `vektoris_testkit::paths::fixture("...")`; temp files via `tempfile`.

## Docs
- Every public item has a doc comment (`missing_docs`); doc comments of schema types are
  user-facing (they become JSON Schema descriptions): state unit, default and meaning.
- Prefer small runnable examples in doc comments for facade functions.
