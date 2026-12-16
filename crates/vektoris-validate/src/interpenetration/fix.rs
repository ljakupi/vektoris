//! The move that the fix of an overlap names.
//!
//! The depth of a pair is the smallest shift over all six directions, but not every shift is
//! a good move: lifting a building, or pushing a car into the ground, only exchanges one
//! error for another. The fix therefore names one move of one object, the smallest of the
//! allowed ones. A shift along an axis separates the pair by moving the second object one
//! way or the first the other way, so every shift gives two candidate moves.
//!
//! Which moves are allowed (`o` is the object that moves):
//!
//! 1. **Sideways** (X, Z): the smaller object moves; smaller is the smaller volume of the
//!    bounds, and with equal volumes (relative tolerance [`EQUAL_VOLUME`]) the second object.
//! 2. **Up**: `o` may be lifted if one of these holds:
//!    - (a) the other object is a catalog `road/` piece and `o` is not a catalog `building/`;
//!    - (b) `o`'s lowest point is more than [`LIFT_MARGIN_M`] above the lowest point of the
//!      other object (it sank into what it stands on), and `o` is the smaller object or of
//!      equal volume;
//!    - (c) the same lowest-point condition, `o` is the larger object, the distance is at
//!      most [`MAX_LARGER_LIFT_M`], and the bounds of the other object cover at least
//!      [`MIN_SUPPORT_COVER`] of the footprint of `o` (overlap area of the bounds in X and
//!      Z divided by the footprint area of `o`). A house is not lifted off a car or a
//!      low box, only off something that carries it.
//! 3. **Down**: only if the object stays at or above `y = 0`, hangs from above (its
//!    highest point is above that of the other object) and is not the larger object. If no
//!    move at all is allowed, the smaller object moves down if it can stay above `y = 0`,
//!    and is lifted otherwise.
//! 4. **A room never moves.** Its partner then moves sideways whatever the sizes. Of two rooms
//!    the second moves sideways.
//!
//! The smallest distance wins; distances within [`EQUAL_SHIFT_M`] are equal, and then the
//! smaller object moves, and then the first direction in the order X+, X-, Y+, Y-, Z+, Z-.

use super::depth::Shifts;

/// Volumes of bounds that differ by less than this fraction are equal (world bounds are `f32`).
const EQUAL_VOLUME: f64 = 1e-4;

/// An object may be lifted if its lowest point is above that of the other by more than this,
/// metres.
const LIFT_MARGIN_M: f64 = 0.02;

/// The longest distance a larger object is lifted, metres.
const MAX_LARGER_LIFT_M: f64 = 0.25;

/// The share of the footprint of a larger object that the bounds of the other object must
/// cover for the larger object to be lifted.
const MIN_SUPPORT_COVER: f64 = 0.2;

/// Shifts closer than this are equal, metres.
const EQUAL_SHIFT_M: f64 = 1e-4;

/// What the choice of a move needs to know about one object of the pair.
#[derive(Debug, Clone, Copy)]
pub(super) struct Party<'a> {
    /// Whether the object is a room.
    pub is_room: bool,
    /// Catalog ID, for catalog assets.
    pub catalog: Option<&'a str>,
    /// Lowest point of the candidate parts, metres.
    pub min_y: f64,
    /// Highest point of the candidate parts, metres.
    pub max_y: f64,
    /// Lower corner of the bounds in X and Z, metres.
    pub min_xz: [f64; 2],
    /// Upper corner of the bounds in X and Z, metres.
    pub max_xz: [f64; 2],
    /// Volume of the bounds of the candidate parts, cubic metres.
    pub volume: f64,
}

impl Party<'_> {
    /// Whether `self` is larger than `other` (volumes within [`EQUAL_VOLUME`] are equal).
    fn is_larger_than(&self, other: &Party) -> bool {
        self.volume > other.volume
            && (self.volume - other.volume).abs() > EQUAL_VOLUME * self.volume.max(other.volume)
    }

    fn footprint_m2(&self) -> f64 {
        (self.max_xz[0] - self.min_xz[0]) * (self.max_xz[1] - self.min_xz[1])
    }

    /// Share of the footprint of `self` that the bounds of `other` cover.
    fn cover_by(&self, other: &Party) -> f64 {
        let overlap = |k: usize| {
            (self.max_xz[k].min(other.max_xz[k]) - self.min_xz[k].max(other.min_xz[k])).max(0.0)
        };
        let footprint = self.footprint_m2();
        if footprint > 0.0 {
            overlap(0) * overlap(1) / footprint
        } else {
            0.0
        }
    }

    fn is_catalog(&self, category: &str) -> bool {
        self.catalog
            .and_then(|id| id.split_once('/'))
            .is_some_and(|(c, _)| c == category)
    }
}

/// Which object of the pair moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mover {
    /// The first object (smaller ID).
    First,
    /// The second object.
    Second,
}

/// One move of one object.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Move {
    /// The object that moves.
    pub mover: Mover,
    /// Axis (0 = X, 1 = Y, 2 = Z).
    pub axis: usize,
    /// Whether the object moves along +axis.
    pub positive: bool,
    /// Distance in metres.
    pub distance_m: f64,
}

/// The smaller of two objects by volume of the bounds; the second if they are equal.
fn smaller(a: &Party, b: &Party) -> Mover {
    if (a.volume - b.volume).abs() <= EQUAL_VOLUME * a.volume.max(b.volume) || a.volume > b.volume {
        Mover::Second
    } else {
        Mover::First
    }
}

/// All candidate moves in the order of the directions X+, X-, Y+, Y-, Z+, Z-, the second
/// object first, then the first.
fn candidates(shifts: &Shifts) -> Vec<Move> {
    let mut moves = Vec::new();
    for axis in 0..3 {
        for (shift_positive, value) in [(true, shifts.plus[axis]), (false, shifts.minus[axis])] {
            let Some(distance_m) = value else { continue };
            for mover in [Mover::Second, Mover::First] {
                // The second object moves with the sign of the shift, the first one against.
                let positive = shift_positive == (mover == Mover::Second);
                moves.push(Move {
                    mover,
                    axis,
                    positive,
                    distance_m,
                });
            }
        }
    }
    moves
}

/// Whether `m` is an allowed move of the pair `(a, b)` under rules 1 to 4, without the
/// fallback.
fn allowed(m: &Move, a: &Party, b: &Party) -> bool {
    let (o, other) = match m.mover {
        Mover::First => (a, b),
        Mover::Second => (b, a),
    };
    if a.is_room && b.is_room {
        return m.mover == Mover::Second && m.axis != 1;
    }
    if o.is_room {
        return false;
    }
    match (m.axis, m.positive) {
        (1, true) => {
            let sunk = o.min_y - other.min_y > LIFT_MARGIN_M;
            let carried = !o.is_larger_than(other)
                || (m.distance_m <= MAX_LARGER_LIFT_M && o.cover_by(other) >= MIN_SUPPORT_COVER);
            (sunk && carried) || (other.is_catalog("road") && !o.is_catalog("building"))
        }
        (1, false) => {
            o.max_y > other.max_y
                && o.min_y - m.distance_m >= -EQUAL_SHIFT_M
                && !o.is_larger_than(other)
        }
        _ => other.is_room || m.mover == smaller(a, b),
    }
}

/// Whether `x` is a better choice than `best`: shorter, or equally short and moved by the
/// smaller object (the candidates come in direction order, so earlier wins otherwise).
fn better(x: &Move, best: &Move, smaller_mover: Mover) -> bool {
    if x.distance_m < best.distance_m - EQUAL_SHIFT_M {
        return true;
    }
    x.distance_m <= best.distance_m + EQUAL_SHIFT_M
        && x.mover == smaller_mover
        && best.mover != smaller_mover
}

fn choose(moves: impl Iterator<Item = Move>, smaller_mover: Mover) -> Option<Move> {
    moves.fold(None, |best, x| match best {
        Some(b) if !better(&x, &b, smaller_mover) => Some(b),
        _ => Some(x),
    })
}

/// The move the fix names for the pair `(a, b)` with these shifts. `None` only if there is no
/// shift at all.
pub(super) fn choose_move(a: &Party, b: &Party, shifts: &Shifts) -> Option<Move> {
    let all = candidates(shifts);
    let smaller_mover = smaller(a, b);
    let party = |m: &Move| match m.mover {
        Mover::First => *a,
        Mover::Second => *b,
    };
    choose(
        all.iter().copied().filter(|m| allowed(m, a, b)),
        smaller_mover,
    )
    // No allowed move: the smaller object moves down if it stays above the ground, else up.
    .or_else(|| {
        let movable = |m: &Move| !party(m).is_room && !(a.is_room && b.is_room);
        let vertical = |up: bool| {
            let fits = |m: &Move| {
                m.axis == 1
                    && m.positive == up
                    && movable(m)
                    && (up || party(m).min_y - m.distance_m >= -EQUAL_SHIFT_M)
            };
            let own = all.iter().copied().filter(|m| fits(m) && m.mover == smaller_mover);
            choose(own, smaller_mover)
                .or_else(|| choose(all.iter().copied().filter(|m| fits(m)), smaller_mover))
        };
        vertical(false).or_else(|| vertical(true))
    })
    .or_else(|| {
        choose(
            all.iter().copied().filter(|m| !party(m).is_room),
            smaller_mover,
        )
    })
    .or_else(|| choose(all.iter().copied(), smaller_mover))
}
