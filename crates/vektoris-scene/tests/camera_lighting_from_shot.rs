//! Integration tests for issue #22: camera, lighting and background from a shot.
//!
//! - AC1: `look_at` an object ID points the camera at the centre of that object's world
//!   bounds (the centre projects to the image centre within 0.5 px); an object with no
//!   drawn meshes resolves to its ground point (the group node's world position).
//! - AC2: `look_at` a point works likewise; lens values are carried over exactly (and are
//!   checked with `Lens::validate`).
//! - AC3: lighting conversion matches the rule for hand-computed cases; omitted lighting
//!   equals `Lights::default()`.
//! - AC4: the background colour is applied; no panics for any valid fixture.
//! - AC5: a camera positioned exactly at its look-at target gives
//!   `BuildError::Camera(CameraError::DegenerateLookAt)`.
//!
//! Expected values are computed by hand from the issue: object bounds centres from the
//! primitive placement rule (ground point at `position_m`), colours with the IEC 61966-2-1
//! sRGB decode (values below computed independently), directions normalised by hand.
//! Shots contain no catalog or file assets, so an empty temp-dir catalog suffices.

use std::collections::BTreeMap;

use tempfile::TempDir;
use vektoris_assets::catalog::Catalog;
use vektoris_camera::{Camera, CameraError, Lens};
use vektoris_core::color::{LinearRgb, Srgb8};
use vektoris_core::geometry::Aabb;
use vektoris_core::glam::{Vec2, Vec3};
use vektoris_scene::{
    BuildError, BuiltScene, DirectionalLight, Lights, NodeId, Scene, build_scene, camera_from_spec,
    lights_from_spec,
};
use vektoris_schema::{CameraSpec, LookAt, ValidShot, load_json};

// ---------------------------------------------------------------------------------------
// Fixtures and helpers
// ---------------------------------------------------------------------------------------

const WIDTH_PX: u32 = 640;
const HEIGHT_PX: u32 = 360;
/// AC1/AC2 tolerance for "projects to the image centre".
const CENTRE_TOL_PX: f32 = 0.5;
const EPS: f32 = 1e-5;

/// An empty catalog in a temp dir (the test shots use no catalog assets).
struct EmptyCatalog {
    _root: TempDir,
    catalog: Catalog,
}

fn empty_catalog() -> EmptyCatalog {
    let root = tempfile::tempdir().expect("catalog dir");
    std::fs::create_dir_all(root.path().join("core")).expect("create core");
    std::fs::write(
        root.path().join("index.json"),
        "{\n  \"format_version\": 1,\n  \"entries\": []\n}\n",
    )
    .expect("write index");
    let catalog = match Catalog::load(root.path()) {
        Ok(c) => c,
        Err(e) => panic!("loading the empty catalog failed: {e}"),
    };
    EmptyCatalog {
        _root: root,
        catalog,
    }
}

/// A valid 640×360 shot JSON with the given `set`, `camera` object and extra top-level
/// fields (`extra` is either empty or starts with a comma).
fn shot_json(set: &str, camera: &str, extra: &str) -> String {
    format!(
        r#"{{
  "shot": "camera_lighting_test",
  "duration_s": 1.0,
  "fps": 24,
  "output": {{ "width_px": {WIDTH_PX}, "height_px": {HEIGHT_PX} }},
  "set": [{set}],
  "camera": {camera}{extra}
}}"#
    )
}

fn load(text: &str) -> ValidShot {
    match load_json(text) {
        Ok(shot) => shot,
        Err(e) => panic!("test shot is invalid: {e:?}\n{text}"),
    }
}

fn try_build(shot: &ValidShot) -> Result<BuiltScene, BuildError> {
    let catalog = empty_catalog();
    let dir = tempfile::tempdir().expect("shot dir");
    build_scene(shot, &catalog.catalog, dir.path())
}

fn build(shot: &ValidShot) -> BuiltScene {
    match try_build(shot) {
        Ok(built) => built,
        Err(e) => panic!("build_scene failed: {e:?}"),
    }
}

fn camera_ok(spec: &CameraSpec, built: &BuiltScene) -> Camera {
    match camera_from_spec(spec, &built.objects, &built.scene) {
        Ok(camera) => camera,
        Err(e) => panic!("camera_from_spec failed: {e:?}"),
    }
}

fn group(built: &BuiltScene, id: &str) -> NodeId {
    *built
        .objects
        .get(id)
        .unwrap_or_else(|| panic!("objects has no entry for `{id}`: {:?}", built.objects))
}

/// Whether `node`'s parent chain (including `node` itself) reaches `ancestor`.
fn descends_from(scene: &Scene, node: NodeId, ancestor: NodeId) -> bool {
    let mut current = Some(node);
    let mut steps = 0;
    while let Some(n) = current {
        if n == ancestor {
            return true;
        }
        steps += 1;
        assert!(steps < 10_000, "parent chain too long (cycle?)");
        current = scene.node(n).parent;
    }
    false
}

/// World bounds of everything drawn below `ancestor` (the issue's object-bounds rule).
fn subtree_bounds(scene: &Scene, ancestor: NodeId) -> Aabb {
    let mut out: Option<Aabb> = None;
    for item in scene.draw_list() {
        if !descends_from(scene, item.node, ancestor) {
            continue;
        }
        let b = scene.mesh(item.mesh).bounds().transformed(&item.world);
        out = Some(match out {
            Some(acc) => acc.union(&b),
            None => b,
        });
    }
    out.unwrap_or_else(|| panic!("nothing drawn below node {ancestor:?}"))
}

/// Asserts that `point` projects to the image centre within [`CENTRE_TOL_PX`].
fn assert_centred(camera: &Camera, point: Vec3, what: &str) {
    let Some(p) = camera.project(point, WIDTH_PX, HEIGHT_PX) else {
        panic!("{what}: {point:?} is behind the camera {camera:?}");
    };
    let centre = Vec2::new(WIDTH_PX as f32 / 2.0, HEIGHT_PX as f32 / 2.0);
    assert!(
        (p.pixel - centre).abs().max_element() <= CENTRE_TOL_PX,
        "{what}: {point:?} projects to {:?}, expected the image centre {centre:?} ± {CENTRE_TOL_PX} px (camera {camera:?})",
        p.pixel
    );
}

fn assert_vec_near(actual: Vec3, expected: Vec3, what: &str) {
    assert!(
        (actual - expected).abs().max_element() <= EPS,
        "{what}: expected {expected:?}, got {actual:?}"
    );
}

fn assert_color_near(actual: LinearRgb, expected: [f32; 3], what: &str) {
    let a = [actual.r, actual.g, actual.b];
    for (i, (x, e)) in a.iter().zip(expected).enumerate() {
        assert!(
            (x - e).abs() <= EPS,
            "{what}: channel {i}: expected {expected:?}, got {a:?}"
        );
    }
}

fn assert_lights_near(actual: &Lights, ambient: [f32; 3], directional: &[DirectionalLight]) {
    assert_color_near(actual.ambient, ambient, "ambient");
    assert_eq!(
        actual.directional.len(),
        directional.len(),
        "number of directional lights: {:?}",
        actual.directional
    );
    for (i, (a, e)) in actual.directional.iter().zip(directional).enumerate() {
        assert_vec_near(a.direction, e.direction, &format!("light {i} direction"));
        assert_color_near(
            a.color,
            [e.color.r, e.color.g, e.color.b],
            &format!("light {i} colour"),
        );
        assert!(
            (a.intensity - e.intensity).abs() <= EPS,
            "light {i} intensity: expected {}, got {}",
            e.intensity,
            a.intensity
        );
    }
}

// sRGB decode of single channels, computed independently with the IEC 61966-2-1 formula
// ((c/255 + 0.055) / 1.055)^2.4.
const LIN_0X40: f32 = 0.051_269_46;
const LIN_0X80: f32 = 0.215_860_5;
const LIN_0X33: f32 = 0.033_104_77;
const LIN_0X66: f32 = 0.132_868_32;
const LIN_0XCC: f32 = 0.603_827_34;

/// Two boxes: `crate` (size [1, 2, 3], yaw 90°, ground point [2, 0, -1]; world bounds
/// x ∈ [0.5, 3.5], y ∈ [0, 2], z ∈ [-1.5, -0.5], centre (2, 1, -1)) and `far`
/// (unit box at [-6, 0, 3]), so the scene centre differs from the crate's.
const TWO_BOXES: &str = r#"
    { "id": "crate", "primitive": "box", "size_m": [1, 2, 3], "position_m": [2, 0, -1], "yaw_deg": 90 },
    { "id": "far", "primitive": "box", "size_m": [1, 1, 1], "position_m": [-6, 0, 3] }
"#;

/// Hand-computed lighting shared by AC3 tests:
/// ambient `#ff8040` × 0.5 = (0.5, 0.5·lin(0x80), 0.5·lin(0x40));
/// light 0: direction [3, 0, -4] → (0.6, 0, -0.8), colour default white, intensity 1.5;
/// light 1: direction [0, -2, 0] → (0, -1, 0), colour `#cc6633`, intensity 0.7.
const LIGHTING: &str = r##"{
    "ambient": { "color": "#ff8040", "intensity": 0.5 },
    "lights": [
      { "type": "directional", "direction": [3, 0, -4], "intensity": 1.5 },
      { "type": "directional", "direction": [0, -2, 0], "color": "#cc6633", "intensity": 0.7 }
    ]
  }"##;

fn expected_ambient() -> [f32; 3] {
    [0.5, 0.5 * LIN_0X80, 0.5 * LIN_0X40]
}

fn expected_directional() -> Vec<DirectionalLight> {
    vec![
        DirectionalLight {
            direction: Vec3::new(0.6, 0.0, -0.8),
            color: LinearRgb {
                r: 1.0,
                g: 1.0,
                b: 1.0,
            },
            intensity: 1.5,
        },
        DirectionalLight {
            direction: Vec3::new(0.0, -1.0, 0.0),
            color: LinearRgb {
                r: LIN_0XCC,
                g: LIN_0X66,
                b: LIN_0X33,
            },
            intensity: 0.7,
        },
    ]
}

fn lighting_spec(json: &str) -> vektoris_schema::LightingSpec {
    let text = shot_json(
        "",
        r#"{ "position_m": [0, 1.6, 6], "look_at": [0, 1, 0] }"#,
        &format!(",\n  \"lighting\": {json}"),
    );
    let shot = load(&text);
    shot.shot()
        .lighting
        .clone()
        .unwrap_or_else(|| panic!("the test shot has lighting:\n{text}"))
}

// ---------------------------------------------------------------------------------------
// AC1: look_at an object ID → centre of its world bounds
// ---------------------------------------------------------------------------------------

// AC1: the crate's bounds centre (2, 1, -1), not its ground point or the scene centre,
// projects to the image centre; the camera sits at `position_m`.
#[test]
fn look_at_object_aims_at_its_world_bounds_centre() {
    let shot = load(&shot_json(
        TWO_BOXES,
        r#"{ "position_m": [5, 2.5, 4], "look_at": "crate" }"#,
        "",
    ));
    let built = build(&shot);
    let camera = camera_ok(&shot.shot().camera, &built);
    assert_eq!(camera.position, Vec3::new(5.0, 2.5, 4.0), "camera position");
    assert_centred(&camera, Vec3::new(2.0, 1.0, -1.0), "crate bounds centre");
}

// AC1: a multi-part object (room: floor and four walls as child nodes) resolves to the
// centre of the union of all its parts' world bounds.
#[test]
fn look_at_room_aims_at_the_union_of_its_parts() {
    let set = r#"
    { "id": "kitchen", "generator": "room", "size_m": [4, 2.5, 3], "position_m": [1, 0, -3] },
    { "id": "stool", "primitive": "box", "size_m": [0.5, 0.5, 0.5], "position_m": [4, 0, 4] }
"#;
    let shot = load(&shot_json(
        set,
        r#"{ "position_m": [6, 4, 6], "look_at": "kitchen" }"#,
        "",
    ));
    let built = build(&shot);
    let expected = subtree_bounds(&built.scene, group(&built, "kitchen")).center();
    // Sanity: the room is centred on its position in x and z (issue #13 notes).
    assert!(
        (expected.x - 1.0).abs() <= 1e-4 && (expected.z + 3.0).abs() <= 1e-4,
        "room bounds centre {expected:?}"
    );
    let camera = camera_ok(&shot.shot().camera, &built);
    assert_centred(&camera, expected, "room bounds centre");
}

// AC1: an object with no drawn meshes resolves to the world position of its group node
// (its ground point, here position_m = [3, 0, -2]).
#[test]
fn look_at_object_without_drawn_meshes_aims_at_its_ground_point() {
    let set = r#"
    { "id": "post", "primitive": "box", "size_m": [0.5, 2, 0.5], "position_m": [3, 0, -2] },
    { "id": "other", "primitive": "box", "size_m": [1, 1, 1], "position_m": [-2, 0, 0] }
"#;
    let shot = load(&shot_json(
        set,
        r#"{ "position_m": [0, 1.5, 4], "look_at": "post" }"#,
        "",
    ));
    let mut built = build(&shot);
    let mesh_node = built
        .scene
        .find_node("post/mesh")
        .unwrap_or_else(|| panic!("no node `post/mesh`"));
    built.scene.node_mut(mesh_node).visible = false;
    let camera = camera_ok(&shot.shot().camera, &built);
    assert_centred(&camera, Vec3::new(3.0, 0.0, -2.0), "post ground point");
}

// AC1 (via build_scene, which "uses these and replaces its placeholder camera"): the
// built scene's camera is the shot camera aimed at the crate's bounds centre.
#[test]
fn build_scene_uses_the_shot_camera_for_an_object_target() {
    let shot = load(&shot_json(
        TWO_BOXES,
        r#"{ "position_m": [5, 2.5, 4], "look_at": "crate" }"#,
        "",
    ));
    let built = build(&shot);
    let camera = built.scene.camera;
    assert_eq!(
        camera.position,
        Vec3::new(5.0, 2.5, 4.0),
        "scene camera position"
    );
    assert_eq!(
        camera.lens,
        Lens::default(),
        "scene camera lens (spec defaults)"
    );
    assert_centred(&camera, Vec3::new(2.0, 1.0, -1.0), "scene camera target");
}

// ---------------------------------------------------------------------------------------
// AC2: look_at a point; lens carried over exactly
// ---------------------------------------------------------------------------------------

const POINT_CAMERA: &str = r#"{
    "position_m": [4, 3, 5], "look_at": [1, 0.5, -2],
    "focal_length_mm": 50, "sensor_mm": [24, 16], "near_m": 0.1, "far_m": 120,
    "aperture_f": 2.8, "focus_distance_m": 3
  }"#;

fn point_lens() -> Lens {
    Lens {
        focal_length_mm: 50.0,
        sensor_mm: [24.0, 16.0],
        near_m: 0.1,
        far_m: 120.0,
    }
}

// AC2: the look-at point projects to the image centre and the lens equals the spec's
// values exactly (aperture and focus distance have no Lens field).
#[test]
fn look_at_point_aims_at_it_and_carries_the_lens_over_exactly() {
    let shot = load(&shot_json(TWO_BOXES, POINT_CAMERA, ""));
    let built = build(&shot);
    let camera = camera_ok(&shot.shot().camera, &built);
    assert_eq!(camera.position, Vec3::new(4.0, 3.0, 5.0), "camera position");
    assert_eq!(camera.lens, point_lens(), "lens");
    assert_centred(&camera, Vec3::new(1.0, 0.5, -2.0), "look-at point");
}

// AC2: a point target needs no objects at all.
#[test]
fn look_at_point_works_without_objects() {
    let shot = load(&shot_json(
        "",
        r#"{ "position_m": [-3, 2, 1], "look_at": [0, 0.5, 0] }"#,
        "",
    ));
    let scene = Scene::new(
        Camera::look_at(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO, Lens::default())
            .expect("valid initial camera"),
    );
    let camera = match camera_from_spec(&shot.shot().camera, &BTreeMap::new(), &scene) {
        Ok(c) => c,
        Err(e) => panic!("camera_from_spec failed: {e:?}"),
    };
    assert_eq!(
        camera.position,
        Vec3::new(-3.0, 2.0, 1.0),
        "camera position"
    );
    assert_eq!(camera.lens, Lens::default(), "lens from spec defaults");
    assert_centred(&camera, Vec3::new(0.0, 0.5, 0.0), "look-at point");
}

// AC2 (via build_scene): the built scene carries the point camera and its exact lens.
#[test]
fn build_scene_uses_the_shot_camera_for_a_point_target() {
    let shot = load(&shot_json(TWO_BOXES, POINT_CAMERA, ""));
    let camera = build(&shot).scene.camera;
    assert_eq!(
        camera.position,
        Vec3::new(4.0, 3.0, 5.0),
        "scene camera position"
    );
    assert_eq!(camera.lens, point_lens(), "scene camera lens");
    assert_centred(&camera, Vec3::new(1.0, 0.5, -2.0), "scene camera target");
}

// AC2 (scope: the lens is checked with Lens::validate, since Camera::look_at does not
// validate it): a spec built in code with near_m >= far_m is rejected.
#[test]
fn invalid_lens_gives_a_camera_error() {
    let spec = CameraSpec {
        position_m: [0.0, 1.0, 5.0],
        look_at: LookAt::Point([0.0, 1.0, 0.0]),
        focal_length_mm: 35.0,
        sensor_mm: [36.0, 24.0],
        near_m: 10.0,
        far_m: 1.0,
        aperture_f: None,
        focus_distance_m: None,
    };
    let scene = Scene::new(
        Camera::look_at(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO, Lens::default())
            .expect("valid initial camera"),
    );
    let result = camera_from_spec(&spec, &BTreeMap::new(), &scene);
    assert!(
        matches!(
            result,
            Err(BuildError::Camera(CameraError::InvalidLens { .. }))
        ),
        "expected BuildError::Camera(InvalidLens), got {result:?}"
    );
}

// ---------------------------------------------------------------------------------------
// AC3: lighting conversion
// ---------------------------------------------------------------------------------------

// AC3: omitted lighting is the default rig.
#[test]
fn omitted_lighting_is_the_default_rig() {
    assert_eq!(lights_from_spec(None), Lights::default());
}

// AC3: ambient = linear colour × intensity; directional lights keep normalised direction,
// linear colour (default white) and intensity as separate fields, in order.
#[test]
fn lighting_converts_by_the_rule_for_hand_computed_values() {
    let spec = lighting_spec(LIGHTING);
    let lights = lights_from_spec(Some(&spec));
    assert_lights_near(&lights, expected_ambient(), &expected_directional());
}

// AC3: lighting present without ambient → ambient 0; lights still converted.
#[test]
fn lighting_without_ambient_has_black_ambient() {
    let spec = lighting_spec(
        r##"{ "lights": [ { "type": "directional", "direction": [0, 0, -5], "color": "#808080", "intensity": 2 } ] }"##,
    );
    let lights = lights_from_spec(Some(&spec));
    assert_lights_near(
        &lights,
        [0.0, 0.0, 0.0],
        &[DirectionalLight {
            direction: Vec3::new(0.0, 0.0, -1.0),
            color: LinearRgb {
                r: LIN_0X80,
                g: LIN_0X80,
                b: LIN_0X80,
            },
            intensity: 2.0,
        }],
    );
}

// AC3: explicit empty lights and no ambient → no light at all (the agent's choice), not
// the default rig.
#[test]
fn explicit_empty_lighting_has_no_lights() {
    let spec = lighting_spec(r#"{ "lights": [] }"#);
    let lights = lights_from_spec(Some(&spec));
    assert_lights_near(&lights, [0.0, 0.0, 0.0], &[]);
}

// AC3: ambient only → no directional lights.
#[test]
fn ambient_only_lighting_has_no_directional_lights() {
    let spec = lighting_spec(r##"{ "ambient": { "color": "#ffffff", "intensity": 0.3 } }"##);
    let lights = lights_from_spec(Some(&spec));
    assert_lights_near(&lights, [0.3, 0.3, 0.3], &[]);
}

// AC3 (via build_scene): the built scene carries the converted lights.
#[test]
fn build_scene_applies_the_shot_lighting() {
    let shot = load(&shot_json(
        TWO_BOXES,
        r#"{ "position_m": [5, 2.5, 4], "look_at": "crate" }"#,
        &format!(",\n  \"lighting\": {LIGHTING}"),
    ));
    let built = build(&shot);
    assert_lights_near(
        &built.scene.lights,
        expected_ambient(),
        &expected_directional(),
    );
}

// ---------------------------------------------------------------------------------------
// AC4: background; no panics for any valid fixture
// ---------------------------------------------------------------------------------------

// AC4: `background` sets Scene::background; omitted keeps the default `#9aa4ad`.
#[test]
fn background_is_applied_and_defaults_to_9aa4ad() {
    let camera = r#"{ "position_m": [5, 2.5, 4], "look_at": "crate" }"#;
    let with = build(&load(&shot_json(
        TWO_BOXES,
        camera,
        r##",
  "background": "#10a0Fe""##,
    )));
    assert_eq!(
        with.scene.background,
        Srgb8 {
            r: 0x10,
            g: 0xa0,
            b: 0xfe
        },
        "background from the shot"
    );
    let without = build(&load(&shot_json(TWO_BOXES, camera, "")));
    assert_eq!(
        without.scene.background,
        Srgb8 {
            r: 0x9a,
            g: 0xa4,
            b: 0xad
        },
        "default background"
    );
}

// AC4: a range of valid shots (object and point targets, top-down and bottom-up views,
// rooms, ground, every lighting variant, background) builds without panicking, and the
// camera and lights are finite.
#[test]
fn valid_shots_build_without_panicking() {
    let set = r##"
    { "id": "floor", "generator": "ground", "size_m": [20, 0, 20] },
    { "id": "kitchen", "generator": "room", "size_m": [4, 2.5, 3], "position_m": [1, 0, -3],
      "openings": [ { "wall": "north", "kind": "door", "offset_m": 0, "width_m": 0.9, "height_m": 2.0 } ] },
    { "id": "ball", "primitive": "sphere", "size_m": [0.4, 0.4, 0.4], "position_m": [0, 0, 1], "color": "#aa3322" },
    { "id": "ramp", "primitive": "wedge", "size_m": [1, 0.5, 2], "position_m": [2, 0, 2], "rotation_deg": [0, 45, 0] }
"##;
    let cases: [(&str, &str); 7] = [
        (r#"{ "position_m": [0, 10, 0], "look_at": [0, 0, 0] }"#, ""),
        (r#"{ "position_m": [0, -5, 0], "look_at": "ball" }"#, ""),
        (r#"{ "position_m": [6, 4, 6], "look_at": "kitchen" }"#, ""),
        (
            r#"{ "position_m": [0, 30, 0.001], "look_at": "floor" }"#,
            "",
        ),
        (
            r#"{ "position_m": [3, 1, 5], "look_at": "ramp", "focal_length_mm": 18 }"#,
            &format!(",\n  \"lighting\": {LIGHTING}"),
        ),
        (
            r#"{ "position_m": [3, 1, 5], "look_at": [0, 1, 0] }"#,
            r##",
  "lighting": { "lights": [] }, "background": "#000000""##,
        ),
        (
            r#"{ "position_m": [-4, 2, 0], "look_at": "ball" }"#,
            r##",
  "lighting": { "ambient": { "color": "#ffffff", "intensity": 1 } }"##,
        ),
    ];
    for (camera, extra) in cases {
        let text = shot_json(set, camera, extra);
        let shot = load(&text);
        let built = match try_build(&shot) {
            Ok(b) => b,
            Err(e) => panic!("build_scene failed: {e:?}\n{text}"),
        };
        let cam = built.scene.camera;
        assert!(
            cam.position.is_finite() && cam.rotation.is_finite(),
            "non-finite camera {cam:?}\n{text}"
        );
        assert_eq!(
            cam.position,
            Vec3::from_array(shot.shot().camera.position_m),
            "scene camera position\n{text}"
        );
        let direct = camera_ok(&shot.shot().camera, &built);
        assert!(
            direct.position.is_finite() && direct.rotation.is_finite(),
            "non-finite camera_from_spec result {direct:?}\n{text}"
        );
        let lights = lights_from_spec(shot.shot().lighting.as_ref());
        for light in &lights.directional {
            assert!(
                light.direction.is_finite() && (light.direction.length() - 1.0).abs() <= 1e-5,
                "light direction not unit length: {light:?}\n{text}"
            );
        }
    }
}

// ---------------------------------------------------------------------------------------
// AC5: camera at its target
// ---------------------------------------------------------------------------------------

fn assert_degenerate<T>(result: Result<T, BuildError>, what: &str) {
    match result {
        Ok(_) => panic!("{what}: expected BuildError::Camera(DegenerateLookAt), got Ok"),
        Err(e) => assert!(
            matches!(e, BuildError::Camera(CameraError::DegenerateLookAt)),
            "{what}: expected BuildError::Camera(DegenerateLookAt), got {e:?}"
        ),
    }
}

// AC5: a point target equal to the camera position.
#[test]
fn camera_at_its_point_target_is_degenerate() {
    let shot = load(&shot_json(
        TWO_BOXES,
        r#"{ "position_m": [1, 0.5, 2], "look_at": [1, 0.5, 2] }"#,
        "",
    ));
    // build_scene itself rejects it ...
    assert_degenerate(try_build(&shot), "build_scene");
    // ... and so does camera_from_spec on a scene built without the camera.
    let objects = BTreeMap::new();
    let scene = Scene::new(
        Camera::look_at(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO, Lens::default())
            .expect("valid initial camera"),
    );
    assert_degenerate(
        camera_from_spec(&shot.shot().camera, &objects, &scene),
        "camera_from_spec",
    );
}

// AC5: an object target whose bounds centre equals the camera position (the crate's
// centre is (2, 1, -1)).
#[test]
fn camera_at_its_object_target_centre_is_degenerate() {
    let shot = load(&shot_json(
        TWO_BOXES,
        r#"{ "position_m": [2, 1, -1], "look_at": "crate" }"#,
        "",
    ));
    assert_degenerate(try_build(&shot), "build_scene");
}
