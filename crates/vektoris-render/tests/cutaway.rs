//! Near-wall cutaway in orthographic views (issue #121, AC4–AC8). Needs a GPU.
//!
//! Scene: a room of interior size `[4, 2.5, 3]` with 0.1 m walls, so its outer bounds are
//! x ±2.1, z ±1.6 and y −0.1..2.5 (2.6 with a ceiling), and a red unit box on the floor at
//! the origin. Ambient white 1.0 without directional lights shows every flat face in its
//! exact sRGB colour. Images are 320×180 px with margin 1.1.
//!
//! Hand-computed framing:
//! - elevation: half height `1.1 · 2.6 / 2 = 1.43` m, 62.94 px/m, centre y 1.2, image right
//!   = −Z;
//! - plan (with ceiling): half height `1.1 · 3.2 / 2 = 1.76` m, 51.14 px/m, image right =
//!   +X, image down = +Z.

use std::collections::BTreeMap;

use vektoris_camera::{Camera, Lens, OrthoCamera, View};
use vektoris_core::color::{LinearRgb, Srgb8};
use vektoris_core::geometry::Aabb;
use vektoris_core::glam::Vec3;
use vektoris_core::rotation::yaw_deg;
use vektoris_core::transform::Transform;
use vektoris_render::{
    ContactSheet, ContactSheetOptions, GpuContext, PanelKind, RenderSettings, Renderer, Shading,
    SheetFrame, render_contact_sheet,
};
use vektoris_scene::{
    Lights, NodeId, NodeRole, Primitive, RoomOptions, Scene, primitive_mesh, room, room_part_role,
};
use vektoris_testkit::{Tolerance, compare};

const W: u32 = 320;
const H: u32 = 180;
const ASPECT: f32 = 16.0 / 9.0;
const MARGIN: f32 = 1.1;
/// Interior size of the room in metres.
const ROOM: Vec3 = Vec3::new(4.0, 2.5, 3.0);
/// Room part names without a ceiling.
const PARTS: [&str; 5] = [
    "floor",
    "wall_north",
    "wall_south",
    "wall_east",
    "wall_west",
];

const RED: [u8; 3] = [0xff, 0x00, 0x00];
/// Default wall colour `#c9c4b8`.
const WALL: [u8; 3] = [0xc9, 0xc4, 0xb8];
/// Default floor colour `#8a8a84`.
const FLOOR: [u8; 3] = [0x8a, 0x8a, 0x84];
/// Default ceiling colour `#d9d6cf`.
const CEILING: [u8; 3] = [0xd9, 0xd6, 0xcf];
/// `Scene::new` background `#9aa4ad`.
const BACKGROUND: [u8; 3] = [0x9a, 0xa4, 0xad];
/// Per-channel tolerance of the colour probes (AC4).
const TOL: u8 = 2;

fn context() -> GpuContext {
    GpuContext::new().expect("headless GPU context on the development machine")
}

fn renderer(ctx: &GpuContext) -> Renderer {
    Renderer::new(ctx).expect("renderer pipelines")
}

fn settings() -> RenderSettings {
    RenderSettings {
        width_px: W,
        height_px: H,
        shading: Shading::Flat,
    }
}

fn srgb(hex: &str) -> LinearRgb {
    LinearRgb::from(hex.parse::<Srgb8>().expect("valid hex"))
}

/// Adds object `id` as a group node at `at` with one box mesh child `id/mesh`.
fn add_box(scene: &mut Scene, id: &str, size: Vec3, at: Vec3, color: &str) -> NodeId {
    let mesh = scene.add_mesh(primitive_mesh(Primitive::Box, size, srgb(color)).expect("box mesh"));
    let group = scene
        .add_node(id, None, Transform::from_translation(at), None)
        .expect("group node");
    scene
        .add_node(
            format!("{id}/mesh"),
            Some(group),
            Transform::IDENTITY,
            Some(mesh),
        )
        .expect("mesh node");
    group
}

/// Adds group `room` with part nodes `room/{part}` tagged by `room_part_role`.
fn add_room(scene: &mut Scene, local: Transform, options: &RoomOptions) -> NodeId {
    let group = scene
        .add_node("room", None, local, None)
        .expect("room group");
    for (part, mesh) in room(ROOM, &[], options).expect("room") {
        let mesh = scene.add_mesh(mesh);
        let id = scene
            .add_node(
                format!("room/{part}"),
                Some(group),
                Transform::IDENTITY,
                Some(mesh),
            )
            .expect("room part");
        scene.node_mut(id).role = room_part_role(&part);
    }
    group
}

/// The tagged AC4–AC7 scene. The scene camera is the AC7 camera: outside the east wall,
/// looking at the box.
fn red_box_room(room_local: Transform, options: &RoomOptions) -> Scene {
    let camera = Camera::look_at(
        Vec3::new(6.0, 1.5, 0.0),
        Vec3::new(0.0, 0.5, 0.0),
        Lens::default(),
    )
    .expect("valid camera");
    let mut scene = Scene::new(camera);
    scene.lights = Lights {
        ambient: LinearRgb {
            r: 1.0,
            g: 1.0,
            b: 1.0,
        },
        directional: Vec::new(),
    };
    add_room(&mut scene, room_local, options);
    add_box(&mut scene, "box", Vec3::ONE, Vec3::ZERO, "#ff0000");
    scene
}

fn part_node(scene: &Scene, part: &str) -> NodeId {
    scene
        .find_node(&format!("room/{part}"))
        .unwrap_or_else(|| panic!("no node room/{part}"))
}

/// The same scene with every role reset to `Object`.
fn untagged(scene: &Scene) -> Scene {
    let mut plain = scene.clone();
    let mut reset = 0;
    for item in scene.draw_list() {
        let node = plain.node_mut(item.node);
        reset += u32::from(node.role != NodeRole::Object);
        node.role = NodeRole::Object;
    }
    assert!(reset >= 4, "test setup: the walls should have been tagged");
    plain
}

fn elevation(scene: &Scene) -> OrthoCamera {
    let bounds = scene.bounds().expect("scene bounds");
    OrthoCamera::elevation(&bounds, ASPECT, MARGIN).expect("elevation framing")
}

fn plan(scene: &Scene) -> OrthoCamera {
    let bounds = scene.bounds().expect("scene bounds");
    OrthoCamera::plan(&bounds, ASPECT, MARGIN).expect("plan framing")
}

fn render_ortho(
    r: &mut Renderer,
    ctx: &GpuContext,
    scene: &Scene,
    cam: OrthoCamera,
) -> image::RgbaImage {
    r.render_view(ctx, scene, &View::Orthographic(cam), &settings())
        .expect("ortho render")
}

/// Pixel containing the projection of `p`.
fn pixel(cam: &OrthoCamera, p: Vec3) -> (u32, u32) {
    let at = cam.project(p, W, H).expect("point in front of the camera");
    let (x, y) = (at.pixel.x.floor(), at.pixel.y.floor());
    assert!(
        x >= 0.0 && y >= 0.0 && x < W as f32 && y < H as f32,
        "test setup: {p:?} projects outside the image: {:?}",
        at.pixel
    );
    (x as u32, y as u32)
}

fn rgb(image: &image::RgbaImage, (x, y): (u32, u32)) -> [u8; 3] {
    let p = image.get_pixel(x, y).0;
    [p[0], p[1], p[2]]
}

fn assert_colour(image: &image::RgbaImage, at: (u32, u32), want: [u8; 3], what: &str) {
    let got = rgb(image, at);
    assert!(
        (0..3).all(|c| got[c].abs_diff(want[c]) <= TOL),
        "{what}: pixel {at:?} is {got:02x?}, expected {want:02x?} ±{TOL}"
    );
}

// AC4: the elevation cuts the east wall: the box is visible, the west wall (seen from
// inside) and the north wall (edge-on) stay. With every role `Object` the east wall hides
// the box.
#[test]
fn elevation_cuts_the_near_wall() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let scene = red_box_room(Transform::IDENTITY, &RoomOptions::default());
    let cam = elevation(&scene);
    let on_box = pixel(&cam, Vec3::new(0.0, 0.5, 0.0));
    let on_west = pixel(&cam, Vec3::new(-2.0, 2.0, 0.0));
    let on_north = pixel(&cam, Vec3::new(0.5, 1.5, -1.55));
    // Hand check: y 0.5 → 90 + 0.7·62.94 = 134.1; y 2 → 39.7; z −1.55 → 160 + 97.6.
    assert_eq!(on_box, (160, 134), "test setup: box pixel");
    assert_eq!(on_west, (160, 39), "test setup: west wall pixel");
    assert_eq!(on_north, (257, 71), "test setup: north wall pixel");

    let image = render_ortho(&mut r, &ctx, &scene, cam);
    assert_colour(&image, on_box, RED, "box behind the east wall");
    assert_colour(&image, on_west, WALL, "west wall kept");
    assert_colour(&image, on_north, WALL, "north wall kept");

    // The west wall spans the interior in z only, so at z = −1.55 the wall colour above can
    // only come from the north wall; hiding the west wall shows the background at the west
    // probe (the east wall is really gone) and keeps the north strip.
    let mut no_west = scene.clone();
    let west = part_node(&no_west, "wall_west");
    no_west.node_mut(west).visible = false;
    let image = render_ortho(&mut r, &ctx, &no_west, cam);
    assert_colour(&image, on_west, BACKGROUND, "west wall hidden");
    assert_colour(&image, on_north, WALL, "north wall kept without west");

    // Control.
    let image = render_ortho(&mut r, &ctx, &untagged(&scene), cam);
    assert_colour(&image, on_box, WALL, "untagged: east wall hides the box");
}

// AC5: the plan cuts the ceiling: box, floor and the top of every wall are visible. With
// every role `Object` the ceiling hides the box.
#[test]
fn plan_cuts_the_ceiling() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let options = RoomOptions {
        ceiling: true,
        ..Default::default()
    };
    let scene = red_box_room(Transform::IDENTITY, &options);
    let cam = plan(&scene);
    let on_box = pixel(&cam, Vec3::new(0.0, 1.0, 0.0));
    let on_east = pixel(&cam, Vec3::new(2.05, 2.5, 0.0));
    let on_floor = pixel(&cam, Vec3::new(1.5, 0.0, 1.0));
    // Hand check: 160 + 2.05·51.14 = 264.8; 160 + 1.5·51.14 = 236.7, 90 + 51.14 = 141.1.
    assert_eq!(on_box, (160, 90), "test setup: box pixel");
    assert_eq!(on_east, (264, 90), "test setup: east wall pixel");
    assert_eq!(on_floor, (236, 141), "test setup: floor pixel");

    let image = render_ortho(&mut r, &ctx, &scene, cam);
    assert_colour(&image, on_box, RED, "box under the ceiling");
    assert_colour(&image, on_east, WALL, "east wall top kept");
    assert_colour(&image, on_floor, FLOOR, "floor");
    for (name, p) in [
        ("west", Vec3::new(-2.05, 2.5, 0.0)),
        ("north", Vec3::new(0.0, 2.5, -1.55)),
        ("south", Vec3::new(0.0, 2.5, 1.55)),
    ] {
        let what = format!("{name} wall top kept");
        assert_colour(&image, pixel(&cam, p), WALL, &what);
    }

    // Control.
    let image = render_ortho(&mut r, &ctx, &untagged(&scene), cam);
    assert_colour(&image, on_box, CEILING, "untagged: ceiling hides the box");
}

// AC6: room at yaw 30°, elevation from +X: the east and the south walls are cut away. The
// line of sight to (0, 0.5, 0) leaves the room through the east wall (room-local z =
// 2·tan 30° = 1.15 < 1.5); the one to z = 0.45 through the south wall (room-local x = 1.70
// < 2 at z = 1.5). Behind y = 2 the west wall stays.
#[test]
fn elevation_of_a_rotated_room_cuts_east_and_south() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let turned = Transform::new(Vec3::ZERO, yaw_deg(30.0), Vec3::ONE);
    let scene = red_box_room(turned, &RoomOptions::default());
    let cam = elevation(&scene);
    let through_east = pixel(&cam, Vec3::new(0.0, 0.5, 0.0));
    let through_south = pixel(&cam, Vec3::new(0.5, 0.5, 0.45));
    let far_wall = pixel(&cam, Vec3::new(0.0, 2.0, 0.0));

    let image = render_ortho(&mut r, &ctx, &scene, cam);
    assert_colour(&image, through_east, RED, "box through the east wall");
    assert_colour(&image, through_south, RED, "box through the south wall");
    assert_colour(&image, far_wall, WALL, "far wall kept");

    // Control: both lines of sight are blocked without roles.
    let image = render_ortho(&mut r, &ctx, &untagged(&scene), cam);
    assert_colour(&image, through_east, WALL, "untagged: east wall");
    assert_colour(&image, through_south, WALL, "untagged: south wall");
}

// AC7: perspective renders ignore roles. From outside the east wall, `render` and
// `render_view(Perspective)` are byte-identical for the tagged and the untagged scene, and
// the east wall still hides the box.
#[test]
fn perspective_renders_ignore_roles() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let scene = red_box_room(Transform::IDENTITY, &RoomOptions::default());
    let plain = untagged(&scene);
    let want = r
        .render(&ctx, &plain, &settings())
        .expect("untagged render");
    // The camera looks straight at the box centre: image centre.
    assert_colour(&want, (W / 2, H / 2), WALL, "east wall in front of the box");

    let view = View::Perspective(scene.camera);
    let others = [
        (
            "render, tagged",
            r.render(&ctx, &scene, &settings()).expect("tagged render"),
        ),
        (
            "render_view, tagged",
            r.render_view(&ctx, &scene, &view, &settings())
                .expect("tagged view"),
        ),
        (
            "render_view, untagged",
            r.render_view(&ctx, &plain, &view, &settings())
                .expect("untagged view"),
        ),
    ];
    for (what, image) in others {
        assert_eq!(image.dimensions(), want.dimensions(), "{what}: size");
        assert!(
            image.as_raw() == want.as_raw(),
            "{what}: differs from the untagged render"
        );
    }
}

/// The contact-sheet scene of `contact_sheet.rs` (`room_scene`): the room, table and chair
/// boxes, camera at [1.5, 1.6, 1.2] looking at [0, 0.5, 0]; default lights and background.
fn contact_sheet_scene() -> (Scene, BTreeMap<String, NodeId>) {
    let camera = Camera::look_at(
        Vec3::new(1.5, 1.6, 1.2),
        Vec3::new(0.0, 0.5, 0.0),
        Lens::default(),
    )
    .expect("valid camera");
    let mut scene = Scene::new(camera);
    let mut objects = BTreeMap::new();
    let group = add_room(&mut scene, Transform::IDENTITY, &RoomOptions::default());
    objects.insert("room".to_owned(), group);
    let table = add_box(
        &mut scene,
        "table",
        Vec3::new(1.2, 0.75, 0.8),
        Vec3::ZERO,
        "#8a6a3b",
    );
    objects.insert("table".to_owned(), table);
    let chair = add_box(
        &mut scene,
        "chair",
        Vec3::new(0.45, 0.9, 0.45),
        Vec3::new(0.9, 0.0, 0.3),
        "#4a6a8a",
    );
    objects.insert("chair".to_owned(), chair);
    (scene, objects)
}

fn contact_sheet(
    r: &mut Renderer,
    ctx: &GpuContext,
    scene: &Scene,
    objects: &BTreeMap<String, NodeId>,
) -> ContactSheet {
    let frames = [0.0, 1.0].map(|time_s| SheetFrame { time_s, scene });
    let options = ContactSheetOptions {
        cell_width_px: W,
        shading: Shading::Flat,
        labels: true,
    };
    render_contact_sheet(r, ctx, &frames, objects, ASPECT, &options).expect("contact sheet")
}

// AC8: tagging the room changes only the elevation panel: camera and plan panels match
// the untagged sheet, and the elevation shows the table that was behind the east wall.
#[test]
fn contact_sheet_elevation_shows_the_table() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let (scene, objects) = contact_sheet_scene();
    let plain = untagged(&scene);
    for part in PARTS {
        assert_eq!(
            plain.node(part_node(&plain, part)).role,
            NodeRole::Object,
            "test setup: room/{part}"
        );
    }
    let tagged_sheet = contact_sheet(&mut r, &ctx, &scene, &objects);
    let plain_sheet = contact_sheet(&mut r, &ctx, &plain, &objects);
    let kinds: Vec<PanelKind> = tagged_sheet.panels.iter().map(|p| p.kind).collect();
    assert_eq!(
        kinds,
        vec![
            PanelKind::Camera { time_s: 0.0 },
            PanelKind::Camera { time_s: 1.0 },
            PanelKind::Plan,
            PanelKind::Elevation,
        ]
    );
    assert_eq!(plain_sheet.panels.len(), 4, "untagged panel count");
    for i in 0..3 {
        let (a, b) = (&tagged_sheet.panels[i].image, &plain_sheet.panels[i].image);
        let cmp = compare(a, b, Tolerance::RENDER).expect("same size");
        assert!(
            cmp.passes(Tolerance::RENDER),
            "panel {i} ({:?}) changed: {} differing pixels, max channel delta {}",
            kinds[i],
            cmp.differing_pixels,
            cmp.max_channel_delta
        );
    }

    // Issue #100 framing: scene bounds united with the camera position, margin 1.1. The
    // probe is on the table (z ±0.4, height 0.75) beside the chair (z 0.075..0.525).
    let eye = Aabb {
        min: scene.camera.position,
        max: scene.camera.position,
    };
    let bounds = scene.bounds().expect("scene bounds").union(&eye);
    let cam = OrthoCamera::elevation(&bounds, ASPECT, MARGIN).expect("elevation framing");
    let at = pixel(&cam, Vec3::new(0.0, 0.2, -0.3));
    // Hand check: the camera is inside the room bounds, so 62.94 px/m as in AC4.
    assert_eq!(at, (178, 152), "test setup: table pixel");
    let with = rgb(&tagged_sheet.panels[3].image, at);
    let without = rgb(&plain_sheet.panels[3].image, at);
    assert!(
        (0..3).any(|c| with[c].abs_diff(without[c]) > 30),
        "elevation pixel {at:?}: tagged {with:?}, untagged {without:?}; expected the table \
         instead of the east wall"
    );
}
