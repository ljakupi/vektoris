//! Camera clearance: the camera is not inside geometry, below the ground or too close to a
//! surface.

use crate::context::{ObjectKind, ValidationContext};
use crate::diagnostic::{Diagnostic, Severity};
use crate::validator::Validator;

/// Minimum distance between the camera and any surface (ground objects excluded), metres.
pub const MIN_CLEARANCE_M: f32 = 0.25;

/// How far below y = 0 the camera may be before it counts as below ground, metres.
pub const GROUND_TOLERANCE_M: f32 = 0.001;

const INSIDE: &str = "CAMERA_INSIDE_OBJECT";
const BELOW_GROUND: &str = "CAMERA_BELOW_GROUND";
const TOO_CLOSE: &str = "CAMERA_TOO_CLOSE";

/// The camera is not inside geometry, not below the ground and not too close to a surface.
#[derive(Debug, Clone, Copy, Default)]
pub struct CameraClearance;

/// Rounds `value` down to millimetres, so that a printed distance below the threshold never
/// reads as equal to it.
fn floor_mm(value: f32) -> f64 {
    (f64::from(value) * 1000.0).floor() / 1000.0
}

impl Validator for CameraClearance {
    fn name(&self) -> &'static str {
        "camera_clearance"
    }

    fn codes(&self) -> &'static [&'static str] {
        &[INSIDE, BELOW_GROUND, TOO_CLOSE]
    }

    fn check(&self, ctx: &ValidationContext<'_>, out: &mut Vec<Diagnostic>) {
        let p = ctx.scene().camera.position;
        let range = ctx.time_range();
        let world = ctx.world();

        if p.y < -GROUND_TOLERANCE_M {
            out.push(
                Diagnostic::new(
                    BELOW_GROUND,
                    Severity::Error,
                    Vec::new(),
                    range,
                    format!(
                        "the camera is below the ground: position_m[1] is {:.4} m (ground is y = 0)",
                        p.y
                    ),
                    "raise camera.position_m[1] above 0",
                )
                .with_detail("height_m", f64::from(p.y)),
            );
        }

        // `parts_containing` is sorted by object ID, then part name.
        let mut inside: Vec<String> = Vec::new();
        for (id, part) in world.parts_containing(p, &|_| true) {
            if inside.last() != Some(&id) {
                out.push(Diagnostic::new(
                    INSIDE,
                    Severity::Error,
                    vec![id.clone()],
                    range,
                    format!("the camera is inside {part}"),
                    format!("move the camera out of {id}"),
                ));
                inside.push(id);
            }
        }

        let filter = |o: &crate::world::ObjectGeometry| {
            o.kind != ObjectKind::Ground && !inside.contains(&o.id)
        };
        if let Some(hit) = world.nearest_surface(p, &filter)
            && hit.distance_m < MIN_CLEARANCE_M
        {
            let id = hit.object_id;
            out.push(
                Diagnostic::new(
                    TOO_CLOSE,
                    Severity::Warning,
                    vec![id.clone()],
                    range,
                    format!(
                        "the camera is {:.3} m from {} (minimum clearance {:.2} m)",
                        floor_mm(hit.distance_m),
                        hit.part,
                        MIN_CLEARANCE_M
                    ),
                    format!("move the camera at least {MIN_CLEARANCE_M} m away from {id}"),
                )
                .with_detail("distance_m", f64::from(hit.distance_m)),
            );
        }
    }
}
