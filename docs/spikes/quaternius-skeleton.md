# Spike #24: Quaternius skeleton compatibility

Status: done. Tool: `cargo run -p vektoris-assets --example inspect_skin -- [--joints] [--clips] FILE...`
(throwaway, reads glTF/GLB with the `gltf` crate, never decodes images). Every number below
comes from that tool run on the staged packs; nothing was rendered.

## Verdict

PLAN §5.3 assumed: base characters and the animation library share **bone names,
hierarchy and rest pose**, so any clip plays on any character with no retargeting.

| Part of the assumption | Result |
|---|---|
| Same bone names, same hierarchy, same joint order | **Holds, exactly.** 65 joints in every skin of every file (identical names, parents and order). |
| Every clip targets only joints that exist on every character | **Holds.** All 86 clips target the same 65 names; every clip animates all 65 joints (195 channels = 65 x translation/rotation/scale). |
| Same rest pose | **Fails.** Proportions differ per character (rest joint positions up to 0.157 m apart) and local/world rest rotations differ up to 23 / 14 degrees. The two animation libraries share one rig exactly; the base characters and the mannequin do not. |
| "No retargeting" | **Holds in the sense of no bone mapping**: bind by name. A small, per-character *pose adaptation* is still needed (see Recommendation): clips carry constant translation channels for every bone and an absolute pelvis path, both authored for the library's proportions. |

The PLAN text is updated accordingly (§5.3).

## Files inspected

| Pack | File | Format | Size | Skins | Joints | Clips |
|---|---|---|---|---|---|---|
| Universal Base Characters | `Base Characters/Godot - UE/Superhero_Male_FullBody.gltf` (+ .bin + PNG textures) | glTF 2.0 | 31 KB + 720 KB bin | 1 | 65 | 0 |
| Universal Base Characters | `.../Superhero_Female_FullBody.gltf` | glTF 2.0 | 32 KB + 991 KB bin | 1 | 65 | 0 |
| Universal Base Characters | `Hairstyles/Rigged to Head Bone/glTF (Godot -Unreal)/Hair_Long.gltf` (sample of 8) | glTF 2.0 | small | 1 | 65 | 0 |
| UAL 2 | `Female Mannequin/Unreal-Godot/Mannequin_F.glb` | GLB | 1.44 MB | 1 | 65 | 0 |
| UAL 1 | `Unreal-Godot/UAL1_Standard.glb`, `UAL1_Standard_RM.glb` | GLB | 7.6 MB each | 1 | 65 | 43 each |
| UAL 2 | `Unreal-Godot/UAL2_Standard.glb`, `UAL2_Standard_RM.glb` | GLB | 8.1 MB each | 1 | 65 | 43 each |

Not parseable by the `gltf` crate and not inspected: the Unity/Unreal FBX variants (same
pack, FBX binary). A string scan of `Superhero_Male_FullBody.fbx` and `UAL1_Standard.fbx`
shows the same bone names (`root`, `pelvis`, `Head`, `thigh_l`, ...) and clip names
(`Armature|Walk_Loop`...). The characters' hairstyle files "Origin at 0" are static meshes
(no skin); "Rigged to Head Bone" (sample `Hair_Long.gltf`) carries a 65-joint skin with the same names,
parents and order, at the Female's rest pose (rest data identical to `Superhero_Female`
where inspected: `Head` y 1.5496).

Licence: CC0 1.0 for all packs (`License_Standard.txt`, `License.txt`).

## Source to use: Unreal-Godot glTF/GLB

Use the `Unreal-Godot` GLBs and the `Godot - UE` glTFs:

- It is the only variant the importer reads (glTF); no FBX importer exists or is planned.
- Quaternius states the Unreal glTF export exists to avoid an FBX unit-scale bug on rigged
  characters (`Unreal-Engine-README.txt`).
- FBX files are about 3x larger (UAL1 FBX 23.8 MB vs 7.6 MB GLB).
- Units/axes: no scale anywhere (armature ancestor scale = 1.000 on every skin, node scales
  1.0), metres, Y up, characters face +Z (toe joints `ball_leaf_*` have larger +Z than the
  heel/foot joints), i.e. the conventions of `docs/conventions.md` with no conversion.
  Exception: joint **local** frames follow Blender's bone convention (below).

## Skeleton: names and hierarchy (identical in all 8 files)

65 joints, no IK/twist/helper bones, no `Armature` in the skin (the `Armature` node is the
non-joint parent of `root`, translation 0, scale 1). Joint order (skin index) is the same in
every file: `root`(0), `pelvis`(1), `spine_01..03`(2-4), `neck_01`(5), `Head`(6), left arm
(7-30), right arm (31-54), left leg (55-59), right leg (60-64).

```
root                                   (local rotation -90 deg about X: Blender Z-up convention)
└─ pelvis
   ├─ spine_01 ─ spine_02 ─ spine_03
   │    ├─ neck_01 ─ Head
   │    ├─ clavicle_l ─ upperarm_l ─ lowerarm_l ─ hand_l
   │    │       └─ for f in index, middle, pinky, ring:  f_01_l ─ f_02_l ─ f_03_l ─ f_04_leaf_l
   │    │          thumb_01_l ─ thumb_02_l ─ thumb_03_l ─ thumb_04_leaf_l   (all five children of hand_l)
   │    └─ clavicle_r ─ ... (same, suffix _r)
   ├─ thigh_l ─ calf_l ─ foot_l ─ ball_l ─ ball_leaf_l
   └─ thigh_r ─ calf_r ─ foot_r ─ ball_r ─ ball_leaf_r
```

Counts: 1 + 1 + 3 + 2 (neck, head) + 2 x (4 arm + 20 finger) + 2 x 5 legs = 65. The head
bone is spelled `Head` (capital H); every other name is lowercase snake case.

Comparison results (tool, each file against `UAL1_Standard.glb`): same names and order: true for
all; names only in one side: none; parent differences: none.

## Rest pose, scale and inverse bind matrices

Rest world positions in metres (node hierarchy applied; the inverse bind matrices agree with
them: the translation of inverse(IBM) equals the rest world position for every joint):

| Joint | UAL1 = UAL2 (all four files) | Mannequin_F | Superhero Male | Superhero Female |
|---|---|---|---|---|
| pelvis y | 0.9167 | 0.9167 | 0.9491 | 0.9318 |
| spine_03 y | 1.3148 | 1.3148 | 1.3109 | 1.2906 |
| Head y | 1.5687 | 1.5687 | 1.5998 | 1.5496 |
| upperarm_l x / y | 0.1919 / 1.4408 | 0.1515 / 1.4408 | 0.2120 / 1.4555 | 0.1516 / 1.4181 |
| hand_l x | 0.7389 | 0.6455 | 0.7065 | 0.6411 |
| thigh_l x / y | 0.0890 / 0.9321 | 0.0890 / 0.9321 | 0.1143 / 0.9712 | 0.1114 / 0.9441 |
| foot_l y | 0.1037 | 0.1037 | 0.0865 | 0.0707 |
| mesh height (POSITION max y) | 1.829 | 1.808 | 1.810 | 1.767 |

Differences against the UAL rig (largest over the 65 joints):

| File | max rest world position diff | max local rest rotation diff | max rest world rotation diff | max IBM element diff | joints with world rest rotation diff > 1 deg |
|---|---|---|---|---|---|
| UAL1/UAL2 Standard/RM (4 files) | 0.000 m | 0.056 deg (float noise) | 0.1 deg | 0.000 | 0 |
| Mannequin_F | 0.093 m (`index_04_leaf_l`) | 9.0 deg (`clavicle_l`) | 9.0 deg | 0.129 (`clavicle_l`) | 2: `clavicle_l/r` 9.0 |
| Superhero Male | 0.064 m (`ball_leaf_r`) | 17.1 deg (`neck_01`) | 12.8 deg (`thumb_02_r`) | 0.330 (`thumb_02_r`) | 51: `spine_03` 11.1, `thumb_01..03_l/r` 12.8, `neck_01` 6.0, `clavicle` 4.3, `foot` 4.1, fingers 2-4, `spine_02` 3.1, `pelvis` 1.9 |
| Superhero Female | 0.157 m (`pinky_04_leaf_l`) | 23.2 deg (`neck_01`) | 13.8 deg (`neck_01`) | 0.365 (`neck_01`) | 41: `neck_01` 13.8, `spine_03` 9.5, `foot` 8.7, `thumb` 3.4-4.4, `thigh` 3.1, `spine_02` 2.1, fingers 1-2 |

Observations:

- UAL1 (both files) and UAL2 (both files) have **identical rest data** (differences 0.000 m and 0.000000 in the IBMs): same skin, same
  mesh (8 546 vertices, a mannequin with arms spanning 1.94 m), same IBMs. The `_RM` files
  differ only in the clip data (root translation).
- The base characters and `Mannequin_F` are *different bodies on the same skeleton*:
  different bone lengths and orientations. `Mannequin_F` has the library's spine, pelvis and
  legs (identical joint positions) but arms 0.09 m shorter and shoulders rotated 9 deg. The
  Superhero characters differ everywhere: hip height 0.949 / 0.932 vs 0.917 m, thigh
  separation 0.229 / 0.223 vs 0.178 m, plus the rotation differences in the table.
- All rigs are in a T-pose-like rest (arms horizontal at y = 1.41-1.46 m).
- Local bone frames use the Blender convention: `root` has local rotation (-0.7071, 0, 0,
  0.7071) (xyzw) and `pelvis`/`thigh` carry large local rotations (e.g. pelvis
  (0.79, 0, 0, 0.61)). The pelvis's *local translation* is (0, 0.05, 0.9167) in the
  root's rotated frame, so the pelvis height is the local **z** component, not y. Anything
  that reads or writes channel values must account for that (see pelvis below).
- Animation values are **absolute** local rotations/translations (glTF semantics), not
  deltas from rest.

Consequence of absolute values on a character with a different rest pose: a joint whose
world rest rotation differs by delta from the library's renders its skinned mesh rotated by
delta (it does not compound down the chain). Worst cases: Male `spine_03` 11 deg and
`neck_01` 6 deg (visibly pitched torso and head), thumbs 13 deg (hidden in blockout),
Female `neck_01` 14 deg and feet 8.7 deg (toes dip into or lift off the ground).
Mannequin_F: shoulders 9 deg.

## Clips

### Targets

Every one of the 86 clips has 195 channels (65 translation + 65 rotation + 65 scale), all
`LINEAR` interpolation, at 30 fps (durations are multiples of 1/30 s; at most 157 keys per
channel). Every target name exists in the 65-joint skin of every file (UAL1, UAL2, both
characters, Mannequin_F, hair): "target names absent from reference skin: none". No clip
animates a node that is not a joint.

### What the channels actually contain

| Channel kind | Finding |
|---|---|
| Rotation, 65 joints | The real animation. |
| Scale, 65 joints | All keys equal 1 (max deviation < 0.001 in all four files). Droppable. |
| Translation, 63 joints (all but `pelvis`, `root`) | Constant, equal to the **library rig's** rest local translation (max deviation < 1 mm). Applied as-is they impose the library's bone lengths on any other character (arms 0.09 m longer than Mannequin_F's, hips 0.05 m narrower than the Superheroes'). Must be ignored or replaced by the character's own rest translation. |
| `pelvis` translation | The only translation that animates in the Standard files (up to 1.35 m deviation; sit, crouch, roll, jump). Values are absolute, in root-local axes, for pelvis rest height 0.9167 m. |
| `root` translation | Zero in the Standard files; in the `_RM` files it carries the baked locomotion (see below). |

### Root motion

- `UAL*_Standard.glb`: locomotion plays **in place** (root and pelvis horizontal translation
  0 for Walk, Jog, Sprint, Swim, Crouch_Fwd, Push, Slide_Loop, Roll...). Pelvis translation
  only moves vertically/forward within a pose (sit, jump, roll body offset).
- `UAL*_Standard_RM.glb`: the same clips with root translation baked in, always along +Z
  (the characters' forward) and linear over the clip. Measured travel:

| Clip | Duration s | RM root travel m | Implied speed m/s |
|---|---|---|---|
| Walk_Loop / Walk_Formal_Loop | 1.333 | 1.30 | 0.98 |
| Walk_Carry_Loop | 2.000 | 1.30 | 0.65 |
| Zombie_Walk_Fwd_Loop | 1.333 | 1.40 | 1.05 |
| Crouch_Fwd_Loop | 2.000 | 1.50 | 0.75 |
| Push_Loop | 2.667 | 0.80 | 0.30 |
| Swim_Fwd_Loop | 1.333 | 2.90 | 2.18 |
| Jog_Fwd_Loop | 0.933 | 5.00 | 5.36 |
| Sprint_Loop | 0.667 | 5.50 | 8.25 |
| Slide_Loop | 2.000 | 9.00 | 4.50 |
| Roll | 1.467 | 4.99 | 3.40 |

Travel values are round numbers (1.30, 5.00, 5.50, 9.00): they look like designer-set root
speeds, not measurements of foot travel. Jog at 5.4 m/s and Sprint at 8.3 m/s are fast.
Foot slide at these speeds is **unmeasured** and a Phase 4 risk for path following.

### Clip lists, durations, loop suitability

"pose gap" is the largest rotation difference between the first and last key over all
channels (degrees): below 2 means the pose closes, so a loop would have no pop (it says
nothing about velocity continuity). All 31 clips named `*_Loop` close (<= 1.3 deg). Only
`*_Loop` clips are intended to loop; Phase 4 ingestion decides this per clip (several
one-shot or travelling clips, e.g. ClimbUp_1m, Sword_Attack, Sword_Dash, Interact,
PickUp_Table, Pistol_Shoot, also close). "RM root travel" is from the `_RM` file.

UAL1 (43 clips, 66.2 s):

| clip | duration s | pose gap deg | RM root travel m (+Z) | pose closes |
|---|---|---|---|---|
| A_TPose | 2.500 | 0.0 | 0 | yes |
| Crouch_Fwd_Loop | 2.000 | 0.1 | 1.50 | yes |
| Crouch_Idle_Loop | 2.933 | 0.0 | 0 | yes |
| Dance_Loop | 1.000 | 0.0 | 0 | yes |
| Death01 | 2.400 | 134.3 | -0.65 | no |
| Driving_Loop | 1.667 | 0.0 | 0 | yes |
| Fixing_Kneeling | 5.200 | 0.9 | 0 | yes |
| Hit_Chest | 0.333 | 13.5 | 0 | no |
| Hit_Head | 0.433 | 13.7 | 0 | no |
| Idle_Loop | 2.500 | 0.4 | 0 | yes |
| Idle_Talking_Loop | 2.933 | 0.0 | 0 | yes |
| Idle_Torch_Loop | 1.267 | 0.1 | 0 | yes |
| Interact | 2.000 | 0.1 | 0 | yes |
| Jog_Fwd_Loop | 0.933 | 0.6 | 5.00 | yes |
| Jump_Land | 1.267 | 95.6 | 0 | no |
| Jump_Loop | 2.500 | 0.1 | 0 | yes |
| Jump_Start | 1.333 | 95.6 | 0 | no |
| PickUp_Table | 0.833 | 0.1 | 0 | yes |
| Pistol_Aim_Down / _Neutral / _Up | 0.167 | 0.0 | 0 | yes (poses) |
| Pistol_Idle_Loop | 1.667 | 0.1 | 0 | yes |
| Pistol_Reload | 1.667 | 0.0 | 0 | yes |
| Pistol_Shoot | 0.633 | 0.0 | 0 | yes |
| Punch_Cross | 1.000 | 0.0 | 0 | yes |
| Punch_Jab | 0.867 | 0.0 | 0 | yes |
| Push_Loop | 2.667 | 0.0 | 0.80 | yes |
| Roll | 1.467 | 104.4 | 4.99 | no |
| Sitting_Enter | 1.300 | 98.3 | 0 | no |
| Sitting_Exit | 1.033 | 98.3 | 0 | no |
| Sitting_Idle_Loop | 1.667 | 0.1 | 0 | yes |
| Sitting_Talking_Loop | 2.933 | 0.0 | 0 | yes |
| Spell_Simple_Enter | 0.533 | 115.8 | 0 | no |
| Spell_Simple_Exit | 0.433 | 115.8 | 0 | no |
| Spell_Simple_Idle_Loop | 2.100 | 0.0 | 0 | yes |
| Spell_Simple_Shoot | 0.500 | 0.1 | 0 | yes |
| Sprint_Loop | 0.667 | 0.7 | 5.50 | yes |
| Swim_Fwd_Loop | 1.333 | 0.0 | 2.90 | yes |
| Swim_Idle_Loop | 3.333 | 0.0 | 0 | yes |
| Sword_Attack | 1.533 | 0.1 | 1.50 | yes |
| Sword_Idle | 1.667 | 0.0 | 0 | yes |
| Walk_Formal_Loop | 1.333 | 1.2 | 1.30 | yes |
| Walk_Loop | 1.333 | 0.1 | 1.30 | yes |

UAL2 (43 clips, 73.2 s; `A_TPose` is the only name shared with UAL1):

| clip | duration s | pose gap deg | RM root travel m (+Z) | pose closes |
|---|---|---|---|---|
| A_TPose | 2.500 | 0.0 | 0 | yes |
| Chest_Open | 1.367 | 0.1 | 0 | yes |
| ClimbUp_1m | 0.667 | 0.0 | 1.68 | yes |
| Consume | 1.333 | 0.1 | 0 | yes |
| Farm_Harvest | 2.500 | 0.1 | 0 | yes |
| Farm_PlantSeed | 2.767 | 0.0 | 0 | yes |
| Farm_Watering | 3.800 | 0.1 | 0 | yes |
| Hit_Knockback | 0.833 | 164.5 | -3.00 | no |
| Idle_FoldArms_Loop | 2.500 | 0.5 | 0 | yes |
| Idle_Lantern_Loop | 2.500 | 0.2 | 0 | yes |
| Idle_No_Loop | 2.500 | 0.2 | 0 | yes |
| Idle_Rail_Call | 2.500 | 0.9 | 0 | yes |
| Idle_Rail_Loop | 2.500 | 0.1 | 0 | yes |
| Idle_Shield_Break | 1.067 | 0.0 | 0 | yes |
| Idle_Shield_Loop | 2.500 | 0.4 | 0 | yes |
| Idle_TalkingPhone_Loop | 2.933 | 0.0 | 0 | yes |
| LayToIdle | 1.533 | 94.2 | 0 | no |
| Melee_Hook | 0.467 | 108.5 | 0.35 | no |
| Melee_Hook_Rec | 0.600 | 108.5 | 0 | no |
| NinjaJump_Idle_Loop | 2.000 | 0.1 | 0 | yes |
| NinjaJump_Land | 1.267 | 142.9 | 0 | no |
| NinjaJump_Start | 0.967 | 89.3 | 0 | no |
| OverhandThrow | 1.333 | 59.9 | 0 | no |
| Shield_Dash | 1.100 | 91.6 | 1.00 | no |
| Shield_OneShot | 0.833 | 0.1 | 0 | yes |
| Slide_Exit | 0.500 | 135.1 | 2.00 | no |
| Slide_Loop | 2.000 | 0.1 | 9.00 | yes |
| Slide_Start | 0.833 | 135.1 | 4.00 | no |
| Sword_Block | 1.233 | 0.0 | 0 | yes |
| Sword_Dash | 1.567 | 0.1 | 3.69 | yes |
| Sword_Heavy_Combo | 4.333 | 44.3 | 5.32 | no |
| Sword_Regular_A | 0.433 | 134.3 | 0.82 | no |
| Sword_Regular_A_Rec | 0.967 | 134.3 | 0.31 | no |
| Sword_Regular_B | 0.533 | 140.7 | -0.05 | no |
| Sword_Regular_B_Rec | 1.033 | 124.1 | 0.37 | no |
| Sword_Regular_C | 2.000 | 118.8 | 1.56 | no |
| Sword_Regular_Combo | 3.000 | 20.5 | 2.34 | no |
| TreeChopping_Loop | 0.967 | 0.1 | 0 | yes |
| Walk_Carry_Loop | 2.000 | 0.1 | 1.30 | yes |
| Yes | 2.500 | 0.2 | 0 | yes |
| Zombie_Idle_Loop | 1.333 | 1.3 | 0 | yes |
| Zombie_Scratch | 1.800 | 0.1 | 0 | yes |
| Zombie_Walk_Fwd_Loop | 1.333 | 0.0 | 1.40 | yes |

### What the free editions lack

Present for PLAN §5.5: idle (several), walk (normal, formal, carry, zombie), jog, sprint,
crouch walk/idle, sit enter / idle / talking / exit, talk (standing, sitting, phone),
pick up (table), interact, open chest, consume (eat/drink), climb 1 m, roll, jump, slide,
push, swim, fixing (kneeling), farm actions, tree chopping, hit/death reactions, combat.

Missing (record as catalog gaps): waving, pointing, nodding/shaking head with a
conversation context (only `Yes`, `Idle_No_Loop`), clapping, shrugging, turning in place,
walking backwards and strafing, stairs up/down, opening/closing a door, sitting down on
a chair of a different height, sitting on the floor, lying down (only `LayToIdle`), sleeping,
typing, handshake/hug/two-person interactions, carrying with both hands other than walking,
running turns, dancing beyond one 1 s `Dance_Loop`. All combat and fantasy clips (pistol,
sword, spell, shield, punch, zombie) are of limited use for everyday scenes.

## Built-in mannequin

Options on the standard skeleton, all 65-joint skinned meshes with CC0 licence:

| Candidate | Vertices | File | Notes |
|---|---|---|---|
| Mesh inside `UAL1_Standard.glb` (library rig) | 8 546 | 7.6 MB with clips; mesh+skin alone is much smaller once clips are stripped | Exactly the rig the clips were authored on: zero rest-pose adaptation. Neutral sex-less mannequin, 1.83 m, arm span 1.94 m (arms longer than the characters'). |
| `Mannequin_F.glb` | 25 636 | 1.44 MB | Female "mannequin"; dense mesh (3x); rest shoulders differ 9 deg and arms 0.09 m shorter than the library. |
| Superhero Male / Female | 8 483 / 8 844 | glTF 31 KB + bin 0.7 / 1.0 MB + 3 PNG maps each (about 8.5-9 MB per character, not needed for clay shading) | Real characters with textures; not neutral. |

**Decision (owner, 2026-12-15):** the built-in mannequin is the neutral mesh from the
Universal Animation Library (stripped: mesh + skin, no clips), and its rest pose is the clip
reference, so it needs no adaptation. `Mannequin_F` is not used. Textures are not needed
anywhere (blockout clay shading).

## Core-set budget (25 MB)

Sizes on disk: UAL1 7.6 MB, UAL2 8.1 MB per GLB (Standard and RM each). Both Standard files
15.7 MB; adding both RM files would reach 31.7 MB, over the budget on their own.
Mannequin_F 1.4 MB; the Superhero glTF + bin 0.75-1.0 MB each (without the PNG textures).
The clips are bulky because they store 195 channels per clip while only 66 carry data
(65 rotation + the pelvis translation): dropping the 129 constant channels at ingestion
should cut roughly 60 % (estimate from channel count and element size, not measured).
A budget of about 3 (characters + mannequin) + 2 x ~3-4 (stripped clips) is realistic; the
real size has to be measured at ingestion (#18/Phase 4).

## Recommendation for Phase 4

1. **Standard skeleton definition:** the 65 names and the hierarchy above, with the
   rest pose of the neutral Universal Animation Library mannequin (UAL1 rig) as the
   reference (the one every clip was authored on; owner decision 1). Store
   it as data (names, parents, reference rest local transforms) in `vektoris-anim`, and
   verify every catalog character and clip against it at ingestion: same 65 names, same
   parents, same order (cheap and the checks pass today).
2. **Retargeting:** no bone mapping and no IK retarget are needed (bind by joint name).
   A small **pose adaptation** *is* needed, applied when a clip is bound to a character:
   - Ignore all scale channels (all 1) and all translation channels except `pelvis`
     (and `root` in RM files): use the character's own rest local translation. Ingestion
     strips these channels (approved, owner decision 2), keeping rotations, the pelvis
     translation and the RM root translation where used.
   - Pelvis translation: `character_rest + (clip_value - library_rest) * k` with
     `k = character pelvis height / 0.9167` (Male 1.035, Female 1.017, Mannequin_F 1.000;
     height is the local z component because of the root's -90 deg rotation).
   - Rotations: either use the absolute values (error up to 14 deg on single bones as
     measured above) or apply them as a delta from the library rest,
     `character_rest_local * (library_rest_local^-1 * clip_local)`, which reproduces the
     character's own bind pose when the clip equals the library rest. Decide with a render
     test in Phase 4; both are cheap per-frame quaternion operations.
3. **Variant:** ingest the **Standard (in place)** files and keep root speed as catalog
   metadata per clip (derived from the `_RM` files, e.g. `root_speed_m_s`), instead of
   shipping both variants. In-place clips are what path following needs
   (PLAN §5.5); the RM travel values (round numbers) are only a starting point for the
   speed and must be checked against foot travel.
4. **Locomotion speed and foot slide:** measure foot-contact speed per locomotion clip
   before relying on the RM numbers; Jog 5.4 m/s and Sprint 8.3 m/s look high.
5. **Characters (owner decision 3):** ship Superhero Male and Female as the two adult
   bodies; teen and child are uniform scale presets of them (no teen body exists in the
   free pack). Uniform scaling also scales the pelvis translation (item 2) and the foot
   offsets, so check ground contact at those scales. Hairstyle files are out of scope
   for v1.
6. **Seat/interaction clips:** sitting clips are in the pelvis translation (up to 0.4 m
   relative offset), authored for the library's pelvis height; scale like any pelvis
   translation (item 2) and align to the seat anchor from PLAN §5.5.

### Risks

- Rest-pose and proportion differences will show at feet (8.7 deg on Female) and
  neck/torso (11-14 deg) without the rotation delta adaptation; not verified visually.
- Per-character clip fit is unverified for sit and ground contact: foot height differs
  (Male foot rest y 0.087 m, Female 0.071 m, library 0.104 m) so feet may float or sink by
  up to ~3 cm unless ground contact is corrected.
- Clips have no foot-contact metadata; Phase 4 needs to derive or annotate it.
- Everyday-action gaps (above) limit the first scenes.
- The 25 MB budget needs clip stripping to carry both libraries.

## Owner decisions (2026-12-15)

1. **Mannequin:** the built-in mannequin is the neutral mesh from the Universal Animation
   Library, and its rest pose is the clip reference.
2. **Asset modification:** ingestion may strip the constant translation and scale channels,
   keeping rotations, the pelvis translation and the RM root translation where used.
3. **Characters:** v1 ships one adult male and one adult female body (Superhero Male and
   Female); teen and child are uniform scale presets of these.
