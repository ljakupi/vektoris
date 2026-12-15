//! Line of sight: required subjects are not hidden behind other objects.

use std::collections::BTreeSet;

use vektoris_core::glam::Vec3;

use crate::context::ValidationContext;
use crate::diagnostic::{Diagnostic, Severity};
use crate::validator::Validator;
use crate::world::ObjectGeometry;

/// Maximum number of sample points per subject.
pub const MAX_SAMPLES: usize = 64;

/// Hits closer than this to the sample point are ignored, metres.
pub const SURFACE_EPSILON_M: f32 = 0.01;

/// Visible fraction below which a subject counts as blocked.
pub const BLOCKED_BELOW: f32 = 0.2;

/// Visible fraction below which a subject counts as partly blocked.
pub const PARTLY_BLOCKED_BELOW: f32 = 0.6;

/// Required subjects are not hidden behind other objects.
#[derive(Debug, Clone, Copy, Default)]
pub struct LineOfSight;

const BLOCKED: &str = "LINE_OF_SIGHT_BLOCKED";
const PARTLY_BLOCKED: &str = "LINE_OF_SIGHT_PARTLY_BLOCKED";

impl Validator for LineOfSight {
    fn name(&self) -> &'static str {
        "line_of_sight"
    }

    fn codes(&self) -> &'static [&'static str] {
        &[BLOCKED, PARTLY_BLOCKED]
    }

    fn check(&self, ctx: &ValidationContext<'_>, out: &mut Vec<Diagnostic>) {
        for id in ctx.required_in_frame() {
            if let Some(diagnostic) = check_subject(ctx, id) {
                out.push(diagnostic);
            }
        }
    }
}

/// The sample points of a subject: its world vertices, deduplicated bit-exactly, sorted by
/// `(x, y, z)` and thinned to at most [`MAX_SAMPLES`].
fn sample_points(geometry: &ObjectGeometry) -> Vec<Vec3> {
    let mut points: Vec<Vec3> = geometry
        .parts
        .iter()
        .flat_map(|part| part.vertices().iter().copied())
        .collect();
    points.sort_by(|a, b| {
        a.x.total_cmp(&b.x)
            .then(a.y.total_cmp(&b.y))
            .then(a.z.total_cmp(&b.z))
    });
    points.dedup_by(|a, b| {
        a.x.to_bits() == b.x.to_bits()
            && a.y.to_bits() == b.y.to_bits()
            && a.z.to_bits() == b.z.to_bits()
    });
    let n = points.len();
    if n > MAX_SAMPLES {
        points = (0..MAX_SAMPLES)
            .map(|i| points[i * n / MAX_SAMPLES])
            .collect();
    }
    points
}

/// The diagnostic for one required subject, if any.
fn check_subject(ctx: &ValidationContext<'_>, id: &str) -> Option<Diagnostic> {
    let world = ctx.world();
    let geometry = world.object(id)?;
    let cam = &ctx.scene().camera;
    let [width_px, height_px] = ctx.output_px();
    let (w, h) = (width_px as f32, height_px as f32);
    let forward = cam.forward();
    let not_subject = |o: &ObjectGeometry| o.id != id;

    let mut in_frame = 0usize;
    let mut visible = 0usize;
    let mut blockers: BTreeSet<String> = BTreeSet::new();
    for v in sample_points(geometry) {
        let to_sample = v - cam.position;
        let depth = to_sample.dot(forward);
        if !(depth >= cam.lens.near_m && depth <= cam.lens.far_m) {
            continue;
        }
        let Some(p) = cam.project(v, width_px, height_px) else {
            continue;
        };
        if !(p.pixel.x >= 0.0 && p.pixel.x <= w && p.pixel.y >= 0.0 && p.pixel.y <= h) {
            continue;
        }
        in_frame += 1;
        let max_m = to_sample.length() - SURFACE_EPSILON_M;
        match world.cast_ray(cam.position, to_sample, max_m, &not_subject) {
            Some(hit) => {
                blockers.insert(hit.object_id);
            }
            None => visible += 1,
        }
    }
    if in_frame == 0 {
        return None;
    }

    let fraction = visible as f32 / in_frame as f32;
    let (code, severity, threshold) = if fraction < BLOCKED_BELOW {
        (BLOCKED, Severity::Error, BLOCKED_BELOW)
    } else if fraction < PARTLY_BLOCKED_BELOW {
        (PARTLY_BLOCKED, Severity::Warning, PARTLY_BLOCKED_BELOW)
    } else {
        return None;
    };

    let names = blockers.iter().cloned().collect::<Vec<_>>().join(", ");
    let mut objects = vec![id.to_owned()];
    objects.extend(blockers);
    // Exact counts next to the fraction keep the message meaningful when the fraction is
    // rounded close to its threshold.
    Some(
        Diagnostic::new(
            code,
            severity,
            objects,
            ctx.time_range(),
            format!(
                "{id} is hidden behind {names}: the camera sees {visible} of {in_frame} sample \
                 points (visible fraction {fraction:.3}, below {threshold})"
            ),
            format!(
                "move the camera or {names} so the camera sees {id}, or raise the camera to look \
                 over {names}"
            ),
        )
        .with_detail("visible_fraction", f64::from(fraction))
        .with_detail("samples", in_frame as f64),
    )
}
