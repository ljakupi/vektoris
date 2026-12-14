# Claude Code setup for Vektoris

How the agentic TDD workflow is wired. Rules for agents are in `/CLAUDE.md`.

## Entry point
`/implement-issue <n> [<n> ...]` (skill `skills/implement-issue`). The main session is the
orchestrator; it never writes tests or code itself.

## Roles (`agents/`)
| Agent | Role | Model | Effort |
|---|---|---|---|
| `vektoris-test-writer` | RED: tests + `todo!()` stubs, RED commit | Opus 5.5 (`claude-opus-5-5`) | medium |
| `vektoris-implementer` | GREEN: implementation until `scripts/gate.sh` passes | Sonnet 5.5 (`claude-sonnet-5-5`) | medium |
| `vektoris-reviewer` | Review against issue and rules, verdict | Opus 5.5 | medium |
| orchestrator (skill) | scheduling, checks, GitHub, merge | Opus 5.5 | medium |

`settings.json` also caps both models at medium effort for this project
(`modelSettings.*.maxEffortLevel`), overriding user-level defaults.

## Enforcement
- `hooks/guard.py` (PreToolUse on Edit/Write/MultiEdit/NotebookEdit/Bash): role-aware
  rules using the hook input's `agent_type`. Implementer: no protected test paths, no
  gate config. Everyone: no golden references, no `cargo clean`, no force-push, no
  golden approval. Role agents: no push/merge/issue edits.
- `scripts/check-test-immutability.py <RED>`: the mechanical guarantee. Run by the
  orchestrator after each implementer run and after each rebase; any change to protected
  test paths, gate config, lint/profile tables, or unapproved golden references stops
  the issue.
- Protected path patterns: `scripts/vk_paths.py` (shared by both).
- Golden approval: `scripts/approve-golden.sh` (interactive terminal only, commits with
  a `Golden-Approved:` trailer).

## Tracker
Pinned issue #63 ("Vektoris tracker", label `tracker`): status by phase, in progress,
waiting on owner, notes for agents, items to promote into the repo. The orchestrator
reads its body in preflight, passes the notes to every agent, and updates it after each
merge or flag; agents contribute through a `tracker notes:` line in their reports. Its
comments are never read by agents (public repo).

## Supporting skills (`skills/`)
`rust-conventions`, `wgpu-headless`, `golden-testing`, `write-issue`, `update-agent-guide`.

## Sources that influenced this setup
Written for this project; no third-party skill was installed. Ideas borrowed from:
- **Microsoft Pragmatic Rust Guidelines** (microsoft.github.io/rust-guidelines): rule IDs
  `M-PANIC-ON-BUG`, `M-UNSAFE`, `M-LINT-OVERRIDE-EXPECT`, `M-TAUTOLOGICAL-TESTS` in
  `rust-conventions` and the reviewer checklist; `#[expect]` instead of `#[allow]`
  (enforced via clippy `allow_attributes`).
- **Rust API Guidelines checklist** (rust-lang.github.io/api-guidelines): `C-*` items in
  `rust-conventions` and the reviewer.
- **Google Comprehensive Rust**, thiserror/anyhow chapter: library vs binary error split.
- **obra/superpowers** (`test-driven-development`, `subagent-driven-development`): fresh
  agent per role, "watch it fail for the right reason", verification before completion.
- **8th Light, "Teaching the Agent Our Craft"** (2026): RED report with observed failure
  reasons; path-allowlist hooks because prompts alone are not enforcement — extended
  here to block the implementer from tests and to diff against the RED commit.
- **alexop.dev, custom TDD workflow with Claude Code**: "fix the implementation, never
  the test" as an explicit implementer rule.
- **nizos/tdd-guard**: idea of hook-enforced TDD (not installed; superseded upstream).
- **wgpu `wgpu_test`** and **Vello snapshot tests**: candidate and diff images on failure,
  opt-in reference updates — adapted so that missing references fail and only a human
  approves.
- **anthropics/skills** and **Jeffallan/claude-skills**: SKILL.md descriptions that say
  what and when; short skills with details loaded on demand.
- **Claude Code docs** (code.claude.com): subagent frontmatter (`model`, `effort`,
  `skills`, `disallowedTools`, `maxTurns`), hook input fields (`agent_type`), and
  `permissionDecision: "deny"`.
