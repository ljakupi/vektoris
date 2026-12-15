//! Contact sheet (issue #100, AC1–AC7). Needs a GPU.
//!
//! Layout values are computed by hand from the issue's formulas (`GAP` 8, `CAPTION_H` 24):
//! with `cell_width_px` 320 and aspect 16/9, `cell_h = round(320 / (16/9)) = 180`; the
//! panel in column c, row r has its image at `x = 8 + 328·c`, `y = 32 + 212·r` and its
//! caption strip is the 24 rows above. Three frames give `3·320 + 4·8 = 992` ×
//! `2·(24 + 180) + 3·8 = 432`; one or two frames give `2·320 + 3·8 = 664` × 432.
//!
//! Plan and elevation probes use `OrthoCamera::plan`/`elevation` with the framing the
//! issue defines (scene bounds united with the camera position, cell aspect, margin 1.1);
//! the main probe positions are also checked against hand-computed values.

use std::collections::BTreeMap;

use vektoris_camera::{Camera, Lens, OrthoCamera, View};
use vektoris_core::color::{LinearRgb, Srgb8};
use vektoris_core::geometry::Aabb;
use vektoris_core::glam::Vec3;
use vektoris_core::transform::Transform;
use vektoris_render::{
    ContactSheet, ContactSheetOptions, GpuContext, PanelKind, RenderError, RenderSettings,
    Renderer, Shading, SheetFrame, render_contact_sheet,
};
use vektoris_scene::{
    Lights, NodeId, Primitive, RoomOptions, Scene, primitive_mesh, room, room_part_role,
};
use vektoris_testkit::{Tolerance, assert_golden, compare};

const CELL_W: u32 = 320;
const CELL_H: u32 = 180;
const ASPECT: f32 = 16.0 / 9.0;
const GAP: u32 = 8;
const CAPTION_H: u32 = 24;
/// Sheet background `#1e1e1e`.
const SHEET_BG: [u8; 3] = [0x1e, 0x1e, 0x1e];
/// Caption and label text `#ffffff`.
const WHITE: [u8; 3] = [0xff, 0xff, 0xff];
/// Label outline `#000000`.
const BLACK: [u8; 3] = [0x00, 0x00, 0x00];
/// Camera marker `#ff3b30`.
const MARKER: [u8; 3] = [0xff, 0x3b, 0x30];
/// Pure red `#ff0000` in linear RGB.
const RED: LinearRgb = LinearRgb {
    r: 1.0,
    g: 0.0,
    b: 0.0,
};

fn context() -> GpuContext {
    GpuContext::new().expect("headless GPU context on the development machine")
}

fn renderer(ctx: &GpuContext) -> Renderer {
    Renderer::new(ctx).expect("renderer pipelines")
}

fn options(labels: bool) -> ContactSheetOptions {
    ContactSheetOptions {
        cell_width_px: CELL_W,
        shading: Shading::Flat,
        labels,
    }
}

fn cell_settings() -> RenderSettings {
    RenderSettings {
        width_px: CELL_W,
        height_px: CELL_H,
        shading: Shading::Flat,
    }
}

/// Ambient white 1.0 and no directional light: flat faces are exactly their sRGB colour.
fn base_colour_lights() -> Lights {
    Lights {
        ambient: LinearRgb {
            r: 1.0,
            g: 1.0,
            b: 1.0,
        },
        directional: Vec::new(),
    }
}

/// A red `1 × 1 × 1` box (ground point at the origin, y ∈ [0, 1]) as object `box`: group
/// node `box` with mesh child `box/mesh`. Base-colour lighting.
fn red_box_scene(camera_pos: Vec3, target: Vec3) -> (Scene, BTreeMap<String, NodeId>) {
    let camera = Camera::look_at(camera_pos, target, Lens::default()).expect("valid camera");
    let mut scene = Scene::new(camera);
    scene.lights = base_colour_lights();
    let mesh = primitive_mesh(Primitive::Box, Vec3::ONE, RED).expect("unit box mesh");
    let mesh = scene.add_mesh(mesh);
    let group = scene
        .add_node("box", None, Transform::IDENTITY, None)
        .expect("group node");
    scene
        .add_node("box/mesh", Some(group), Transform::IDENTITY, Some(mesh))
        .expect("mesh node");
    let mut objects = BTreeMap::new();
    objects.insert("box".to_owned(), group);
    (scene, objects)
}

/// The AC3/AC4 scene: the red box and a camera at `[0, 1.5, 5]` looking at the box.
fn ac3_scene() -> (Scene, BTreeMap<String, NodeId>) {
    red_box_scene(Vec3::new(0.0, 1.5, 5.0), Vec3::new(0.0, 0.5, 0.0))
}

/// Plan/elevation framing bounds per the issue: `scene.bounds()` united with the camera
/// position.
fn framing_bounds(scene: &Scene) -> Aabb {
    let cam = Aabb {
        min: scene.camera.position,
        max: scene.camera.position,
    };
    scene.bounds().map_or(cam, |b| b.union(&cam))
}

fn cell_aspect() -> f32 {
    CELL_W as f32 / CELL_H as f32
}

fn plan_camera(scene: &Scene) -> OrthoCamera {
    OrthoCamera::plan(&framing_bounds(scene), cell_aspect(), 1.1).expect("plan framing")
}

fn elevation_camera(scene: &Scene) -> OrthoCamera {
    OrthoCamera::elevation(&framing_bounds(scene), cell_aspect(), 1.1).expect("elevation framing")
}

/// Pixel `(i, j)` containing the projection of `p` into a cell.
fn project_px(cam: &OrthoCamera, p: Vec3) -> (u32, u32) {
    let proj = cam
        .project(p, CELL_W, CELL_H)
        .expect("point in front of the ortho camera");
    let (x, y) = (proj.pixel.x.floor(), proj.pixel.y.floor());
    assert!(
        x >= 0.0 && y >= 0.0 && x < CELL_W as f32 && y < CELL_H as f32,
        "test setup: {p:?} projects outside the cell: {:?}",
        proj.pixel
    );
    (x as u32, y as u32)
}

fn rgb(image: &image::RgbaImage, x: u32, y: u32) -> [u8; 3] {
    let p = image.get_pixel(x, y).0;
    [p[0], p[1], p[2]]
}

fn crop(image: &image::RgbaImage, x: u32, y: u32, w: u32, h: u32) -> image::RgbaImage {
    image::imageops::crop_imm(image, x, y, w, h).to_image()
}

/// Whether the half-open region `[x0, x1) × [y0, y1)` contains a pixel of colour `c`.
fn region_contains(
    image: &image::RgbaImage,
    (x0, y0, x1, y1): (u32, u32, u32, u32),
    c: [u8; 3],
) -> bool {
    (y0..y1).any(|y| (x0..x1).any(|x| rgb(image, x, y) == c))
}

fn assert_region_all(
    image: &image::RgbaImage,
    (x0, y0, x1, y1): (u32, u32, u32, u32),
    c: [u8; 3],
    what: &str,
) {
    for y in y0..y1 {
        for x in x0..x1 {
            assert_eq!(rgb(image, x, y), c, "{what}: pixel ({x}, {y})");
        }
    }
}

/// Image position of the panel in column `c`, row `r` (issue formula, by hand).
fn panel_pos(c: u32, r: u32) -> (u32, u32) {
    (
        GAP + c * (CELL_W + GAP),
        GAP + r * (CAPTION_H + CELL_H + GAP) + CAPTION_H,
    )
}

/// The panel's image appears unchanged in the sheet at `(x_px, y_px)`.
fn assert_panels_in_sheet(sheet: &ContactSheet) {
    for (i, panel) in sheet.panels.iter().enumerate() {
        assert_eq!(panel.image.dimensions(), (CELL_W, CELL_H), "panel {i} size");
        let in_sheet = crop(&sheet.image, panel.x_px, panel.y_px, CELL_W, CELL_H);
        assert!(
            in_sheet.as_raw() == panel.image.as_raw(),
            "panel {i} ({:?}) is not copied unchanged into the sheet at ({}, {})",
            panel.kind,
            panel.x_px,
            panel.y_px
        );
    }
}

fn sheet(
    r: &mut Renderer,
    ctx: &GpuContext,
    frames: &[SheetFrame<'_>],
    objects: &BTreeMap<String, NodeId>,
    labels: bool,
) -> ContactSheet {
    render_contact_sheet(r, ctx, frames, objects, ASPECT, &options(labels)).expect("contact sheet")
}

// AC1: three frames, cell 320, aspect 16/9 → 992 × 432, five panels camera ×3, plan,
// elevation at the formula positions; gaps are background.
#[test]
fn layout_three_frames() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let (scene, objects) = ac3_scene();
    let frames = [
        SheetFrame {
            time_s: 0.0,
            scene: &scene,
        },
        SheetFrame {
            time_s: 0.5,
            scene: &scene,
        },
        SheetFrame {
            time_s: 1.25,
            scene: &scene,
        },
    ];
    let s = sheet(&mut r, &ctx, &frames, &objects, true);
    assert_eq!(s.image.dimensions(), (992, 432), "sheet size");

    let want = [
        (PanelKind::Camera { time_s: 0.0 }, 8, 32),
        (PanelKind::Camera { time_s: 0.5 }, 336, 32),
        (PanelKind::Camera { time_s: 1.25 }, 664, 32),
        (PanelKind::Plan, 8, 244),
        (PanelKind::Elevation, 336, 244),
    ];
    assert_eq!(s.panels.len(), want.len(), "panel count");
    for (i, (panel, (kind, x, y))) in s.panels.iter().zip(want).enumerate() {
        assert_eq!(panel.kind, kind, "panel {i} kind");
        assert_eq!((panel.x_px, panel.y_px), (x, y), "panel {i} position");
        // Cross-check the hand values against the formula.
        let (c, row) = if i < 3 {
            (i as u32, 0)
        } else {
            (i as u32 - 3, 1)
        };
        assert_eq!(panel_pos(c, row), (x, y), "formula for panel {i}");
    }
    assert_panels_in_sheet(&s);

    // Vertical gaps (left, between columns, right) and horizontal gaps are background.
    for x0 in [0, 328, 656, 984] {
        assert_region_all(&s.image, (x0, 0, x0 + GAP, 432), SHEET_BG, "vertical gap");
    }
    for y0 in [0, 212, 424] {
        assert_region_all(&s.image, (0, y0, 992, y0 + GAP), SHEET_BG, "horizontal gap");
    }
    // Unused cell in row 1, column 2 (caption strip and image) is background.
    assert_region_all(
        &s.image,
        (664, 220, 984, 424),
        SHEET_BG,
        "unused cell (2, 1)",
    );
}

// AC1: with one frame the sheet still has 2 columns (664 × 432) and the unused top-right
// cell (caption strip and image) is all #1e1e1e.
#[test]
fn layout_one_frame_keeps_two_columns() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let (scene, objects) = ac3_scene();
    let frames = [SheetFrame {
        time_s: 0.0,
        scene: &scene,
    }];
    let s = sheet(&mut r, &ctx, &frames, &objects, true);
    assert_eq!(s.image.dimensions(), (664, 432), "sheet size");
    let kinds: Vec<PanelKind> = s.panels.iter().map(|p| p.kind).collect();
    assert_eq!(
        kinds,
        vec![
            PanelKind::Camera { time_s: 0.0 },
            PanelKind::Plan,
            PanelKind::Elevation
        ]
    );
    let pos: Vec<(u32, u32)> = s.panels.iter().map(|p| (p.x_px, p.y_px)).collect();
    assert_eq!(pos, vec![(8, 32), (8, 244), (336, 244)]);
    assert_panels_in_sheet(&s);
    assert_region_all(
        &s.image,
        (336, 8, 656, 212),
        SHEET_BG,
        "unused top-right cell",
    );
}

// AC2: each camera panel is bit-identical to `renderer.render(ctx, frame.scene, 320×180
// Flat)` from the same context (labels on: camera panels stay clean), and is copied
// unchanged into the sheet. Two different scenes check that each frame uses its own.
#[test]
fn camera_panels_equal_plain_renders() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let (mut scene_a, objects) = red_box_scene(Vec3::new(2.5, 2.0, 4.0), Vec3::new(0.0, 0.5, 0.0));
    scene_a.lights = Lights::default();
    let (mut scene_b, _) = red_box_scene(Vec3::new(-3.0, 1.5, 3.0), Vec3::new(0.0, 0.5, 0.0));
    scene_b.lights = Lights::default();
    let frames = [
        SheetFrame {
            time_s: 0.0,
            scene: &scene_a,
        },
        SheetFrame {
            time_s: 2.0,
            scene: &scene_b,
        },
    ];
    let s = sheet(&mut r, &ctx, &frames, &objects, true);
    let want_a = r
        .render(&ctx, &scene_a, &cell_settings())
        .expect("render a");
    let want_b = r
        .render(&ctx, &scene_b, &cell_settings())
        .expect("render b");
    assert!(
        want_a.as_raw() != want_b.as_raw(),
        "test setup: the two frames should look different"
    );
    assert_eq!(s.panels.len(), 4, "panel count");
    for (i, want) in [want_a, want_b].iter().enumerate() {
        let panel = &s.panels[i];
        assert_eq!(
            panel.kind,
            PanelKind::Camera {
                time_s: frames[i].time_s
            }
        );
        assert_eq!(panel.image.dimensions(), (CELL_W, CELL_H), "panel {i} size");
        assert!(
            panel.image.as_raw() == want.as_raw(),
            "camera panel {i} differs from renderer.render"
        );
    }
    assert_panels_in_sheet(&s);
}

// AC3: red box at the origin, camera at [0, 1.5, 5]: in the plan panel the box's projected
// centre is red-dominant and the projected camera position is exactly #ff3b30 (also in
// the sheet). The elevation panel shows the marker too.
#[test]
fn plan_panel_shows_box_and_camera_marker() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let (scene, objects) = ac3_scene();
    let frames = [SheetFrame {
        time_s: 0.0,
        scene: &scene,
    }];
    // Labels off so the label does not cover the box centre.
    let s = sheet(&mut r, &ctx, &frames, &objects, false);
    let plan = &s.panels[1];
    assert_eq!(plan.kind, PanelKind::Plan);

    let cam = plan_camera(&scene);
    let (bx, by) = project_px(&cam, Vec3::new(0.0, 0.5, 0.0));
    let (cx, cy) = project_px(&cam, scene.camera.position);
    // Hand check of the framing: bounds [-0.5, 0, -0.5]..[0.5, 1.5, 5], centre z 2.25,
    // half height 1.1 · 5.5 / 2 = 3.025 m → box centre (160, 23.06), camera (160, 171.8).
    assert_eq!((bx, by), (160, 23), "test setup: box centre pixel");
    assert_eq!((cx, cy), (160, 171), "test setup: camera pixel");

    let px = rgb(&plan.image, bx, by);
    assert!(
        px[0] >= 200 && px[1] <= 40 && px[2] <= 40,
        "plan box centre ({bx}, {by}) should be red-dominant, got {px:?}"
    );
    assert_eq!(rgb(&plan.image, cx, cy), MARKER, "plan camera pixel");
    assert_eq!(
        rgb(&s.image, plan.x_px + cx, plan.y_px + cy),
        MARKER,
        "plan camera pixel in the sheet"
    );
    // The disc has radius 5 px: pixels 3 px from the centre are marker too.
    for (dx, dy) in [(3i32, 0i32), (-3, 0), (0, 3), (0, -3)] {
        let (x, y) = ((cx as i32 + dx) as u32, (cy as i32 + dy) as u32);
        assert_eq!(rgb(&plan.image, x, y), MARKER, "plan disc pixel ({x}, {y})");
    }

    let elevation = &s.panels[2];
    assert_eq!(elevation.kind, PanelKind::Elevation);
    let (ex, ey) = project_px(&elevation_camera(&scene), scene.camera.position);
    assert_eq!(
        rgb(&elevation.image, ex, ey),
        MARKER,
        "elevation camera pixel"
    );
}

// AC3 (scope: camera marker lines): with a level camera at [0, 0.5, 5] looking down −Z,
// the plan shows 2-px lines along the left and right edges of the horizontal FOV and the
// elevation along the top and bottom edges of the vertical FOV. Probes 0.5 m from the
// camera along each edge (inside the ≥ 1 m line length) are #ff3b30 within ±1 px.
#[test]
fn camera_marker_draws_fov_edges() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let (scene, objects) = red_box_scene(Vec3::new(0.0, 0.5, 5.0), Vec3::new(0.0, 0.5, 0.0));
    let frames = [SheetFrame {
        time_s: 0.0,
        scene: &scene,
    }];
    let s = sheet(&mut r, &ctx, &frames, &objects, false);
    let pos = scene.camera.position;
    let near_marker = |image: &image::RgbaImage, (x, y): (u32, u32)| {
        (y.saturating_sub(1)..=(y + 1).min(CELL_H - 1)).any(|yy| {
            (x.saturating_sub(1)..=(x + 1).min(CELL_W - 1)).any(|xx| rgb(image, xx, yy) == MARKER)
        })
    };

    let half_h = Lens::default().horizontal_fov_rad() / 2.0;
    let plan_cam = plan_camera(&scene);
    for side in [-1.0f32, 1.0] {
        let probe = pos + 0.5 * Vec3::new(side * half_h.sin(), 0.0, -half_h.cos());
        let at = project_px(&plan_cam, probe);
        assert!(
            near_marker(&s.panels[1].image, at),
            "plan FOV edge (side {side}) not drawn near {at:?}"
        );
    }

    let half_v = Lens::default().vertical_fov_rad(cell_aspect()) / 2.0;
    let elev_cam = elevation_camera(&scene);
    for side in [-1.0f32, 1.0] {
        let probe = pos + 0.5 * Vec3::new(0.0, side * half_v.sin(), -half_v.cos());
        let at = project_px(&elev_cam, probe);
        assert!(
            near_marker(&s.panels[2].image, at),
            "elevation FOV edge (side {side}) not drawn near {at:?}"
        );
    }
}

/// The 20×14 px box centred on `(x, y)` (half-open), as used by AC4.
fn label_box((x, y): (u32, u32)) -> (u32, u32, u32, u32) {
    (x - 10, y - 7, x + 10, y + 7)
}

// AC4: with labels on, the 20×14 box around the box's projected plan centre contains
// #ffffff and #000000; with labels off it contains neither and the plan panel equals the
// ortho render plus the camera marker only. Labels add only white and black pixels.
#[test]
fn plan_labels_on_and_off() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let (scene, objects) = ac3_scene();
    let frames = [SheetFrame {
        time_s: 0.0,
        scene: &scene,
    }];
    let on = sheet(&mut r, &ctx, &frames, &objects, true);
    let off = sheet(&mut r, &ctx, &frames, &objects, false);
    let cam = plan_camera(&scene);
    let centre = project_px(&cam, Vec3::new(0.0, 0.5, 0.0));
    let b = label_box(centre);

    let plan_on = &on.panels[1].image;
    let plan_off = &off.panels[1].image;
    assert!(
        region_contains(plan_on, b, WHITE),
        "labels on: no white in {b:?}"
    );
    assert!(
        region_contains(plan_on, b, BLACK),
        "labels on: no black in {b:?}"
    );
    assert!(
        !region_contains(plan_off, b, WHITE),
        "labels off: white in {b:?}"
    );
    assert!(
        !region_contains(plan_off, b, BLACK),
        "labels off: black in {b:?}"
    );

    // Labels off: ortho render + marker only.
    let ortho = r
        .render_view(&ctx, &scene, &View::Orthographic(cam), &cell_settings())
        .expect("ortho plan render");
    assert_eq!(plan_off.dimensions(), ortho.dimensions(), "plan size");
    let mut marker_px = 0;
    for (x, y, p) in plan_off.enumerate_pixels() {
        if p == ortho.get_pixel(x, y) {
            continue;
        }
        assert_eq!(
            [p.0[0], p.0[1], p.0[2]],
            MARKER,
            "labels off: plan pixel ({x}, {y}) differs from the ortho render and is not the marker"
        );
        marker_px += 1;
    }
    // A radius-5 disc alone covers about 78 pixels.
    assert!(
        marker_px >= 60,
        "labels off: only {marker_px} marker pixels"
    );

    // Labels on differs from labels off only by white and black label pixels.
    let mut label_px = 0;
    for (x, y, p) in plan_on.enumerate_pixels() {
        if p == plan_off.get_pixel(x, y) {
            continue;
        }
        let c = [p.0[0], p.0[1], p.0[2]];
        assert!(
            c == WHITE || c == BLACK,
            "labels on: pixel ({x}, {y}) = {c:?} is neither label white nor outline black"
        );
        label_px += 1;
    }
    assert!(label_px > 0, "labels on: no label pixels");
}

// AC4 (scope: labels on the elevation): the label is centred 4 px above the projected
// top-centre (0, 1, 0) of the box; with labels off that region has no white or black.
#[test]
fn elevation_labels_on_and_off() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let (scene, objects) = ac3_scene();
    let frames = [SheetFrame {
        time_s: 0.0,
        scene: &scene,
    }];
    let on = sheet(&mut r, &ctx, &frames, &objects, true);
    let off = sheet(&mut r, &ctx, &frames, &objects, false);
    let (x, y) = project_px(&elevation_camera(&scene), Vec3::new(0.0, 1.0, 0.0));
    // Hand check: elevation half height 1.1 · 5.5 / (2 · 16/9) = 1.7016 m, centre
    // (y 0.75, z 2.25) → top-centre at (279.0, 76.8).
    assert_eq!((x, y), (279, 76), "test setup: elevation top-centre pixel");
    let b = label_box((x, y - 4));
    assert!(
        region_contains(&on.panels[2].image, b, WHITE),
        "labels on: no white in {b:?}"
    );
    assert!(
        region_contains(&on.panels[2].image, b, BLACK),
        "labels on: no black in {b:?}"
    );
    assert!(
        !region_contains(&off.panels[2].image, b, WHITE),
        "labels off: white in {b:?}"
    );
    assert!(
        !region_contains(&off.panels[2].image, b, BLACK),
        "labels off: black in {b:?}"
    );
}

/// Caption strip of the panel at `(x, y)`: `[x, x + 320) × [y − 24, y)`.
fn caption_strip(sheet: &ContactSheet, i: usize) -> image::RgbaImage {
    let p = &sheet.panels[i];
    crop(&sheet.image, p.x_px, p.y_px - CAPTION_H, CELL_W, CAPTION_H)
}

// AC5: the caption strip of panel 0 contains #ffffff within its first 150 px and its last
// 20 columns are #1e1e1e. Captions are white on background only (no anti-aliasing), start
// 4 px in, sit in rows 5..19 (14 px glyphs centred in 24 rows), and the text depends on the
// frame time ("camera t=" is shared, "0.00s" vs "1.25s" is not).
#[test]
fn captions() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let (scene, objects) = ac3_scene();
    let frames = [
        SheetFrame {
            time_s: 0.0,
            scene: &scene,
        },
        SheetFrame {
            time_s: 1.25,
            scene: &scene,
        },
    ];
    let s = sheet(&mut r, &ctx, &frames, &objects, true);
    let strip0 = caption_strip(&s, 0);
    assert!(
        region_contains(&strip0, (0, 0, 150, CAPTION_H), WHITE),
        "panel 0 caption: no white in the first 150 px"
    );
    assert_region_all(
        &strip0,
        (CELL_W - 20, 0, CELL_W, CAPTION_H),
        SHEET_BG,
        "panel 0 caption: last 20 columns",
    );
    let mut min_x = u32::MAX;
    for (x, y, p) in strip0.enumerate_pixels() {
        let c = [p.0[0], p.0[1], p.0[2]];
        assert!(
            c == WHITE || c == SHEET_BG,
            "caption pixel ({x}, {y}) = {c:?}"
        );
        if c == WHITE {
            assert!(
                (5..19).contains(&y),
                "caption pixel ({x}, {y}) outside rows 5..19"
            );
            min_x = min_x.min(x);
        }
    }
    assert!(
        (4..16).contains(&min_x),
        "caption should start 4 px into the strip, first white column {min_x}"
    );

    // "camera t=" (9 glyphs, 4 + 9·12 = 112 px) is the same for both frames; the times
    // differ.
    let strip1 = caption_strip(&s, 1);
    assert!(
        crop(&strip0, 0, 0, 112, CAPTION_H).as_raw()
            == crop(&strip1, 0, 0, 112, CAPTION_H).as_raw(),
        "\"camera t=\" prefix differs between the two camera captions"
    );
    assert!(
        strip0.as_raw() != strip1.as_raw(),
        "captions of t=0 and t=1.25 are identical"
    );

    // Plan caption (row 1, column 0) has text.
    let plan_strip = caption_strip(&s, 2);
    assert_eq!(s.panels[2].kind, PanelKind::Plan);
    assert!(
        region_contains(&plan_strip, (0, 0, CELL_W, CAPTION_H), WHITE),
        "plan caption"
    );
    // Elevation caption "elevation (from +x, -z right)" is 29 glyphs (4 + 28·12 + 10 =
    // 350 px > 320): text reaches the cell's right end and is clipped there.
    let elev = &s.panels[3];
    assert_eq!(elev.kind, PanelKind::Elevation);
    let elev_strip = caption_strip(&s, 3);
    assert!(
        region_contains(&elev_strip, (280, 0, CELL_W, CAPTION_H), WHITE),
        "elevation caption should reach the end of the cell"
    );
    let right = elev.x_px + CELL_W;
    assert_eq!(right, 656);
    assert_region_all(
        &s.image,
        (right, elev.y_px - CAPTION_H, right + GAP, elev.y_px),
        SHEET_BG,
        "elevation caption clipped at the cell edge",
    );
}

// AC6: empty frames → NoFrames; aspect 0 (and other non-finite or non-positive values) →
// InvalidSize with width = cell width and height 0.
#[test]
fn errors() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let (scene, objects) = ac3_scene();
    let err = render_contact_sheet(&mut r, &ctx, &[], &objects, ASPECT, &options(true));
    assert!(
        matches!(err, Err(RenderError::NoFrames)),
        "empty frames: {err:?}"
    );

    let frames = [SheetFrame {
        time_s: 0.0,
        scene: &scene,
    }];
    for aspect in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        let err = render_contact_sheet(&mut r, &ctx, &frames, &objects, aspect, &options(true));
        assert!(
            matches!(
                err,
                Err(RenderError::InvalidSize {
                    width_px: 320,
                    height_px: 0,
                    ..
                })
            ),
            "aspect {aspect}: {err:?}"
        );
    }
}

fn srgb(hex: &str) -> LinearRgb {
    LinearRgb::from(hex.parse::<Srgb8>().expect("valid hex"))
}

/// Adds object `id` as a group node at `at` with one box mesh child `id/mesh`.
fn add_box(
    scene: &mut Scene,
    objects: &mut BTreeMap<String, NodeId>,
    id: &str,
    size: Vec3,
    at: Vec3,
    color: &str,
) {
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
    objects.insert(id.to_owned(), group);
}

/// The AC7 scene: room [4, 2.5, 3], table and chair boxes, camera at [1.5, 1.6, 1.2]
/// looking at [0, 0.5, 0]; default lights and background.
fn room_scene() -> (Scene, BTreeMap<String, NodeId>) {
    let camera = Camera::look_at(
        Vec3::new(1.5, 1.6, 1.2),
        Vec3::new(0.0, 0.5, 0.0),
        Lens::default(),
    )
    .expect("valid camera");
    let mut scene = Scene::new(camera);
    let mut objects = BTreeMap::new();
    let group = scene
        .add_node("room", None, Transform::IDENTITY, None)
        .expect("room group");
    for (part, mesh) in room(Vec3::new(4.0, 2.5, 3.0), &[], &RoomOptions::default()).expect("room")
    {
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
    objects.insert("room".to_owned(), group);
    add_box(
        &mut scene,
        &mut objects,
        "table",
        Vec3::new(1.2, 0.75, 0.8),
        Vec3::ZERO,
        "#8a6a3b",
    );
    add_box(
        &mut scene,
        &mut objects,
        "chair",
        Vec3::new(0.45, 0.9, 0.45),
        Vec3::new(0.9, 0.0, 0.3),
        "#4a6a8a",
    );
    (scene, objects)
}

// AC7: golden `phase3/contact_sheet_room` (two frames t = 0 and 1, cell 320, 16/9, labels
// on), with analytic checks first: size, camera marker on the plan, table label, and
// determinism (a second sheet matches within Tolerance::RENDER, captions bit-exact).
#[test]
fn golden_contact_sheet_room() {
    let ctx = context();
    let mut r = renderer(&ctx);
    let (scene, objects) = room_scene();
    let frames = [
        SheetFrame {
            time_s: 0.0,
            scene: &scene,
        },
        SheetFrame {
            time_s: 1.0,
            scene: &scene,
        },
    ];
    let s = sheet(&mut r, &ctx, &frames, &objects, true);
    assert_eq!(s.image.dimensions(), (664, 432), "sheet size");
    assert_eq!(s.panels.len(), 4, "panel count");
    assert_panels_in_sheet(&s);

    let plan = &s.panels[2];
    assert_eq!(plan.kind, PanelKind::Plan);
    let cam = plan_camera(&scene);
    let cam_px = project_px(&cam, scene.camera.position);
    assert_eq!(
        rgb(&plan.image, cam_px.0, cam_px.1),
        MARKER,
        "plan camera pixel"
    );
    let table = label_box(project_px(&cam, Vec3::new(0.0, 0.375, 0.0)));
    assert!(
        region_contains(&plan.image, table, WHITE),
        "table label white"
    );
    assert!(
        region_contains(&plan.image, table, BLACK),
        "table label outline"
    );

    let again = sheet(&mut r, &ctx, &frames, &objects, true);
    let cmp = compare(&s.image, &again.image, Tolerance::RENDER).expect("same size");
    assert!(
        cmp.passes(Tolerance::RENDER),
        "sheet not deterministic: {} differing pixels, max channel delta {}",
        cmp.differing_pixels,
        cmp.max_channel_delta
    );
    for i in 0..s.panels.len() {
        assert!(
            caption_strip(&s, i).as_raw() == caption_strip(&again, i).as_raw(),
            "caption {i} not bit-exact"
        );
    }

    assert_golden("phase3/contact_sheet_room", &s.image, Tolerance::RENDER);
}
