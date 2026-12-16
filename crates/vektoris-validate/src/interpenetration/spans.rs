//! Inside/outside spans of one object along a line parallel to a world axis.
//!
//! A line parallel to axis `a` is described by its position `q` in the other two
//! coordinates `u = (a + 1) % 3` and `v = (a + 2) % 3` (a cyclic order, so the 2D
//! orientation of a projected triangle has the sign of the triangle normal's `a` component).
//! Every triangle the line pierces is a crossing: the line enters the solid where the
//! outward normal points against it and leaves where it points along it. Counting +1 and -1
//! in order along the line gives the spans where the count is at least 1.

/// Spans closer together than this are one span, metres. They come from parts of one object
/// that touch, and from rounding of world-space vertices.
const MERGE_GAP_M: f64 = 1e-5;

/// A world-space triangle of an object, wound counter-clockwise seen from outside.
#[derive(Debug, Clone, Copy)]
pub(super) struct Triangle {
    /// The corners, in the order of the mesh.
    pub vertices: [[f64; 3]; 3],
    /// Index of the part (among the object's candidate parts) the triangle belongs to.
    pub part: u32,
}

/// A triangle projected along an axis.
#[derive(Debug, Clone, Copy)]
pub(super) struct Projected {
    uv: [[f64; 2]; 3],
    axis_coordinate: [f64; 3],
    /// Twice the signed area of the projection; positive when the line leaves the solid.
    area: f64,
    part: u32,
    min: [f64; 2],
    max: [f64; 2],
}

/// One piercing of a triangle by a line.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Crossing {
    t: f64,
    enters: bool,
    part: u32,
}

/// A stretch of a line inside an object.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Span {
    /// Coordinate along the axis where the span starts.
    pub lo: f64,
    /// Coordinate along the axis where the span ends.
    pub hi: f64,
    /// Part whose surface starts the span.
    pub start_part: u32,
}

/// The spans of one line.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct LineSpans {
    /// The spans, in order along the line.
    pub spans: Vec<Span>,
    /// `false` if the crossings do not balance (the surface is open at this line).
    pub reliable: bool,
    /// The crossings in order, entering ones first within groups of equal position.
    crossings: Vec<Crossing>,
}

/// The two coordinates perpendicular to `axis`.
pub(super) fn perpendicular(axis: usize) -> [usize; 2] {
    [(axis + 1) % 3, (axis + 2) % 3]
}

fn cross(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn sub(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

/// Whether `q` is left of the edge `p0 -> p1`. A point on the edge counts as left of the
/// edge in its canonical direction (lexicographically smaller end first), computed from the
/// same numbers whichever way the edge is traversed. A point on an edge shared by two
/// triangles seen from opposite sides is therefore inside exactly one of them.
fn left_of(p0: [f64; 2], p1: [f64; 2], q: [f64; 2]) -> bool {
    if p0 <= p1 {
        cross(sub(p1, p0), sub(q, p0)) >= 0.0
    } else {
        cross(sub(p0, p1), sub(q, p1)) < 0.0
    }
}

impl Projected {
    /// Projects `triangle` along `axis`; `None` if it is parallel to the axis (or degenerate).
    pub fn new(triangle: &Triangle, axis: usize) -> Option<Self> {
        let [u, v] = perpendicular(axis);
        let uv = triangle.vertices.map(|p| [p[u], p[v]]);
        let area = cross(sub(uv[1], uv[0]), sub(uv[2], uv[0]));
        if area == 0.0 || !area.is_finite() {
            return None;
        }
        let low = |i: usize| uv.iter().map(|p| p[i]).fold(f64::INFINITY, f64::min);
        let high = |i: usize| uv.iter().map(|p| p[i]).fold(f64::NEG_INFINITY, f64::max);
        Some(Self {
            uv,
            axis_coordinate: triangle.vertices.map(|p| p[axis]),
            area,
            part: triangle.part,
            min: [low(0), low(1)],
            max: [high(0), high(1)],
        })
    }

    /// Lower corner of the projected bounds.
    pub fn min(&self) -> [f64; 2] {
        self.min
    }

    /// Upper corner of the projected bounds.
    pub fn max(&self) -> [f64; 2] {
        self.max
    }

    /// The crossing of the line at `q`, if the projection contains `q`.
    fn crossing(&self, q: [f64; 2]) -> Option<Crossing> {
        if q[0] < self.min[0] || q[0] > self.max[0] || q[1] < self.min[1] || q[1] > self.max[1] {
            return None;
        }
        let counter_clockwise = self.area > 0.0;
        let inside =
            (0..3).all(|i| left_of(self.uv[i], self.uv[(i + 1) % 3], q) == counter_clockwise);
        if !inside {
            return None;
        }
        let l1 = cross(sub(q, self.uv[0]), sub(self.uv[2], self.uv[0])) / self.area;
        let l2 = cross(sub(self.uv[1], self.uv[0]), sub(q, self.uv[0])) / self.area;
        let l0 = 1.0 - l1 - l2;
        let [w0, w1, w2] = self.axis_coordinate;
        Some(Crossing {
            t: l0 * w0 + l1 * w1 + l2 * w2,
            enters: !counter_clockwise,
            part: self.part,
        })
    }
}

/// The spans of the line at `q` through `triangles` (already projected along the same axis).
///
/// Crossings within [`MERGE_GAP_M`] of each other form one group and the entering ones of a
/// group are processed first: coincident faces (double sheets, touching parts) differ by
/// rounding only and must not make the line unreliable.
pub(super) fn line_spans<'a>(
    triangles: impl Iterator<Item = &'a Projected>,
    q: [f64; 2],
) -> LineSpans {
    let mut crossings: Vec<Crossing> = triangles.filter_map(|t| t.crossing(q)).collect();
    crossings.sort_by(|a, b| a.t.total_cmp(&b.t).then_with(|| a.part.cmp(&b.part)));
    // Group chains of close crossings and put the entering ones first within a group.
    let mut start = 0;
    while start < crossings.len() {
        let mut end = start + 1;
        while end < crossings.len() && crossings[end].t - crossings[end - 1].t <= MERGE_GAP_M {
            end += 1;
        }
        crossings[start..end].sort_by_key(|x| std::cmp::Reverse(x.enters));
        start = end;
    }
    let mut reliable = true;
    let mut depth = 0_u32;
    let mut open: Option<Span> = None;
    let mut spans: Vec<Span> = Vec::new();
    for c in &crossings {
        if c.enters {
            if depth == 0 {
                open = Some(Span {
                    lo: c.t,
                    hi: c.t,
                    start_part: c.part,
                });
            }
            depth += 1;
        } else if depth == 0 {
            reliable = false;
        } else {
            depth -= 1;
            if depth == 0
                && let Some(mut span) = open.take()
            {
                span.hi = c.t;
                spans.push(span);
            }
        }
    }
    if depth != 0 {
        reliable = false;
    }
    LineSpans {
        spans: merge_touching(spans),
        reliable,
        crossings,
    }
}

impl LineSpans {
    /// The crossings above `c` in walking order, and those at or below it in walking order
    /// (downwards). A group of crossings within [`MERGE_GAP_M`] that lies on both sides of
    /// `c` is one group on one side (the side of its middle), in its group order: entering
    /// first, not by position.
    fn sides(&self, c: f64) -> (Vec<&[Crossing]>, Vec<&[Crossing]>) {
        let mut above: Vec<&[Crossing]> = Vec::new();
        let mut below: Vec<&[Crossing]> = Vec::new();
        let mut start = 0;
        while start < self.crossings.len() {
            let mut end = start + 1;
            while end < self.crossings.len()
                && self.crossings[end].t - self.crossings[end - 1].t <= MERGE_GAP_M
            {
                end += 1;
            }
            let group = &self.crossings[start..end];
            let middle = (group[0].t + group[group.len() - 1].t) / 2.0;
            if middle > c {
                above.push(group);
            } else {
                below.push(group);
            }
            start = end;
        }
        below.reverse();
        (above, below)
    }

    /// The span around coordinate `c`, known to be inside the object although the line is
    /// unreliable: walks outwards in both directions starting with a count of 1. Going up,
    /// entering counts +1 and leaving -1; going down the reverse. A span ends where the
    /// count reaches 0 and, if it never does, at `bounds` (the object's first part then
    /// starts it).
    pub fn span_around(&self, c: f64, bounds: [f64; 2]) -> Span {
        let (above, below) = self.sides(c);
        let hi = walk(&above, true).map_or(bounds[1], |x| x.t);
        let lo = walk(&below, false);
        Span {
            lo: lo.map_or(bounds[0], |x| x.t),
            hi,
            start_part: lo.map_or(0, |x| x.part),
        }
    }
}

/// Follows `groups` (in walking order) with a count of 1; the crossing that brings it to 0.
/// The crossings of a group count together, increases first.
fn walk(groups: &[&[Crossing]], upwards: bool) -> Option<Crossing> {
    let mut count = 1_i64;
    for group in groups {
        // Walking up, an entering crossing raises the count; walking down, a leaving one.
        let raises = |x: &&Crossing| x.enters == upwards;
        count += i64::try_from(group.iter().filter(raises).count()).unwrap_or(i64::MAX);
        for x in group.iter().filter(|x| !raises(x)) {
            count -= 1;
            if count == 0 {
                return Some(*x);
            }
        }
    }
    None
}

/// Joins spans separated by no more than [`MERGE_GAP_M`].
fn merge_touching(spans: Vec<Span>) -> Vec<Span> {
    let mut merged: Vec<Span> = Vec::with_capacity(spans.len());
    for span in spans {
        match merged.last_mut() {
            Some(last) if span.lo - last.hi <= MERGE_GAP_M => last.hi = last.hi.max(span.hi),
            _ => merged.push(span),
        }
    }
    merged
}

/// Overlap of two spans along the line, if they share a stretch longer than `min_len`.
pub(super) fn shared_stretch(a: &Span, b: &Span, min_len: f64) -> Option<(f64, f64)> {
    let lo = a.lo.max(b.lo);
    let hi = a.hi.min(b.hi);
    (hi - lo > min_len).then_some((lo, hi))
}
