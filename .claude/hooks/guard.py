#!/usr/bin/env python3
"""PreToolUse guard for the Vektoris TDD workflow.

Configured in .claude/settings.json for Edit|Write|MultiEdit|NotebookEdit|Bash. Claude
Code passes the tool call as JSON on stdin, including `agent_type` when the call comes
from a subagent. The role decides what is allowed:

  everyone (incl. the main session):
    - never write golden references (tests/golden/**/*.png, *.meta.json)
    - never run `cargo clean`, scripts/approve-golden.sh, or force-push
  vektoris-test-writer:   no gate/workflow config; no push/merge/issue edits
  vektoris-implementer:   additionally no protected test paths (also via Bash write
                          commands), no VEKTORIS_GOLDEN_PENDING
  vektoris-reviewer:      no file writes, no git history changes

This hook is defence in depth. The mechanical guarantee is
scripts/check-test-immutability.py, which the orchestrator runs after every
implementer run and after every rebase.
"""

import json
import sys as _sys

_sys.dont_write_bytecode = True
import os
import re
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "scripts"))

ROLES = {
    "vektoris-test-writer": "test-writer",
    "vektoris-implementer": "implementer",
    "vektoris-reviewer": "reviewer",
}
TDD_ROLES = set(ROLES.values())
WRITE_TOOLS = {"Edit", "Write", "MultiEdit", "NotebookEdit"}

# Shell constructs that modify files or git state.
WRITE_OPS = re.compile(
    r"(\bsed\s+(-[a-zA-Z]*i|--in-place)|\bperl\s+-[a-zA-Z]*i|(^|[^0-9&])>>?|\btee\b|\bmv\b|\brm\b|\bcp\b|\brsync\b|"
    r"\btruncate\b|\bdd\b|\bln\b|\binstall\b|\bpatch\b|\bgit\s+(checkout|restore|rm|mv|apply|stash|reset|clean|am|cherry-pick|revert)\b|"
    r"\b(python3?|ruby|node|perl)\b)"
)
# Mentions of protected test locations in a shell command.
TEST_PATH_MENTION = re.compile(r"(^|[\s'\"=:/(])(tests/|tests\.rs\b|benches/|[\w.-]+/tests/)")
CONFIG_PATH_MENTION = re.compile(
    r"(scripts/|clippy\.toml|rustfmt\.toml|rust-toolchain\.toml|\.cargo/|\.claude/|CLAUDE\.md)"
)
GOLDEN_MENTION = re.compile(r"tests/golden/")
# Start of a simple command: line start, or after ; & | ( or $( (optionally after
# VAR=value assignments), so words inside quoted text or heredocs do not count.
CMD_START = r"(?m)(?:^|[;&|(]|\$\()\s*(?:\w+=\S*\s+)*"


def respond_deny(reason):
    print(json.dumps({
        "hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "deny",
            "permissionDecisionReason": reason,
        }
    }))
    sys.exit(0)


def repo_relative(path, cwd):
    """Path relative to the git checkout (worktree) containing it, or None."""
    if not os.path.isabs(path):
        path = os.path.join(cwd, path)
    path = os.path.normpath(path)
    d = os.path.dirname(path)
    while True:
        if os.path.exists(os.path.join(d, ".git")):
            return os.path.relpath(path, d).replace(os.sep, "/")
        parent = os.path.dirname(d)
        if parent == d:
            return None
        d = parent


def check_write(role, rel):
    import vk_paths

    classes = vk_paths.classify(rel)
    if "golden" in classes:
        respond_deny(
            f"BLOCKED: {rel} is a golden reference. Golden references are approved by a human only "
            "(scripts/approve-golden.sh in a terminal). A failing golden test writes its candidate to "
            "target/golden-candidates/ automatically; leave it there."
        )
    if role == "reviewer":
        respond_deny("BLOCKED: the reviewer does not modify files. Report findings in your verdict instead.")
    if role in TDD_ROLES and "config" in classes:
        respond_deny(
            f"BLOCKED: {rel} is gate/workflow configuration (scripts, lint/format config, toolchain, "
            ".cargo, .claude, CLAUDE.md). TDD roles may not change it. If it must change, stop and say why."
        )
    if role == "implementer" and "test" in classes:
        respond_deny(
            f"BLOCKED (test immutability): {rel} is a protected test path. The implementer must never edit, "
            "delete, weaken or skip tests. If you believe a test is wrong, stop and report TEST_BUG with the "
            "test name, the acceptance criterion, and evidence."
        )


def check_bash(role, command):
    # Issue worktrees live under .claude/worktrees/<name>; that prefix is not a config path.
    command = re.sub(r"\.claude/worktrees/[\w.-]+", "<worktree>", command)
    if re.search(CMD_START + r"cargo\s+(\+\S+\s+)?clean\b", command):
        respond_deny("BLOCKED: never run `cargo clean`; it wipes the build cache shared by all worktrees. "
                     "Ask the human to run scripts/clean-build-cache.sh if really needed.")
    if re.search(CMD_START + r"(\S*/)?approve-golden\.sh(?!\s+--list)", command):
        respond_deny("BLOCKED: golden references are approved by a human only.")
    if re.search(r"\bgit\s+push\b.*(\s--force\b|\s-f\b|\s--force-with-lease\b|\s\+\S)", command):
        respond_deny("BLOCKED: force-push is never allowed.")
    if role not in TDD_ROLES:
        return
    if re.search(r"\bgit\s+push\b|\bgh\s+pr\s+(create|merge|close|edit)\b|\bgh\s+issue\s+(close|edit|comment|create)\b|"
                 r"\bgit\s+(worktree|rebase|branch\s+-[dD])\b", command):
        respond_deny("BLOCKED: only the implement-issue orchestrator pushes, rebases, merges, manages "
                     "worktrees and edits GitHub issues. Finish your role and report.")
    if "VEKTORIS_GOLDEN_PENDING" in command:
        respond_deny("BLOCKED: VEKTORIS_GOLDEN_PENDING is reserved for the orchestrator.")
    writes = bool(WRITE_OPS.search(command))
    if writes and GOLDEN_MENTION.search(command):
        respond_deny("BLOCKED: shell command would modify golden references (human only).")
    if writes and CONFIG_PATH_MENTION.search(command) and not re.match(r"^\s*(cd\s+\S+\s*&&\s*)?scripts/(gate\.sh|check-test-immutability\.py)", command):
        respond_deny("BLOCKED: shell command appears to modify gate/workflow configuration.")
    if role == "implementer" and writes and TEST_PATH_MENTION.search(command):
        respond_deny(
            "BLOCKED (test immutability): this shell command appears to modify a protected test path. "
            "The implementer must never edit, delete, weaken or skip tests. If a test is wrong, stop and "
            "report TEST_BUG with evidence. (If this is a false positive, rephrase the command so it does "
            "not write near test paths, e.g. redirect logs to the scratchpad.)"
        )
    if role == "reviewer" and re.search(r"\bgit\s+(commit|add|checkout|restore|reset|stash|apply|cherry-pick|revert|am)\b", command):
        respond_deny("BLOCKED: the reviewer does not change the branch.")


def main():
    data = json.load(sys.stdin)
    agent_type = data.get("agent_type") or ""
    role = ROLES.get(agent_type, "main" if not agent_type else "other")
    try:
        tool = data.get("tool_name", "")
        tool_input = data.get("tool_input") or {}
        cwd = data.get("cwd") or os.getcwd()
        if tool in WRITE_TOOLS:
            path = tool_input.get("file_path") or tool_input.get("notebook_path")
            if path:
                rel = repo_relative(path, cwd)
                if rel is not None:
                    check_write(role, rel)
        elif tool == "Bash":
            check_bash(role, tool_input.get("command", ""))
    except SystemExit:
        raise
    except Exception as exc:
        # Fail closed for the TDD roles, open for everyone else.
        if role in TDD_ROLES:
            respond_deny(f"guard hook error ({exc!r}); blocked to be safe. Report this to the orchestrator.")
    sys.exit(0)


if __name__ == "__main__":
    main()
