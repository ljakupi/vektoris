# Pack manifests

A pack manifest `catalog/packs/<pack>.json` describes how a source pack that a human
downloaded into `catalog/staging/<pack>/` becomes catalog entries. Agents never download
packs. Ingest with:

```
cargo run -p vektoris-assets --example ingest -- catalog/packs/<pack>.json
```

The files are read from `catalog/staging/<pack>/`, copied to
`catalog/core/<source>/<pack>/` (with every external buffer and image they reference,
relative paths preserved) and merged into `catalog/index.json`, sorted by ID. Re-running
is idempotent. Nothing is written if any check fails.

## Format

```json
{
  "pack": "furniture_kit",
  "source": "kenney",
  "license": {
    "spdx": "CC0-1.0",
    "author": "Kenney",
    "source_name": "Furniture Kit",
    "source_url": "https://kenney.nl/assets/furniture-kit"
  },
  "normalize": { "scale": 1.0, "up": "+y", "forward": "+z" },
  "files": [
    {
      "path": "Models/GLTF format/chairCushion.glb",
      "id": "furniture/chair_cushion",
      "tags": ["chair", "seat"],
      "description": "Chair with a cushion"
    }
  ]
}
```

- `pack`, `source`: plain directory names (the target is `core/<source>/<pack>/`).
- `license`: only `CC0-1.0` is accepted; copied into every entry.
- `normalize`: one rule for the whole pack (scale to metres, source up axis, source
  forward axis). `offset_m` is computed per file so the ground point is at the origin.
- `files[].forward` (optional): the source axis this file faces; it replaces
  `normalize.forward` for that file only (dimensions and `offset_m` use it). Omitted: the
  pack's value. A value parallel to the pack's `up` is `InvalidNormalization` for that ID.
- `base_color_encoding` (optional): `"linear"` (default) or `"srgb"`, how the `baseColorFactor` of
  the pack's files is read, see "Base colour encoding". It is copied into every entry of the pack
  and not written when it is `linear`.
- `files[].path`: path inside the staging pack; `id`: `"<category>/<name>"` in
  snake_case; `tags`, `description`: search data.

Unknown fields are rejected.

## Texture colours

The renderer draws one flat colour per mesh. A material's `baseColorTexture` (typically
a palette texture such as Kenney's `colormap.png`) is therefore baked when a file is
imported: each triangle takes the texel at the mean of its three UVs, multiplied by
`baseColorFactor`, and triangles with the same colour become one mesh. Entries keep the
source file unchanged. A file whose texture cannot be baked (no UV set, unreadable or
unsupported image) is rejected by ingestion with `TextureNotBaked`. Vertex colours are
ignored.

## Base colour encoding

glTF stores `baseColorFactor` as linear values, and `import_gltf(path)` reads it that way. Two
Kenney kits have no textures and keep their colours only in the factor, written as **sRGB** values
against the specification: the Nature Kit and the Furniture Kit. Read as linear they render too
pale (the Nature Kit `grass` factor (0.173, 0.847, 0.722) is `#2cd8b8` as sRGB but `#73eddd` as
linear). Their manifests set `"base_color_encoding": "srgb"`; ingestion and `Catalog::load_model`
then decode each RGB factor with the sRGB transfer function before use (alpha and texel colours
are not affected; a palette texture is always read as sRGB). The other seven kits take their
colours from a palette texture with the factor (1, 1, 1), so they need no setting; the only exception is the untextured material `glass` of the Building Kit and the Food Kit, see below. Models
placed with `file:` are always read as linear.

To find out which encoding an untextured kit uses, list the `baseColorFactor` of each material its
models use, then count the opaque pixels in the previews of the models that use it (`Side/<model>.png`,
`Isometric/<model>_NE.png`, `Isometric/<model>_SW.png`) that are within 2 per channel of the factor times 255 (sRGB reading) and of the sRGB encoding of
the factor (linear reading). The kit uses the reading that matches many pixels. Lit surfaces are
shaded, so exact matches are rare. Nature Kit: `grass` 35129 pixels as sRGB, 0 as linear. Furniture
Kit: `wood` 355 as sRGB, 10 as linear; `metalDark` 278 and 0. If a kit has only few or no matching
pixels either way, do not guess: compare renders of two models with the previews and ask. The
material `glass` (0.752, 0.853, 1.0, alpha 0.5, `BLEND`) of the Building Kit and the Food Kit
(10 and 2 models) is left linear: its previews show it half transparent and lit to near white, so
neither reading can be told from them.

## Doubled triangles

Some files store a surface twice: every triangle of it exists a second time with the same
three positions and opposite winding (one layer per side, often with different materials).
Inside/outside tests count two layers as none, so `OBJECTS_INTERPENETRATE` would never
report such a model. The importer therefore drops, per glTF mesh and across all its
primitives, one triangle of each such pair (positions rounded to 1e-5 m in mesh space). The
triangle that comes first in the imported mesh order (after texture baking) stays, so the
colours stay as they were. Triangles with the same winding are not touched, and the
triangles are dropped before normals are computed. Three layers of one triangle are paired
one by one (A, reversed A, A leaves one A).

This is done only if what remains is **closed**: every directed edge of the remaining
triangles occurs as often as its opposite, counted over the whole glTF mesh. Otherwise the
mesh is imported unchanged, for two reasons:

- It would stay open: cartons, buckets and tents made of doubled sheets, single sheets,
  models without a bottom. With one layer dropped such a container would count as filled,
  and things placed inside it would be reported as overlapping it.
- Its first-drawn layer mixes outer and inner triangles, so the directed edges do not match
  although there is no hole (for example five trees and `terrain/cliff_waterfall_stone`).

Files with invalid indices or non-finite positions are not cleaned and give the usual import
errors. Entries keep the source file unchanged; the clean-up happens at import and does not
change the bounds. In the current kits 18 models have at least one cleaned mesh (among them
`nature/log`, `structure/camp_metal_panel`, `terrain/cliff_corner_large_stone`); the four
burgers and `food/sub` are cleaned only in part, because some of their meshes stay open.
190 more models have doubled triangles and are imported unchanged.

## Kenney kits

Every model of a Kenney kit becomes one catalog entry (`catalog/core/kenney/<pack>/`).
Manifests: `kenney_furniture_kit.json` (140 models), `kenney_city_kit_suburban.json`
(40 models), `kenney_city_kit_commercial.json` (41), `kenney_city_kit_roads.json` (95),
`kenney_car_kit.json` (50), `kenney_survival_kit.json` (80), `kenney_building_kit.json`
(79), `kenney_nature_kit.json` (329, the complete kit: vegetation and props, then the terrain
models `cliff_*`, `ground_*`, `rock_*`, `stone_*`), `kenney_food_kit.json` (200). These are all nine staged
kits (1054 models). Later kits follow the same rules and append a row to `catalog/LICENSES/kenney.md`.

### IDs and categories

- ID = `<category>/<name>`; both parts match `^[a-z][a-z0-9_]*$`, no `__`, no trailing `_`.
  IDs are unique across the whole catalog: ingestion silently *updates* an existing ID,
  so the first ingest of a pack must report `updated 0`.
- Name = the file stem in snake_case: `-` becomes `_`, `_` is inserted before an
  uppercase letter that follows a lowercase letter or digit, then everything is
  lowercased (`chairCushion` -> `chair_cushion`, `fence-1x2` -> `fence_1x2`,
  `plantSmall1` -> `plant_small1`). Only deliberate renames deviate: the
  `interior_` prefix on Furniture Kit room pieces (`wall` -> `interior_wall`), typo
  `wallCornerRond` -> `interior_wall_corner_round`, `bear` -> `teddy_bear`,
  `building-type-<x>` -> `house_<x>`, `tree-large` -> `tree_poplar_large`,
  `tree-small` -> `tree_poplar_small`. City Kit Commercial: `building-<x>` ->
  `building/commercial_<x>`, `building-skyscraper-<x>` -> `building/skyscraper_<x>`,
  `low-detail-building-<x>` -> `building/low_detail_<x>`, `low-detail-building-wide-<x>`
  -> `building/low_detail_wide_<x>`. City Kit Roads: `tile-slantHigh` ->
  `road/tile_slant_high`. Car Kit: `cone`, `cone-flat` -> `street/traffic_cone`,
  `street/traffic_cone_flat`; `box` -> `prop/cardboard_box` (`prop/box` stays free for the
  Survival Kit). Survival Kit: `fence*`, `floor*`, `metal-panel*` ->
  `structure/camp_<name>`; `structure` -> `structure/camp_shelter`, `structure-<x>` ->
  `structure/camp_shelter_<x>`; `grass` -> `nature/grass_clump`, `grass-large` ->
  `nature/grass_clump_large`; `tree`, `tree-tall`, `tree-autumn`, `tree-autumn-tall` ->
  `nature/tree_pine`, `tree_pine_tall`, `tree_pine_autumn`, `tree_pine_autumn_tall`; other
  `tree-*` and `rock-*` -> `nature/<name>`; `patch-grass*` -> `terrain/patch_grass*`;
  everything else -> `prop/<name>`. Building Kit: every file -> `structure/<name>`. Nature Kit
  terrain: `cliff_*` and `ground_*` -> `terrain/<name>`, `rock_*` and `stone_*` -> `nature/<name>`
  (`nature/rock_large_a`, `nature/stone_tall_j`; no clash with the Survival Kit's `rock_a`). Food Kit:
  every name is the file stem in snake_case except the five typos `advocado-half` ->
  `food/avocado_half`, `bottle-musterd` -> `food/bottle_mustard`, `chopstic-decorative` ->
  `kitchenware/chopstick_decorative`, `ice-cream-cne` -> `food/ice_cream_cone`, `wholer-ham` ->
  `food/whole_ham_long` (a second, longer ham leg); `rollingPin` -> `kitchenware/rolling_pin`.
- Categories: `furniture` (indoor furniture, appliances, electronics, decor), `structure`
  (modular building parts: walls, floors, doorways, doors, windows, stairs, fences,
  gates, bridges), `building` (complete buildings), `street` (urban street props and
  paving, street furniture, signs, lights, poles, cones), `nature` (trees, plants, rocks),
  `road` (road, bridge and tile pieces), `vehicle` (cars, trucks, tractors, karts, wheels
  and car parts); `prop` (loose props: camp gear, tools, containers, tents), `terrain`
  (flat ground patches, Nature Kit cliffs and ground tiles), `food` (food and drinks, and the
  containers shown with food or drink in them), `kitchenware` (empty cookware, tableware, utensils
  and tools; see "Food Kit categories").
- Furniture Kit room pieces (`wall*`, `floor*`, `doorway*`, `paneling`, `stairs*`) are
  `structure/interior_<name>`; the plain names `structure/wall`, `structure/floor_half`,
  ... stay free for the Building Kit.
- Near-duplicate variants are all kept; their tags tell them apart.

### Tags and descriptions

Search has no stemming and no synonyms, so agents only find words that are literally in
the ID name, the tags or the description (name token 3 points, tag 2, description 1).
Write them per model after looking at the preview image.

- At least 3 tags, one lowercase word each (`[a-z0-9]+`), no duplicates in an entry.
- Tags: the object noun in singular, its common synonyms (sofa -> `couch`, fridge ->
  `refrigerator`, television -> `tv`, bookcase -> `bookshelf` + `shelf`, lounge chair ->
  `armchair`, doorway -> `door`, rug -> `carpet`, trashcan -> `trash` + `bin`, house ->
  `home` + `building`), the room or setting (`kitchen`, `bathroom`, `bedroom`, `living`,
  `office`, `garden`, `street`, `suburban`) and distinguishing words (material and colour
  words in the forms agents might type, e.g. `wood` and `wooden`; `round`, `square`,
  `modern`, `cushion`, `open`, `closed`, `large`, `small`).
- Description: one sentence of 10-120 characters saying what the object is and how it
  differs from its siblings.
- When a kit's previews are too small to read, render the GLB from two sides and write
  what it shows. The 21 suburban houses are told apart by storeys (`bungalow`, `single`,
  `two`, `storey`), roof (`gabled`, `flat`, `shed`) and features (`garage`, `porch`,
  `dormer`, `chimney`, `solar`, `carport`, `terrace`).

### Scale

All kits are +Y up (for the facing direction see "Forward axis" below) and use arbitrary
source units (about one unit per "tile"),
so each pack needs one `normalize.scale` (all models of a pack share it, which keeps
their relative sizes). The three city kits share one grid (road tile 1.0), so City Kit
Commercial and City Kit Roads use exactly the suburban factor; cars are measured
against the roads.

#### Forward axis

All Kenney packs use `"up": "+y"`. `forward` is the direction the front of the model
faces in the source file: `+z` for every pack except **City Kit Commercial, which uses
`-z`** (its shop fronts, entrances and low-detail fronts face -Z in the source, so they
face +Z after normalisation). The Suburban houses also front -Z in the source and the
Roads kit's signs, traffic lights and highway gantries (including their loose `*_object_*`
parts) face -X in the source; a pack-wide value would also turn the neighbouring pieces, so
those files carry a per-file `"forward": "-z"` / `"-x"` (`files[].forward`, see "Format").
`street/road_sign_empty_hanging` is a post with a side arm and no face; it keeps the
pack's `+z`. Symmetric commercial pieces
(awnings, overhangs, parasols) are unaffected. **The Building Kit uses `+x`**: its walls are
thin along X, and every asymmetric piece agrees that +X is the outside of a building (the
corner columns and plinths sit on the +X/+Z outer corner, the siding ribs of `plating*`, the
overhanging lip of `border*` and the parapets of `roof_flat_*` are on +X), while the nails
of `barricade_*` and the bolts of `plating_detailed*` are on the -X (inner) face. With
`forward: +x` walls run along X and their outside faces +Z. Windows, doorways and doors are
the same on both faces. After normalisation the only pieces whose detail faces -Z are the
barricades (planks and nails) and the bolt heads of `plating_detailed*`: that is the inner
side, as in a house seen from the front. The **Nature Kit uses `-z`**: the sign
panel, the open ends of both open tents and the face of `statue_head` are on -Z in the source; the
small window of every tent is on +Z in the source. The terrain models of the same kit were looked
at too: the cave opening of `cliff_cave_rock` and the water of `cliff_waterfall_rock` also face -Z
in the source, so `-z` turns them to +Z and the terrain issue keeps this axis. The Survival Kit stays `+z` (the `chest` clasp is
on +Z, the hinges on -Z; most other pieces are symmetric). **The Food Kit uses `+x`**: the labels of
bottles, shakers and cartons, the cut faces of halves and the loaf, the tap of `barrel`, the
openings of boxes and the front of the take-away `chinese` box face +X in the source, so they face
+Z after normalisation. Not covered by one axis: cup handles point to +X (`kitchenware/cup`,
`food/cup_coffee`, `food/cup_tea`; the handle of `kitchenware/mug` points to +Z), the handle of
`frying_pan` to +X, cutlery and tools lie along Z with the head to -Z and the handle to +Z (the two chopsticks lie along X), the
head of `food/fish` is at -X and the bone of the hams at +X.

#### Scale: Furniture Kit

| Reference | Raw height | Target | Result at 2.1 |
|---|---|---|---|
| `doorway` | 1.01 | about 2.0-2.2 m | 2.12 m |
| `chair` | 0.47 | 0.7-1.1 m (seat back) | 0.99 m |
| `table` | 0.327 | 0.65-0.85 m | 0.69 m |
| `kitchenFridge` | 0.92 | about 1.7-2.0 m | 1.93 m |
| `wall` | 1.29 | room height 2.4-2.8 m | 2.71 m |

Allowed range for the doorway and table together: about 1.99-2.27. **Chosen: 2.1.**

#### Scale: City Kit Suburban

| Reference | Raw size | Target | Result at 6.0 |
|---|---|---|---|
| `fence` | 0.27 high | 1.0-1.8 m | 1.62 m |
| `tree-large` | 0.767 high | 4-8 m | 4.60 m |
| `path-long` | 0.2 wide | 1.0-1.5 m | 1.20 m |
| `driveway-long` | 0.36 wide | about 2-3 m | 2.16 m |
| `building-type-a` | 0.834 high | 4-7 m | 5.0 m |

Allowed range from fence, tree and path: about 5.22-6.66. **Chosen: 6.0.**

#### Scale: City Kit Commercial and City Kit Roads

Both use the suburban factor **6.0** (checked by a test), so a road tile is 6 m wide and
the houses of the Suburban kit fit next to the shops.

| Reference | Raw size | Target | Result at 6.0 |
|---|---|---|---|
| `road-straight` | 1.0 wide | two lanes, about 5-9 m | 6.0 m |
| `light-square` | 0.6 high | street light 3-8 m | 3.6 m |
| `traffic-light` | 0.515 high | 2.5-6 m | 3.1 m |
| `construction-cone` | 0.094 high | 0.3-0.9 m | 0.56 m |
| `dumpster` | 0.209 high | 1.0-1.6 m | 1.25 m |
| `building-a` (commercial) | 1.293 high | 6-12 m | 7.8 m |
| `building-skyscraper-d` | 5.47 high | skyscraper | 32.8 m |

#### Scale: Car Kit

Cars are stylised (short and tall), so the factor follows the sedan and the wheel, and
the result is checked against the 6 m road.

| Reference | Raw size | Target | Result at 1.25 |
|---|---|---|---|
| `sedan` width | 1.5 | 1.6-2.0 m | 1.88 m |
| `sedan` length | 2.55 | at least 3.0 m (faces Z) | 3.19 m |
| `wheel-default` | 0.6 diameter | 0.55-0.8 m | 0.75 m |

Allowed range from the sedan width and length and the wheel: about 1.18-1.33.
**Chosen: 1.25.** A sedan is 1.9 m wide in a 6 m road (about 3 m per lane). Wheels and
`debris-*` parts have their origin at the wheel centre; ingestion computes the ground
offset per file, so they rest on the ground.

#### Scale: Survival Kit

The kit is small (a fence is 0.52 units high), so one factor brings the people-sized
tools, barrel and tent to real size.

| Reference | Raw height | Target | Result at 2.6 |
|---|---|---|---|
| `fence` | 0.517 | 1.0-1.8 m | 1.35 m |
| `tent` | 0.491 | 1.2-2.2 m | 1.28 m |
| `barrel` | 0.344 | 0.7-1.0 m | 0.89 m |
| `tool-axe` | 0.256 | 0.5-0.9 m | 0.67 m |
| `box` | 0.25 | cube of about 0.6 m | 0.65 m |
| `tree` | 1.411 | pine of 3-6 m | 3.7 m |

Allowed range from fence, tent, barrel and axe: about 2.44-2.91. **Chosen: 2.6.** The
modular `camp_*` pieces form a grid of 0.5 raw units = 1.3 m per cell.

#### Scale: Building Kit

| Reference | Raw size | Target | Result at 1.0 |
|---|---|---|---|
| `wall` | 2.4 high, 2.0 wide | room height 2.3-3.2 m | 2.4 m |
| `door-rotate-square-a` | 2.1 high | 1.9-2.3 m | 2.1 m |

Allowed range from wall and door: about 0.96-1.09. **Chosen: 1.0** (the kit is already in
metres; a module is 2 m wide, "wide" pieces 4 m). **Forward axis: `+x`**, reasoning above.
Every file is grounded on the centre of its own bounding box, so pieces that are
off-centre in the source lose that offset. The agent guide §6 gives, for each of them, the
position that restores its place next to its neighbour: `wall_corner*` (including the
column variants), `border*`, `barricade_*`, `roof_flat_side`, `roof_flat_corner*`,
`floor_quarter`, `stairs_*_short` and the gutter elbows. The Survival Kit has the same
effect for `camp_fence*`, `camp_shelter_metal_wall` and `camp_shelter_metal_doorway`;
`plating` and `plating_detailed` are also off-centre in the source (0.5 m in x); they place
normally by their own centre. `camp_metal_panel*` is centred in its file and goes 0.6 m from a
frame's centre to close a side.
Zero-thickness `terrain/patch_grass*` needs `y = 0.01` over a ground.

#### Scale: Nature Kit

One manifest for the whole kit (329 files, all ingested); the vegetation and props issue created it,
the terrain issue appended `cliff_*`, `ground_*`, `rock_*`, `stone_*` with the same `normalize` block and
licence. Each `stone_<shape>` has the geometry of `rock_<shape>` (`stone_large_a`, `rock_large_a`) with
light blue-grey stone instead of grass on earth, except `stone_tall_f` and `stone_tall_g`, which are mirrored (x flipped).

| Reference | Raw size | Target | Result at 3.0 |
|---|---|---|---|
| `fence_simple` | 0.345 high | 0.9-1.3 m | 1.04 m |
| `canoe` | 1.15 long | 3-5 m | 3.45 m |
| `tent_detailedClosed` | 0.561 high | 1.2-2.2 m | 1.68 m |
| `tree_default` | 1.708 high | 4-10 m | 5.12 m |
| bridge and fence modules, `cliff_block_rock`, ground tiles | 1.0 wide | 3 m module | 3.0 m |

Allowed range from these: about 2.61-3.77. **Chosen: 3.0** (a 1 m raw tile becomes 3 m).
**Forward axis `-z`** (reasoning above). Every file is placed by the centre of its own bounding
box. Most models have their lowest point 0.05 raw (0.15 m) below their origin, which ingestion
removes; the exceptions are `bridge_center_stone_round` and `bridge_center_wood_round`, whose
lowest point is 0.1 raw above the origin, so next to their `bridge_side_*_round` end pieces they
need `y = 0.45`. Off-centre in the source (offsets in the agent guide section 6): the straight
fences (`fence_simple`, `fence_simple_center`, `fence_simple_high`, `fence_simple_low`,
`fence_planks`, `fence_planks_double`, `fence_gate`) lie on a tile edge 1.4 m from the tile
centre, `hanging_moss` 1.45 m, path and crop-row corners and ends 0.3-0.6 m, and the trunk of
`tree_thin` and its variants 0.3 m.

Terrain: the 56 cliff pieces and the 29 ground tiles share the 1.0 raw (3 m) grid: `cliff_block_*` and
every ground tile are 3 m squares. Base-height exception: the lowest point of every cliff, rock, stone and
of `ground_grass` is 0.05 raw (0.15 m) below the origin, but that of the other 28 ground tiles
(the path and river tiles, including the flat `ground_path_open` and `ground_river_open`) is 0.10 raw
(0.30 m) below it: ingestion grounds each file at its own lowest point, so a tile with a rim has its
bed at the origin and its grass rim 0.15 m higher, and `ground_grass`, `ground_path_open` and
`ground_river_open` are flat (height 0). Next to a rimmed tile, `ground_grass` and the cliffs therefore need
`y = 0.15` above the tile's `y`. Off-centre pieces (offsets in the agent guide section 6, at
`yaw_deg: 0` in placement axes): `cliff_rock`/`_stone`, `cliff_cave`, `cliff_waterfall` 1.247 m from
the tile centre towards the wall (-Z), `cliff_top` and `cliff_waterfall_top` 1.097 m, `cliff_large` and
`cliff_half` 0.872 m, the corner posts 1.247, 1.097 and 0.872 m on both axes, `cliff_diagonal` 0.253 m,
`cliff_top_diagonal` 0.403 m, `cliff_steps` and `cliff_steps_corner` 0.075 m; every other terrain
file, rocks and stones included, is centred. `cliff_block_slope_rock` and `_stone` are 3.6 m wide and overhang their tile
by 0.3 m on each side. The terrain fronts agree with `-z`: walls, caves, waterfalls, steps and slopes
face +Z after normalisation.

#### Scale: Food Kit

The kit is modelled oversized and not to one scale, so one factor brings the plate, the bottle,
the apple and the mug into range and individual models stay off (see "Caveats").

| Reference | Raw size | Target | Result at 0.36 |
|---|---|---|---|
| `plate` | 0.892 wide | 0.24-0.34 m | 0.32 m |
| `wine-red` | 0.699 high | 0.24-0.36 m | 0.25 m |
| `apple` | 0.191 high | 0.06-0.11 m | 0.069 m |
| `mug` | 0.273 high | 0.08-0.13 m | 0.098 m |

Allowed range from these four: about 0.343-0.381. **Chosen: 0.36.** **Forward axis `+x`**, reasoning
in "Forward axis" above. Every file is placed by the centre of its own bounding box.

#### Food Kit categories

All 200 files have an ID. `food/` holds food, drinks and containers shown with food or drink in
them (`bowl_soup`, `bowl_broth`, `bowl_cereal`, `pan_stew`, `pot_stew`, `plate_dinner`,
`plate_sauerkraut`, `styrofoam_dinner`, `can_open`, `chinese`, `cup_coffee`, `cup_tea`, `soda_glass`,
`cocktail`, `sundae`, `soy`, `fries`, `frikandel_speciaal`, `salad`, `soda`, `frappe`, `honey`,
`peanut_butter`). `kitchenware/` holds empty cookware, tableware, utensils and tools. Decision for the
borderline files, "is it shown with food in it?": **all eight go to `kitchenware/`** because they show
nothing edible: `bag`, `bag_flat` (closed paper bags), `barrel` (closed keg), `fries_empty`,
`pizza_box` (empty, lid open), `popsicle_stick` (a bare stick), `steamer` (closed, lid on) and
`styrofoam` (empty tray). The empty `ice_cream_cone` and `ice_cream_cup` stay in `food/` (the
dessert's name) and the empty `egg_cup`, `cup`, `mug`, `glass`, `bowl` stay in `kitchenware/`.

#### Food Kit caveats

- **Not to one scale** (factors from `dimensions_m` against a real size). Too large: `strawberry`
  (0.066 m high, about 2 times), `cupcake` (0.153 m, about 2), `muffin` (0.089 m, 1.3), `pie` (0.34 m
  wide, 1.4), `mincemeat_pie` (0.22 m wide, a real one is about 0.07 m: 3). Too small: `watermelon`
  (0.17 m, 1.8), `pumpkin` (0.15 m wide, 1.7), `pineapple` (0.17 m, 1.8), `corn` (0.11 m, 1.7),
  `loaf_baguette` (0.30 m long, 2), `barrel` (0.27 m, 2), `rice_ball` (0.05 m, 1.7). Correct single
  objects with `scale`.
- **Zero thickness.** `utensil_fork`, `utensil_knife` and `utensil_spoon` are single sheets whose
  head lies in the base plane: at exactly the table height they z-fight, 0.002 m above it they
  render cleanly. The bowl of `cooking_spoon` has doubled faces too and shows an artefact at table
  height (clean at 0.001 m); `cooking_fork` does not.
- **Off-centre parts.** The pan of `frying_pan` has its centre at x = -0.071 m (the handle is on
  +X); the tray of `styrofoam` and `styrofoam_dinner` lies at z = +0.094 m with the open lid behind.
- **Heights that worked in a render** (offset above the base object's ground point): `pot_lid` on
  `pot` 0.115 m and on `pan` 0.05 m, `frying_pan_lid` on `frying_pan` 0.03 m and x -0.071 m, `egg`
  on `egg_cup` 0.03 m, `cup_coffee` or `cup` on `cup_saucer` 0.004 m, `mortar_pestle` in `mortar`
  0.02 m, `pizza` in `pizza_box` 0.012 m.
- **On their side or cut:** `barrel` lies on its side with the tap to +Z; the halves (`apple_half`,
  `pear_half`, `avocado_half`, `onion_half`, `mushroom_half`) stand with the cut face to +Z, and
  `lemon_half`, `coconut_half` and `egg_half` have it facing up.
- **Misleading names.** `cup_saucer` is only a saucer, `mortar_pestle` only the pestle, `mortar` only
  the bowl, `tajine` only the base (`tajine_lid` the lid), `pot_stew_lid` only a lid, `plate_broken`
  looks like an intact plate, `shaker_pepper` is white with a brown label on the front and `shaker_salt` brown
  with a white label on the front, `paprika` is a red bell pepper and `pepper` a red chilli, `peanut_butter` is a jar
  with a green band, `soda` a purple paper cup with lid and straw, `cookie_chocolate` a dark sandwich
  cookie, `ice_cream_scoop_chocolate` a pink scoop with chocolate topping, `mug` a wooden tankard,
  `cup` a plain white mug, `hot_dog_raw` a plain sausage without a bun.
- **Look-alikes.** `bacon` and `bacon_raw` differ only in colour; `burger` has cheese, lettuce and
  tomato, `burger_cheese` only patty and cheese; `pan` is shallow and `pot` deep (both with two
  handles), `frying_pan` has one long handle. The pale blue panels of `pot_stew_lid` and
  `frying_pan_lid` are opaque.
- Content: shown with content are `bowl_broth`, `bowl_cereal` (with spoon), `bowl_soup`, `pan_stew`,
  `pot_stew`, `salad`, `plate_dinner`, `plate_sauerkraut`, `styrofoam_dinner`, `can_open`, `chinese`,
  `cup_coffee`, `cup_tea`, `soda_glass`, `cocktail`, `sundae`, `soy`, `fries`, `frikandel_speciaal`;
  empty are `bowl`, `pan`, `pot`, `cup`, `mug`, `glass`, `glass_wine`, `egg_cup`, `mortar`, `tajine`,
  `fries_empty`, `pizza_box`, `styrofoam`, `ice_cream_cone`, `ice_cream_cup`.
