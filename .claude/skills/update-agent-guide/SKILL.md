---
name: update-agent-guide
description: Update docs/agent-guide.md, the user-facing "how to use Vektoris" document for AI agents, whenever a change touches the public interface (shot/sequence schema, catalog, asset requests, validators and diagnostics, CLI, MCP tools, error reports). Use when implementing or reviewing such changes.
---

# Updating the agent guide

`docs/agent-guide.md` is part of the product: AI agents read it (and only it) to write
shot files and drive the CLI/MCP. It grows with every issue that changes the public
interface, **in the same pull request**.

## Rules
- Write for a model with no other context: precise, compact, no marketing.
- Put things in the existing section (see the guide's table of contents); keep its
  structure. Replace "Not yet available" notes when a feature lands.
- Every field: name, type, unit, default, allowed values, meaning — in a table.
- Every error code or diagnostic: code, meaning, how to fix.
- Examples are complete and **tagged** so tests validate them:
  - ```` ```json shot ```` / ```` ```ron shot ```` — a complete shot file
  - ```` ```json sequence ```` / ```` ```ron sequence ```` — a complete sequence file
  - untagged or `json` blocks are not validated; use them only for fragments.
  `tests/agent_guide.rs` parses and validates every tagged block; a broken example fails
  the gate.
- Facts must match the code (names, defaults, limits). The reviewer checks this.
- Units and axes always as in `docs/conventions.md`.

## Size budget
The guide must fit comfortably in a model's context: keep it under ~12 000 words
(~16k tokens). When it grows past that, split it into a short core guide
(`docs/agent-guide.md`) plus reference pages (`docs/reference/*.md`) linked from it
(planned in issue #62); examples in reference pages must also be listed in the
`DOCS` array of `tests/agent_guide.rs` (a test-writer change).

## Checklist for a PR
- [ ] New/changed fields documented with type, unit, default.
- [ ] New error codes/diagnostics in the right table.
- [ ] At least one tagged example uses the new feature (or an existing one updated).
- [ ] "Not yet available" notes updated.
- [ ] `cargo test -p vektoris-tests --test agent_guide` passes.
