//! Golden-image comparison with tolerance.
//!
//! References are PNG files named `<name>.png` in a reference directory
//! (`tests/golden/` in the workspace). A comparison counts a pixel as *differing*
//! when any RGBA channel differs by more than [`Tolerance::channel_delta`]; the check
//! passes when the share of differing pixels is at most
//! [`Tolerance::max_differing_fraction`].
//!
//! On a missing or mismatching reference, the candidate image (and, for a mismatch,
//! a diff image) is written to the candidate directory for human review. References
//! are only ever created by `scripts/approve-golden.sh`, never by tests.

use std::fmt;
use std::path::{Path, PathBuf};

use image::{Rgba, RgbaImage};

use crate::paths;

/// How much two images may differ and still count as equal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tolerance {
    /// Largest per-channel absolute difference (0–255) that still counts as equal.
    pub channel_delta: u8,
    /// Largest share of differing pixels (0.0–1.0) that still passes.
    pub max_differing_fraction: f64,
}

impl Tolerance {
    /// Byte-identical images only.
    pub const EXACT: Self = Self {
        channel_delta: 0,
        max_differing_fraction: 0.0,
    };

    /// Default for renders on the reference machine: absorbs rasterisation and
    /// shading rounding noise, but catches any visible change in shape or colour.
    pub const RENDER: Self = Self {
        channel_delta: 2,
        max_differing_fraction: 0.001,
    };
}

/// Result of comparing two images of equal size.
#[derive(Debug, Clone)]
pub struct Comparison {
    /// Pixels where at least one channel differs by more than the tolerance.
    pub differing_pixels: u64,
    /// Total pixel count.
    pub total_pixels: u64,
    /// Largest per-channel difference found anywhere in the image.
    pub max_channel_delta: u8,
    /// Visualisation: differing pixels in red, others as a dimmed grey of the expected image.
    pub diff_image: RgbaImage,
}

impl Comparison {
    /// Share of differing pixels, 0.0–1.0.
    pub fn differing_fraction(&self) -> f64 {
        if self.total_pixels == 0 {
            0.0
        } else {
            self.differing_pixels as f64 / self.total_pixels as f64
        }
    }

    /// Whether the comparison is within `tolerance`.
    pub fn passes(&self, tolerance: Tolerance) -> bool {
        self.differing_fraction() <= tolerance.max_differing_fraction
    }
}

/// Compare `actual` against `expected`. Returns `None` when the dimensions differ.
pub fn compare(
    expected: &RgbaImage,
    actual: &RgbaImage,
    tolerance: Tolerance,
) -> Option<Comparison> {
    if expected.dimensions() != actual.dimensions() {
        return None;
    }
    let (width, height) = expected.dimensions();
    let mut diff_image = RgbaImage::new(width, height);
    let mut differing_pixels = 0_u64;
    let mut max_channel_delta = 0_u8;
    for ((e, a), d) in expected
        .pixels()
        .zip(actual.pixels())
        .zip(diff_image.pixels_mut())
    {
        let delta =
            e.0.iter()
                .zip(a.0.iter())
                .map(|(x, y)| x.abs_diff(*y))
                .max()
                .unwrap_or(0);
        max_channel_delta = max_channel_delta.max(delta);
        if delta > tolerance.channel_delta {
            differing_pixels += 1;
            *d = Rgba([255, 0, 0, 255]);
        } else {
            let luma = (u16::from(e.0[0]) + u16::from(e.0[1]) + u16::from(e.0[2])) / 3;
            let dim = u8::try_from(luma / 3).unwrap_or(u8::MAX);
            *d = Rgba([dim, dim, dim, 255]);
        }
    }
    Some(Comparison {
        differing_pixels,
        total_pixels: u64::from(width) * u64::from(height),
        max_channel_delta,
        diff_image,
    })
}

/// Why a golden check failed.
#[derive(Debug)]
pub enum GoldenFailure {
    /// The name is not a valid reference name.
    InvalidName(String),
    /// No reference exists yet. The candidate was written for review.
    Missing {
        /// Golden name.
        name: String,
        /// Where the candidate image was written.
        candidate: PathBuf,
    },
    /// The reference and the actual image have different sizes.
    SizeMismatch {
        /// Golden name.
        name: String,
        /// Reference dimensions.
        expected: (u32, u32),
        /// Actual dimensions.
        actual: (u32, u32),
        /// Where the candidate image was written.
        candidate: PathBuf,
    },
    /// The images differ beyond the tolerance.
    Mismatch {
        /// Golden name.
        name: String,
        /// Share of differing pixels.
        differing_fraction: f64,
        /// Largest channel difference.
        max_channel_delta: u8,
        /// Tolerance used.
        tolerance: Tolerance,
        /// Where the candidate image was written.
        candidate: PathBuf,
        /// Where the diff image was written.
        diff: PathBuf,
    },
    /// Reading or writing an image failed.
    Io(String),
}

impl fmt::Display for GoldenFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const REVIEW: &str = "A human must review the candidate and approve it with \
             `scripts/approve-golden.sh <name>`; agents must never approve references.";
        match self {
            Self::InvalidName(name) => write!(
                f,
                "invalid golden name {name:?}: use lowercase a-z, 0-9, '_', '-' and '/' separators"
            ),
            Self::Missing { name, candidate } => write!(
                f,
                "GOLDEN MISSING `{name}`: no reference yet. Candidate written to {}. {REVIEW}",
                candidate.display()
            ),
            Self::SizeMismatch {
                name,
                expected,
                actual,
                candidate,
            } => write!(
                f,
                "GOLDEN SIZE MISMATCH `{name}`: reference {}x{}, actual {}x{}. Candidate written to {}. {REVIEW}",
                expected.0,
                expected.1,
                actual.0,
                actual.1,
                candidate.display()
            ),
            Self::Mismatch {
                name,
                differing_fraction,
                max_channel_delta,
                tolerance,
                candidate,
                diff,
            } => write!(
                f,
                "GOLDEN MISMATCH `{name}`: {:.4}% of pixels differ by more than {} \
                 (allowed {:.4}%), max channel delta {max_channel_delta}. Candidate: {}, diff: {}. {REVIEW}",
                differing_fraction * 100.0,
                tolerance.channel_delta,
                tolerance.max_differing_fraction * 100.0,
                candidate.display(),
                diff.display()
            ),
            Self::Io(msg) => write!(f, "golden image I/O error: {msg}"),
        }
    }
}

impl std::error::Error for GoldenFailure {}

/// Where references are read from and candidates are written to.
#[derive(Debug, Clone)]
pub struct GoldenStore {
    reference_dir: PathBuf,
    candidate_dir: PathBuf,
}

impl GoldenStore {
    /// A store with explicit directories (used by the testkit's own tests).
    pub fn new(reference_dir: impl Into<PathBuf>, candidate_dir: impl Into<PathBuf>) -> Self {
        Self {
            reference_dir: reference_dir.into(),
            candidate_dir: candidate_dir.into(),
        }
    }

    /// The workspace store: references in `tests/golden/`, candidates in
    /// `<target>/golden-candidates/`.
    pub fn workspace() -> Self {
        Self::new(
            paths::workspace_root().join("tests").join("golden"),
            paths::target_dir().join("golden-candidates"),
        )
    }

    /// Path of the reference image for `name`.
    pub fn reference_path(&self, name: &str) -> PathBuf {
        self.reference_dir.join(format!("{name}.png"))
    }

    /// Path of the candidate image for `name`.
    pub fn candidate_path(&self, name: &str) -> PathBuf {
        self.candidate_dir.join(format!("{name}.png"))
    }

    /// Path of the diff image for `name`.
    pub fn diff_path(&self, name: &str) -> PathBuf {
        self.candidate_dir.join(format!("{name}.diff.png"))
    }

    /// Compare `actual` with the reference for `name`.
    ///
    /// On success any stale candidate for `name` is removed. On failure the
    /// candidate (and diff) is written for review. The reference is never written.
    pub fn check(
        &self,
        name: &str,
        actual: &RgbaImage,
        tolerance: Tolerance,
    ) -> Result<(), GoldenFailure> {
        if !is_valid_name(name) {
            return Err(GoldenFailure::InvalidName(name.to_owned()));
        }
        let reference_path = self.reference_path(name);
        if !reference_path.exists() {
            let candidate = self.write_candidate(name, actual)?;
            return Err(GoldenFailure::Missing {
                name: name.to_owned(),
                candidate,
            });
        }
        let expected = image::open(&reference_path)
            .map_err(|e| GoldenFailure::Io(format!("{}: {e}", reference_path.display())))?
            .to_rgba8();
        let Some(comparison) = compare(&expected, actual, tolerance) else {
            let candidate = self.write_candidate(name, actual)?;
            return Err(GoldenFailure::SizeMismatch {
                name: name.to_owned(),
                expected: expected.dimensions(),
                actual: actual.dimensions(),
                candidate,
            });
        };
        if comparison.passes(tolerance) {
            for stale in [self.candidate_path(name), self.diff_path(name)] {
                if stale.exists() {
                    std::fs::remove_file(&stale)
                        .map_err(|e| GoldenFailure::Io(format!("{}: {e}", stale.display())))?;
                }
            }
            return Ok(());
        }
        let candidate = self.write_candidate(name, actual)?;
        let diff = self.diff_path(name);
        save(&comparison.diff_image, &diff)?;
        Err(GoldenFailure::Mismatch {
            name: name.to_owned(),
            differing_fraction: comparison.differing_fraction(),
            max_channel_delta: comparison.max_channel_delta,
            tolerance,
            candidate,
            diff,
        })
    }

    fn write_candidate(&self, name: &str, actual: &RgbaImage) -> Result<PathBuf, GoldenFailure> {
        let path = self.candidate_path(name);
        save(actual, &path)?;
        Ok(path)
    }
}

fn save(image: &RgbaImage, path: &Path) -> Result<(), GoldenFailure> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| GoldenFailure::Io(format!("{}: {e}", parent.display())))?;
    }
    image
        .save(path)
        .map_err(|e| GoldenFailure::Io(format!("{}: {e}", path.display())))
}

/// Reference names: non-empty `/`-separated segments of lowercase ASCII letters,
/// digits, `_` and `-`, for example `phase1/flat_cube`.
fn is_valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.split('/').all(|segment| {
            !segment.is_empty()
                && segment
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
        })
}

/// Environment variable that switches golden assertions into *record-pending* mode.
///
/// Only the `implement-issue` orchestrator sets it (`VEKTORIS_GOLDEN_PENDING=record`), to
/// check that everything except not-yet-approved golden images passes. In that mode a
/// missing or mismatching reference writes its candidate and does **not** fail the test;
/// pending candidates are then listed with `scripts/approve-golden.sh --list`. Agents in
/// the TDD roles are blocked from setting it, and the final gate before a merge never
/// sets it.
pub const PENDING_ENV: &str = "VEKTORIS_GOLDEN_PENDING";

/// Decide whether a golden check result fails the test.
///
/// Returns `Err(message)` when the test must fail. In record-pending mode, failures that
/// a human must review (missing, size mismatch, mismatch) are tolerated; invalid names and
/// I/O errors still fail.
pub fn golden_verdict(
    result: Result<(), GoldenFailure>,
    record_pending: bool,
) -> Result<(), String> {
    match result {
        Ok(()) => Ok(()),
        Err(
            GoldenFailure::Missing { .. }
            | GoldenFailure::SizeMismatch { .. }
            | GoldenFailure::Mismatch { .. },
        ) if record_pending => Ok(()),
        Err(failure) => Err(failure.to_string()),
    }
}

/// Assert that `actual` matches the workspace golden reference `name`
/// (`tests/golden/<name>.png`) within `tolerance`. Panics with review instructions otherwise
/// (see [`PENDING_ENV`] for the orchestrator-only record-pending mode).
#[track_caller]
pub fn assert_golden(name: &str, actual: &RgbaImage, tolerance: Tolerance) {
    let record_pending = std::env::var(PENDING_ENV).is_ok_and(|v| v == "record");
    let result = GoldenStore::workspace().check(name, actual, tolerance);
    if let Err(message) = golden_verdict(result, record_pending) {
        panic!("{message}");
    }
}

#[cfg(test)]
mod tests;
