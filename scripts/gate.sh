#!/usr/bin/env bash
# The local quality gate. Exit status 0 is the definition of "passing".
# There is no CI: this script is the only protection for `main`.
#
# Usage: scripts/gate.sh
set -euo pipefail
cd "$(dirname "$0")/.."

start=$(date +%s)
step() { printf '\n==> %s\n' "$*"; }

step "format (cargo fmt --check)"
cargo fmt --all --check

step "lint (clippy, warnings are errors)"
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings

step "tests (unit, integration, doc, golden)"
cargo test --workspace --all-features --locked

step "docs (rustdoc, warnings are errors)"
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps --locked --quiet

printf '\nGATE PASSED in %ss\n' "$(( $(date +%s) - start ))"
