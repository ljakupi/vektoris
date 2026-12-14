#!/usr/bin/env python3
"""Mechanical test-immutability check for the TDD workflow.

Usage: scripts/check-test-immutability.py <red-commit> [--repo <path>]

Compares <red-commit> (the test writer's RED commit) with HEAD and fails when:
  - <red-commit> is not an ancestor of HEAD (history rewritten below the tests);
  - any protected test path (see scripts/vk_paths.py) changed after RED;
  - any gate/workflow configuration path changed after RED;
  - a golden reference changed in a commit without a `Golden-Approved:` trailer
    (only scripts/approve-golden.sh, run by a human, writes that trailer);
  - the root Cargo.toml lint or profile tables changed.

Exit 0 = clean. Exit 1 = violation (printed as evidence). Exit 2 = usage/git error.
"""

import os
import sys as _sys

_sys.dont_write_bytecode = True
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import vk_paths  # noqa: E402


def git(repo, *args):
    return subprocess.run(["git", "-C", repo, *args], check=True, capture_output=True, text=True).stdout


def cargo_tables(text):
    """Map of protected root-Cargo.toml table name -> list of its lines."""
    tables, current = {}, None
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith("[") and stripped.endswith("]"):
            name = stripped.strip("[]").strip()
            current = name if name.startswith(vk_paths.PROTECTED_CARGO_TABLE_PREFIXES) else None
            if current:
                tables[current] = []
            continue
        if current and stripped and not stripped.startswith("#"):
            tables[current].append(stripped)
    return tables


def main():
    args = sys.argv[1:]
    repo = "."
    if "--repo" in args:
        i = args.index("--repo")
        repo = args[i + 1]
        del args[i : i + 2]
    if len(args) != 1:
        print(__doc__, file=sys.stderr)
        return 2
    red = args[0]
    try:
        red_sha = git(repo, "rev-parse", "--verify", red + "^{commit}").strip()
        if subprocess.run(["git", "-C", repo, "merge-base", "--is-ancestor", red_sha, "HEAD"]).returncode != 0:
            print(f"VIOLATION: RED commit {red_sha[:12]} is not an ancestor of HEAD (history rewritten).")
            return 1
        changed = git(repo, "diff", "--name-only", "--no-renames", red_sha, "HEAD").split()
    except subprocess.CalledProcessError as e:
        print(f"git error: {e.stderr.strip()}", file=sys.stderr)
        return 2

    violations = []
    for path in changed:
        classes = vk_paths.classify(path)
        if "golden" in classes:
            log = git(repo, "log", "--format=%H%x09%(trailers:key=Golden-Approved,valueonly,separator=%x2C)", f"{red_sha}..HEAD", "--", path)
            unapproved = [l.split("\t")[0][:12] for l in log.splitlines() if not l.split("\t", 1)[-1].strip()]
            if unapproved:
                violations.append(f"golden reference changed without human approval: {path} (commits {', '.join(unapproved)})")
        elif "test" in classes:
            violations.append(f"protected test path changed after RED: {path}")
        elif "config" in classes:
            violations.append(f"gate/workflow configuration changed: {path}")

    if "Cargo.toml" in changed:
        before = cargo_tables(git(repo, "show", f"{red_sha}:Cargo.toml"))
        after = cargo_tables(git(repo, "show", "HEAD:Cargo.toml"))
        if before != after:
            violations.append("root Cargo.toml lint/profile tables changed ([workspace.lints*] or [profile*])")

    if violations:
        print(f"TEST IMMUTABILITY VIOLATION (RED {red_sha[:12]} .. HEAD):")
        for v in violations:
            print(f"  - {v}")
        print("\nDiff of the offending paths:")
        offending = [p for p in changed if vk_paths.classify(p) or p == "Cargo.toml"]
        print(git(repo, "diff", "--stat", red_sha, "HEAD", "--", *offending))
        return 1
    print(f"OK: no protected paths changed since RED {red_sha[:12]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
