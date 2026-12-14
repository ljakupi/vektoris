---
name: golden-testing
description: How Vektoris tests rendered images — analytic pixel tests first, golden-image regression tests with vektoris_testkit::assert_golden and tolerances, candidate files, and the human-only approval flow. Use when writing, implementing or reviewing any test that checks rendered output.
---

# Golden-image testing in Vektoris

## Two layers
1. **Analytic tests prove acceptance criteria** and pass automatically: pixel probes
   (colour at a pixel ± tolerance), silhouette bounding boxes compared with
   `Camera::project` of the geometry, coverage counts (share of non-background pixels),
   occlusion (which colour wins at a pixel), determinism (render twice → identical bytes).
2. **Golden images catch regressions** in everything the analytic tests don't look at.
   They are compared with a tolerance against a human-approved reference.

Every golden test should sit next to analytic tests for the same scene.

## Writing a golden test
```rust
use vektoris_testkit::{assert_golden, Tolerance};
let image = render(...);                       // image::RgbaImage
assert_golden("phase1/box_flat", &image, Tolerance::RENDER);
```
- Names: lowercase `[a-z0-9_-]` segments separated by `/`, grouped by phase or feature.
- Reference: `tests/golden/<name>.png` (+ `<name>.meta.json` with OS, chip, wgpu version).
- `Tolerance::RENDER` = per-channel delta 2, at most 0.1 % differing pixels. Use
  `Tolerance::EXACT` for CPU-generated images. A looser tolerance needs a reason in the
  test and the issue.
- Keep images small (≤ 640×480) and scenes simple; fixed camera, lights and sizes.

## What happens on failure
- Missing reference → `GOLDEN MISSING`, candidate written to
  `target/golden-candidates/<name>.png`.
- Different size or pixels → `GOLDEN SIZE MISMATCH` / `GOLDEN MISMATCH`, candidate plus
  `<name>.diff.png` (differing pixels in red).
- A passing comparison deletes stale candidates.

## Approval (human only)
- **Agents never create, copy or edit files in `tests/golden/`** (a hook blocks it, and
  the immutability check rejects golden changes without a `Golden-Approved` trailer).
- The owner reviews candidates and runs `scripts/approve-golden.sh <name>...` in an
  interactive terminal; it commits with the trailer.
- Implementer: look at your candidates (the Read tool shows PNGs) and describe them in
  the GREEN report. Reviewer: judge whether they plausibly show what the test describes.
- Orchestrator only: `VEKTORIS_GOLDEN_PENDING=record` makes missing/mismatching goldens
  non-fatal so the rest of the gate can be checked. Never use it elsewhere.

## When a reference changes
A change that alters an approved image needs a reason in the PR and goes through owner
approval again; never "fix" a golden test by loosening its tolerance.

Influences: wgpu's `wgpu_test` image comparison (actual/difference files on failure) and
Vello's snapshot harness (opt-in updates, missing reference fails) — adapted so that a
missing reference always fails and only a human can approve.
