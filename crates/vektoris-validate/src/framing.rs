//! Framing: required subjects are inside the camera view, not cropped and not tiny.

use vektoris_core::glam::Vec2;

use crate::context::ValidationContext;
use crate::diagnostic::{Diagnostic, Severity};
use crate::validator::Validator;

/// Pixels a subject may extend beyond the image edge before it counts as cropped.
pub const CROP_TOLERANCE_PX: f32 = 0.5;

/// Below this fraction of the image width or height a subject is reported as too small.
pub const MIN_SCREEN_FRACTION: f32 = 0.02;

const OUT_OF_FRAME: &str = "FRAMING_SUBJECT_OUT_OF_FRAME";
const CROPPED: &str = "FRAMING_SUBJECT_CROPPED";
const TOO_SMALL: &str = "FRAMING_SUBJECT_TOO_SMALL";

/// Required subjects are inside the camera view, not cropped and not tiny.
#[derive(Debug, Clone, Copy, Default)]
pub struct Framing;

impl Validator for Framing {
    fn name(&self) -> &'static str {
        "framing"
    }

    fn codes(&self) -> &'static [&'static str] {
        &[OUT_OF_FRAME, CROPPED, TOO_SMALL]
    }

    fn check(&self, ctx: &ValidationContext<'_>, out: &mut Vec<Diagnostic>) {
        for id in ctx.required_in_frame() {
            if let Some(diagnostic) = check_subject(ctx, id) {
                out.push(diagnostic);
            }
        }
    }
}

/// The diagnostic for one required subject, if any.
fn check_subject(ctx: &ValidationContext<'_>, id: &str) -> Option<Diagnostic> {
    let geometry = ctx.world().object(id)?;
    let cam = &ctx.scene().camera;
    let [width_px, height_px] = ctx.output_px();
    let (w, h) = (width_px as f32, height_px as f32);
    let forward = cam.forward();

    let mut any_vertex = false;
    let mut clipped = false;
    let mut min = Vec2::INFINITY;
    let mut max = Vec2::NEG_INFINITY;
    let mut front = 0usize;
    for part in &geometry.parts {
        for &v in part.vertices() {
            any_vertex = true;
            let depth = (v - cam.position).dot(forward);
            if depth < cam.lens.near_m || depth > cam.lens.far_m {
                clipped = true;
                continue;
            }
            if let Some(p) = cam.project(v, width_px, height_px) {
                front += 1;
                min = min.min(p.pixel);
                max = max.max(p.pixel);
            }
        }
    }
    if !any_vertex {
        return None;
    }

    let objects = vec![id.to_owned()];
    let range = ctx.time_range();
    let out_of_frame =
        front == 0 || max.x < 0.0 || min.x > w || max.y < 0.0 || min.y > h || !min.is_finite();
    if out_of_frame {
        return Some(Diagnostic::new(
            OUT_OF_FRAME,
            Severity::Error,
            objects,
            range,
            format!("{id} is outside the camera view (no part of it projects into the image)"),
            format!(
                "aim the camera at {id} (camera.look_at: \"{id}\") or move the camera so {id} is in view"
            ),
        ));
    }

    let beyond = f64::from(CROP_TOLERANCE_PX);
    let extends = f64::from(-min.x) > beyond
        || f64::from(-min.y) > beyond
        || f64::from(max.x - w) > beyond
        || f64::from(max.y - h) > beyond;
    if clipped || extends {
        let size = max - min;
        let area = f64::from(size.x) * f64::from(size.y);
        let visible_fraction = if area > 0.0 {
            let lo = min.max(Vec2::ZERO);
            let hi = max.min(Vec2::new(w, h));
            let inside = (hi - lo).max(Vec2::ZERO);
            (f64::from(inside.x) * f64::from(inside.y) / area).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let reason = if clipped {
            "is cut off by the near or far clip plane"
        } else {
            "is cut off by the image edge"
        };
        return Some(
            Diagnostic::new(
                CROPPED,
                Severity::Warning,
                objects,
                range,
                format!(
                    "{id} {reason}: {:.2} of its projected area is visible",
                    visible_fraction
                ),
                format!(
                    "move the camera back, use a shorter focal_length_mm, or aim closer to the centre of {id}"
                ),
            )
            .with_detail("visible_fraction", visible_fraction),
        );
    }

    let size = max - min;
    let screen_fraction = (size.x / w).max(size.y / h);
    if screen_fraction < MIN_SCREEN_FRACTION {
        return Some(
            Diagnostic::new(
                TOO_SMALL,
                Severity::Info,
                objects,
                range,
                format!(
                    "{id} is too small to read: it spans {:.2} of the image width or height (minimum {:.2})",
                    screen_fraction, MIN_SCREEN_FRACTION
                ),
                "move the camera closer or use a longer focal_length_mm",
            )
            .with_detail("screen_fraction", f64::from(screen_fraction)),
        );
    }
    None
}
