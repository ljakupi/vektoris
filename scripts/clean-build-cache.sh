#!/usr/bin/env bash
# Delete the shared Cargo build-dir used by all Vektoris worktrees
# (see .cargo/config.toml). Use this instead of `cargo clean`.
# Refuses while any cargo or rustc process is running.
set -euo pipefail
dir="${CARGO_HOME:-$HOME/.cargo}/build-cache/vektoris"
if pgrep -x cargo >/dev/null || pgrep -x rustc >/dev/null; then
  echo "refusing: cargo/rustc is running; another worktree may be building" >&2
  exit 1
fi
if [[ -d "$dir" ]]; then
  du -sh "$dir"
  rm -rf "$dir"
  echo "removed $dir"
else
  echo "nothing to clean at $dir"
fi
