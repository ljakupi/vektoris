//! Interpenetration: objects do not overlap each other.
//!
//! Each object counts as one solid made of the triangles of all its candidate parts (parts
//! with a shape, except the floor of a room). For every pair of objects whose bounds overlap,
//! sample lines parallel to the world axes find the stretches inside both objects, and the
//! depth is the smallest shift along one axis that separates them (see the private modules
//! `spans` for the lines and `depth` for the sample points and shifts).
//!
//! parry3d's `contact` and `contains_point` are deliberately not used. `contact` on two
//! triangle meshes gives the deepest single triangle pair and not the overlap of the solids
//! (it is 0 for two equal axis-aligned boxes); `contains_point` needs closed parts, which
//! most catalog models do not have, and it reports objects under a table top as inside it.
//!
//! Lines are unreliable where an object's surface is open (a model without a bottom): the
//! crossings do not balance. Sample points come only from reliable lines, and a sample point
//! is known to be inside both objects. Where the line through it along another axis is
//! unreliable, the span is walked outwards from the point with a count of 1 and ends where
//! the count reaches 0, or at the object's bounds. No axis is dropped.
//!
//! The fix names one move of one object (private module `fix`): the smallest of the allowed
//! moves, sideways for the smaller object, up for an object that sank into its support (a
//! larger one only a little and only off something that carries it) or stands in a road tile,
//! down only for what hangs, is not the larger object and stays above the ground; a room
//! moves only if the other object is a room. Its distance can be larger than the depth,
//! which is the smallest shift of all.
//!
//! Limits: single sheets (cloth, carton sides) have no inside; an overlap that is small
//! against the objects can fall between the sample lines; and the depth is measured along
//! the world axes, so for turned objects it can be larger than the real overlap.

mod depth;
mod fix;
mod spans;

use crate::context::{ObjectKind, ValidationContext};
use crate::diagnostic::{Diagnostic, Severity};
use crate::validator::Validator;
use crate::world::ObjectGeometry;

use depth::{PairDepth, Shifts, Solid, pair_depth};
use fix::{Mover, Party, choose_move};
use spans::Triangle;

/// Overlap depth up to which touching objects are accepted, metres.
pub const TOLERANCE_M: f32 = 0.02;

/// Depth from which an overlap is an error instead of a warning, metres.
pub const ERROR_DEPTH_M: f32 = 0.10;

const CODE: &str = "OBJECTS_INTERPENETRATE";

/// Catalog categories whose pieces overlap on purpose and are not compared with each other.
const MODULAR_CATEGORIES: [&str; 2] = ["structure", "road"];

/// Objects (including room walls) do not overlap each other.
#[derive(Debug, Clone, Copy, Default)]
pub struct Interpenetration;

impl Validator for Interpenetration {
    fn name(&self) -> &'static str {
        "interpenetration"
    }

    fn codes(&self) -> &'static [&'static str] {
        &[CODE]
    }

    fn check(&self, ctx: &ValidationContext<'_>, out: &mut Vec<Diagnostic>) {
        let solids: Vec<(&ObjectGeometry, Solid)> = ctx
            .world()
            .objects()
            .iter()
            .filter(|o| o.kind != ObjectKind::Ground)
            .filter_map(|o| solid(o).map(|s| (o, s)))
            .collect();
        for (i, (a, solid_a)) in solids.iter().enumerate() {
            for (b, solid_b) in &solids[i + 1..] {
                if same_modular_category(ctx, &a.id, &b.id) {
                    continue;
                }
                if let Some(diagnostic) = check_pair(ctx, a, solid_a, b, solid_b) {
                    out.push(diagnostic);
                }
            }
        }
    }
}

/// The candidate parts of `object` as one solid; `None` without any.
fn solid(object: &ObjectGeometry) -> Option<Solid> {
    let floor = format!("{}/floor", object.id);
    let parts: Vec<_> = object
        .parts
        .iter()
        .filter(|p| p.has_shape() && !(object.kind == ObjectKind::Room && p.name() == floor))
        .collect();
    let bounds = parts
        .iter()
        .map(|p| p.bounds())
        .reduce(|a, b| a.union(&b))?;
    let triangles = parts
        .iter()
        .enumerate()
        .flat_map(|(index, part)| {
            let part_index = u32::try_from(index).expect("fewer than 2^32 parts");
            part.triangles().map(move |t| Triangle {
                vertices: t.map(|v| [v.x, v.y, v.z].map(f64::from)),
                part: part_index,
            })
        })
        .collect();
    Some(Solid {
        part_names: parts.iter().map(|p| p.name().to_owned()).collect(),
        triangles,
        min: bounds.min.to_array().map(f64::from),
        max: bounds.max.to_array().map(f64::from),
    })
}

/// The catalog category of an object (`"structure"` for `structure/wall`).
fn category<'a>(ctx: &'a ValidationContext<'_>, id: &str) -> Option<&'a str> {
    let catalog = ctx.object(id)?.catalog.as_ref()?;
    catalog.id.split_once('/').map(|(category, _)| category)
}

/// Whether both objects are catalog pieces of one modular category.
fn same_modular_category(ctx: &ValidationContext<'_>, a: &str, b: &str) -> bool {
    match (category(ctx, a), category(ctx, b)) {
        (Some(ca), Some(cb)) => ca == cb && MODULAR_CATEGORIES.contains(&ca),
        _ => false,
    }
}

/// Overlap of two boxes per axis, if it is more than the tolerance on every axis.
fn overlap_region(a: &Solid, b: &Solid) -> Option<([f64; 3], [f64; 3])> {
    let min: [f64; 3] = std::array::from_fn(|k| a.min[k].max(b.min[k]));
    let max: [f64; 3] = std::array::from_fn(|k| a.max[k].min(b.max[k]));
    (0..3)
        .all(|k| max[k] - min[k] > f64::from(TOLERANCE_M))
        .then_some((min, max))
}

fn check_pair(
    ctx: &ValidationContext<'_>,
    a: &ObjectGeometry,
    solid_a: &Solid,
    b: &ObjectGeometry,
    solid_b: &Solid,
) -> Option<Diagnostic> {
    let (min, max) = overlap_region(solid_a, solid_b)?;
    let PairDepth {
        depth_m,
        part_a,
        part_b,
        shifts,
    } = pair_depth(solid_a, solid_b, min, max)?;
    // Depths are reported in f32 like every other length.
    let depth = depth_m as f32;
    if depth.is_nan() || depth <= TOLERANCE_M {
        return None;
    }
    let severity = if depth >= ERROR_DEPTH_M {
        Severity::Error
    } else {
        Severity::Warning
    };
    let depth_m = f64::from(depth);
    let parties = [party(ctx, a, solid_a), party(ctx, b, solid_b)];
    let name_a = &solid_a.part_names[part_a as usize];
    let name_b = &solid_b.part_names[part_b as usize];
    Some(
        Diagnostic::new(
            CODE,
            severity,
            vec![a.id.clone(), b.id.clone()],
            ctx.time_range(),
            format!("{name_a} and {name_b} overlap by {depth_m:.2} m"),
            fix_text([&a.id, &b.id], [&parties[0], &parties[1]], &shifts, depth_m),
        )
        .with_detail("depth_m", depth_m),
    )
}

/// The fix: one move of one object (see `fix`), with the distance rounded up to 0.01 m,
/// ignoring an excess of 0.0001 m.
fn fix_text(ids: [&str; 2], parties: [&Party<'_>; 2], shifts: &Shifts, depth_m: f64) -> String {
    let [a, b] = parties;
    // `choose_move` finds a move whenever there is a shift, and the depth is one.
    let (id, axis, positive, distance_m) = match choose_move(a, b, shifts) {
        Some(m) => (
            ids[usize::from(m.mover == Mover::Second)],
            m.axis,
            m.positive,
            m.distance_m,
        ),
        None => (ids[1], 1, true, depth_m),
    };
    let distance = ((distance_m - 0.0001) * 100.0).ceil() / 100.0;
    let sign = if positive { "+" } else { "-" };
    format!(
        "move {id} by {sign}{distance:.2} m along {}",
        ["X", "Y", "Z"][axis]
    )
}

/// What the choice of the move needs to know about `object`.
fn party<'a>(ctx: &'a ValidationContext<'_>, object: &ObjectGeometry, solid: &Solid) -> Party<'a> {
    Party {
        is_room: object.kind == ObjectKind::Room,
        catalog: ctx
            .object(&object.id)
            .and_then(|o| o.catalog.as_ref())
            .map(|c| c.id.as_str()),
        min_y: solid.min[1],
        max_y: solid.max[1],
        min_xz: [solid.min[0], solid.min[2]],
        max_xz: [solid.max[0], solid.max[2]],
        volume: (0..3).map(|k| solid.max[k] - solid.min[k]).product(),
    }
}
