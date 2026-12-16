//! Hanging objects: an object whose top touches the underside of something that is held up
//! without it (a ceiling, a slab on pillars or walls) is not floating.

use std::collections::BTreeSet;

use super::surfaces::touches;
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
    ctx.world()
        .objects()
        .iter()
        .filter(|h| h.id != object.id && h.kind != ObjectKind::Ground && touches(object, h))
        .collect()
}

/// Objects that `object` rests on: their top touches its underside.
fn holders<'a>(ctx: &'a ValidationContext<'_>, object: &ObjectGeometry) -> Vec<&'a ObjectGeometry> {
    ctx.world()
        .objects()
        .iter()
        .filter(|x| x.id != object.id && touches(x, object))
        .collect()
}

/// What an object that is sunk into its support (ignoring `banned`) leans on.
enum SunkInto<'a> {
    /// The object is not sunk.
    No,
    /// Sunk into the implicit ground: held up.
    Ground,
    /// Sunk into this object, which must be held up in turn.
    Object(&'a ObjectGeometry),
}

/// The support that the `GROUND_SUNK` diagnostic of `o` names, if `o` is sunk.
fn sunk_into<'a>(ctx: &'a ValidationContext<'_>, o: &ObjectGeometry, banned: &str) -> SunkInto<'a> {
    match find(ctx, o, &[banned.to_owned()]) {
        Some(d) if d.code == SUNK => match d.objects.get(1).and_then(|id| ctx.world().object(id)) {
            Some(support) => SunkInto::Object(support),
            None => SunkInto::Ground,
        },
        _ => SunkInto::No,
    }
}

/// Whether any of `start` is held up when the object `banned` is ignored: it is a root
/// itself, or it rests on, hangs from, or is sunk into something held up. The walk keeps a
/// visited set, so it ends on cycles and visits each object once.
fn is_held(ctx: &ValidationContext<'_>, start: Vec<&ObjectGeometry>, banned: &str) -> bool {
    let mut visited: BTreeSet<&str> = BTreeSet::from([banned]);
    let mut stack: Vec<&ObjectGeometry> = Vec::new();
    for o in start {
        if visited.insert(o.id.as_str()) {
            stack.push(o);
        }
    }
    while let Some(o) = stack.pop() {
        if is_root(o) {
            return true;
        }
        let support = match sunk_into(ctx, o, banned) {
            SunkInto::Ground => return true,
            SunkInto::Object(support) => Some(support),
            SunkInto::No => None,
        };
        let next = holders(ctx, o)
            .into_iter()
            .chain(hangers(ctx, o))
            .chain(support);
        for n in next {
            if visited.insert(n.id.as_str()) {
                stack.push(n);
            }
        }
    }
    false
}

/// Whether `o` is held up by itself: a room, the ground, or an object at ground level.
fn is_root(o: &ObjectGeometry) -> bool {
    matches!(o.kind, ObjectKind::Room | ObjectKind::Ground)
        || o.bounds.is_some_and(|b| b.min.y <= TOLERANCE_M)
}
