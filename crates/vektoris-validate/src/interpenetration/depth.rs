//! Sample lines and the depth of two overlapping solids.
//!
//! The region where the bounds of both objects overlap is cut by a grid of lines parallel to
//! each world axis. Where a line is inside both objects, the shifts along it that would
//! separate the objects are measured; the depth is the smallest shift over all six
//! directions.

use super::spans::{
    LineSpans, Projected, Span, Triangle, line_spans, perpendicular, shared_stretch,
};

/// Lines per grid side and axis.
const GRID: usize = 16;

/// Offsets of the lines in their grid cells for the two perpendicular coordinates. They are
/// not 0.5 so that lines of a symmetric scene do not run along symmetry planes or edges.
const OFFSETS: [f64; 2] = [0.4871, 0.5093];

/// Stretches inside both objects up to this length are ignored, metres.
const MIN_STRETCH_M: f64 = 1e-4;

/// An object as one solid: the triangles of all its candidate parts.
#[derive(Debug)]
pub(super) struct Solid {
    /// Names of the candidate parts, indexed by `Triangle::part`.
    pub part_names: Vec<String>,
    /// The triangles in world space.
    pub triangles: Vec<Triangle>,
    /// Lower corner of the bounds of the parts.
    pub min: [f64; 3],
    /// Upper corner of the bounds of the parts.
    pub max: [f64; 3],
}

/// The estimated overlap of two solids.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PairDepth {
    /// Smallest shift along one world axis that separates the solids, metres.
    pub depth_m: f64,
    /// Part of the first solid whose surface starts its span in the chosen direction.
    pub part_a: u32,
    /// Part of the second solid whose surface starts its span in the chosen direction.
    pub part_b: u32,
    /// The shifts of all six directions.
    pub shifts: Shifts,
}

/// The shift that separates the solids in each direction, metres; `None` where no sample
/// point has a span in that direction.
///
/// `plus[k]` is `a.hi - b.lo` along axis `k`: the second solid moves along +axis by it, or
/// the first along -axis. `minus[k]` is `b.hi - a.lo`: the second moves along -axis, or the
/// first along +axis.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Shifts {
    /// Shifts for `a.hi - b.lo`, per axis X, Y, Z.
    pub plus: [Option<f64>; 3],
    /// Shifts for `b.hi - a.lo`, per axis X, Y, Z.
    pub minus: [Option<f64>; 3],
}

/// The largest shift in one direction and the parts that start the spans there.
#[derive(Debug, Clone, Copy)]
struct Shift {
    value: f64,
    part_a: u32,
    part_b: u32,
}

impl Shift {
    fn keep_larger(slot: &mut Option<Shift>, candidate: Shift) {
        if slot.is_none_or(|s| candidate.value > s.value) {
            *slot = Some(candidate);
        }
    }
}

/// What the lines along one axis found.
#[derive(Debug, Default)]
struct AxisResult {
    /// Shift of the second solid along +axis that separates it (`a.hi - b.lo`).
    plus: Option<Shift>,
    /// Shift of the second solid along -axis that separates it (`b.hi - a.lo`).
    minus: Option<Shift>,
}

/// The triangles of one solid projected along an axis and sorted into the grid cells that
/// their bounds cover. A sample line only needs the triangles of its own cell.
struct Grid {
    /// Extent of the whole solid along the axis.
    bounds: [f64; 2],
    projected: Vec<Projected>,
    cells: Vec<Vec<u32>>,
}

/// The sample region seen along one axis: its extent in the two perpendicular coordinates.
struct Region {
    lo: [f64; 2],
    extent: [f64; 2],
}

impl Region {
    fn new(axis: usize, min: [f64; 3], max: [f64; 3]) -> Self {
        let [u, v] = perpendicular(axis);
        Self {
            lo: [min[u], min[v]],
            extent: [max[u] - min[u], max[v] - min[v]],
        }
    }

    /// The cell of coordinate `c` of perpendicular coordinate `k`, clamped to the grid.
    fn cell(&self, k: usize, c: f64) -> usize {
        let cell = ((c - self.lo[k]) / self.extent[k] * GRID as f64).floor();
        // Saturating float-to-int conversion; NaN becomes 0.
        (cell as usize).min(GRID - 1)
    }

    /// Position of line `index` in perpendicular coordinate `k`.
    fn line(&self, k: usize, index: usize) -> f64 {
        self.lo[k] + self.extent[k] * (index as f64 + OFFSETS[k]) / GRID as f64
    }

    fn grid(&self, solid: &Solid, axis: usize) -> Grid {
        let projected: Vec<Projected> = solid
            .triangles
            .iter()
            .filter_map(|t| Projected::new(t, axis))
            .collect();
        let mut cells = vec![Vec::new(); GRID * GRID];
        for (index, p) in projected.iter().enumerate() {
            let (lo, hi) = (p.min(), p.max());
            let outside = (0..2).any(|k| hi[k] < self.lo[k] || lo[k] > self.lo[k] + self.extent[k]);
            if outside {
                continue;
            }
            let id = u32::try_from(index).expect("fewer than 2^32 triangles");
            for i in self.cell(0, lo[0])..=self.cell(0, hi[0]) {
                for j in self.cell(1, lo[1])..=self.cell(1, hi[1]) {
                    cells[i * GRID + j].push(id);
                }
            }
        }
        Grid {
            bounds: [solid.min[axis], solid.max[axis]],
            projected,
            cells,
        }
    }
}

impl Grid {
    fn spans(&self, cell: usize, q: [f64; 2]) -> LineSpans {
        line_spans(
            self.cells[cell]
                .iter()
                .map(|&i| &self.projected[i as usize]),
            q,
        )
    }
}

/// A point inside both solids, found by a grid line.
#[derive(Debug, Clone, Copy)]
struct SamplePoint {
    coordinates: [f64; 3],
    /// Axis of the grid line that found the point, and the spans of both solids there.
    axis: usize,
    spans: (Span, Span),
}

/// Midpoints of the stretches inside both solids on the grid lines along `axis`. Lines that
/// are unreliable for one of the solids give no points.
fn sample_points(region: &Region, axis: usize, grids: &(Grid, Grid), out: &mut Vec<SamplePoint>) {
    let [u, v] = perpendicular(axis);
    for i in 0..GRID {
        for j in 0..GRID {
            let q = [region.line(0, i), region.line(1, j)];
            let cell = i * GRID + j;
            let (spans_a, spans_b) = (grids.0.spans(cell, q), grids.1.spans(cell, q));
            if !spans_a.reliable || !spans_b.reliable {
                continue;
            }
            for sa in &spans_a.spans {
                for sb in &spans_b.spans {
                    if let Some((lo, hi)) = shared_stretch(sa, sb, MIN_STRETCH_M) {
                        let mut coordinates = [0.0; 3];
                        coordinates[axis] = (lo + hi) / 2.0;
                        coordinates[u] = q[0];
                        coordinates[v] = q[1];
                        out.push(SamplePoint {
                            coordinates,
                            axis,
                            spans: (*sa, *sb),
                        });
                    }
                }
            }
        }
    }
}

/// The span among `spans` that contains coordinate `c`.
fn containing(spans: &LineSpans, c: f64) -> Option<Span> {
    spans.spans.iter().find(|s| s.lo <= c && c <= s.hi).copied()
}

/// The depth of `a` and `b`, which overlap in the box `min..max`; `None` if no line finds a
/// stretch inside both.
///
/// The sample points of the grid lines along all three axes form one set. At every point the
/// spans of both solids on the lines along X, Y and Z through it give the shifts in all six
/// directions; a direction without a containing span at a point adds nothing there. Where a
/// line through a point is unreliable (the surface is open there), the span is walked
/// outwards from the point instead, so every axis counts. A direction without any value is
/// left out (it is not 0).
pub(super) fn pair_depth(a: &Solid, b: &Solid, min: [f64; 3], max: [f64; 3]) -> Option<PairDepth> {
    let regions: Vec<Region> = (0..3).map(|axis| Region::new(axis, min, max)).collect();
    let grids: Vec<(Grid, Grid)> = (0..3)
        .map(|axis| (regions[axis].grid(a, axis), regions[axis].grid(b, axis)))
        .collect();
    let mut points = Vec::new();
    for axis in 0..3 {
        sample_points(&regions[axis], axis, &grids[axis], &mut points);
    }
    let mut results: Vec<AxisResult> = (0..3).map(|_| AxisResult::default()).collect();
    for point in &points {
        for axis in 0..3 {
            let (sa, sb) = if axis == point.axis {
                (Some(point.spans.0), Some(point.spans.1))
            } else {
                let [u, v] = perpendicular(axis);
                let q = [point.coordinates[u], point.coordinates[v]];
                let region = &regions[axis];
                let cell = region.cell(0, q[0]) * GRID + region.cell(1, q[1]);
                let c = point.coordinates[axis];
                let span = |grid: &Grid| {
                    let line = grid.spans(cell, q);
                    if line.reliable {
                        containing(&line, c)
                    } else {
                        Some(line.span_around(c, grid.bounds))
                    }
                };
                (span(&grids[axis].0), span(&grids[axis].1))
            };
            if let (Some(sa), Some(sb)) = (sa, sb) {
                let shift = |value| Shift {
                    value,
                    part_a: sa.start_part,
                    part_b: sb.start_part,
                };
                let result = &mut results[axis];
                Shift::keep_larger(&mut result.plus, shift(sa.hi - sb.lo));
                Shift::keep_larger(&mut result.minus, shift(sb.hi - sa.lo));
            }
        }
    }
    results
        .iter()
        .flat_map(|r| [r.plus, r.minus])
        .flatten()
        .fold(None::<Shift>, |best, s| match best {
            Some(b) if b.value <= s.value => Some(b),
            _ => Some(s),
        })
        .map(|s| PairDepth {
            depth_m: s.value,
            part_a: s.part_a,
            part_b: s.part_b,
            shifts: Shifts {
                plus: std::array::from_fn(|k| results[k].plus.map(|s| s.value)),
                minus: std::array::from_fn(|k| results[k].minus.map(|s| s.value)),
            },
        })
}
