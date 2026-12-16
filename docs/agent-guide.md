# Vektoris agent guide

How to use Vektoris, written for AI agents. Read this document and nothing else to
compose, check and render shots.

> **Status (December 2026): early development.** Sections marked *Not yet available*
> describe features that do not exist yet; their issue number says where they are being
> built. Do not use fields or commands from those sections.

## Contents

1. [What Vektoris does](#1-what-vektoris-does)
2. [Workflow](#2-workflow)
3. [Conventions](#3-conventions)
4. [Shot files](#4-shot-files)
5. [Sequence files](#5-sequence-files)
6. [Asset catalog](#6-asset-catalog)
7. [Asset requests](#7-asset-requests)
8. [Errors and validators](#8-errors-and-validators)
9. [Command-line interface](#9-command-line-interface)
10. [MCP tools](#10-mcp-tools)
11. [Worked examples](#11-worked-examples)
12. [Limits and known gaps](#12-limits-and-known-gaps)

---

## 1. What Vektoris does

Vektoris turns a declarative **shot file** into a 3D previz: it assembles a scene from
pre-made, openly licensed (CC0) assets, places characters and props, animates them,
points a virtual camera, checks the scene for spatial mistakes, and renders
blockout-quality stills and video.

The renders are **reference material for downstream video models**: shape, proportion,
position, motion and camera are accurate; surfaces are flat colours on purpose.

Vektoris does **not**: model or sculpt new objects, texture or rig them, render
realistically (no PBR, global illumination, hair or cloth), write stories, generate
reference images, or call video models. If an object you need is not in the catalog, you
use a primitive stand-in or request an asset (section 7).

## 2. Workflow

1. **Find assets** in the catalog (section 6) and note their IDs and real-world sizes.
2. **Write a shot file** (section 4): set, cast, actions, camera, lighting.
3. **Validate** it with `vektoris validate shot.json --json` (section 9): schema errors and
   spatial diagnostics come back with a code, the field or objects involved, and a suggested
   fix (section 8). Fix and repeat.
4. **Preview** with `vektoris preview shot.json --out preview/` (section 9): a contact sheet
   of camera views, a top-down plan and a side elevation; plan and elevation cut away the near room wall. It does not run the validators.
5. **Render** the full shot to PNG frames (and MP4 when `ffmpeg` is installed).

Every step is stateless: one file in, one result out.

*Command for step 5: not yet available (CLI in #54; MCP in #56).*

## 3. Conventions

These are fixed. Every number in a shot file follows them.

| Topic | Convention |
|---|---|
| Axes | Right-handed, **+Y up**. Ground is the plane y = 0. Same as glTF. |
| Length | **Metres** |
| Facing | Assets and characters face **+Z**. A camera looks along its local −Z. |
| Placement | `position_m` places an object's **ground point** (bottom centre of its bounding box). `[0, 0, 0]` = standing on the ground at the origin. |
| Rotation | `yaw_deg`: degrees about +Y, counter-clockwise seen from above; `yaw_deg: 90` turns an object facing +Z to face +X. Or `rotation_deg: [x, y, z]`: intrinsic X→Y→Z Euler degrees. Never both. |
| Time | Seconds. `fps` is an integer (24, 25, 30, 48, 50, 60). `duration_s × fps` must be a whole number. Frame n is shown at t = n / fps. Intervals `from_s`–`to_s` include `from_s` and exclude `to_s`. |
| Units in names | Every number with a unit has it in its field name: `_m`, `_s`, `_deg`, `_mm`, `_px`. |
| Colour | sRGB hex strings, `"#rrggbb"`. |
| Camera lens | `focal_length_mm` on a sensor of `sensor_mm` (default 36 × 24 mm, full frame); horizontal field of view from the sensor width. |
| IDs | Object IDs in a shot: `snake_case`, unique. Catalog assets: `catalog:<category>/<name>`. glTF files: `file:<path>` relative to the shot file. |

## 4. Shot files

A shot is one continuous camera take with a fixed duration and frame rate, written as
JSON (`.json`) or RON (`.ron`). Unknown fields are errors, so typos are caught.

*Sections 4.1 to 4.6 list the fields that exist now.*

Errors name the field path (for example `set[1].position_m`). For an unknown field the
path is the enclosing entry (`set[1]`) and the message names the misspelled field.
Vectors are arrays `[x, y, z]` in JSON and tuples `(x, y, z)` in RON.

### 4.1 Header and output

| Field | Type | Unit | Default | Meaning |
|---|---|---|---|---|
| `format_version` | integer | - | 1 | File format version. |
| `shot` | string | - | required | Shot ID, `snake_case`. |
| `duration_s` | number | s | required | Length of the shot. |
| `fps` | integer | frames/s | required | Frame rate. |
| `output` | object | - | 1280 x 720 | Output image size. |
| `output.width_px` | integer | px | 1280 | Image width (required inside `output`). |
| `output.height_px` | integer | px | 720 | Image height (required inside `output`). |
| `set` | array | - | empty | Static elements, see 4.2. |
| `cast` | array | - | empty | Actors, see 4.3. |
| `camera` | object | - | required | Static camera, see 4.5. |
| `lighting` | object | - | default rig | Lights, see 4.6. |
| `background` | string | - | `"#9aa4ad"` | Background colour `"#rrggbb"`. |

Minimal example:

```json shot
{
  "shot": "minimal",
  "duration_s": 2.0,
  "fps": 24,
  "camera": { "position_m": [0.0, 1.5, 4.0], "look_at": [0.0, 1.0, 0.0] }
}
```

**Asset references** are strings: `catalog:<category>/<name>` (for example
`catalog:furniture/chair_wood_01`) or `file:<path>` (a glTF file, path relative to the
shot file). Anything else is an error at the field.

### 4.2 Set: props, primitives, generators

Each `set` entry has exactly one source: `asset`, `primitive` or `generator` (checked by
validation, #13).

| Field | Type | Unit | Default | Meaning |
|---|---|---|---|---|
| `id` | string | - | required | Object ID, `snake_case`, unique. |
| `asset` | asset reference | - | none | Prop from the catalog or a file. |
| `primitive` | string | - | none | `box`, `plane`, `cylinder`, `sphere`, `capsule`, `wedge`, `stairs`. |
| `generator` | string | - | none | `room` or `ground`. |
| `size_m` | `[x, y, z]` | m | none | Size of a primitive or generator. |
| `openings` | array | - | empty | Door and window openings; rooms only. |
| `color` | string | - | none | `"#rrggbb"` sRGB; primitives and generators. |
| `position_m` | `[x, y, z]` | m | `[0, 0, 0]` | Ground point position. |
| `yaw_deg` | number | deg | none | Rotation about +Y, counter-clockwise from above. |
| `rotation_deg` | `[x, y, z]` | deg | none | Intrinsic XYZ rotation (alternative to `yaw_deg`). |
| `scale` | number | - | 1 | Uniform scale. Catalog assets are real-size: normally 1 (§8.2). |

Primitives are generated stand-ins. `size_m` is always the bounding box `[x, y, z]`;
the ground point (bottom centre) is at the origin and the front faces +Z. All components
must be finite and greater than 0, except the plane, whose `y` must be exactly 0.

| `primitive` | `size_m` meaning | Orientation |
|---|---|---|
| `box` | Width x, height y, depth z. | Flat shaded. |
| `plane` | Width x, depth z; `y` must be `0`. | Horizontal at `y = 0`, faces up. |
| `cylinder` | Diameters x and z (elliptical if different), height y. | Vertical axis. |
| `sphere` | Ellipsoid diameters x, y, z. | Centre at `y / 2`. |
| `capsule` | Diameter x (= z), total height y, which must be at least the diameter. If x differs from z the cross-section is elliptical and y must be at least max(x, z). | Vertical axis, hemispherical ends. |
| `wedge` | Width x, height y at the high end, depth z. | Full height at -Z, zero height at +Z (a ramp rising toward -Z). |
| `stairs` | Width x, total height y, depth z. | `max(1, round(y / 0.18))` equal steps rising toward -Z; the top step is at the -Z end. More than 10,000 steps (y above about 1800 m) is an error. |

Opening fields (walls: north = -Z, south = +Z, east = +X, west = -X, seen from inside):

| Field | Type | Unit | Default | Meaning |
|---|---|---|---|---|
| `wall` | string | - | required | `north`, `south`, `east`, `west`. |
| `kind` | string | - | required | `door` or `window`. |
| `offset_m` | number | m | 0 | Opening centre relative to the wall centre. |
| `width_m` | number | m | required | Opening width. |
| `height_m` | number | m | required | Opening height. |
| `sill_m` | number | m | door 0.0, window 0.9 | Bottom edge above the floor. |

Generators:

- `room`: `size_m` is the clear interior `[x, y, z]`. The floor top is at `y = 0` and the
  interior is centred on the room's ground point in x and z. Walls are 0.1 m thick and
  stand **outside** the interior (inner faces at `x = ±size_x/2`, `z = ±size_z/2`), meet
  at the corners and reach exactly `y = size_y`. A floor slab 0.1 m thick lies below
  `y = 0`. Rooms have no ceiling (a shot file cannot request one). Plan and elevation
  previews cut away the walls that face the viewer (the elevation, seen from +X, leaves
  out the east wall), so the interior is visible. Camera views always draw every wall.
  Default colours: floor `#8a8a84`, walls `#c9c4b8`; a `color` on the entry
  replaces both.
- Parts are named `floor`, `wall_north`, `wall_south`, `wall_east`, `wall_west` (and
  `ceiling`), so validators and diagnostics can address them.
- `ground`: a horizontal plane of x by z metres at `y = 0`, centred on the origin; default
  colour `#7d8a6a`.

Opening placement: `offset_m` runs along the wall from its centre, toward +X on the
north and south walls and toward +Z on the east and west walls.

```text
            north wall (-Z)
        -X  +------------------+  +X
            |  [window]        |
  west (-X) |   offset_m > 0 ->| east (+X)      top view, +Z points down
            |        [door]    |
            +------------------+
            south wall (+Z)
```

An opening fits when `width_m` and `height_m` are greater than 0, `sill_m` is not
negative, `offset_m ± width_m/2` stays within the wall's interior length (`size_x` for
north/south, `size_z` for east/west; touching the edge is allowed) and
`sill_m + height_m` is at most `size_y`. Openings on the same wall must not overlap;
touching edges are allowed. Otherwise generation fails with an `opening outside wall` or
`overlapping openings` error naming the opening index(es). Overlapping openings are not
checked by `validate`; they are reported when the scene is built, as an error naming the
object ID and the opening indices. The same holds for a capsule shorter than its diameter
and for stairs with more than 10,000 steps.

**Placement.** Every set and cast entry gets the root transform
`T(position_m) · R · S(scale)`, where `R` comes from `yaw_deg` or `rotation_deg`
(intrinsic XYZ; one of them, default no rotation). Rotation and scale act about the
ground point, so `position_m` is where the object's ground point ends up. Cast entries
are static props until Phase 4. Primitive colour defaults to `#b9b2a6`, ground to
`#7d8a6a`.

**Files and names.** A `file:` asset is a glTF file relative to the shot file's
directory. It is imported with scale 1, +Y up, +Z forward, and moved so the centre of the
bottom of its bounds is the ground point. Each object gets a node named by its ID; its
parts are named `"{id}/..."`: glTF node names (`"{id}/node_k"` when unnamed), `"{id}/mesh"`
for a primitive or the ground, and `"{id}/floor"`, `"{id}/wall_north"`, ... for rooms.

```json shot
{
  "shot": "room_with_box",
  "duration_s": 2.0,
  "fps": 24,
  "set": [
    {
      "id": "room",
      "generator": "room",
      "size_m": [5.0, 2.6, 4.0],
      "openings": [
        { "wall": "north", "kind": "window", "width_m": 1.2, "height_m": 1.0 }
      ]
    },
    { "id": "crate", "primitive": "box", "size_m": [0.5, 0.5, 0.5], "color": "#8a6a3b", "position_m": [1.0, 0.0, 0.5] }
  ],
  "camera": { "position_m": [0.0, 1.5, 3.5], "look_at": [0.0, 1.0, 0.0] }
}
```

### 4.3 Cast

| Field | Type | Unit | Default | Meaning |
|---|---|---|---|---|
| `id` | string | - | required | Object ID, `snake_case`, unique. |
| `asset` | asset reference | - | required | Character or actor asset. |
| `position_m` | `[x, y, z]` | m | `[0, 0, 0]` | Ground point position. |
| `yaw_deg` | number | deg | none | Rotation about +Y, counter-clockwise from above. |
| `rotation_deg` | `[x, y, z]` | deg | none | Intrinsic XYZ rotation. |
| `scale` | number | - | 1 | Uniform scale. |

```json shot
{
  "shot": "one_actor",
  "duration_s": 2.0,
  "fps": 24,
  "cast": [
    { "id": "alex", "asset": "catalog:characters/person_01", "position_m": [0.0, 0.0, -1.0], "yaw_deg": 180.0 }
  ],
  "camera": { "position_m": [0.0, 1.6, 3.0], "look_at": "alex" }
}
```

*Animated characters arrive in Phase 4.*

### 4.4 Actions and motion
*Not yet available (Phase 4: #40–#44).*

### 4.5 Camera

`camera` is required: a static camera described like a physical lens.

| Field | Type | Unit | Default | Meaning |
|---|---|---|---|---|
| `position_m` | `[x, y, z]` | m | required | Camera position. |
| `look_at` | `[x, y, z]` or string | m | required | A point to aim at, or the ID of a `set`/`cast` object. |
| `focal_length_mm` | number | mm | 35 | Focal length. |
| `sensor_mm` | `[w, h]` | mm | `[36, 24]` | Sensor size (full frame). |
| `near_m` | number | m | 0.05 | Near clip plane. |
| `far_m` | number | m | 500 | Far clip plane. |
| `aperture_f` | number | f-number | none | Recorded, not rendered. |
| `focus_distance_m` | number | m | none | Recorded, not rendered. |

A `look_at` object ID resolves to the centre of that object's world bounds (the union
of the bounds of its drawn meshes); an object with no drawn mesh resolves to its ground
point (`position_m`). `position_m` must differ from the look-at point: a camera
positioned exactly at its target is an error (`DEGENERATE_LOOK_AT`, §8.3; move the camera
or change the target). A `look_at` of any other type is an error at `camera.look_at`.
Camera moves and framing helpers are not yet available (#47, #48).

`require_in_frame` is an optional top-level array of `set`/`cast` IDs (default empty)
naming the subjects that must be fully visible in the camera view and not hidden behind
other objects. Order is kept. The list is checked by the framing and line-of-sight
validators (§8.2); known, unique IDs are checked against the shot (§8.1).

```json shot
{
  "shot": "framed_crate",
  "duration_s": 2.0,
  "fps": 24,
  "set": [
    { "id": "ground", "generator": "ground", "size_m": [10.0, 0.0, 10.0] },
    { "id": "crate", "primitive": "box", "size_m": [0.5, 0.5, 0.5], "color": "#8a6a3b" }
  ],
  "camera": { "position_m": [2.0, 1.5, 3.0], "look_at": "crate" },
  "require_in_frame": ["crate"]
}
```

### 4.6 Lighting and background

`lighting` is optional. Omitted lighting means the default rig: ambient light of
linear grey 0.25, and one white directional light, intensity 0.8, travelling along
normalize(`[-0.4, -1.0, -0.3]`). If `lighting` is present, the ambient light is black
unless `ambient` is given (the final ambient colour is its linear colour times its
intensity), and only the listed lights are used; empty `lights` with no `ambient` renders
black surfaces.

| Field | Type | Unit | Default | Meaning |
|---|---|---|---|---|
| `lighting.ambient.color` | string | - | required | `"#rrggbb"` sRGB. |
| `lighting.ambient.intensity` | number | - | required | Intensity multiplier. |
| `lighting.lights` | array | - | empty | Lights, tagged by `type`. |

Light entry with `"type": "directional"`:

| Field | Type | Unit | Default | Meaning |
|---|---|---|---|---|
| `direction` | `[x, y, z]` | - | required | Direction the light **travels** (from the light into the scene); need not be normalised. |
| `color` | string | - | `"#ffffff"` | `"#rrggbb"` sRGB. |
| `intensity` | number | - | required | Intensity multiplier. |

Other light types (for example `"spot"`) are errors at `lighting.lights[i]`; only
`directional` is supported. Presets and shadows are not yet available (#49).

`background` is an optional `"#rrggbb"` string, default `"#9aa4ad"`.

```json shot
{
  "shot": "lit_box",
  "duration_s": 2.0,
  "fps": 24,
  "set": [
    { "id": "ground", "generator": "ground", "size_m": [10.0, 0.0, 10.0] },
    { "id": "crate", "primitive": "box", "size_m": [0.5, 0.5, 0.5], "color": "#8a6a3b" }
  ],
  "camera": { "position_m": [2.0, 1.5, 3.0], "look_at": "crate", "focal_length_mm": 50 },
  "lighting": {
    "ambient": { "color": "#808080", "intensity": 0.3 },
    "lights": [
      { "type": "directional", "direction": [-0.4, -1.0, -0.3], "intensity": 0.8 }
    ]
  },
  "background": "#9aa4ad"
}
```

### 4.7 JSON Schema
The JSON Schema (draft 2020-12) of a shot file is committed at
`docs/schema/shot.schema.json`. It is generated from the Rust types, so field names,
descriptions and units match this guide; every object rejects unknown fields
(`additionalProperties: false`). It checks structure only; semantic rules
are checked by validation. Regenerate it with
`cargo run -p vektoris-schema --example export_schema`. Without the repository,
`vektoris schema` prints the same schema to stdout (section 9).

## 5. Sequence files

*Not yet available (#60).* A sequence lists shots and shared definitions (cast, set, base
lighting) so consecutive shots stay consistent.

## 6. Asset catalog

The catalog (`catalog/index.json`, `format_version` 1) lists the assets you can place by
ID. Every entry contains:

| Field | Meaning |
|---|---|
| `id` | `"<category>/<name>"`, both `snake_case` (e.g. `"furniture/chair"`). |
| `tags`, `description` | What the asset is, for search. |
| `dimensions_m` | Real-world size `[x, y, z]` in metres of the normalised model. |
| `license` | SPDX identifier (only `CC0-1.0` is allowed), author, source name and URL. |
| `sha256` | Hash of the source file; verified, so entries cannot silently change. |
| `dependencies` | Optional list of `{ "path", "sha256" }`: the external buffers and images the source file references, paths relative to the catalog root, sorted by path. Each is hash-verified. |
| `base_color_encoding` | Optional, `"srgb"`; absent means `"linear"`: how the source file's `baseColorFactor` is read (`"srgb"` for the Nature and Furniture Kits). `file:` models are always read as linear. |

`Catalog::verify()` returns integrity issues sorted by entry ID, then code, then (for the
`DEPENDENCY_*`, `UNDECLARED_DEPENDENCY` and `PATH_OUTSIDE_CATALOG` codes) by path or raw URI.
All 13 codes:

| Code | Meaning | Fix |
|---|---|---|
| `INVALID_ID` | The entry ID is not `<category>/<name>` in `snake_case`. | Rename the entry. |
| `DUPLICATE_ID` | Two or more entries share an ID. | Make the IDs unique. |
| `DISALLOWED_LICENSE` | The license is not `CC0-1.0`. | Replace the asset or fix the recorded license. |
| `INVALID_NORMALIZATION` | Scale is not a finite number > 0, or up/forward are parallel. | Correct the entry's `normalize`. |
| `MISSING_FILE` | The entry's `file` cannot be read. | Restore the file or re-ingest the pack. |
| `HASH_MISMATCH` | The source file's SHA-256 differs from the index. | Re-ingest the pack. |
| `IMPORT_FAILED` | The source file cannot be imported as glTF. | Replace or repair the file. |
| `DIMENSIONS_MISMATCH` | `dimensions_m` differs from the normalised model by more than 1 mm. | Re-ingest the pack. |
| `GROUND_POINT_OFFSET` | The normalised ground point is not at the origin (more than 1 mm). | Fix `normalize` or re-ingest. |
| `DEPENDENCY_MISSING` | A listed dependency file does not exist. | Restore it or re-ingest the pack. |
| `DEPENDENCY_HASH_MISMATCH` | A listed dependency changed. | Re-ingest the pack. |
| `UNDECLARED_DEPENDENCY` | The glTF references an external buffer or image that `dependencies` does not list, or that resolves outside the catalog root. | Re-ingest the pack; keep references inside the pack. |
| `PATH_OUTSIDE_CATALOG` | `file` or a `dependencies[].path` is absolute, empty or escapes the catalog root (`..`). That file is never read, and for `file` no file-based checks run. | Use a path relative to the catalog root. |

Every asset is normalised when loaded: +Y up, facing +Z, in metres, with its ground point
(centre of the bottom face) at its local origin. Hence `position_m` places the ground
point of an asset, and sizes are real-world metres, not arbitrary units.

### Searching the catalog

`Catalog::search(&SearchQuery) -> Vec<SearchHit>` (the CLI command arrives in Phase 3).

| Query field | Type | Default | Meaning |
|---|---|---|---|
| `text` | string | `""` | Free text, e.g. `"wooden chair"`. |
| `kind` | `prop` or none | none | Keep only entries of this kind. |
| `category` | string or none | none | Exact ID category (the part before `/`), e.g. `"furniture"`. |
| `tags` | list of strings | `[]` | Entry must have every listed tag (exact match). |
| `limit` | integer or none | 10 | Maximum hits; capped at 100. |

Tokens: lowercase, split on non-alphanumerics, tokens shorter than 2 characters dropped,
one trailing `s` stripped from tokens longer than 3 characters (`chairs` becomes `chair`).
No synonyms or fuzzy matching: `wooden` does not match `wood`.

Score per distinct query token: +3 if it equals a token of the ID name part (after the
`/`), +2 if it equals a token of a tag, +1 if it equals a token of the description. An
entry needs at least one matching token. Hits are sorted by score descending, then ID
ascending. With empty text and at least one filter, all entries passing the filters are
returned with score 0, sorted by ID; empty text and no filters returns nothing.

Each hit has `id`, `score`, `dimensions_m` (metres, so you can choose without loading
geometry), `description`, `tags` and `matched_tokens`. Example: `"wooden chair"` with
`category: "furniture"` ranks `furniture/chair` first when its tags or description
contain `wooden` and `chair`.

### Bundled core set

The bundled catalog (`catalog/core/`, all CC0, author Kenney) currently holds 1054 models
from nine kits: Kenney *Furniture Kit* (140), *City Kit Suburban* (40), *City Kit Commercial*
(41), *City Kit Roads* (95), *Car Kit* (50), *Survival Kit* (80), *Building Kit* (79), *Nature
Kit* (329) and *Food Kit* (200). IDs are `<category>/<name>`; names are the kit's file names in
snake_case. All assets are scaled to real-world metres; the three city kits share one scale (a
road tile is 6 m wide, a sedan is 1.9 m wide), so roads, buildings, street props and cars fit
together. The Survival Kit is scaled to real-world size (a fence 1.35 m, a barrel 0.9 m) and the
Building Kit already is (a wall is 2.0 m wide and 2.4 m high). In the Nature Kit a fence is 1.04 m
high, a tent 1.7 m and a tree 2.7 to 6.2 m; its cliff blocks and ground tiles are 3 m squares. The Food Kit is real-size on average (plate 0.32 m,
wine bottle 0.25 m) but not to one scale: `food/strawberry`, `cupcake`, `muffin`, `pie` and `mincemeat_pie` are 1.3 to 3
times too large; `watermelon`, `pumpkin`, `pineapple`, `corn` and `loaf_baguette` 1.7 to 2 times too small;
fix with `scale`. Zero-thickness `kitchenware/utensil_fork`, `_knife` and `_spoon` flicker on a table: place
them at `y: 0.002` above it. Misleading names: `cup_saucer` is only a saucer, `mortar` and `mortar_pestle` the
bowl and the pestle, `plate_broken` looks intact, `food/paprika` is a bell pepper, `food/pepper` a chilli.

| Category | Holds | Example IDs |
|---|---|---|
| `furniture` | Indoor furniture, appliances, electronics, decor | `furniture/chair`, `furniture/lounge_sofa`, `furniture/bed_double`, `furniture/kitchen_fridge`, `furniture/lamp_round_floor`, `furniture/teddy_bear` |
| `structure` | Modular building parts, in three families that do not fit each other: Furniture Kit interior walls, floors, doorways, stairs (`interior_*`); Survival Kit camp pieces (`camp_*`: fences, floor tiles, metal panels, wooden and metal shelter frames `camp_shelter*`); Building Kit parts (`wall*`, `door_rotate_*`, `floor*`, `stairs_*`, `roof_flat_*`, `border*`, `column*`, `gutter_vertical*`, `plating*`, `barricade_*`, `detail_pipe`). Also garden fences and shop awnings and overhangs; Nature Kit wooden fences (`fence_simple*`, `fence_planks*`, `fence_gate`, `fence_bend*`, `fence_corner`; 1.04 m high, 3 m modules) and bridges (`bridge_stone*`, `bridge_wood*`, `bridge_side_*`, `bridge_center_*`) | `structure/fence_simple`, `structure/fence_gate`, `structure/bridge_wood`, `structure/interior_doorway`, `structure/interior_wall`, `structure/fence`, `structure/detail_awning`, `structure/camp_fence`, `structure/camp_shelter`, `structure/wall`, `structure/wall_window_square`, `structure/wall_doorway_square`, `structure/door_rotate_square_a`, `structure/stairs_open`, `structure/roof_flat_center` |
| `building` | Suburban houses `house_a` to `house_u`; commercial buildings `commercial_a` to `commercial_n`, skyscrapers `skyscraper_a` to `skyscraper_e`, and `low_detail_*` towers and blocks (tags `background`, `distant`) for the far distance | `building/house_a`, `building/house_u`, `building/commercial_a`, `building/skyscraper_a`, `building/low_detail_a` |
| `street` | Street and garden props: paths, driveways, planter; street lights, traffic lights, road signs, cones, barriers, dumpster, utility poles, parasols | `street/path_long`, `street/driveway_long`, `street/planter`, `street/light_square`, `street/traffic_light`, `street/road_sign_stop`, `street/construction_cone`, `street/dumpster`, `street/traffic_cone` |
| `road` | Road tiles on a 6 m grid (straight, bends, crossroads, T-junctions, roundabout, crossing, ramps, bridge), `*_barrier` guard strips, bridge pillars, `tile_*` blocks. Larger pieces span 2-3 cells (`road_curve` 12 x 12 m, `road_split` 6 x 12 m, `road_slant_curve` 12 x 6 m, `road_roundabout` 18 x 18 m); read `dimensions_m` | `road/road_straight`, `road/road_crossroad`, `road/road_roundabout`, `road/road_bridge` |
| `vehicle` | Cars, trucks, tractors, karts (facing +Z), wheels and car parts (tag `part`) | `vehicle/sedan`, `vehicle/police`, `vehicle/taxi`, `vehicle/firetruck`, `vehicle/wheel_default` |
| `prop` | Loose props: barrels, boxes, bottles, bucket, bedrolls, campfires, chest, fish, resource piles, signposts, tents, tools (axe, hammer, hoe, pickaxe, shovel; `*_upgraded` have a dark metal handle), workbenches; Nature Kit: `bed`, `bed_floor`, `canoe`, `canoe_paddle`, `campfire_bricks`, `campfire_logs`, `campfire_planks`, `campfire_stones`, `pot_large`, `pot_small`, `sign`, `statue_*`, `tent_small_*`, `tent_detailed_*` | `prop/cardboard_box`, `prop/box`, `prop/barrel`, `prop/tent`, `prop/tool_axe`, `prop/campfire_pit`, `prop/chest`, `prop/workbench`, `prop/canoe`, `prop/tent_detailed_closed`, `prop/statue_obelisk`, `prop/campfire_logs` |
| `nature` | Trees, rocks, grass; Nature Kit: eleven tree shapes (`tree_oak`, `tree_cone`, `tree_thin`, ...) each in a base, `_dark` and `_fall` colour, pines (`tree_pine_default_*`, `tree_pine_ground_*`, `tree_pine_round_*`, `tree_pine_small_*`, `tree_pine_tall_*`), palms (`tree_palm*`), bushes and plants (`plant_*`), flowers (`flower_*`), mushrooms, stumps, logs, lilies, cacti, crops (`crop_*`, `crops_*`), `hanging_moss`, rocks `rock_large_*`, `rock_small_*`, `rock_tall_*` (grass on earth) and `stone_*` (matching shapes in light blue-grey stone) | `nature/tree_poplar_large`, `nature/tree_pine`, `nature/tree_log`, `nature/rock_a`, `nature/grass_clump`, `nature/tree_oak`, `nature/tree_oak_fall`, `nature/tree_pine_tall_a_detailed`, `nature/tree_palm`, `nature/flower_red_a`, `nature/plant_bush`, `nature/mushroom_red`, `nature/crops_corn_stage_d`, `nature/cactus_tall`, `nature/stump_old`, `nature/rock_large_a`, `nature/stone_large_a` |
| `food` | Fruit, vegetables, meat, fish, bread, sweets, drinks and meals, including containers shown with food (`bowl_soup`, `cup_coffee`) | `food/apple`, `food/wine_red`, `food/burger`, `food/pizza` |
| `kitchenware` | Empty cookware, tableware, utensils and tools; empty or closed packaging, `barrel`, `steamer` | `kitchenware/plate`, `kitchenware/frying_pan`, `kitchenware/pot`, `kitchenware/utensil_fork` |
| `terrain` | Flat ground patches; Nature Kit: stepping-stone and plank paths (`terrain/path_stone*`, `terrain/path_wood*`), platforms (`terrain/platform_*`), 56 cliff pieces (`cliff_*`, each `_rock` and `_stone`) and 29 ground tiles (`ground_*`), see "Nature Kit terrain" | `terrain/patch_grass`, `terrain/patch_grass_large`, `terrain/path_stone`, `terrain/path_wood`, `terrain/platform_grass`, `terrain/cliff_block_rock`, `terrain/ground_grass`, `terrain/ground_river_straight` |

Facing and directions (at `yaw_deg: 0`):

- Furniture, vehicles, commercial buildings (shop fronts and main entrances) and most other
  assets face **+Z**.
- The 21 suburban houses (`building/house_a` to `house_u`) face **+Z** too: the planters,
  garage door or porch are on the +Z side, no turn is needed.
- Road signs (`street/road_sign_*`, including the `*_object_*` plates), traffic lights
  (`street/traffic_light*`) and highway gantries (`street/sign_highway*`) show their faces
  to **+Z**. Exceptions: `street/road_sign_street` has two plates at right angles, so only
  one faces +Z; `street/road_sign_empty` is a plain post without a face; the blank
  `street/road_sign_empty_hanging` is a post with an arm, has no clear front, and its arm
  reaches away from the +Z side. Gantry boards span along X, i.e. across a road that runs
  along Z (`road_straight` runs along X).
- Road tiles are 6 m cells. `road_straight`, `road_straight_half`, `road_crossing`,
  `road_driveway_*`, `road_side*` and `road_slant*` run along X. `road_end*` have their open
  end at +X (the cap is at -X) and `road_split` has its single end at +X (the fork is at
  -X), so they connect to a `road_straight` at +X at `yaw_deg: 0`.
- `road_bridge` contains its own ground-level road tile that runs along X, with the deck
  running along Z above it. At `yaw_deg: 0` it fits over an X-running road as it is;
  `yaw_deg: 90` makes the deck run along X above a Z-running road.
- The barriers `road_straight_barrier*`, `road_side_barrier`, `road_side_entry_barrier` and
  `road_side_exit_barrier` run along Z: give them `yaw_deg: -90` to lie on the tile of the
  same name (the sign matters for the entry and exit barriers; the symmetric ones also take
  90). All other `*_barrier` pieces use the same transform as their tile.

**Survival Kit** (the Survival Kit's `prop/`, `nature/` and `terrain/` models and
`structure/camp_*`): faces **+Z** (the
`prop/chest` clasp is at the front; most pieces are symmetric). `structure/camp_*` pieces
share a grid of 1.3 m. Every file is placed by the centre of its own bounding box, so the
pieces that sit at the edge of a shelter frame in the kit need an offset: at `yaw_deg: 0`,
for a frame (`camp_shelter*`) at `position_m` `(x, y, z)`, put `camp_fence` and
`camp_fence_doorway` at `z - 0.59`, `camp_fence_fortified`, `camp_shelter_metal_wall` and
`camp_shelter_metal_doorway` at `z - 0.58` (same `x`, `y`). `camp_metal_panel*` is centred in
its own file, so at the position of a frame it would stand in the middle of the cell; to close
a side of a frame, put it on that side, 0.6 m from the frame's centre (this fits the 1.3 m
wooden frames and the 1.39 m metal frames to within 2 cm) and turn it so that its +Z face
(the screwed face of the `camp_metal_panel_screws*` panels; only the full-size `camp_metal_panel_screws` is rust-red there, `_narrow` and `_half` are grey with screws) looks out:

| Side | `position_m` | `yaw_deg` |
|---|---|---|
| back | `(x, y, z - 0.6)` | 180 |
| front | `(x, y, z + 0.6)` | 0 |
| left | `(x - 0.6, y, z)` | -90 |
| right | `(x + 0.6, y, z)` | 90 |

A panel is 1.3 m high and wide like the wooden frame; two `_narrow` panels (0.65 m) at
`±0.325` along the side fill it (a metal frame keeps a gap of about 0.09 m); two `_half` panels
(0.65 m high) at `y` and `y + 0.65` fill the height. The full frames (`camp_shelter`,
`_canvas`, `_floor`, `_roof`, `_metal`, `_metal_floor`, `_metal_roof`) and `camp_floor*` are
centred (offset at most 1.4 cm) and are placed at the frame's own position.
`terrain/patch_grass*` has zero thickness and z-fights with a ground at `y = 0`: place it at
`y: 0.01`.

**Nature Kit** (the IDs listed in the table above): faces **+Z** (open tent fronts, the `sign` board, the
face of `statue_head`; every tent has a small window at its back, -Z). A canoe is 3.45 m long; fence,
bridge, path and crop-row pieces are 3 m modules. Colour variants: each tree shape exists as base,
`_dark` and `_fall` (tags `dark`, `autumn`, `fall`) with the same geometry. Grass and base crowns are teal
(`#2cd8b8`, `#29c9ab`), `_dark` crowns and all pines dark blue-teal (`#2ba6aa`), earth orange-brown (`#e28357`),
stone light blue-grey (`#b8e2e8`), water light blue (`#b0f4ff`). `_fall` is an orange crown on a cream
trunk, except `tree_default_fall` and `tree_blocks_fall` (cream all over) and `tree_tall_fall` (orange all over);
`tree_cone_dark` and `tree_small_dark` are terracotta-brown. Read the
description of a hit.

Every file is placed by the centre of its own bounding box, so pieces that sit off-centre in their
3 m tile need an offset. For a tile centred at `(xt, 0, zt)` the table gives the offset `(dx, dz)`
at `yaw_deg: 0`; at another yaw the offset turns with the piece: `(dz, -dx)` at 90, `(-dx, -dz)` at
180, `(-dz, dx)` at 270, so the position is `(xt + that x, 0, zt + that z)`. Row, path and fence
tiles run along X at yaw 0 and along Z at yaw 90 or 270.

| Piece | dx | dz | Notes at yaw 0 |
|---|---|---|---|
| `fence_corner`, `fence_bend`, `fence_bend_center`, `fence_simple_diagonal`, `fence_simple_diagonal_center` | 0 | 0 | the corner joins +X and -Z |
| `fence_simple`, `fence_simple_center`, `fence_simple_high`, `fence_simple_low`, `fence_gate` | 0 | 1.395 | on the +Z edge of the tile, same from both sides |
| `fence_planks` | 0 | 1.434 | on the +Z edge of the tile, posts on the -Z side |
| `fence_planks_double` | 0 | 1.488 | on the +Z edge of the tile, posts on the -Z side |
| `crops_dirt_row`, `crops_dirt_double_row` | 0 | -0.093 | along X |
| `crops_dirt_row_corner` | 0.332 | -0.332 | joins +X and -Z |
| `crops_dirt_double_row_corner` | 0.093 | -0.093 | joins +X and -Z |
| `crops_dirt_row_end`, `crops_dirt_double_row_end` | -0.6 | -0.093 | open towards -X |
| `path_stone_corner` | 0.304 | -0.256 | joins +X and -Z |
| `path_wood_corner` | 0.375 | -0.375 | joins +X and -Z |
| `path_stone_end` | -0.573 | 0.022 | open towards -X |
| `path_wood_end` | -0.578 | 0 | open towards -X |

So the four edges of a tile of `fence_simple` are: `(xt, zt + 1.395)` at yaw 0, `(xt + 1.395, zt)` at
90, `(xt, zt - 1.395)` at 180 and `(xt - 1.395, zt)` at 270; use 1.434
for `fence_planks` and 1.488 for `fence_planks_double` (their posts are then on the inside). A corner at yaw 0, 90, 180, 270 joins
east+north, north+west, west+south, south+east (north is -Z). Other crop-row and path pieces are
centred within 0.1 m. `tree_thin`, `tree_thin_dark` and `tree_thin_fall` have their trunk 0.3 m from
the model origin. Rows and paths are 0.15 m thick.

Bridges: `bridge_stone`, `bridge_stone_narrow`, `bridge_stone_round`, `bridge_stone_round_narrow` and
the four `bridge_wood*` equivalents are complete, 3.12 m long along X, with four posts. For a longer
bridge, a `bridge_side_*` end piece has its two posts at its +X end: put the left end at `yaw_deg: 180`
and the right end at 0 for posts at the outer ends, and a `bridge_center_*` between them (no posts,
3 m). `bridge_center_stone_round` and `bridge_center_wood_round` start 0.45 m higher than the
`_round` end pieces, so give them `y = 0.45`; the other centre pieces take `y = 0`.
`hanging_moss` is a flat strip, 0.48 m wide, 1.44 m high and 0.11 m thick: to hang it from the top of
a wall whose face looks to +Z at `z = zf`, use `z = zf + 0.06` and `y = wall_top - 1.44` (for the 0.1 m
`structure/wall` at `z = 0` that is `z = 0.11`, `y = 0.96`). `validate` reports `GROUND_FLOATING` for
the raised bridge centre and for the moss; this is expected, do not follow its fix.

```json shot
{
  "shot": "yard",
  "duration_s": 2.0,
  "fps": 24,
  "set": [
    { "id": "ground", "generator": "ground", "size_m": [30.0, 0.0, 30.0] },
    { "id": "corner", "asset": "catalog:structure/fence_corner", "position_m": [0.0, 0.0, 0.0] },
    { "id": "fence", "asset": "catalog:structure/fence_simple", "position_m": [3.0, 0.0, 1.395] },
    { "id": "gate", "asset": "catalog:structure/fence_gate", "position_m": [6.0, 0.0, 1.395] },
    { "id": "side", "asset": "catalog:structure/fence_simple_center", "position_m": [-1.395, 0.0, -3.0], "yaw_deg": 270.0 },
    { "id": "bridge_w", "asset": "catalog:structure/bridge_side_wood_round", "position_m": [-3.0, 0.0, -9.0], "yaw_deg": 180.0 },
    { "id": "bridge_m", "asset": "catalog:structure/bridge_center_wood_round", "position_m": [0.0, 0.45, -9.0] },
    { "id": "bridge_e", "asset": "catalog:structure/bridge_side_wood_round", "position_m": [3.0, 0.0, -9.0] },
    { "id": "oak", "asset": "catalog:nature/tree_oak", "position_m": [-4.5, 0.0, -1.0] },
    { "id": "tent", "asset": "catalog:prop/tent_detailed_open", "position_m": [9.0, 0.0, -4.0] }
  ],
  "camera": { "position_m": [4.0, 9.0, 12.0], "look_at": [2.0, 0.5, -3.0], "focal_length_mm": 28.0 }
}
```

**Nature Kit terrain** (`terrain/cliff_*`, `terrain/ground_*`; rocks and stones are centred props).
Cliff blocks and ground tiles are **3 m squares** on one grid; put a tile at its grid point `(xt, h, zt)`. `nature/stone_<shape>` is `nature/rock_<shape>` in
light blue-grey stone, except `stone_tall_f` and `stone_tall_g`, which are mirrored.

| Pieces | y |
|---|---|
| `ground_path_*`, `ground_river_*` except `ground_path_open` and `ground_river_open` (0.15 m thick: bed at the origin, rim 0.15 m up) | `h` |
| `ground_path_open`, `ground_river_open` (flat) | `h` |
| `ground_grass`, cliffs, rocks next to a rimmed tile | `h + 0.15` |

Flat tiles z-fight with a `ground` at `y = 0`: use `h = 0.01`. `validate` then reports `GROUND_FLOATING` for the
raised pieces; this is expected, do not follow its fix.

Path and river tiles share 14 shapes (N = -Z, S = +Z, E = +X, W = -X). A yaw of 90 turns N to W to S to E, so a
`bend` opens W+N, S+W, E+S, N+E at yaw 0, 90, 180, 270.

| `ground_path_*`, `ground_river_*` | Open towards (yaw 0) |
|---|---|
| `straight`, `rocks` | N and S (`terrain/path_stone` runs along X) |
| `bend`, `bend_bank` | W and N |
| `split` | W, E, N; bank along S |
| `cross` | all four |
| `end`, `end_closed` | N; ramp up to grass (`end`) or rounded end (`end_closed`) at S |
| `corner` | wide to W and N; banks on E and S |
| `corner_small` | all; raised corner at N+E |
| `side` | W, N, E; bank along S |
| `side_open` | W, S, E; channel exit at N |
| `open`, `tile` | flat all over; closed hollow or pond |

Cliff pieces (`_rock` or `_stone`), offsets from the tile centre at yaw 0 (turn them with the yaw rule); pieces not
listed are centred:

| Piece | dx | dz |
|---|---|---|
| `cliff`, `cliff_cave`, `cliff_waterfall` | 0 | -1.247 |
| `cliff_top`, `cliff_waterfall_top` | 0 | -1.097 |
| `cliff_large`, `cliff_half` | 0 | -0.872 |
| `cliff_corner` | 1.247 | -1.247 |
| `cliff_corner_top` | 1.097 | -1.097 |
| `cliff_corner_large`, `cliff_half_corner` | 0.872 | -0.872 |
| `cliff_diagonal` (on the cut face of `cliff_block_diagonal`, solid at N+E) | -0.253 | 0.253 |
| `cliff_top_diagonal` | -0.403 | 0.403 |
| `cliff_steps` (five 0.6 m steps, low at S) | 0 | 0.075 |
| `cliff_steps_corner` | -0.075 | 0.075 |

Around a plateau of blocks, every ground cell that touches it gets one piece, at this yaw:

| The plateau lies | yaw 0 | 90 | 180 | 270 |
|---|---|---|---|---|
| on one side: walls (`cliff`, `cliff_large`, `cliff_half`, `cliff_top`, `cliff_cave`, `cliff_waterfall*`), `cliff_steps`, `cliff_block_slope*` | N | W | S | E |
| on two sides: `cliff_corner_inner*`, `cliff_half_corner_inner`, `cliff_steps_corner_inner` | N+E | W+N | S+W | E+S |
| only at a corner: `cliff_corner`, `_corner_large`, `_corner_top`, `cliff_half_corner`, `cliff_steps_corner` | NE | NW | SW | SE |

Steps and slopes fill the whole cell instead of the wall; `cliff_steps_corner` joins two `cliff_steps` flights.
`cliff_block_slope_rock` and `_stone` are 3.6 m wide, the `_walls` variants 3.0 m. The top pieces (`cliff_top`,
`cliff_corner_top`, `cliff_corner_inner_top`, `cliff_top_diagonal`, `cliff_waterfall_top`) are full 3 m walls with a
grass rim: use them instead of the plain pieces for the highest level, at the plateau's `y`; for two levels use plain
pieces below and top pieces at `y + 3` around a second layer of blocks.

River, banks and a cliff with steps (river at `h`, the rest at `h + 0.15`; `validate` gives seven expected
`GROUND_FLOATING` warnings; the grass under the steps fills the cell):

```json shot
{
  "shot": "r_cliff",
  "duration_s": 1.0,
  "fps": 24,
  "set": [
    { "id": "ground", "generator": "ground", "size_m": [30.0, 0.0, 30.0] },
    { "id": "bw0", "asset": "catalog:terrain/ground_grass", "position_m": [-3, 0.16, 0] },
    { "id": "r0", "asset": "catalog:terrain/ground_river_straight", "position_m": [0, 0.01, 0] },
    { "id": "be0", "asset": "catalog:terrain/ground_grass", "position_m": [3, 0.16, 0] },
    { "id": "bw1", "asset": "catalog:terrain/ground_grass", "position_m": [-3, 0.16, 3] },
    { "id": "r1", "asset": "catalog:terrain/ground_river_straight", "position_m": [0, 0.01, 3] },
    { "id": "be1", "asset": "catalog:terrain/ground_grass", "position_m": [3, 0.16, 3] },
    { "id": "under", "asset": "catalog:terrain/ground_grass", "position_m": [6, 0.16, 0] },
    { "id": "steps", "asset": "catalog:terrain/cliff_steps_rock", "position_m": [5.925, 0.16, 0], "yaw_deg": 270 },
    { "id": "block_e", "asset": "catalog:terrain/cliff_block_rock", "position_m": [9, 0.16, 0] },
    { "id": "block_s", "asset": "catalog:terrain/cliff_block_rock", "position_m": [6, 0.16, 3] },
    { "id": "wall_s", "asset": "catalog:terrain/cliff_rock", "position_m": [4.247, 0.16, 3], "yaw_deg": 270 }
  ],
  "camera": { "position_m": [-5.0, 9.0, 10.0], "look_at": [4.0, 1.0, 1.5], "focal_length_mm": 35.0 }
}
```

**Building Kit**: the `structure/` IDs `barricade_*`, `border*`, `column*`, `detail_pipe`,
`door_rotate_*`, `floor*`, `gutter_vertical*`, `plating*`, `roof_flat_*`, `stairs_*` and
`wall*` (the Furniture Kit's are `interior_*`; `fence*` and `detail_awning` belong to other
kits). At `yaw_deg: 0` walls, window walls, doorways, floors and roofs run along **X** and
their outside faces **+Z**; a wall is 2.0 m wide and 2.4 m high, a `wall_*wide*` piece 4.0 m,
`wall_half` 1.0 m. `wall_window_*`, `wall_doorway_*` and `door_rotate_*` look the same from
both faces; the window glass is an opaque pane in the middle of the wall. Doors are closed,
0.93 m wide, with the hinges at +X, and fit the doorway of the same `position_m`:
`door_rotate_square_*` fits `wall_doorway_square`, `door_rotate_round_*` fits
`wall_doorway_round`; no door fits `wall_doorway_wide_*` (its opening is far wider than a door).

Every file is placed by the centre of its own bounding box, so off-centre pieces need an
offset. All values were checked in `vektoris preview` against a 2.0 m `wall` (or `border`)
at `(xn, 0, zn)` and give a continuous facade at `yaw_deg: 0`:

| Piece | x | y | z |
|---|---|---|---|
| `wall_corner`, `_round`, `_diagonal` (left end; the outer corner is at -X, +Z) | `xn - 2.0` | 0 | `zn - 0.95` |
| `wall_corner_column` | `xn - 2.0375` | 0 | `zn - 0.9125` |
| `wall_corner_column_bottom` | `xn - 2.0625` | 0 | `zn - 0.8875` |
| `wall_corner_column_small` | `xn - 1.539` | 0 | `zn - 0.4125` |
| `wall_corner_column_small_bottom` | `xn - 1.5625` | 0 | `zn - 0.3875` |
| any `wall_corner*` as the right end: `yaw_deg: 90` | mirror: `xn + `the value above | 0 | same as above |
| any `border*_corner*` as the right end: `yaw_deg: 90` | mirror: `xn + 2.1` (`_small`: `xn + 1.6`) | as the border | same as the left one |
| `border`, `border_high` (a ledge outside the wall) | `xn` | 0 (base), 2.1 or 1.9 (top cornice on a 2.4 m wall) | `zn + 0.15` |
| `border_corner`, `_diagonal`, `_round`, `border_high_corner`, `_diagonal`, `_round` (left of a `border` at `xn`) | `xn - 2.1` | as the border | `zn - 0.85` |
| `border_corner_small`, `border_high_corner_small` | `xn - 1.6` | as the border | `zn - 0.35` |
| `barricade_window_a`, `_b`, on the inside (nails face -Z) | `xn` | 0.82, 0.76 | `zn - 0.04` |
| `barricade_window_c`, on the inside | `xn` | 0.62 | `zn - 0.06` |
| `barricade_window_a`, `_b`, on the outside: `yaw_deg: 180` | `xn` | 0.82, 0.76 | `zn + 0.04` |
| `barricade_window_c`, on the outside: `yaw_deg: 180` | `xn` | 0.62 | `zn + 0.06` |
| `barricade_doorway_a`, `_b`, `_c` (on the inside; visible from both sides) | `xn` | 0.32, 0.26, 0.18 | `zn - 0.04` (`_c`: `zn - 0.06`) |
| `roof_flat_side` (raised edge at +Z), in the roof cell centred at `(xs, ys, zs)` (instead of a `roof_flat_center` there) | `xs` | `ys` | `zs + 0.1` |
| `roof_flat_corner`, `roof_flat_corner_inner` (corner at -X, +Z), in the roof cell centred at `(xs, ys, zs)` (instead of a `roof_flat_center`) | `xs - 0.1` | `ys` | `zs + 0.1` |
| `floor_quarter` (covers the +X half of a `floor_half` at `xh`) | `xh + 0.5` | as the floor | same |
| `stairs_*_short` (covers the low, +X half of a long stair at `xl`) | `xl + 1.0` | as the stair | same |
| `gutter_vertical_bottom` (elbow below a pipe at `(xp, yp, zp)`, outlet to +X) | `xp + 0.05` | `yp - 0.3` | `zp` |
| `gutter_vertical_top` (elbow on a pipe whose top is at `yt`, opens to -X) | `xp - 0.05` | `yt` | `zp` |

Notes: a `wall_corner*` left of a `*wide*` piece moves 1.0 m further to -X (`xn` is the centre of
that piece, which is 4.0 m wide), left of a `wall_half` 0.5 m less. A `roof_flat_center` goes
at `y: 2.4` on 2.4 m walls. The window glass is opaque, so a barricade on the inside of a
window cannot be seen from +Z; use the outside variant to show it from the front.
`border` is 0.3 m high, `border_high` 0.5 m. Stairs climb towards **-X** (`yaw_deg: 180` to
climb towards +X); `*_short` are half height. `plating*` has its ribs on +Z and the bolts of
the `_detailed` ones on -Z.

```json shot
{
  "shot": "facade",
  "duration_s": 2.0,
  "fps": 24,
  "set": [
    { "id": "ground", "generator": "ground", "size_m": [20.0, 0.0, 20.0] },
    { "id": "corner", "asset": "catalog:structure/wall_corner", "position_m": [-4.0, 0.0, -0.95] },
    { "id": "doorway", "asset": "catalog:structure/wall_doorway_square", "position_m": [-2.0, 0.0, 0.0] },
    { "id": "door", "asset": "catalog:structure/door_rotate_square_a", "position_m": [-2.0, 0.0, 0.0] },
    { "id": "window", "asset": "catalog:structure/wall_window_square", "position_m": [0.0, 0.0, 0.0] },
    { "id": "boards", "asset": "catalog:structure/barricade_window_a", "position_m": [0.0, 0.82, 0.04], "yaw_deg": 180.0 },
    { "id": "wall", "asset": "catalog:structure/wall", "position_m": [2.0, 0.0, 0.0] },
    { "id": "roof", "asset": "catalog:structure/roof_flat_center", "position_m": [0.0, 2.4, -1.0] }
  ],
  "camera": { "position_m": [0.0, 5.0, 9.0], "look_at": [-1.0, 1.2, 0.0], "focal_length_mm": 28.0 }
}
```

Tip: search with single nouns and a `category` filter (`text: "sofa"`, `category:
"furniture"`), because there is no stemming; synonyms such as `couch`, `tv`,
`refrigerator` or `bookshelf` are listed in the tags. Variants of one object are told
apart by tags (`round`/`square`, `cushion`, `open`/`closed`, `large`/`small`); use the
hit's `description`, `tags` and `dimensions_m` to pick one.

## 7. Asset requests

When a shot references catalog IDs that do not exist, building the scene fails with one
*asset missing* result that lists **all** of them. Each entry has `object_id` (the shot
object), `reference` (as written, e.g. `"catalog:furniture/crate_wood_02"`) and up to 5
`candidates`: catalog search hits (see "Searching the catalog") for the ID's name part
(`_` read as a space) within the ID's category. Pick a candidate and replace the
reference, or ask for the asset to be added. Downloads and the approval flow are not yet
available (#58, #59); they will only happen after the caller approves them.

Each missing asset is reported as `ASSET_MISSING` (§8.3) with `details` `object_id`,
`reference` and `candidates`, one report per missing asset in shot order.

A missing or unreadable `file:` asset is a separate error, `FILE_ASSET_FAILED` (§8.3),
with `details` `object_id` and the resolved `path`.

## 8. Errors and validators

### 8.1 Schema errors
A shot that parses is then checked semantically. All problems are reported at once, sorted
by field path then code; each has a `code`, a `path`, a `message` and a `fix`. A NaN or
infinite number gives only `NON_FINITE_NUMBER` at its field. When a set entry does not have
exactly one source, the size, field and opening checks of that entry are skipped.
`NON_POSITIVE_DURATION` is reported whatever the fps; `FRACTIONAL_FRAME_COUNT` and
`DURATION_TOO_LONG` need a supported fps. The numeric fields of an opening are
checked for NaN and infinity even when its `size_m` is missing or invalid; the fit check
needs a valid `size_m`.

| Code | Path | Meaning | How to fix |
|---|---|---|---|
| `UNSUPPORTED_FORMAT_VERSION` | `format_version` | Only version 1 exists. | Set `format_version: 1` or omit it. |
| `INVALID_ID` | `shot`, `set[i].id`, `cast[i].id` | ID is not snake_case (`^[a-z][a-z0-9_]*$`, max 64, no `__`, no trailing `_`). | Rename, for example `kitchen_intro`. |
| `DUPLICATE_ID` | `set[i].id`, `cast[i].id` | ID reused; set and cast share one namespace (later occurrences are reported). | Give every entry a unique ID. |
| `UNSUPPORTED_FPS` | `fps` | Not one of 24, 25, 30, 48, 50, 60. | Use a supported rate. |
| `NON_POSITIVE_DURATION` | `duration_s` | Duration is 0 or negative. | Use a duration > 0. |
| `FRACTIONAL_FRAME_COUNT` | `duration_s` | `duration_s × fps` is not a whole number. | Use frames / fps, for example 2.0 s at 24 fps. |
| `DURATION_TOO_LONG` | `duration_s` | `duration_s × fps` exceeds 4294967295 frames. | Shorten the shot. |
| `INVALID_OUTPUT_SIZE` | `output.width_px`, `output.height_px` | Size is 0 or above 8192. | Use 1..=8192. |
| `NON_FINITE_NUMBER` | the field | NaN or infinity. | Use finite numbers. |
| `CONFLICTING_ROTATION` | `set[i]`, `cast[i]` | Both `yaw_deg` and `rotation_deg` given. | Keep one. |
| `SET_SOURCE_COUNT` | `set[i]` | Not exactly one of `asset`, `primitive`, `generator`. | Keep exactly one. |
| `MISSING_SIZE` | `set[i].size_m` | Primitive or generator without `size_m`. | Add `size_m`. |
| `INVALID_SIZE` | `set[i].size_m` | A component is <= 0; for `plane` and `ground` the height must be exactly 0 and x, z > 0. | Use positive sizes. |
| `UNEXPECTED_FIELD_FOR_SOURCE` | `set[i].openings`, `set[i].color` | `openings` on a non-room, or `color` on an asset. | Remove the field. |
| `OPENING_OUTSIDE_WALL` | `set[i].openings[j]` | The opening fails if `width_m` or `height_m` is <= 0, or if it does not fit its wall: width span `offset_m ± width_m/2` within ±length/2 (north/south: `size_m[0]`, east/west: `size_m[2]`), and `[sill_m, sill_m + height_m]` within `[0, size_m[1]]` (default sill: door 0, window 0.9; edges allowed). Checked only when the room's `size_m` is valid. | Use positive width and height; shrink or move the opening. |
| `INVALID_COLOR` | colour field | Not `"#rrggbb"`. | Use six hex digits. |
| `INVALID_SCALE` | `set[i].scale`, `cast[i].scale` | Scale <= 0. | Use a positive scale. |
| `INVALID_LENS` | `camera.focal_length_mm`, `camera.sensor_mm`, `camera.near_m`, `camera.far_m` | Value <= 0, or `near_m >= far_m` (reported at `camera.near_m`). | Use positive values with near < far. |
| `UNKNOWN_LOOK_AT_TARGET` | `camera.look_at` | Object ID not in set or cast. | Use an existing ID or a point. |
| `UNKNOWN_FRAME_SUBJECT` | `require_in_frame[i]` | Entry is not a set or cast ID. | Use the ID of an existing set or cast entry. |
| `DUPLICATE_FRAME_SUBJECT` | `require_in_frame[i]` | ID already listed earlier (every later occurrence is reported) (unknown IDs are reported as UNKNOWN_FRAME_SUBJECT at every occurrence). | List each subject once. |
| `ZERO_LIGHT_DIRECTION` | `lighting.lights[i].direction` | Direction length <= 1e-6. | Use a non-zero direction. |

### 8.2 Spatial validators
Validators run after the schema check (§8.1) and the scene build. A shot with schema
errors or missing assets reports those (§7, §8.1, §8.3) and is not validated spatially.
Diagnostics are not errors of the call: a validated shot always returns a report, which
may be empty. Run `vektoris validate` (§9) to get the diagnostics.

**Diagnostic fields.**

| Field | Meaning |
|---|---|
| `code` | Stable `SCREAMING_SNAKE_CASE` code, listed in the table below. |
| `severity` | `error`: the shot is wrong, fix it. `warning`: probably wrong. `info`: a hint. |
| `objects` | Shot object IDs (set and cast) the diagnostic is about. |
| `time_range` | `from_s`, `to_s` in seconds, half-open `[from_s, to_s)`. Currently always the whole shot (`0` to `duration_s`); motion is evaluated per frame later. |
| `message` | What is wrong, with the measured values. |
| `fix` | What to change. |
| `details` | Numbers with unit-suffixed keys, for example `gap_m`. |

Diagnostics are sorted by time, severity (errors first), code, then objects. Report
format (JSON):

```json
{
  "diagnostics": [
    {
      "code": "GROUND_FLOATING",
      "severity": "warning",
      "objects": ["crate"],
      "time_range": { "from_s": 0.0, "to_s": 2.0 },
      "message": "...",
      "fix": "...",
      "details": { "gap_m": 0.3 }
    }
  ],
  "errors": 0,
  "warnings": 1,
  "infos": 0
}
```

Text format, one line per diagnostic, then the counts:

```text
warning GROUND_FLOATING [crate] 0.000-2.000 s: <message> Fix: <fix>
0 errors, 1 warnings, 0 infos
```

**`require_in_frame`.** The shot's top-level `require_in_frame` lists object IDs that
must be visible. The framing and line-of-sight validators use it as their list of
subjects; without it they have nothing to check.

**Codes.** One row per diagnostic code.

| Code | Validator | Severity | Meaning | How to fix |
|---|---|---|---|---|
| `FRAMING_SUBJECT_OUT_OF_FRAME` | `framing` | error | A `require_in_frame` subject is not visible: it is behind the camera, beyond `far_m`, or its projected box lies entirely outside the image (touching the edge counts as inside). No details. | Aim the camera at it (`camera.look_at`: its ID) or move the camera so it is in view. |
| `FRAMING_SUBJECT_CROPPED` | `framing` | warning | Part of the subject is closer than `near_m`, beyond `far_m`, or its projected box extends more than 0.5 px past an image edge. `details`: `visible_fraction` (0..1, share of the projected box inside the image). | Move the camera back, use a shorter `focal_length_mm`, or aim closer to the centre of the subject. |
| `FRAMING_SUBJECT_TOO_SMALL` | `framing` | info | The subject is fully in view but spans less than 2 % of the image width and of the image height. `details`: `screen_fraction` (the larger of the two). | Move the camera closer or use a longer `focal_length_mm`. |
| `CAMERA_INSIDE_OBJECT` | `camera_clearance` | error | The camera position is inside a closed part of an object, for example a box, a table or a wall slab of a room (the message names the part, e.g. `room/wall_north`). One diagnostic per object, in ID order; `objects` has the ID. The inside of a room is not inside anything. No details. | Move the camera out of the object. |
| `CAMERA_BELOW_GROUND` | `camera_clearance` | error | `camera.position_m[1]` is more than 0.001 m below `0`, the ground level, whether or not the shot has a `ground` object. `objects` is empty. `details`: `height_m` (the camera's y). | Raise `camera.position_m[1]` above 0. |
| `CAMERA_TOO_CLOSE` | `camera_clearance` | warning | The camera is less than 0.25 m from the nearest surface. `ground` objects do not count (low-angle shots over the ground are fine), and neither do objects the camera is inside (reported as `CAMERA_INSIDE_OBJECT`). At most one diagnostic, for the nearest object (ties: smaller ID). `details`: `distance_m`. | Move the camera at least 0.25 m away from the object. |
| `LINE_OF_SIGHT_BLOCKED` | `line_of_sight` | error | Other objects hide a `require_in_frame` subject: the camera sees less than 0.2 of its sample points. `visible_fraction` is the share of the subject's in-frame sample points (up to 64 of its vertices) that the camera can see along a straight line; blocked points are counted only if a surface of another object lies between the camera and the point. `objects` is the subject followed by the blockers (the objects that hide at least one sample point), sorted by ID. `details`: `visible_fraction` (0..1), `samples` (number of in-frame sample points). | Move the camera or the blockers so the camera sees the subject, or raise the camera to look over them. |
| `LINE_OF_SIGHT_PARTLY_BLOCKED` | `line_of_sight` | warning | Same check; the visible fraction is at least 0.2 but below 0.6. `objects` and `details` as for `LINE_OF_SIGHT_BLOCKED`. | Same as for `LINE_OF_SIGHT_BLOCKED`. |
| `GROUND_FLOATING` | `ground_contact` | warning | A prop, character or primitive hovers more than 0.02 m above its support. `objects` is the object, followed by the support object if there is one (`["cup", "table"]`; `["box"]` when the support is the implicit ground). `details`: `gap_m`. | Set `position_m[1]` to the height in the fix, which names the support. The value is absolute; for tilted objects see the note below. An object whose top touches a ceiling or the underside of something that is held up without it is not reported. If the object is mounted on a wall, ignore this warning. |
| `GROUND_SUNK` | `ground_contact` | warning | The object's bottom is more than 0.02 m below its support. `objects` as for `GROUND_FLOATING`. `details`: `depth_m`. | Raise `position_m[1]` to the height in the fix; for tilted objects see the note below. If it names a large object and a small one inside it, the small one is usually misplaced: move it onto the large object instead of raising the large one. |
| `OBJECTS_INTERPENETRATE` | `interpenetration` | warning or error | Two objects overlap. `objects` is the pair, sorted by ID. `details`: `depth_m`, an estimate of the overlap: roughly the smallest move along one world axis (X, Y or Z) that separates them. Overlaps up to 0.02 m are accepted. `warning` above 0.02 m up to 0.10 m (often invisible in a blockout), `error` from 0.10 m. The message names the two parts. Room walls and ceilings count; room floors and `ground` objects do not (sinking into those is `GROUND_SUNK`). | Do what the fix says: one move of one object, for example `move table by +0.40 m along Y`. The smaller object moves sideways; an object that sank into its support, or stands in a road tile, moves up (a larger object only up to 0.25 m, and only off something that carries it); nothing moves into the ground, and a room moves only if the other object is a room. The distance can be larger than `depth_m`, and is rounded up to 0.01 m. Validate again after moving; if the fix alternates between two directions, move the object sideways until it is clear. |
| `SCALE_IMPLAUSIBLE_SIZE` | `scale` | warning | A catalog object's height (catalog height x `scale`) is outside the range of its class. `details`: `height_m`, `min_m`, `max_m`, `scale`. | Use scale 1 or pick a different asset. |
| `SCALE_UNUSUAL_FACTOR` | `scale` | info | A catalog object, not a character, has `scale` outside 0.8-1.25. `details`: `scale`. | Use scale 1 unless you need a different size. Ignore it for Food Kit models that §6 tells you to rescale. |

The ground-contact validator checks every prop, character and primitive (not `room` or
`ground` objects, which are only supports). Its support is the highest surface under the
object's footprint, or the ground `y = 0`: rays go straight down from 9 points of the
footprint (3 × 3 at 10 %, 50 % and 90 % of its extent), starting 0.25 m above the object's
bottom (half its height for lower objects), so a table top above a chair standing under
it is not its support. The gap and the depth are measured from the object's bottom to
that height, with a tolerance of 0.02 m. A surface that the object is sunk into counts up to
0.25 m above its bottom, also for thin objects (a plate sunk 0.04 m into a table top is
measured against the top, not against what is below the table). A floor or ground object at
the same height as `y = 0` is named as the support. A surface above the object's bottom that
the object only straddles (a storage box under a table top) is not its support, and neither
are things the object carries (a ball in a bathtub, books in an open carton, a person on a
stair step). The fix height is absolute and right for upright objects whose ground point is
their bottom; for tilted objects add `depth_m` to, or subtract `gap_m` from, the current
`position_m[1]`. Catalog rugs are 0.021 m thick, so furniture standing on a rug goes to
`y = 0.021`.

Known limits of ground contact:

- An object sunk deeper than 0.25 m into another object is measured against the surface
  below it and may be reported as floating. `OBJECTS_INTERPENETRATE` reports it as well;
  trust that one.
- A thin-legged object (a table on a platform, a car on a road) sunk into another object
  may be missed by ground contact; `OBJECTS_INTERPENETRATE` reports it. Vehicles drive on
  road lanes at `y = 0.06`; at `y = 0` a car gets a warning of 0.06 m.
- A floating object with something low under it may be missed. Check by eye.
- An item centred exactly on a seam of its support can still get wrong advice at some yaws
  (`food/fish` centred on `furniture/cardboard_box_closed`, whose two lid flaps end at
  different heights: at support yaw 180 the fix is 0.54, the lower side, and at 0.58 it
  says to go down to 0.54). The same happens where separate parts of a model meet
  (`kitchenware/barrel` centred on `food/watermelon` at yaw 30 or 180 gets fix 0.00). Place
  the item 1 cm to one side of the seam, then 1 cm to the other, and use the higher fix.
- An object that hangs from something that itself counts as floating (a lamp under a
  wall-mounted cabinet) is still reported as floating, and so may be one that is sunk into
  both a floating and a held object. Five models whose top has no up-facing surface near
  their highest point (`nature/tree_trunk`, `nature/tree_autumn_trunk`, `nature/lily_large`,
  `nature/plant_flat_short`, `nature/plant_flat_tall`) are also still reported when they
  hang, and so may be very thin round wires (3 mm or less) and what hangs from them.
- A thin object sunk into a single-sheet top (`furniture/table_glass`)
  may get no ground advice or misleading advice, and `OBJECTS_INTERPENETRATE` does not report
  it either. Put the object's bottom at the top of the table, `y = 0.686`, and check by eye.
- A hollow or open object that overlaps something standing at the same height is reported
  by `OBJECTS_INTERPENETRATE`, except for the models listed in its limits below.
- A closed container with a single-sheet bottom (for example `furniture/cardboard_box_closed`)
  may be reported as sunk into an item placed inside it. Ignore the warning.
- An object on a room floor between 0.02 m and 0.25 m below `y = 0` (for objects lower than
  0.5 m: down to half their height) is reported as sunk, because the ground is `y = 0`.
  The fix "raise to 0.00" is wrong there: ignore the warning.

**Interpenetration.** `interpenetration` compares every pair of props, characters,
primitives and rooms (not `ground` objects, and not a room's floor). Each object counts as
one solid made of all its parts, so overlapping parts of one object are never reported
against each other. Things that rest on or stand under another object are fine: a ball on
the floor of a bathtub, books in an open carton, a person on a stair step, a cup on a
table, a chair under a table, furniture on a rug at `y = 0.021`.

Known limits of interpenetration:

- An object 0.02 m thick or less along a world axis is never reported, because overlaps up
  to 0.02 m are accepted (compare `dimensions_m`), for example cutlery
  (`kitchenware/cooking_knife*`, `kitchenware/utensil_*`, `kitchenware/chopstick*`,
  `kitchenware/cheese_slicer`, `kitchenware/cooking_spoon`), `food/pizza`,
  `food/*_slice`, `food/bread`, `kitchenware/cup_saucer`, thin primitives.
- Modular pieces of the same category are not compared with each other: two `structure/*`
  pieces, or two `road/*` pieces (doors in doorways, boards on windows, wall corners,
  borders, camp shelter panels, barriers on a road tile overlap on purpose). A
  `structure/*` piece is still compared with a room wall or a prop. Check the placement
  rules of section 6 by eye.
- Models without an inside are never reported when they overlap something, also when turned
  (`yaw_deg`) or enlarged: `furniture/cardboard_box_*`, `prop/bucket`; `nature/grass*`,
  `nature/plant_bush*`, `nature/flower_yellow_b`, `nature/crops_wheat_stage_a`; the trees
  `nature/tree_blocks_fall`, `tree_cone_dark`, `tree_default_fall`, `tree_small_dark`,
  `tree_tall_fall`; `terrain/cliff_top_diagonal_stone`, `cliff_waterfall_stone`;
  `terrain/ground_grass`, `terrain/patch_grass*`; `kitchenware/ginger_bread_cutter`,
  `kitchenware/utensil_*`; the tiles `terrain/ground_path_<shape>` and
  `terrain/ground_river_<shape>` with the shape `corner`, `end`, `end_closed`, `open`, `side`
  or `tile`. `nature/log`, `structure/camp_metal_panel`, `camp_metal_panel_narrow` and
  `terrain/cliff_corner_large_stone` are found.
- Often missed (found in some positions only): `nature/crops_leafs_*`,
  `nature/crops_corn_stage_a`, `_b`, `_c`, `nature/crop_carrot`, `nature/plant_flat_*`,
  `nature/tree_palm`, `nature/tree_palm_bend`, `nature/flower_*_a`, `nature/rock_flat_grass`;
  `prop/tent_small_*`, `prop/tent_detailed_*`; the tiles `terrain/ground_path_<shape>` and
  `terrain/ground_river_<shape>` with the shape `straight` or `rocks` (found in some
  positions when the tile's yaw is a multiple of 90, otherwise almost never) or `bend`,
  `bend_bank`, `corner_small`, `cross`, `side_open` or `split` (found only when the tile is
  turned to a yaw that is not a multiple of 90); `terrain/cliff_corner_inner_stone`;
  `structure/camp_metal_panel_screws*`, `structure/camp_shelter_metal_floor`,
  `structure/camp_shelter_canvas`, `structure/camp_shelter_metal_roof`;
  `road/road_end_round_barrier`; `furniture/kitchen_cabinet_upper_double`,
  `furniture/shower_round`; `furniture/bathroom_mirror` and `furniture/lamp_wall` against a
  wall; `food/corn`, `food/beet`, `food/radish`, `food/carrot`, `food/leek`, `food/chinese`,
  `food/pineapple`, `food/pepper`, `food/fries`, `food/frikandel_speciaal`,
  `food/mussel_open`, `food/bowl_cereal`, `food/candy_bar_wrapper`,
  `food/chocolate_wrapper`, `kitchenware/cake_slicer`, `kitchenware/cooking_spatula`,
  `kitchenware/cooking_fork`, `kitchenware/whisk`, `kitchenware/pizza_cutter`. Check these by
  eye.
- An object standing free inside a hollow model (a fridge, a washer) is not an overlap.
- An overlap that is small compared with the objects can be missed: check thin parts of
  large objects by eye.
- Where only a thin or curved edge is in contact, `depth_m` can read low (0.03 m instead
  of 0.05 m).
- For objects turned away from the world axes, `depth_m` is measured along the axes and can
  be a little larger than the real overlap.
- `structure/door_rotate_*` needs a room opening at least 0.93 m wide and 2.1 m high, and
  `structure/interior_doorway` one of 1.022 x 2.121 m; a narrower opening is reported
  against the room wall. Widen the opening in the room's `openings`.
- Furniture at `y = 0` on a rug gets a warning of 0.021 m; use `y = 0.021`.
- On a flat primitive box used as a road the smaller object moves sideways, not up: use a
  `road/` tile, or put the vehicle at the height of the box. A lamp that ends inside a
  ceiling slab is told to move sideways, possibly by metres; moving it down by `depth_m` is
  better.
- `terrain/cliff_block_slope_rock` and `_stone` (3.6 m wide) overlap their neighbours on
  the 3 m grid: use the `_walls` variants there.

**Scale sanity** (catalog assets only). The class is the first in this list (heights in m)
with a keyword among the words of the ID's name, then of the tags; a character without
one is a `person`: person (character, human, man, woman) 1-2.2, door
1.9-2.6, lamp (streetlight, lantern) 0.2-6, chair (armchair) 0.6-1.3, stool 0.4-0.9, sofa
(couch) 0.6-1.1, bed 0.3-1.5, desk 0.65-0.9, bench 0.35-1, shelf (bookcase, bookshelf)
0.2-2.5, table 0.35-1.2, tree 1.5-30, car 1.2-2.2. A model whose own height does not fit
its class is not checked; props get the size warning only outside 0.8-1.25.

The framing validator checks only the IDs in `require_in_frame` (§4.5). It uses the
subject's actual geometry (its projected vertices), so a camera that frames the subject
with some border is never reported. A subject without visible geometry (for example a
hidden one) is not reported. At most one framing diagnostic is reported per subject.

The line-of-sight validator also checks only the IDs in `require_in_frame`. It casts a ray
from the camera to each sample point that is inside the image and between `near_m` and
`far_m`; the subject's own geometry never blocks, and surfaces within 0.01 m of the sample
point (such as the ground under a box) are ignored. A subject with no sample point in the
image is not reported here (framing reports it). At most one line-of-sight diagnostic is
reported per subject.

### 8.3 Error reports
Every failure that is not a spatial diagnostic is reported as a list of reports
`{"code", "message", "details"}`: `code` is a stable `SCREAMING_SNAKE_CASE` string,
`message` is human-readable and `details` is always a JSON object (`{}` when empty). A
schema-invalid shot gives one report per issue (the §8.1 codes, with `details` `path` and
`fix`) and missing catalog assets give one `ASSET_MISSING` report per asset; every other
failure gives exactly one report. Codes are never renamed or removed.

| Code | Meaning | `details` | How to fix |
|---|---|---|---|
| `SHOT_UNREADABLE` | The shot file cannot be read. | none | Check the path and permissions. |
| `SHOT_PARSE_ERROR` | The file is not valid JSON/RON, has an unknown field, or has an unsupported extension (use `.json` or `.ron`). | none (line and column are in `message`) | Fix the syntax or field named in `message`. |
| `ASSET_MISSING` | A `catalog:` ID does not exist. | `object_id`, `reference`, `candidates` | Pick a candidate (§7) or request the asset. |
| `CATALOG_UNAVAILABLE` | The catalog index cannot be read or parsed. | none | Check the catalog directory. |
| `INVALID_NORMALIZATION` | A catalog entry has an invalid normalisation. | `id` | Fix the catalog entry. |
| `IMPORT_FAILED` | A glTF file or catalog model cannot be imported. | `id`, `path` (catalog entry) or `path` (glTF file; `{}` when not a read error) | Replace or repair the file. |
| `FILE_ASSET_FAILED` | A `file:` asset cannot be imported. | `object_id`, `path` | Check the path (relative to the shot file) and the glTF. |
| `PRIMITIVE_FAILED` | A primitive cannot be built with its size. | `object_id` | Use a valid `size_m` for that primitive. |
| `GENERATOR_FAILED` | A generator (room, ground) cannot be built. | `object_id` | Use a valid `size_m` and openings. |
| `INVALID_LENS` | The camera lens is invalid when the camera is built. | `reason` | Use positive lens values with `near_m` < `far_m`. |
| `DEGENERATE_LOOK_AT` | The camera is at its look-at point. | none | Move the camera or the target. |
| `INVALID_ASPECT` | The output aspect ratio is not finite and positive. | `aspect` | Use a positive output size. |
| `SCENE_ERROR` | The scene graph rejected a node. | none | Report this; it indicates an internal inconsistency. |
| `INVALID_OUTPUT_SIZE` | The output size is 0 or above the GPU limit. | `width_px`, `height_px`, `max_px` | Use 1..=`max_px`. |
| `GPU_UNAVAILABLE` | No usable GPU adapter or device. | none | Run on a machine with a GPU. |
| `GPU_ERROR` | The GPU failed while rendering or reading back. | none | Retry; use a smaller output size. |
| `IO_ERROR` | An image could not be written. | none | Check the output path. |
| `NO_FRAMES` | A contact sheet was requested with no frames ("a contact sheet needs at least one frame"). | none | Request at least one preview frame. |
| `INVALID_TIME` | A requested time (`render` still or `preview` `--time`) is not finite or outside `[0, duration_s)`, or no preview time was given. | `time_s`, `duration_s` | Use a time within the shot. |
| `VALIDATION_INPUT_INVALID` | The validator input built from the shot was rejected (duplicate object, unknown subject, empty output size or time range). Unreachable for shots that pass schema validation. | none (the reason is in `message`) | Report this; it indicates an internal inconsistency. |

## 9. Command-line interface

Run `vektoris <command>`; `vektoris --help` lists the commands and `vektoris <command> --help`
documents one.

**Exit codes** (every command):

| Code | Meaning | What to do |
|---|---|---|
| `0` | Success. | none |
| `1` | The input has problems you must fix: schema errors, missing assets, validation errors, a missing shot file (any `vektoris::Error` except a render failure). | Read the errors and edit the shot. |
| `2` | Usage error (clap: unknown command, bad argument) or environment failure (no GPU, output file cannot be written). | Fix the command line, or report the environment problem; editing the shot will not help. |

**Error output.** Without `--json`, each error is one line on stderr:
`error {code}: {message}`. With `--json` (commands that support it), stdout holds one
document: `{"ok": false, "errors": [{"code": "...", "message": "...", "details": {...}}]}`.
`code`, `message` and `details` are the error reports of section 8. A CLI-only failure to
write an output file or to write to stdout uses the code `OUTPUT_WRITE_FAILED`; a broken
stdout is reported as a text line on stderr only, also with `--json`.

**`vektoris schema [shot]`** prints the JSON Schema of a shot file to stdout and exits 0. The
output is identical to `docs/schema/shot.schema.json` (section 4.7). `shot` is the default and
only kind; `sequence` is rejected with exit 2 until sequence files exist.

**`vektoris validate <shot> [--json] [--catalog DIR]`** loads the shot (`.json` or `.ron`),
builds the scene and runs the spatial validators (section 8.2). `--catalog` uses a catalog
directory instead of the bundled one.

Text output (stdout): one line per diagnostic, then the summary line. A clean shot prints only
`0 errors, 0 warnings, 0 infos`.

```text
warning GROUND_FLOATING [crate] 0.000-2.000 s: crate floats 0.30 m above the ground Fix: set crate's position_m[1] to 0.00 so it stands on the ground; ignore this if crate is mounted on a wall
0 errors, 1 warnings, 0 infos
```

With `--json`, stdout holds one document with the keys `ok`, `errors` and (when the
validators ran) `report`:

```json
{"ok": true, "errors": [], "report": {"diagnostics": [{"code": "GROUND_FLOATING", "severity": "warning", "objects": ["crate"], "time_range": {"from_s": 0.0, "to_s": 2.0}, "message": "...", "fix": "...", "details": {"gap_m": 0.3}}], "errors": 0, "warnings": 1, "infos": 0}}
```

`ok` is `false` iff the report has an `error` diagnostic. If the shot cannot be validated
(schema errors, missing assets, unreadable file), `errors` lists the error reports (section
8.1, 8.3), `ok` is `false` and there is no `report` key; text mode prints them to stderr.

Exit codes: `0` no `error` diagnostics (warnings and infos do not fail), `1` errors to fix
(error diagnostics or an input that cannot be validated), `2` environment failure.

**`vektoris preview <shot> --out DIR [--time S]... [--cell-width PX] [--shading flat|clay] [--no-labels] [--catalog DIR] [--json]`**
renders a contact sheet of the shot and writes it as PNG files. It does not run the validators:
it shows whatever the shot describes, so a broken shot is still previewable (use `validate`
for diagnostics).

| Argument | Default | Meaning |
|---|---|---|
| `--out DIR` | required | Output directory, created if missing. |
| `--time S` | `0` | Time in seconds of a camera panel, in `[0, duration_s)`; repeat for several panels (`--time 0 --time 1.5`). |
| `--cell-width PX` | `480` | Width of each panel in pixels; the height follows the shot's output aspect ratio. |
| `--shading` | `flat` | `flat` (per-face colours) or `clay` (one neutral clay colour, sRGB `#b9b2a6`). |
| `--no-labels` | labels on | Omit object labels on plan and elevation. |
| `--catalog DIR` | bundled | Catalog directory. |
| `--json` | off | One JSON document on stdout instead of text. |

Layout: camera panels (one per `--time`, in that order) on top, each captioned with its time;
below them the plan (top view, north = -Z up) and the elevation (seen from +X, -Z to the
right). Plan and elevation label every object with its shot ID and show the camera as a red
marker with its field-of-view lines. In this version scenes are static, so every time shows the
same scene.

Files written (existing files with the same names are overwritten, nothing else is touched):
`contact_sheet.png` (the whole sheet), `camera_00.png`, `camera_01.png`, ... (one per time, in
`--time` order), `plan.png`, `elevation.png`. Text output: one line `wrote <path>` per file in
that order. With `--json`:

```json
{"ok": true, "files": [{"kind": "contact_sheet", "path": "preview/contact_sheet.png"}, {"kind": "camera", "time_s": 0.0, "path": "preview/camera_00.png"}, {"kind": "plan", "path": "preview/plan.png"}, {"kind": "elevation", "path": "preview/elevation.png"}]}
```

Errors use the envelope above; exit `1` for shot problems including `INVALID_TIME` (a time
outside the shot), `2` for GPU failures or files that cannot be written (`OUTPUT_WRITE_FAILED`).
If the shot fails, no output directory is created. If writing a file fails, the files
already written stay in the directory; rerunning overwrites them.

*Not yet available:* `render` (#54).

## 10. MCP tools

*Not yet available (#56).*

## 11. Worked examples

### 11.1 Kitchen, static

The file is `examples/shots/kitchen_static.json`. Check it with `vektoris validate
examples/shots/kitchen_static.json` and look at it with `vektoris preview
examples/shots/kitchen_static.json --out preview/`. Every example in this guide that is
tagged `json shot`, `ron shot`, `json sequence` or `ron sequence` is checked by the test
suite, so examples always match the current schema.

```json shot
{
  "shot": "kitchen_static",
  "duration_s": 2.0,
  "fps": 24,
  "output": { "width_px": 640, "height_px": 360 },
  "set": [
    {
      "id": "kitchen",
      "generator": "room",
      "size_m": [6.0, 2.6, 6.0],
      "openings": [
        { "wall": "north", "kind": "window", "offset_m": -0.72, "width_m": 1.4, "height_m": 1.2, "sill_m": 1.0 },
        { "wall": "west", "kind": "door", "offset_m": -1.1, "width_m": 0.9, "height_m": 2.0 }
      ]
    },
    { "id": "fridge", "asset": "catalog:furniture/kitchen_fridge_small", "position_m": [-2.54, 0.0, -2.69] },
    { "id": "stove", "asset": "catalog:furniture/kitchen_stove", "position_m": [-1.63, 0.0, -2.52] },
    { "id": "sink", "asset": "catalog:furniture/kitchen_sink", "position_m": [-0.72, 0.0, -2.52] },
    { "id": "cabinet", "asset": "catalog:furniture/kitchen_cabinet_drawer", "position_m": [0.19, 0.0, -2.52] },
    { "id": "shelf", "asset": "catalog:furniture/bookcase_open_low", "position_m": [1.07, 0.0, -2.72] },
    { "id": "lamp", "asset": "catalog:furniture/lamp_square_table", "position_m": [1.15, 0.777, -2.72] },
    { "id": "table", "asset": "catalog:furniture/table", "position_m": [0.1, 0.0, -0.5] },
    { "id": "chair_north", "asset": "catalog:furniture/chair", "position_m": [0.1, 0.0, -1.22] },
    { "id": "chair_west", "asset": "catalog:furniture/chair", "position_m": [-1.05, 0.0, -0.5], "yaw_deg": 90.0 },
    { "id": "chair_south", "asset": "catalog:furniture/chair", "position_m": [0.3, 0.0, 0.22], "yaw_deg": 180.0 },
    { "id": "plate", "asset": "catalog:kitchenware/plate", "position_m": [0.3, 0.686, -0.25] },
    { "id": "coffee", "asset": "catalog:food/cup_coffee", "position_m": [0.55, 0.686, -0.35] },
    { "id": "bowl", "asset": "catalog:kitchenware/bowl", "position_m": [0.6, 0.686, -0.55] },
    { "id": "apple", "asset": "catalog:food/apple", "position_m": [0.564, 0.709, -0.57] },
    { "id": "orange", "asset": "catalog:food/orange", "position_m": [0.634, 0.709, -0.57] },
    { "id": "lemon", "asset": "catalog:food/lemon", "position_m": [0.6, 0.709, -0.51] },
    { "id": "pot", "asset": "catalog:kitchenware/pot", "position_m": [-1.456, 0.924, -2.44] },
    { "id": "plant", "asset": "catalog:furniture/plant_small1", "position_m": [0.4, 0.882, -2.6] },
    { "id": "books", "asset": "catalog:furniture/books", "position_m": [1.0, 0.273, -2.72] }
  ],
  "camera": { "position_m": [2.4, 1.5, 2.3], "look_at": "table", "focal_length_mm": 30.0 }
}
```

- The room is centred on the origin: the north wall's inner face is at `z = -3`; openings use
  `offset_m` from the wall's centre.
- `position_m` is the ground point: a 0.945 m deep unit against that wall is centred at
  `z = -2.52`. Chairs face +Z; `yaw_deg` 0, 90 and 180 turn them towards the table.
- Things on things: `y` is the support height (table top 0.686, worktop 0.882, lower shelf
  board 0.273, stove grate 0.924, bowl floor 0.709). If unsure, start above the support:
  `validate` reports `GROUND_FLOATING` and the fix names the height, rounded to 0.01 m (a
  bowl: 0.71 to 0.76, the rim for the apple). An object left at `y = 0` under a table is not reported (§8.2).
- `look_at: "table"` aims at the table's bounds centre. No `lighting` means the default rig.

## 12. Limits and known gaps

- Blockout fidelity only: flat colours, simple lighting. Asset textures are reduced to one
  flat colour per triangle; vertex colours are ignored.
- Characters (Phase 4): humanoids on one standard skeleton; no faces, fingers, clothing or
  hair; no animals. Children are approximated by scaling a teen body.
- Motion clips come from game-oriented libraries; everyday actions (cooking, typing,
  hugging) are thin.
- Rendering is tested on Apple Silicon (Metal).
- Wall-mounted objects (wall shelves, pictures) are reported as `GROUND_FLOATING` (warning),
  because a chair floating next to a wall must be reported too; the fix says to ignore it
  for such objects. Objects that hang (a lamp whose top touches a ceiling or the underside
  of a slab) are not reported. There is no opt-out yet.
