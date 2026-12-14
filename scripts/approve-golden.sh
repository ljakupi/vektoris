#!/usr/bin/env bash
# Approve golden-image candidates as references. HUMAN USE ONLY.
#
# Usage (in a normal terminal, not through an agent):
#   scripts/approve-golden.sh <name> [<name>...]     e.g. phase1/flat_cube
#   scripts/approve-golden.sh --list                  show pending candidates
#
# For each name: opens the reference (if any), the candidate and the diff in Preview,
# asks for confirmation, then copies the candidate to tests/golden/<name>.png, records
# the machine it was produced on in tests/golden/<name>.meta.json, and commits the
# approved files with a `Golden-Approved: <names>` trailer. The trailer is what the
# test-immutability check accepts as human approval; agents never write it.
#
# Run it in the checkout (or issue worktree) that produced the candidates.
set -euo pipefail
cd "$(dirname "$0")/.."

target="${CARGO_TARGET_DIR:-target}"
candidates="$target/golden-candidates"

if [[ "${1:-}" == "--list" ]]; then
  find "$candidates" -name '*.png' ! -name '*.diff.png' 2>/dev/null \
    | sed "s|^$candidates/||; s|\.png$||" | sort
  exit 0
fi

if [[ $# -eq 0 ]]; then
  echo "usage: $0 <name> [<name>...] | --list" >&2
  exit 2
fi

if [[ ! -t 0 || ! -t 1 ]]; then
  echo "refusing: approve-golden.sh needs an interactive terminal. Golden references are approved by a human only." >&2
  exit 3
fi

os="$(sw_vers -productName) $(sw_vers -productVersion) ($(sw_vers -buildVersion))"
chip="$(sysctl -n machdep.cpu.brand_string)"
wgpu_version="$(awk '/^name = "wgpu"$/{getline; gsub(/version = |"/,""); print; exit}' Cargo.lock)"
commit="$(git rev-parse --short HEAD)"

approved=()
for name in "$@"; do
  candidate="$candidates/$name.png"
  diff="$candidates/$name.diff.png"
  reference="tests/golden/$name.png"
  if [[ ! -f "$candidate" ]]; then
    echo "no candidate for '$name' at $candidate (run scripts/gate.sh first)" >&2
    exit 1
  fi
  files=("$candidate")
  [[ -f "$reference" ]] && files=("$reference" "${files[@]}")
  [[ -f "$diff" ]] && files+=("$diff")
  open -a Preview "${files[@]}"
  if [[ -f "$reference" ]]; then
    echo "'$name': REPLACE existing reference? Shown: reference, candidate, diff."
  else
    echo "'$name': ACCEPT new reference? Shown: candidate."
  fi
  read -r -p "Type the name to approve, anything else to skip: " answer
  if [[ "$answer" != "$name" ]]; then
    echo "skipped $name"
    continue
  fi
  mkdir -p "$(dirname "$reference")"
  cp "$candidate" "$reference"
  cat > "tests/golden/$name.meta.json" <<META
{
  "name": "$name",
  "approved_at": "$(date -u +%Y-%m-%dT%H:%M:%SZ)",
  "os": "$os",
  "chip": "$chip",
  "wgpu": "$wgpu_version",
  "commit": "$commit"
}
META
  rm -f "$candidate" "$diff"
  approved+=("$name")
  echo "approved $name -> $reference"
done

if [[ ${#approved[@]} -eq 0 ]]; then
  echo "nothing approved"
  exit 0
fi
read -r -p "Why are these references new or changed? (one line for the commit message): " why
for name in "${approved[@]}"; do
  git add "tests/golden/$name.png" "tests/golden/$name.meta.json"
done
names="$(IFS=,; echo "${approved[*]}")"
git commit -q -m "Approve golden references: ${names}" -m "${why:-no reason given}" --trailer "Golden-Approved: ${names}"
echo "committed: $(git log -1 --format='%h %s')"
