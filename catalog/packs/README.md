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
