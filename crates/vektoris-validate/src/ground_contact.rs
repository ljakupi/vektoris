//! Ground contact: objects stand on the ground or on the surface below them.

mod hanging;
mod surfaces;

use vektoris_core::glam::Vec3;

use self::surfaces::{Facing, crossings};
use crate::context::{ObjectKind, ValidationContext};
use crate::diagnostic::{Diagnostic, Severity};
use crate::validator::Validator;
use crate::world::ObjectGeometry;

/// Allowed gap or overlap between an object's bottom and its support, metres.
pub const TOLERANCE_M: f32 = 0.02;

/// Height above the object's bottom where support rays start (at most half its height), metres.
pub const PROBE_HEIGHT_M: f32 = 0.25;

/// Depth below y = 0 down to which supports are found, metres.
pub const MAX_DROP_M: f32 = 1000.0;

/// Heights closer than this tie, metres. Ray heights carry rounding noise.
const TIE_EPSILON_M: f32 = 1e-5;

/// Fractions of the footprint extent at which support rays are cast.
const SAMPLE_FRACTIONS: [f32; 3] = [0.1, 0.5, 0.9];

const FLOATING: &str = "GROUND_FLOATING";
const SUNK: &str = "GROUND_SUNK";

/// Props, characters and primitives stand on the ground or on the surface below them.
#[derive(Debug, Clone, Copy, Default)]
pub struct GroundContact;

/// The best support found so far: its height and the supporting object (`None`: the ground).
struct Support {
    height_m: f32,
    object: Option<String>,
}

impl Support {
    /// Whether a hit on `id` at `height_m` beats `self`: higher by more than the tie epsilon,
    /// or tied and either `self` is the implicit ground or `id` is the smaller ID.
    fn loses_to(&self, id: &str, height_m: f32) -> bool {
        if height_m > self.height_m + TIE_EPSILON_M {
            return true;
        }
        if height_m < self.height_m - TIE_EPSILON_M {
            return false;
        }
        self.object.as_deref().is_none_or(|current| id < current)
    }
}

/// Formats metres with 2 decimals, never as `-0.00`.
fn fmt_m(value: f32) -> String {
    let text = format!("{value:.2}");
    if text == "-0.00" {
        "0.00".to_owned()
    } else {
        text
    }
}

impl Validator for GroundContact {
    fn name(&self) -> &'static str {
        "ground_contact"
    }

    fn codes(&self) -> &'static [&'static str] {
        &[FLOATING, SUNK]
    }

    fn check(&self, ctx: &ValidationContext<'_>, out: &mut Vec<Diagnostic>) {
        for object in ctx.world().objects() {
            if matches!(
                object.kind,
                ObjectKind::Prop | ObjectKind::Character | ObjectKind::Primitive
            ) && object.parts.iter().any(|p| p.has_shape())
                && let Some(diagnostic) = check_object(ctx, object)
            {
                out.push(diagnostic);
            }
        }
    }
}

/// The footprint sample points `(x, z)` of `[min, max]` bounds, in x-major order.
fn footprint_samples(min: Vec3, max: Vec3) -> Vec<(f32, f32)> {
    let at = |lo: f32, hi: f32, f: f32| lo + (hi - lo) * f;
    let mut samples = Vec::with_capacity(9);
    for fx in SAMPLE_FRACTIONS {
        for fz in SAMPLE_FRACTIONS {
            samples.push((at(min.x, max.x, fx), at(min.z, max.z, fz)));
        }
    }
    samples
}

/// The diagnostic for one object, if any. An object that hangs from something held up
/// without it is not reported as floating.
fn check_object(ctx: &ValidationContext<'_>, object: &ObjectGeometry) -> Option<Diagnostic> {
    let diagnostic = find(ctx, object, &[])?;
    if diagnostic.code == FLOATING && hanging::hangs(ctx, object) {
        return None;
    }
    Some(diagnostic)
}

/// The height of the surface of `o` that `object` is sunk into at the footprint sample
/// `(x, z)`, if any. Such a surface lies above the support ray's start `probe_y` and at most
/// [`PROBE_HEIGHT_M`] above the object's bottom `y_min`, and the object's underside is below
/// it. Unless it is a room floor or ground, `o` must also reach below the object and have
/// material under the surface that overlaps the object.
fn sunk_surface(
    object: &ObjectGeometry,
    o: &ObjectGeometry,
    (x, z): (f32, f32),
    probe_y: f32,
    y_min: f32,
) -> Option<f32> {
    let other_bounds = o.bounds?;
    if other_bounds.max.y < probe_y {
        return None;
    }
    let all = f32::NEG_INFINITY..=f32::INFINITY;
    let own = crossings(object, x, z, &all);
    let underside = own.first()?.y;
    let top = own.last()?.y;
    let line = crossings(o, x, z, &all);
    let mut best = None;
    for (i, c) in line.iter().enumerate() {
        let h = c.y;
        if c.facing != Facing::Up
            || h <= probe_y
            || h > y_min + PROBE_HEIGHT_M
            || underside >= h - TOLERANCE_M
        {
            continue;
        }
        if !is_floor_like(o, h) {
            if other_bounds.min.y >= y_min - TOLERANCE_M {
                continue;
            }
            // The underside of `o` right below the surface, or the surface itself (a sheet).
            let below = match i.checked_sub(1).map(|j| line[j]) {
                Some(prev) if prev.facing == Facing::Down => prev.y,
                _ => h,
            };
            if top - below <= TOLERANCE_M.min((top - underside) / 2.0) {
                continue;
            }
        }
        best = Some(h);
    }
    best
}

/// Whether the top surface of `o` at height `h` is ground or a room floor.
fn is_floor_like(o: &ObjectGeometry, h: f32) -> bool {
    o.kind == ObjectKind::Ground
        || (o.kind == ObjectKind::Room
            && o.parts
                .iter()
                .any(|p| p.name().ends_with("/floor") && (p.bounds().max.y - h).abs() < 1e-4))
}

/// The diagnostic for `object` when the objects in `excluded` are ignored, if any.
fn find(
    ctx: &ValidationContext<'_>,
    object: &ObjectGeometry,
    excluded: &[String],
) -> Option<Diagnostic> {
    let world = ctx.world();
    let b = object.bounds?;
    let id = object.id.as_str();
    let y_min = b.min.y;
    let height = b.max.y - y_min;
    if !(y_min.is_finite() && height.is_finite()) {
        return None;
    }
    let probe_y = y_min + PROBE_HEIGHT_M.min(height / 2.0);
    let max_m = probe_y + MAX_DROP_M;
    let own = |o: &ObjectGeometry| o.id == id;

    let mut best: Option<Support> = (probe_y >= 0.0).then_some(Support {
        height_m: 0.0,
        object: None,
    });
    let mut skipped_below = false;

    for (x, z) in footprint_samples(b.min, b.max) {
        // The hit at `h` lies inside the object's own material: its next own surface above
        // the underside `u` is above `h`.
        let inside_own_material = |u: f32, h: f32| {
            let from = Vec3::new(x, u + 1e-4, z);
            world
                .cast_ray(from, Vec3::Y, b.max.y - from.y + TOLERANCE_M, &own)
                .is_some_and(|next| from.y + next.distance_m > h + TOLERANCE_M)
        };
        let mut skipped: Vec<String> = Vec::new();
        loop {
            let filter = |o: &ObjectGeometry| {
                o.id != id && !skipped.contains(&o.id) && !excluded.contains(&o.id)
            };
            let Some(hit) = world.cast_ray(Vec3::new(x, probe_y, z), -Vec3::Y, max_m, &filter)
            else {
                break;
            };
            let h = probe_y - hit.distance_m;
            let supports_anything = world
                .object(&hit.object_id)
                .is_some_and(|o| matches!(o.kind, ObjectKind::Room | ObjectKind::Ground));
            let reaches_below = world
                .object(&hit.object_id)
                .and_then(|o| o.bounds)
                .is_some_and(|hb| hb.min.y < y_min - TOLERANCE_M);
            let accepted = h <= y_min + TOLERANCE_M || supports_anything || {
                // The surface is above the object's bottom: it counts only if the object
                // has its underside below it at this sample (it stands in or on it), and
                // the object does not merely carry the hit object.
                let from = Vec3::new(x, y_min - TOLERANCE_M, z);
                let reach = b.max.y - from.y;
                world
                    .cast_ray(from, Vec3::Y, reach, &own)
                    .map(|up| from.y + up.distance_m)
                    .is_some_and(|u| {
                        u < h - TOLERANCE_M && (reaches_below || inside_own_material(u, h))
                    })
            };
            if !accepted {
                skipped.push(hit.object_id);
                skipped_below |= reaches_below;
                continue;
            }
            // Below ground, only surfaces near the object's bottom count.
            if (probe_y >= 0.0 || h >= y_min - TOLERANCE_M)
                && best.as_ref().is_none_or(|s| s.loses_to(&hit.object_id, h))
            {
                best = Some(Support {
                    height_m: h,
                    object: Some(hit.object_id),
                });
            }
            break;
        }
        for o in world.objects() {
            if o.id == id || excluded.contains(&o.id) {
                continue;
            }
            if let Some(h) = sunk_surface(object, o, (x, z), probe_y, y_min)
                && best.as_ref().is_none_or(|s| s.loses_to(&o.id, h))
            {
                best = Some(Support {
                    height_m: h,
                    object: Some(o.id.clone()),
                });
            }
        }
    }

    let support = best.unwrap_or(Support {
        height_m: 0.0,
        object: None,
    });
    let s = support.height_m;
    let gap = y_min - s;
    let target = support.object.as_deref().unwrap_or("the ground");
    let mut objects = vec![id.to_owned()];
    objects.extend(support.object.clone());

    if gap > TOLERANCE_M {
        if skipped_below {
            // The object may stand on a skipped surface through thin legs.
            return None;
        }
        Some(
            Diagnostic::new(
                FLOATING,
                Severity::Warning,
                objects,
                ctx.time_range(),
                format!("{id} floats {} m above {target}", fmt_m(gap)),
                format!(
                    "set {id}'s position_m[1] to {} so it stands on {target}; ignore this if {id} is mounted on a wall",
                    fmt_m(s)
                ),
            )
            .with_detail("gap_m", f64::from(gap)),
        )
    } else if gap < -TOLERANCE_M {
        let depth = -gap;
        Some(
            Diagnostic::new(
                SUNK,
                Severity::Warning,
                objects,
                ctx.time_range(),
                format!("{id} is sunk {} m into {target}", fmt_m(depth)),
                format!("raise {id}'s position_m[1] to {}", fmt_m(s)),
            )
            .with_detail("depth_m", f64::from(depth)),
        )
    } else {
        None
    }
}
