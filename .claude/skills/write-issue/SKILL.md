---
name: write-issue
description: Write or detail a Vektoris GitHub issue in the project template so a coding agent with no other context can implement it in one session — including turning a type:placeholder issue into a detailed one. Use when creating, splitting or detailing issues for ljakupi/vektoris.
argument-hint: "<issue number to detail> | <short description of a new issue>"
---

# Writing Vektoris issues

Every issue is implemented by agents with **no memory** of earlier sessions: the test
writer, the implementer and the reviewer each read only the issue, `CLAUDE.md` and the
code. The issue must stand alone.

## Before writing
1. Read `docs/PLAN.md` (phase, deliverable), `docs/conventions.md`, `CLAUDE.md`, and the
   code the issue builds on (actual type and function names — never guess).
2. Read the body of the pinned tracker issue (#63): the status of merged work and the
   "Notes for agents" often change what an issue must say (only the body, not comments).
3. Verify external facts (crate versions on crates.io, API on docs.rs for the exact
   version, licenses of assets) and write them into the issue.
4. Size: one agent session — roughly ≤ 600 lines of new code, ≤ 8 acceptance criteria,
   one crate (plus tests/docs). Split anything bigger into dependent issues.

## Template (all sections required)
```
## Context
Why this exists, where it fits in the pipeline/phase, what depends on it.

## Scope
Bullet list of what to build.

## Out of scope
What not to build (and which issue covers it).

## Interface sketch
Public types, function signatures, schema fields (Rust code block). Include errors.
New dependencies with exact versions and whether tests/boundaries.rs must change.

## Acceptance criteria
1. Numbered, each independently testable, with concrete values/tolerances.

## Test plan
Which tests (unit/integration/golden/e2e), in which files, prove which criteria.
Golden tests: names, and that the issue will pause for owner approval.

## Touched crates and paths
Every file or directory created or modified (used for overlap detection).

## Dependencies
Issues that must be merged first (#n), or "None".

## Docs impact
Exact changes to docs/agent-guide.md (or "None" with a reason).
```

## Labels and milestone
- `phase:<n>` + milestone "Phase <n> — …", one or more `crate:<name>`, one `type:*`
  (`feature`, `spike`, `assets`, `placeholder`).
- `needs-assets` when the owner must stage source packs first (say exactly which, from
  where, into `catalog/staging/<pack>/`). Recommend paid packs only with name and price,
  for the owner to decide.
- Never add `needs-human`, `golden-review` or `in-progress` when creating; the workflow
  sets them.

## Detailing a placeholder
Rewrite the body in the template (keep the original intent; reference the spike or
earlier issues that informed it), update labels (remove `type:placeholder`, add
`type:feature`/…), and fix dependencies. If it is too big, create the split issues and
turn the placeholder into the first of them.

## After creating or detailing
If the new issue changes the plan's status picture (new issues, splits), the next
`implement-issue` run updates the tracker; mention it in your answer to the owner.

## Creating
`gh issue create -R ljakupi/vektoris --title "<crate>: <imperative summary>" --body-file <file> --milestone "<milestone>" --label ...`
Show the owner the title list before creating several issues at once.
