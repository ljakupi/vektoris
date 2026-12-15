# Vektoris — Project Plan (reviewed)

**An AI-first, headless 3D composition, animation and previz library in Rust + `wgpu`.**

This is the reviewed version of the original plan (December 2026). It is the current
design, not fixed truth: issues may refine it, and a change of design lands here in the
same pull request. Section 11 lists what changed in the review.

---

## 1. What Vektoris is

Vektoris lets AI agents assemble 3D scenes from existing assets, animate them, direct a
virtual camera, and render blockout-quality video and stills. Agents drive it through a
declarative shot file, not through code or a GUI.

It covers two steps of a larger AI video pipeline (the pipeline itself is a separate
project):

- **Scene composition:** place assets, characters, lights.
- **Animation and cinematography:** motion clips, camera moves, timing.

### Core principles

1. **Composition over creation.** Vektoris does not model a chair. It finds a chair in
   its catalog, places it, scales it and lights it.
2. **Blockout fidelity.** Every surface is replaced by a downstream video model. Vektoris
   needs correct shape, proportion, position, motion and camera; not realistic materials,
   textures or detailed meshes.
3. **Declarative and stateless.** One shot file in, one result out. No hidden scene state.
4. **Checked before rendered.** Spatial validators report mistakes as structured
   diagnostics with stable codes and a plain-text explanation an agent can act on.
5. **Open assets only.** Everything bundled or downloaded is CC0 or similarly free to use
   and redistribute, with its license recorded.
6. **Deterministic.** The same shot file gives the same scene evaluation and the same
   diagnostics on every run (bit-exact). Renders are compared with a tolerance.

### Non-goals

- Mesh modelling, sculpting, UV editing, texturing, rigging tools.
- Realistic rendering (PBR accuracy, global illumination, hair, cloth).
- Story writing, reference image generation, video model integration.
- Any GUI.

---

## 2. Architecture

```
shot file (JSON/RON)
      │
      ▼
 [schema]   parse + type validation ───────────────► schema errors with field paths
      │
      ▼
 [assets]   resolve catalog IDs / glTF paths ──────► missing? structured "asset request"
      │
      ▼
 [scene]    build scene graph, evaluate timeline at time t
      │
      ▼
 [validate] spatial checks (parry3d) ──────────────► diagnostics (code, severity, objects, time range, fix)
      │
      ▼
 [render]   wgpu headless ─────────────────────────► stills, contact sheet, PNG frames, MP4, depth
```

Every stage returns structured results, so an agent can stop after validation or after
preview stills without paying for a full render.

---

## 3. Crates and boundaries

The dependency graph is layered and acyclic. Arrows mean "depends on".

```
vektoris-core      ← glam 0.33, serde, thiserror
vektoris-schema    → core            (+ serde_json, ron, schemars, serde_path_to_error)
vektoris-assets    → core            (+ gltf, sha2; network only behind feature `fetch`)
vektoris-anim      → core
vektoris-camera    → core
vektoris-scene     → core, schema, assets, anim, camera
vektoris-validate  → core, scene, camera (+ parry3d)
vektoris-render    → core, scene, camera (+ wgpu, pollster, bytemuck, image)
vektoris           → all library crates (+ image, thiserror)  (public facade, re-exports)
vektoris-cli       → vektoris        (+ clap, anyhow, serde, serde_json)  binary `vektoris`
vektoris-mcp       → vektoris        (+ rmcp, tokio, anyhow) binary `vektoris-mcp`
vektoris-testkit   ← image, serde, serde_json, thiserror (dev-dependency only: golden images, fixture paths)
tests/ (vektoris-tests)              workspace-level tests and test data
```

Rules:

- **Data types live low.** CPU mesh, bounding box, transform, colour and ID types are in
  `core`, so `assets` can produce meshes that `scene`, `validate` and `render` consume
  without depending on each other.
- **Heavy dependencies stay in one crate each:** `wgpu` in render, `parry3d` in
  validate, `gltf` in assets, `tokio`/`rmcp` in mcp.
- **No network outside `vektoris-assets` with feature `fetch`.** Render, validate and
  scene never enable it, so "no network during rendering" holds at build time.
- **Schema types are plain data** (arrays of `f32`, strings, enums). Conversion into
  `glam` types happens in `scene`. This keeps the JSON Schema clean.
- `validate → camera` is an owner decision (2026-12-15, #25): the framing validator
  projects through `vektoris_camera::Camera`. Layering is unchanged, since validate
  already reached camera through scene.
- These rules are enforced by `tests/boundaries.rs`.

### Library versions (verified December 2026)

| Crate | Version | Note |
|---|---|---|
| Rust toolchain | 1.100.1 | pinned in `rust-toolchain.toml`; `image` and `rmcp` need ≥ 1.88, Cargo `build-dir` ≥ 1.91 |
| wgpu | 31.0.1 | API changes between majors: check docs.rs for 31 before writing code |
| glam | 0.33.12 | not 0.34: parry3d 0.31 uses glam 0.33 via glamx 0.3 |
| parry3d | 0.31.1 | |
| gltf | 1.4.1 | stable; no Draco/meshopt (not used by our sources) |
| serde / serde_json / ron | 1.0.230 / 1.0.157 / 0.12.3 | |
| schemars | 1.2.3 | |
| image | 0.25.10 | PNG only |
| clap | 4.6.10 | |
| rmcp | 3.14.0 | official Rust MCP SDK; features `server`, `transport-io`, `macros`, `schemars` |
| tokio | 1.54.2 | mcp crate only |

---

## 4. Conventions (fixed in `vektoris-core`)

Full text: [`docs/conventions.md`](conventions.md). Summary:

- **Space:** right-handed, **Y up**, **metres**, same as glTF. Ground plane is `y = 0`.
- **Facing:** assets and characters face **+Z** (glTF convention). A camera looks down its
  local **−Z**.
- **Placement:** an object's `position_m` places its **ground point** (catalog-recorded
  point on the bottom of the bounding box), not its mesh origin.
- **Rotation:** `yaw_deg` (rotation about +Y, counter-clockwise seen from above) for the
  common case; `rotation_deg: [x, y, z]` intrinsic X→Y→Z Euler angles in degrees for the
  general case. Internally quaternions.
- **Time:** seconds (`f64` for absolute time). Frame `n` is shown at `t = n / fps`. `fps`
  is an integer; `duration_s × fps` must be a whole number of frames. A shot has frames
  `0 .. duration_s × fps` (end exclusive).
- **Units in names:** every number with a unit carries it as a suffix: `_m`, `_s`, `_deg`,
  `_mm`, `_px`. Unitless values (ratios, counts, fps) have no suffix.
- **Colour:** shading in linear space; output PNG/MP4 in sRGB. Colours in files are sRGB
  hex strings (`"#c8b8a0"`).
- **Camera:** physical lens: `focal_length_mm`, `sensor_mm: [w, h]` (default 36×24),
  horizontal sensor fit to the output aspect ratio.
- **IDs:** object IDs in a shot are `snake_case`; catalog IDs are
  `catalog:<category>/<name>`; file references are `file:<path>` relative to the shot file.

---

## 5. Components

### 5.1 Asset catalog

- **Sources:** Kenney and Quaternius kits (CC0), **free editions only**. If a paid pack
  becomes necessary, the agent recommends it to the project owner, who buys, downloads
  and stages it.
- **Intake:** a human downloads source packs into the gitignored `catalog/staging/`;
  agents normalise, hash and catalog them. Agents never scrape itch.io, Patreon or
  similar sites.
- **Distribution:** a small **core set** is committed in `catalog/core/` (plain git, no
  LFS, budget 40 MB enforced by a test) so Vektoris works offline: mannequin, basic
  furniture and street props, starter clips. The **full catalog** is published as
  hash-pinned release assets of this repository under `catalog-v<N>` tags, and downloads
  on first use to the user cache directory.
- **Catalog index (`catalog/index.json`):** ID, kind, tags, description, source file and
  location (bundled or downloaded), normalisation (scale, up and forward axes, offset;
  the ground point ends at the origin), real-world dimensions, license (with author,
  source and source URL), content hash (SHA-256) and hash-pinned dependency files. Seat
  anchors for seats are planned (Phase 4).
- **Search:** deterministic token and tag scoring over ID, tags and description; filters
  by category; ranked results with dimensions. No embeddings in v1.
- **Asset requests:** when nothing fits, a structured "asset missing" result with
  candidates. Downloads happen only after the caller approves, only from
  `catalog/registries.json`, and are hash-checked.
- **No network during rendering.** A shot renders only from local, hashed assets.
- **Normalisation on import:** metres, Y-up, +Z forward, ground point at origin,
  materials reduced to flat blockout colours. Each source has a recorded scale rule.

### 5.2 glTF import

- Load `.glb` / `.gltf`: meshes, node hierarchy, skins, animations, base colours.
- Any glTF file can be used directly (`file:`) or registered into the catalog.
- Ignored on purpose: textures, normal maps, extensions with no effect on blockout.
- Conformance against a subset of the Khronos glTF sample assets whose licenses allow
  redistribution (license recorded per file in `tests/conformance/`).

### 5.3 Characters

- **Standard skeleton:** the Quaternius universal humanoid rig (65 joints, `root` to
  `ball_leaf_*`, library rest pose as the reference). Every catalog character and motion
  clip uses it. **Verified** (spike #24, `docs/spikes/quaternius-skeleton.md`): bone names,
  hierarchy and joint order are identical across all characters and clips, so clips bind by
  joint name with no bone mapping. The rest pose is **not** shared (proportions differ by
  up to 0.16 m, world rest rotations by up to 14 degrees), so a clip is applied through a
  light pose adaptation: constant translation and scale channels are dropped (stripping
  them from the clip files at ingestion is approved; rotations, pelvis translation and the
  RM root translation where used are kept), pelvis translation is scaled by hip height,
  rotations optionally as deltas from the library rest. There is no IK retargeting.
- **Catalog characters:** Quaternius Universal Base Characters (free edition), clay
  shading: one adult male and one adult female (Superhero Male/Female). Teen and child
  are uniform scale presets of these; there is no dedicated child body.
- **Built-in mannequin:** the neutral mesh from the Universal Animation Library on the
  standard skeleton, always available as the fallback. Its rest pose is the clip
  reference.
- Characters with other skeletons are static props until mapped to the standard.
- Out of scope for v1: faces, fingers, clothing, hair, non-humanoid rigs.

### 5.4 Primitives and proxies

- Boxes, planes, cylinders, spheres, capsules, wedges, stairs.
- Generators: room (walls, floor, door and window openings), ground plane, terrain patch.
- Stand-ins, not a modelling system.

### 5.5 Motion

- Clip library: free editions of Quaternius' Universal Animation Library 1 and 2, tagged
  in the catalog.
- Playback with speed, looping, trimming and cross-fade blending.
- **Path following:** a character walks a path at clip speed with low foot slide.
- **Interactions:** clips such as `sit` need a target. v1 uses catalog seat anchors
  (`"seat": "<object id>"`) that align the character to the anchor.
- Object animation: keyframed position, rotation, scale and visibility with easing.
- Everyday actions the libraries lack are recorded as catalog gaps.
- Default behaviour: outside any action, a character holds an idle pose.
- Out of scope for v1: IK, physics, facial animation.

### 5.6 Camera and lighting

- **Lens model (Phase 1):** `focal_length_mm`, `sensor_mm`, sensor fit, near/far,
  look-at. Aperture and focus distance are recorded (for downstream depth-of-field
  prompts) but not rendered.
- **Moves (Phase 5):** static, pan, tilt, dolly, truck, orbit, crane, handheld shake.
  `look_at` (a point or an object ID) overrides the move's orientation when present.
- **Framing helpers:** "medium shot of `hero`", "two-shot of `hero` and `guide`" resolve
  to a camera position.
- **Lights:** directional, point, spot, ambient; named presets (`day_exterior`,
  `day_interior`, `night_interior`, `three_point`).

### 5.7 Timeline

- The unit of work is a **shot**: fixed duration, integer fps, time in seconds.
- A **sequence** file lists shots and shared definitions (cast, set, base lighting).

### 5.8 Renderer (`wgpu`, headless)

- **Previz pass:** flat or clay shading, soft shadows (shadow map + PCF), clear
  silhouettes.
- **Preview stills:** camera view at chosen times, top-down plan, side elevation,
  combined into one contact sheet with captions, object labels and a camera marker on
  plan and elevation (#32, #100, `vektoris preview` #34). Preview does not run the
  validators (owner decision, 2026-12-15). Plan and elevation cut away room walls and
  ceilings that face the viewer (role tags from the room generator); camera views are
  unchanged. Scenes are static in Phase 3, so every chosen
  time shows the same scene; the times become meaningful with motion in Phase 4.
- **Optional depth pass** (linear metres, 16-bit PNG).
- **Output:** PNG frames always. With `ffmpeg` on the PATH, also MP4 (H.264). Without it
  the frames are the deliverable and the result says so.

### 5.9 Spatial validators

Run before rendering. Each diagnostic has a stable `code`, `severity`
(`error`/`warning`/`info`), object IDs, time range, a message, a suggested fix and
numeric details, as JSON and as text.

**Time ranges.** Scenes are static in Phase 3, so the validators check one evaluated
scene and every diagnostic covers the whole shot, `[0, duration_s)`. Time ranges
shorter than the shot become meaningful with motion in Phase 4 (per-frame evaluation).

- **Framing:** required subjects in frame and not cropped. The subjects are the shot's
  `require_in_frame` list (planned in Phase 3, #97); omitted means an empty list, so
  nothing is checked unless the agent names subjects.
- **Camera clearance:** the camera is not inside, below or too close to geometry. Phase 3
  checks the one static camera position; camera paths are checked with camera moves
  (Phase 5).
- **Line of sight:** required subjects (`require_in_frame`) not hidden behind other
  objects.
- **Ground contact:** nothing floating or sunk.
- **Interpenetration:** objects and characters do not overlap.
- **Scale sanity:** the height of each catalog object is checked against a reference
  height table per class (chair, door, person, …), and catalog scale factors far from 1
  are reported (#31). Catalog sizes are already real-world, so a check of world size
  against `dimensions_m × scale` would always pass and is not done.
- **Motion sanity (Phase 4):** walking speed matches clip, no teleporting.

### 5.10 Agent interface

- **CLI:** `validate`, `preview`, `render`, `assets search`, `assets fetch`, `schema`.
- **MCP server** exposing the same operations as tools.
- **JSON Schema** generated from the Rust types into `docs/schema/`.
- **Agent guide** (`docs/agent-guide.md`): grows with every issue; every example in it is
  validated by a test.

---

## 6. Shot file sketch

The exact, current fields are documented in `docs/agent-guide.md` §4 and in the JSON
Schema (`docs/schema/shot.schema.json`). A static shot in the merged schema (the catalog
IDs are examples):

```json
{
  "shot": "s03_kitchen_entry",
  "duration_s": 6.0,
  "fps": 24,
  "output": { "width_px": 1280, "height_px": 720 },
  "set": [
    { "id": "room", "generator": "room", "size_m": [5.0, 2.7, 4.0] },
    { "id": "table", "asset": "catalog:furniture/table_dining_01", "position_m": [1.2, 0.0, 0.5], "yaw_deg": 90 },
    { "id": "chair_1", "asset": "catalog:furniture/chair_wood_01", "position_m": [0.6, 0.0, 0.5], "yaw_deg": 90 }
  ],
  "cast": [
    { "id": "hero", "asset": "catalog:characters/regular_female", "position_m": [-2.0, 0.0, 1.5] }
  ],
  "camera": {
    "position_m": [2.0, 1.5, 1.6],
    "look_at": "hero",
    "focal_length_mm": 35
  }
}
```

`look_at` is an object ID (`"hero"`) or a point `[x, y, z]` in metres. Omitted
`lighting` means the default rig; `lighting` takes `ambient` and `lights` (directional).

Planned additions, illustrative (not accepted by the schema yet; unknown fields are
rejected):

```json
{
  "require_in_frame": ["hero"],
  "actions": [
    { "who": "hero", "clip": "walk", "path_m": [[-2.0, 0.0, 1.5], [0.6, 0.0, 0.8]], "from_s": 0, "to_s": 4 },
    { "who": "hero", "clip": "sit", "seat": "chair_1", "from_s": 4, "to_s": 6 }
  ],
  "camera": {
    "move": { "type": "dolly", "from_m": [2.0, 1.5, 1.6], "to_m": [1.5, 1.4, 1.2] },
    "look_at": "hero",
    "focal_length_mm": 35
  },
  "lighting": { "preset": "day_interior" }
}
```

- `require_in_frame` (Phase 3, #97): IDs of set or cast objects that framing and line of
  sight check. Optional; omitted means an empty list.
- `actions` (Phase 4): clips, paths and seat anchors.
- `camera.move` (Phase 5): replaces `position_m`; `look_at` overrides the move's
  orientation when present.
- `lighting.preset` (Phase 5): named light presets.

---

## 7. Testing strategy

A renderer fails silently, so tests are written first (TDD) and land with each feature.

- **Analytic render tests** prove acceptance criteria automatically: pixel probes
  (colour at a pixel), silhouette bounds, coverage counts, depth values.
- **Golden images** (`tests/golden/`) are the regression layer, compared with
  `vektoris_testkit::assert_golden` and a tolerance. They are generated on the reference
  machine (MacBook Air M2, Metal); each reference records OS, chip and wgpu version.
  **A new or changed reference is never accepted automatically**: the issue stops for
  human review (`scripts/approve-golden.sh`, interactive terminal only).
- **glTF conformance** against redistributable Khronos sample assets.
- **Ground truth against Blender (Phase 5):** a headless Blender script projects known 3D
  points through an equivalent camera; projected pixel positions and depths must match
  ours numerically. Skipped when Blender is not installed.
- **Validator tests:** each validator has known-bad scenes with expected diagnostics.
- **Determinism tests:** same shot → same scene evaluation and diagnostics (bit-exact).
- **Catalog tests:** every entry loads, has a license, matches its hash, and its recorded
  dimensions match its geometry; core set within budget.
- **Documentation tests:** every shot/sequence example in the docs parses and validates.
- **Boundary tests:** crate dependencies follow section 3.
- **No CI.** `scripts/gate.sh` (format, clippy with warnings as errors, all tests, rustdoc)
  is the definition of passing and runs locally before every merge.

---

## 8. Success metrics (library level)

- Share of agent-written shot files that pass schema and validators on the first try.
- Average agent iterations until a shot passes validation.
- Share of asset searches answered from the local catalog.
- Time from shot file to preview stills, and to full previz video.
- Zero golden-image and conformance regressions.

The first two need an LLM evaluation harness (Phase 6).

---

## 9. Roadmap

| Phase | Deliverables | Done when |
|---|---|---|
| 1. Foundations | Core conventions and types (units, transforms, CPU mesh, AABB); lens model and look-at camera; headless `wgpu` device and offscreen target with readback; glTF static meshes with hierarchy and base colours; flat/clay shading with directional + ambient light; PNG output; conformance sample set | Sample glTF scenes render and match approved references |
| 2. Schema and catalog | Shot schema (JSON and RON) with field-path errors; JSON Schema export; catalog index, search, normalisation rules; core set from Kenney (and Quaternius props); primitives; room generator; scene builder (shot → scene); still rendering from a shot; docs examples validated against the schema; end-to-end test harness; skeleton compatibility spike | A static scene is composed from a shot file using catalog IDs only and renders |
| 3. Validators and previews | Diagnostics model; `require_in_frame` shot field; framing, clearance, line-of-sight, ground-contact, interpenetration and scale validators on `parry3d`; `validate_shot` and the validator case harness; orthographic plan and elevation views; contact sheets (camera, plan, elevation); CLI `validate`, `preview`, `schema`. Scenes are static, so diagnostics cover the whole shot | Known-bad scenes produce the expected diagnostics |
| 4. Characters and motion | Standard rig, skinning, base characters, mannequin, clip playback, blending, path following, seat anchors, motion-sanity validator; validators extended to skinned characters; per-frame evaluation, so diagnostics get time ranges shorter than the shot | A character walks a path and sits, with no visible skinning errors |
| 5. Camera, lighting, video | Camera moves, framing helpers, light presets, shadows, `ffmpeg` encoding, depth pass, Blender numeric ground truth, CLI `render` | A full animated shot renders to video and matches the Blender ground truth |
| 6. Agent interface | MCP server, full-catalog release and first-use download, asset request and approval flow, sequence files, LLM evaluation harness, agent-guide completeness | An LLM composes and renders a three-shot sequence using only the guide |

---

## 10. Decisions

| Topic | Decision |
|---|---|
| License | `MIT OR Apache-2.0` for code; assets keep their own (CC0) licenses |
| Repository | Public: github.com/ljakupi/vektoris; squash merges into `main` |
| Toolchain | Rust 1.100.1 pinned; edition 2024 |
| Standard skeleton | Quaternius universal humanoid rig (verify in Phase 2 spike) |
| Asset sources | Kenney and Quaternius, CC0, free editions only; paid packs only on owner purchase |
| Asset intake | Human downloads into `catalog/staging/`; agents process |
| Asset mirror | Release assets of this repo, `catalog-v<N>` tags, SHA-256 pinned |
| Core set | Plain git, ≤ 40 MB |
| Missing assets | Structured request, caller approval, allowlisted registries, hash-pinned |
| Fallback character | Built-in clay mannequin on the standard skeleton |
| Video | PNG frames always; MP4 through `ffmpeg` when installed |
| Collision queries | `parry3d` (shares glam 0.33) |
| Validate → camera | Allowed (2026-12-15): `validate → core, scene, camera (+ parry3d)` |
| Required subjects | `require_in_frame`, default empty: framing and line of sight check only listed IDs (2026-12-15) |
| Phase 3 time ranges | Static scenes: diagnostics cover the whole shot; shorter ranges with motion in Phase 4 (2026-12-15) |
| Preview | `vektoris preview` does not run the validators (2026-12-15) |
| Golden images | Reference machine only; human approval; issue pauses before merge |
| CI | None; `scripts/gate.sh` locally |
| Parallel development | At most 2 issues at once; one `target/` per worktree (a shared `build-dir` served stale binaries) |
| Agent models | Test writer Opus 5.5, implementer Sonnet 5.5, reviewer Opus 5.5, orchestrator Opus 5.5; all medium effort |

### Known gaps to track

- No dedicated teen or child body: v1 has one adult male and one adult female, with teen
  and child as uniform scale presets.
- Clip libraries are game-oriented; everyday actions are thin.
- Part of each Quaternius pack is in a paid edition (excluded for now).
- No non-humanoid characters in v1.
- Golden references are tied to one machine; a new machine or a major wgpu/macOS update
  may require re-approval.

---

## 11. Changes from the original plan

- Dropped "CI on a software GPU backend": there is no CI, and wgpu has no practical
  software rasteriser on macOS. Golden images are machine-specific instead.
- Added an explicit crate dependency graph; mesh and geometry data types moved to `core`.
- Root `tests/` is a workspace package (`vektoris-tests`); added `vektoris-testkit`.
- Lens model and look-at camera moved from Phase 5 to Phase 1 (rendering and the framing
  validator need them); motion sanity moved from Phase 3 to Phase 4.
- Schema conventions made explicit: unit suffixes, rotation, facing, ground-point
  placement, frame timing, output resolution, colour space, `look_at`.
- Seat anchors added for interaction clips such as `sit`.
- Diagnostics get stable codes and JSON output.
- Network access confined to `vektoris-assets` feature `fetch`.
- Blender ground truth is a numeric projection comparison, not an image comparison.
- Asset mirror, intake and paid-pack policy decided; LLM evaluation harness added to
  Phase 6; skeleton compatibility spike added to Phase 2.
