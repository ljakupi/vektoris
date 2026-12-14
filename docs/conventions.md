# Vektoris conventions

The single source of truth for units, axes, time and naming. Code in `vektoris-core`
implements these; `docs/agent-guide.md` restates them for users of shot files. A change
here is a breaking change and needs an issue.

## Space

| Convention | Value |
|---|---|
| Handedness | Right-handed |
| Up axis | **+Y** |
| Length unit | **metre** |
| Ground | the plane `y = 0` |
| Forward of assets and characters | **+Z** (glTF convention) |
| Camera view direction | local **−Z**; local +Y is up in the image |
| Same as | glTF 2.0 |

### Placement

- `position_m: [x, y, z]` places an object's **ground point**: the catalog-recorded point
  on the bottom face of its bounding box (usually the centre of the footprint). An object
  with `position_m: [0, 0, 0]` stands on the ground at the origin.
- Scale is uniform unless the schema says otherwise; `scale: 1.0` means the catalog's
  recorded real-world size.

### Rotation

- `yaw_deg`: rotation about +Y in degrees, counter-clockwise when seen from above
  (right-hand rule). `yaw_deg: 90` turns an object facing +Z to face +X.
- `rotation_deg: [x, y, z]`: intrinsic Euler angles in degrees, applied X, then Y, then Z.
  An object may give `yaw_deg` or `rotation_deg`, not both.
- Internally all rotations are unit quaternions (`glam::Quat`).

## Time

- Absolute time is in **seconds** (`f64` internally, so long shots stay exact at frame
  boundaries).
- `fps` is a positive integer (24, 25, 30, 48, 50 or 60).
- `duration_s × fps` must be a whole number. The shot has `frame_count = duration_s × fps`
  frames, numbered `0 .. frame_count` (end exclusive).
- Frame `n` is evaluated at `t = n / fps`.
- Intervals `from_s .. to_s` are half-open: `from_s` included, `to_s` excluded.

## Names and units in fields

- Every number with a unit carries the unit as a suffix: `_m` (metres), `_s` (seconds),
  `_deg` (degrees), `_mm` (millimetres), `_px` (pixels). Ratios, counts, fps and scale
  factors have no suffix.
- Object IDs in a shot: `snake_case`, unique within the shot (and within a sequence's
  shared definitions).
- Asset references: `catalog:<category>/<name>` for catalog entries,
  `file:<path>` for glTF files, with the path relative to the shot file.
- Diagnostic codes: `SCREAMING_SNAKE_CASE`, stable once released, for example
  `FRAMING_SUBJECT_CROPPED`.

## Camera

- Physical lens: `focal_length_mm`, `sensor_mm: [width, height]` (default `[36, 24]`, full
  frame).
- Sensor fit: **horizontal**. The horizontal field of view comes from the sensor width;
  the vertical field of view follows from the output aspect ratio.
- Clip planes: `near_m` default 0.05, `far_m` default 500.
- `look_at` (a point or an object ID) overrides the orientation of the camera move.

## Colour

- Lighting and shading are computed in **linear** space.
- Output images and video are **sRGB**.
- Colours in files are sRGB hex strings, `"#rrggbb"`.

## Determinism

- Same input → bit-identical scene evaluation and diagnostics.
- No wall-clock time, randomness without a fixed seed, or hash-map iteration order in
  anything that reaches output. Use `BTreeMap` or sort explicitly.
- Diagnostics are sorted by (time, severity, code, object IDs).
- Renders are compared with a tolerance (`vektoris_testkit::Tolerance::RENDER`), not
  bit-exactly.
