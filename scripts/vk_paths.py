"""Protected-path rules shared by the Claude Code guard hook (.claude/hooks/guard.py)
and the test-immutability check (scripts/check-test-immutability.py).

Paths are repository-relative with forward slashes. Patterns use glob syntax where
`*` matches within one path segment and `**/` matches zero or more directories.
"""

import re
import sys

sys.dont_write_bytecode = True

# Written only by the test writer in the RED step; immutable afterwards.
TEST_PATTERNS = [
    "tests/**",
    "crates/*/tests/**",
    "crates/*/src/**/tests.rs",
    "crates/*/src/**/tests/**",
    "crates/*/benches/**",
]

# Quality-gate and workflow configuration: no TDD role may change these.
CONFIG_PATTERNS = [
    "scripts/**",
    "clippy.toml",
    "rustfmt.toml",
    "rust-toolchain.toml",
    ".cargo/**",
    ".claude/**",
    "CLAUDE.md",
]

# Approved golden references: written only by scripts/approve-golden.sh (a human).
GOLDEN_PATTERNS = [
    "tests/golden/**/*.png",
    "tests/golden/**/*.meta.json",
]


def _to_regex(pattern: str) -> "re.Pattern[str]":
    out = ""
    i = 0
    while i < len(pattern):
        if pattern.startswith("**/", i):
            out += "(?:.*/)?"
            i += 3
        elif pattern.startswith("**", i):
            out += ".*"
            i += 2
        elif pattern[i] == "*":
            out += "[^/]*"
            i += 1
        elif pattern[i] == "?":
            out += "[^/]"
            i += 1
        else:
            out += re.escape(pattern[i])
            i += 1
    return re.compile("^" + out + "$")


_COMPILED = {
    "test": [_to_regex(p) for p in TEST_PATTERNS],
    "config": [_to_regex(p) for p in CONFIG_PATTERNS],
    "golden": [_to_regex(p) for p in GOLDEN_PATTERNS],
}


def classify(rel_path: str) -> set:
    """Return the protection classes ('test', 'config', 'golden') of a repo-relative path."""
    rel_path = rel_path.replace("\\", "/")
    while rel_path.startswith("./"):
        rel_path = rel_path[2:]
    return {name for name, regexes in _COMPILED.items() if any(r.match(rel_path) for r in regexes)}


# Root Cargo.toml tables that no TDD role may change (lint levels and build profiles).
PROTECTED_CARGO_TABLE_PREFIXES = ("workspace.lints", "profile")
