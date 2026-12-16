//! Hanging objects: an object whose top touches the underside of something that is held up
//! without it (a ceiling, a slab on pillars or walls) is not floating.

use std::collections::BTreeSet;

use super::surfaces::{Facing, meets, rim_points};
use super::{SUNK, TOLERANCE_M, find};
use crate::context::{ObjectKind, ValidationContext};
use crate::world::ObjectGeometry;

/// Whether `object` hangs from something that is held up without `object`.
pub(super) fn hangs(ctx: &ValidationContext<'_>, object: &ObjectGeometry) -> bool {
    let seeds = hangers(ctx, object);
    is_held(ctx, seeds, &object.id)
}

/// Objects whose underside touches the top of `object` (within the tolerance).
fn hangers<'a>(ctx: &'a ValidationContext<'_>, object: &ObjectGeometry) -> Vec<&'a ObjectGeometry> {
    let points = rim_points(object, true);
    ctx.world()
        .objects()
        .iter()
        .filter(|h| {
            h.id != object.id && h.kind != ObjectKind::Ground && meets(&points, h, Facing::Down)
        })
        .collect()
}

/// Objects that `object` rests on: its underside touches their top, seen from either
/// side (the rim of its bottom over their top, or the rim of their top under its bottom).
fn holders<'a>(ctx: &'a ValidationContext<'_>, object: &ObjectGeometry) -> Vec<&'a ObjectGeometry> {
    let own_rim = rim_points(object, false);
    ctx.world()
        .objects()
        .iter()
        .filter(|x| {
            x.id != object.id
                && (meets(&own_rim, x, Facing::Up)
                    || meets(&rim_points(x, true), object, Facing::Down))
        })
        .collect()
}

/// Whether any of `start` is held up when the object `banned` is ignored: it is a root
/// itself, or it rests on, or hangs from, something held up. The walk keeps a visited set,
/// so it ends on cycles and visits each object once.
fn is_held(ctx: &ValidationContext<'_>, start: Vec<&ObjectGeometry>, banned: &str) -> bool {
    let mut visited: BTreeSet<&str> = BTreeSet::from([banned]);
    let mut stack: Vec<&ObjectGeometry> = Vec::new();
    for o in start {
        if visited.insert(o.id.as_str()) {
            stack.push(o);
        }
    }
    while let Some(o) = stack.pop() {
        if is_root(ctx, o, banned) {
            return true;
        }
        let next = holders(ctx, o).into_iter().chain(hangers(ctx, o));
        for n in next {
            if visited.insert(n.id.as_str()) {
                stack.push(n);
            }
        }
    }
    false
}

/// Whether `o` is held up by itself: a room, the ground, an object at ground level, or one
/// that is sunk into its support (ignoring `banned`).
fn is_root(ctx: &ValidationContext<'_>, o: &ObjectGeometry, banned: &str) -> bool {
    matches!(o.kind, ObjectKind::Room | ObjectKind::Ground)
        || o.bounds.is_some_and(|b| b.min.y <= TOLERANCE_M)
        || matches!(find(ctx, o, &[banned.to_owned()]), Some(d) if d.code == SUNK)
}
