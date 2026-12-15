//! Contact sheet: camera views at chosen times plus a labelled plan and elevation with
//! the camera position and field of view drawn in, composed into one image.

use std::collections::BTreeMap;

use vektoris_camera::{OrthoCamera, View};
use vektoris_core::geometry::Aabb;
use vektoris_core::glam::Vec3;
use vektoris_scene::{NodeId, Scene};

use crate::context::GpuContext;
use crate::error::RenderError;
use crate::font::{GLYPH_W, glyph};
use crate::renderer::{RenderSettings, Renderer, Shading};

/// Gap between panels and around the sheet, pixels.
const GAP: u32 = 8;
/// Height of the caption strip above each panel, pixels.
const CAPTION_H: u32 = 24;
/// Margin factor of the plan and elevation framing.
const MARGIN: f32 = 1.1;
/// Glyph scale of captions and labels.
const SCALE: i32 = 2;
/// Glyph box height in pixels.
const GLYPH_PX_H: i32 = 7 * SCALE;
/// Glyph box width in pixels.
const GLYPH_PX_W: i32 = GLYPH_W as i32 * SCALE;
/// Horizontal advance per character in pixels.
const ADVANCE_PX: i32 = (GLYPH_W as i32 + 1) * SCALE;
/// Camera marker radius in pixels.
const MARKER_RADIUS: i32 = 5;
/// Sheet background `#1e1e1e`.
const BACKGROUND: image::Rgba<u8> = image::Rgba([0x1e, 0x1e, 0x1e, 0xff]);
/// Caption and label text `#ffffff`.
const TEXT: [u8; 3] = [0xff, 0xff, 0xff];
/// Label outline `#000000`.
const OUTLINE: [u8; 3] = [0x00, 0x00, 0x00];
/// Camera marker `#ff3b30`.
const MARKER: [u8; 3] = [0xff, 0x3b, 0x30];

/// Options of [`render_contact_sheet`].
#[derive(Debug, Clone, PartialEq)]
pub struct ContactSheetOptions {
    /// Width of each panel in pixels. Default 480.
    pub cell_width_px: u32,
    /// Shading of all panels. Default `Shading::Flat`.
    pub shading: Shading,
    /// Draw object labels on plan and elevation. Default true.
    pub labels: bool,
}

impl Default for ContactSheetOptions {
    /// Cell width 480 px, flat shading, labels on.
    fn default() -> Self {
        Self {
            cell_width_px: 480,
            shading: Shading::Flat,
            labels: true,
        }
    }
}

/// One camera panel: the scene evaluated at `time_s`.
#[derive(Debug, Clone, Copy)]
pub struct SheetFrame<'a> {
    /// Shot time of this panel in seconds (shown in the caption).
    pub time_s: f64,
    /// The scene evaluated at `time_s`.
    pub scene: &'a Scene,
}

/// What a panel of the contact sheet shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PanelKind {
    /// The shot camera view at `time_s` seconds.
    Camera {
        /// Shot time of this panel in seconds.
        time_s: f64,
    },
    /// Top-down plan (north = −Z up) with labels and the camera marker.
    Plan,
    /// Side elevation seen from +X (−Z right) with labels and the camera marker.
    Elevation,
}

/// One panel of a contact sheet.
#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    /// What the panel shows.
    pub kind: PanelKind,
    /// Left edge of the panel image in the sheet, pixels.
    pub x_px: u32,
    /// Top edge of the panel image in the sheet, pixels.
    pub y_px: u32,
    /// The panel image (plan and elevation include their overlays).
    pub image: image::RgbaImage,
}

/// A composed contact sheet and its panels.
#[derive(Debug, Clone, PartialEq)]
pub struct ContactSheet {
    /// The whole sheet.
    pub image: image::RgbaImage,
    /// Every panel in layout order: camera panels in frame order, then plan, then
    /// elevation.
    pub panels: Vec<Panel>,
}

/// Renders a contact sheet: one camera panel per frame, plus a plan and an elevation of
/// `frames[0].scene` with object labels (`objects`: shot object ID → group node) and the
/// camera marker. `aspect` is the shot's output `width_px / height_px`.
///
/// The plan and elevation are orthographic, so they cut away room walls and ceilings that
/// face the viewer (the elevation, seen from +X, leaves out the east wall); camera panels
/// draw every node. Labels and the camera marker use the full scene.
///
/// # Errors
/// [`RenderError::NoFrames`] if `frames` is empty; [`RenderError::InvalidSize`] for a
/// non-finite or non-positive `aspect` or an invalid cell size; other [`RenderError`]s
/// from rendering. If the plan or elevation framing fails (non-finite scene bounds or
/// camera position), the result is [`RenderError::Gpu`] with a `framing: ...` message; this
/// cannot happen for a valid shot, and the facade reports it as `GPU_ERROR`.
pub fn render_contact_sheet(
    renderer: &mut Renderer,
    ctx: &GpuContext,
    frames: &[SheetFrame<'_>],
    objects: &BTreeMap<String, NodeId>,
    aspect: f32,
    options: &ContactSheetOptions,
) -> Result<ContactSheet, RenderError> {
    let first = frames.first().ok_or(RenderError::NoFrames)?;
    let cell_w = options.cell_width_px;
    let max_px = ctx.device().limits().max_texture_dimension_2d;
    if !aspect.is_finite() || aspect <= 0.0 {
        return Err(RenderError::InvalidSize {
            width_px: cell_w,
            height_px: 0,
            max_px,
        });
    }
    // Saturating float-to-int cast; an absurd height is rejected by the renderer.
    let cell_h = ((cell_w as f32 / aspect).round() as u32).max(1);
    let settings = RenderSettings {
        width_px: cell_w,
        height_px: cell_h,
        shading: options.shading,
    };

    let cols = frames.len().max(2);
    let too_big = || RenderError::InvalidSize {
        width_px: cell_w,
        height_px: cell_h,
        max_px,
    };
    let col_u32 = u32::try_from(cols).map_err(|_| too_big())?;
    let sheet_w = col_u32
        .checked_mul(cell_w)
        .and_then(|w| w.checked_add((col_u32 + 1) * GAP))
        .ok_or_else(too_big)?;
    let sheet_h = cell_h
        .checked_add(CAPTION_H)
        .and_then(|h| h.checked_mul(2))
        .and_then(|h| h.checked_add(3 * GAP))
        .ok_or_else(too_big)?;

    // Panels in layout order: (kind, column, row, image).
    let mut panels: Vec<Panel> = Vec::with_capacity(frames.len() + 2);
    let pos = |c: u32, r: u32| {
        (
            GAP + c * (cell_w + GAP),
            GAP + r * (CAPTION_H + cell_h + GAP) + CAPTION_H,
        )
    };
    for (i, frame) in frames.iter().enumerate() {
        let image = renderer.render(ctx, frame.scene, &settings)?;
        let (x_px, y_px) = pos(i as u32, 0);
        panels.push(Panel {
            kind: PanelKind::Camera {
                time_s: frame.time_s,
            },
            x_px,
            y_px,
            image,
        });
    }

    let scene = first.scene;
    let cam = &scene.camera;
    let cam_bounds = Aabb {
        min: cam.position,
        max: cam.position,
    };
    let frame_bounds = scene.bounds().map_or(cam_bounds, |b| b.union(&cam_bounds));
    let cell_aspect = cell_w as f32 / cell_h as f32;
    let framing = |e: vektoris_camera::CameraError| RenderError::Gpu(format!("framing: {e}"));
    let plan_cam = OrthoCamera::plan(&frame_bounds, cell_aspect, MARGIN).map_err(framing)?;
    let elev_cam = OrthoCamera::elevation(&frame_bounds, cell_aspect, MARGIN).map_err(framing)?;
    let labelled = if options.labels {
        label_targets(scene, objects)
    } else {
        Vec::new()
    };
    let marker_len_m = (frame_bounds.center() - cam.position).length().max(1.0);
    let half_h = cam.lens.horizontal_fov_rad() / 2.0;
    let half_v = cam.lens.vertical_fov_rad(cell_aspect) / 2.0;

    for (kind, ortho) in [
        (PanelKind::Plan, &plan_cam),
        (PanelKind::Elevation, &elev_cam),
    ] {
        let mut image = renderer.render_view(ctx, scene, &View::Orthographic(*ortho), &settings)?;
        let elevation = kind == PanelKind::Elevation;
        let clip = Clip {
            x1: cell_w as i32,
            y1: cell_h as i32,
        };
        for (id, aabb) in &labelled {
            let anchor_world = if elevation {
                Vec3::new(aabb.center().x, aabb.max.y, aabb.center().z)
            } else {
                aabb.center()
            };
            if let Some((ax, ay)) = project_floor(ortho, anchor_world, cell_w, cell_h) {
                let ay = if elevation { ay - 4 } else { ay };
                draw_label(&mut image, clip, id, ax, ay);
            }
        }
        // Edge directions in camera-local space; the ortho view ignores the depth axis,
        // which projects them onto the x/z (plan) or y/z (elevation) plane.
        let edges = if elevation {
            [(0.0, half_v), (0.0, -half_v)]
        } else {
            [(half_h, 0.0), (-half_h, 0.0)]
        };
        draw_camera_marker(
            &mut image,
            clip,
            ortho,
            cam.position,
            edges.map(|(h, v)| {
                let local = Vec3::new(h.sin(), v.sin(), -(h.cos() * v.cos()));
                cam.rotation * local * marker_len_m
            }),
        );
        let (x_px, y_px) = pos(if elevation { 1 } else { 0 }, 1);
        panels.push(Panel {
            kind,
            x_px,
            y_px,
            image,
        });
    }

    let mut sheet = image::RgbaImage::from_pixel(sheet_w, sheet_h, BACKGROUND);
    for panel in &panels {
        image::imageops::replace(
            &mut sheet,
            &panel.image,
            i64::from(panel.x_px),
            i64::from(panel.y_px),
        );
        let caption = match panel.kind {
            PanelKind::Camera { time_s } => format!("camera t={time_s:.2}s"),
            PanelKind::Plan => "plan (top, north = -z up)".to_owned(),
            PanelKind::Elevation => "elevation (from +x, -z right)".to_owned(),
        };
        let strip_y = (panel.y_px - CAPTION_H) as i32;
        let x0 = panel.x_px as i32;
        let clip = Rect {
            x0,
            y0: strip_y,
            x1: x0 + cell_w as i32,
            y1: strip_y + CAPTION_H as i32,
        };
        draw_text(
            &mut sheet,
            clip,
            x0 + 4,
            strip_y + (CAPTION_H as i32 - GLYPH_PX_H) / 2,
            &caption,
            TEXT,
        );
    }
    Ok(ContactSheet {
        image: sheet,
        panels,
    })
}

/// Pixel `(i, j)` containing the projection of `p`, if it is in front of the camera.
fn project_floor(cam: &OrthoCamera, p: Vec3, w: u32, h: u32) -> Option<(i32, i32)> {
    let proj = cam.project(p, w, h)?;
    Some((proj.pixel.x.floor() as i32, proj.pixel.y.floor() as i32))
}

/// Objects with drawable meshes, in ID order, with the world bounds of their subtree.
fn label_targets(scene: &Scene, objects: &BTreeMap<String, NodeId>) -> Vec<(String, Aabb)> {
    let draw = scene.draw_list();
    objects
        .iter()
        .filter_map(|(id, &root)| {
            draw.iter()
                .filter(|item| in_subtree(scene, item.node, root))
                .map(|item| scene.mesh(item.mesh).bounds().transformed(&item.world))
                .reduce(|a, b| a.union(&b))
                .map(|b| (id.clone(), b))
        })
        .collect()
}

/// Whether `node` is `root` or has `root` in its parent chain.
fn in_subtree(scene: &Scene, node: NodeId, root: NodeId) -> bool {
    let mut current = Some(node);
    while let Some(n) = current {
        if n == root {
            return true;
        }
        current = scene.node(n).parent;
    }
    false
}

/// Clip rectangle `[0, x1) × [0, y1)` of a panel image.
#[derive(Debug, Clone, Copy)]
struct Clip {
    x1: i32,
    y1: i32,
}

/// Clip rectangle `[x0, x1) × [y0, y1)` in image pixels.
#[derive(Debug, Clone, Copy)]
struct Rect {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
}

impl From<Clip> for Rect {
    fn from(c: Clip) -> Self {
        Self {
            x0: 0,
            y0: 0,
            x1: c.x1,
            y1: c.y1,
        }
    }
}

fn put(image: &mut image::RgbaImage, clip: Rect, x: i32, y: i32, rgb: [u8; 3]) {
    if x >= clip.x0 && x < clip.x1 && y >= clip.y0 && y < clip.y1 {
        // Inside the clip rectangle, which lies inside the image.
        image.put_pixel(
            x as u32,
            y as u32,
            image::Rgba([rgb[0], rgb[1], rgb[2], 255]),
        );
    }
}

/// Width of `text` in pixels at glyph scale 2.
fn text_width(text: &str) -> i32 {
    let n = text.chars().count() as i32;
    (n * ADVANCE_PX - (ADVANCE_PX - GLYPH_PX_W)).max(0)
}

/// Draws `text` with its top-left corner at `(x, y)`, clipped to `clip`.
fn draw_text(image: &mut image::RgbaImage, clip: Rect, x: i32, y: i32, text: &str, rgb: [u8; 3]) {
    for (i, c) in text.chars().enumerate() {
        let gx = x + i as i32 * ADVANCE_PX;
        for (row, bits) in glyph(c).into_iter().enumerate() {
            for col in 0..GLYPH_W as i32 {
                if bits >> (GLYPH_W as i32 - 1 - col) & 1 == 1 {
                    for dy in 0..SCALE {
                        for dx in 0..SCALE {
                            put(
                                image,
                                clip,
                                gx + col * SCALE + dx,
                                y + row as i32 * SCALE + dy,
                                rgb,
                            );
                        }
                    }
                }
            }
        }
    }
}

/// Draws `text` centred on `(cx, cy)`: black outline first, then white.
fn draw_label(image: &mut image::RgbaImage, clip: Clip, text: &str, cx: i32, cy: i32) {
    let x = cx - text_width(text) / 2;
    let y = cy - GLYPH_PX_H / 2;
    let clip = Rect::from(clip);
    for dy in -1..=1 {
        for dx in -1..=1 {
            if (dx, dy) != (0, 0) {
                draw_text(image, clip, x + dx, y + dy, text, OUTLINE);
            }
        }
    }
    draw_text(image, clip, x, y, text, TEXT);
}

/// Draws the camera disc at `position` and a 2-px line to each of `position + edge`.
fn draw_camera_marker(
    image: &mut image::RgbaImage,
    clip: Clip,
    ortho: &OrthoCamera,
    position: Vec3,
    edges: [Vec3; 2],
) {
    let (w, h) = (clip.x1 as u32, clip.y1 as u32);
    let clip = Rect::from(clip);
    let Some(start) = ortho.project(position, w, h) else {
        return;
    };
    for edge in edges {
        if let Some(end) = ortho.project(position + edge, w, h) {
            draw_line(image, clip, start.pixel.to_array(), end.pixel.to_array());
        }
    }
    let (cx, cy) = (start.pixel.x.floor() as i32, start.pixel.y.floor() as i32);
    for dy in -MARKER_RADIUS..=MARKER_RADIUS {
        for dx in -MARKER_RADIUS..=MARKER_RADIUS {
            if dx * dx + dy * dy <= MARKER_RADIUS * MARKER_RADIUS {
                put(image, clip, cx + dx, cy + dy, MARKER);
            }
        }
    }
}

/// A 2-px wide line without anti-aliasing (integer-stepped DDA).
fn draw_line(image: &mut image::RgbaImage, clip: Rect, from: [f32; 2], to: [f32; 2]) {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let steps = dx.abs().max(dy.abs()).ceil().max(1.0);
    let steps_i = steps as u32;
    let horizontal = dx.abs() >= dy.abs();
    for i in 0..=steps_i {
        let t = i as f32 / steps;
        let x = (from[0] + dx * t).floor() as i32;
        let y = (from[1] + dy * t).floor() as i32;
        put(image, clip, x, y, MARKER);
        if horizontal {
            put(image, clip, x, y + 1, MARKER);
        } else {
            put(image, clip, x + 1, y, MARKER);
        }
    }
}
