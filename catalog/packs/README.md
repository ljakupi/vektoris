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

## Kenney kits

Every model of a Kenney kit becomes one catalog entry (`catalog/core/kenney/<pack>/`).
Manifests: `kenney_furniture_kit.json` (140 models), `kenney_city_kit_suburban.json`
(40 models). Later catalog issues add their kits with the same rules and append a row
to `catalog/LICENSES/kenney.md`.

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
  `tree-small` -> `tree_poplar_small`.
- Categories: `furniture` (indoor furniture, appliances, electronics, decor), `structure`
  (modular building parts: walls, floors, doorways, doors, windows, stairs, fences,
  gates, bridges), `building` (complete buildings), `street` (urban street props and
  paving), `nature` (trees, plants, rocks); later `road`, `vehicle`, `terrain`, `prop`,
  `food`, `kitchenware`.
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

Both kits are +Y up, face +Z, and use arbitrary source units (about one unit per "tile"),
so each pack needs one `normalize.scale` (all models of a pack share it, which keeps
their relative sizes).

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
