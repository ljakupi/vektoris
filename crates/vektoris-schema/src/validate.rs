//! Semantic validation of parsed shots: stable error codes with field paths and fixes.

use std::collections::BTreeSet;
use std::path::Path;
use std::str::FromStr;

use serde::Serialize;

use vektoris_core::{
    color::Srgb8,
    id::ObjectId,
    time::{FrameRate, SUPPORTED_FPS},
};

use crate::camera::LookAt;
use crate::error::SchemaError;
use crate::lighting::LightSpec;
use crate::parse::{parse_json, parse_path, parse_ron};
use crate::set::{GeneratorKind, Opening, OpeningKind, PrimitiveKind, SetEntry, Wall};
use crate::shot::Shot;
use crate::valid_shot::ValidShot;

/// One semantic problem in a shot file.
///
/// Issues are ordered by `path`, then `code` (the derived order).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct SchemaIssue {
    /// Field path, for example `set[1].size_m`; the entry path (for example `set[1]`)
    /// for problems that involve several fields of one entry.
    pub path: String,
    /// Stable error code in `SCREAMING_SNAKE_CASE`, for example `DUPLICATE_ID`.
    pub code: &'static str,
    /// What is wrong.
    pub message: String,
    /// How to fix it.
    pub fix: String,
}

/// Checks a parsed shot against the semantic rules and collects every problem.
///
/// # Errors
/// All issues found, sorted by path then code.
pub fn validate(shot: &Shot) -> Result<ValidShot, Vec<SchemaIssue>> {
    let mut v = Validator { issues: Vec::new() };
    let timing = v.header(shot);
    v.output(shot);
    let ids = v.entries(shot);
    v.camera(shot, &ids);
    v.frame_subjects(shot, &ids);
    v.lighting(shot);
    if let Some(bg) = &shot.background {
        v.color("background", bg);
    }
    let mut issues = v.issues;
    issues.sort();
    match (issues.is_empty(), timing) {
        (true, Some((frame_rate, frame_count, shot_id))) => Ok(ValidShot {
            shot: shot.clone(),
            frame_rate,
            frame_count,
            shot_id,
        }),
        _ => Err(issues),
    }
}

struct Validator {
    issues: Vec<SchemaIssue>,
}

impl Validator {
    fn add(&mut self, path: &str, code: &'static str, message: String, fix: &str) {
        self.issues.push(SchemaIssue {
            path: path.to_owned(),
            code,
            message,
            fix: fix.to_owned(),
        });
    }

    /// Reports `NON_FINITE_NUMBER` at `path` when any value is NaN or infinite.
    fn finite(&mut self, path: &str, values: &[f64]) -> bool {
        if values.iter().all(|v| v.is_finite()) {
            return true;
        }
        self.add(
            path,
            "NON_FINITE_NUMBER",
            format!("{path} contains a NaN or infinite number"),
            "use finite numbers only",
        );
        false
    }

    fn finite_f32(&mut self, path: &str, values: &[f32]) -> bool {
        let wide: Vec<f64> = values.iter().map(|v| f64::from(*v)).collect();
        self.finite(path, &wide)
    }

    fn color(&mut self, path: &str, value: &str) {
        if Srgb8::from_str(value).is_err() {
            self.add(
                path,
                "INVALID_COLOR",
                format!("{value:?} is not a valid colour"),
                "write colours as \"#rrggbb\" with six hexadecimal digits, for example \"#9aa4ad\"",
            );
        }
    }

    fn id(&mut self, path: &str, value: &str) -> Option<ObjectId> {
        match ObjectId::new(value) {
            Ok(id) => Some(id),
            Err(e) => {
                self.add(
                    path,
                    "INVALID_ID",
                    e.to_string(),
                    "use a snake_case ID: lowercase letters, digits and single underscores, starting with a letter, at most 64 characters",
                );
                None
            }
        }
    }

    fn rotation(&mut self, path: &str, yaw: Option<f32>, rot: Option<[f32; 3]>) {
        if let Some(y) = yaw {
            self.finite_f32(&format!("{path}.yaw_deg"), &[y]);
        }
        if let Some(r) = rot {
            self.finite_f32(&format!("{path}.rotation_deg"), &r);
        }
        if yaw.is_some() && rot.is_some() {
            self.add(
                path,
                "CONFLICTING_ROTATION",
                "yaw_deg and rotation_deg are both set".to_owned(),
                "remove one of them: yaw_deg for a turn about +Y, rotation_deg for a full rotation",
            );
        }
    }

    fn scale(&mut self, path: &str, scale: f32) {
        let p = format!("{path}.scale");
        if self.finite_f32(&p, &[scale]) && scale <= 0.0 {
            self.add(
                &p,
                "INVALID_SCALE",
                format!("scale must be greater than 0, got {scale}"),
                "use a positive scale factor, for example 1.0",
            );
        }
    }

    fn header(&mut self, shot: &Shot) -> Option<(FrameRate, u32, ObjectId)> {
        if shot.format_version != 1 {
            self.add(
                "format_version",
                "UNSUPPORTED_FORMAT_VERSION",
                format!("format_version {} is not supported", shot.format_version),
                "set format_version to 1 or remove the field",
            );
        }
        let shot_id = self.id("shot", &shot.shot);
        let rate = match FrameRate::new(shot.fps) {
            Ok(rate) => Some(rate),
            Err(_) => {
                let list: Vec<String> = SUPPORTED_FPS.iter().map(u32::to_string).collect();
                self.add(
                    "fps",
                    "UNSUPPORTED_FPS",
                    format!("{} fps is not supported", shot.fps),
                    &format!("use one of the supported frame rates: {}", list.join(", ")),
                );
                None
            }
        };
        let mut frames = None;
        let finite = self.finite("duration_s", &[shot.duration_s]);
        if finite && shot.duration_s <= 0.0 {
            self.add(
                "duration_s",
                "NON_POSITIVE_DURATION",
                format!("duration_s must be positive, got {}", shot.duration_s),
                "use a duration greater than 0, for example 2.0",
            );
        } else if finite && let Some(rate) = rate {
            {
                if shot.duration_s * f64::from(shot.fps) > f64::from(u32::MAX) {
                    self.add(
                        "duration_s",
                        "DURATION_TOO_LONG",
                        format!(
                            "duration {} s at {} fps exceeds the maximum frame count",
                            shot.duration_s, shot.fps
                        ),
                        "shorten the shot so that duration_s × fps is below 4294967295 frames",
                    );
                } else {
                    match rate.frame_count(shot.duration_s) {
                        Ok(n) => frames = Some(n),
                        Err(_) => {
                            self.add(
                                "duration_s",
                                "FRACTIONAL_FRAME_COUNT",
                                format!(
                                    "duration {} s at {} fps is not a whole number of frames",
                                    shot.duration_s, shot.fps
                                ),
                                "choose a duration that is a multiple of 1/fps, for example frames / fps",
                            );
                        }
                    }
                }
            }
        }
        Some((rate?, frames?, shot_id?))
    }

    fn output(&mut self, shot: &Shot) {
        for (name, value) in [
            ("width_px", shot.output.width_px),
            ("height_px", shot.output.height_px),
        ] {
            if value == 0 || value > 8192 {
                self.add(
                    &format!("output.{name}"),
                    "INVALID_OUTPUT_SIZE",
                    format!("{name} must be between 1 and 8192, got {value}"),
                    "use a size from 1 to 8192 pixels",
                );
            }
        }
    }

    /// Validates set and cast entries; returns every ID used (one namespace).
    fn entries(&mut self, shot: &Shot) -> BTreeSet<String> {
        let mut seen = BTreeSet::new();
        for (i, e) in shot.set.iter().enumerate() {
            self.unique(&mut seen, &format!("set[{i}].id"), &e.id);
            self.set_entry(i, e);
        }
        for (i, e) in shot.cast.iter().enumerate() {
            self.unique(&mut seen, &format!("cast[{i}].id"), &e.id);
            let path = format!("cast[{i}]");
            self.finite_f32(&format!("{path}.position_m"), &e.position_m);
            self.rotation(&path, e.yaw_deg, e.rotation_deg);
            self.scale(&path, e.scale);
        }
        seen
    }

    fn unique(&mut self, seen: &mut BTreeSet<String>, path: &str, id: &str) {
        self.id(path, id);
        if !seen.insert(id.to_owned()) {
            self.add(
                path,
                "DUPLICATE_ID",
                format!("ID {id:?} is used more than once"),
                "give every set and cast entry its own unique ID",
            );
        }
    }

    fn set_entry(&mut self, i: usize, e: &SetEntry) {
        let path = format!("set[{i}]");
        self.finite_f32(&format!("{path}.position_m"), &e.position_m);
        self.rotation(&path, e.yaw_deg, e.rotation_deg);
        self.scale(&path, e.scale);
        if let Some(c) = &e.color {
            self.color(&format!("{path}.color"), c);
        }
        let sources = usize::from(e.asset.is_some())
            + usize::from(e.primitive.is_some())
            + usize::from(e.generator.is_some());
        if sources != 1 {
            self.add(
                &path,
                "SET_SOURCE_COUNT",
                format!(
                    "exactly one of asset, primitive or generator is required, found {sources}"
                ),
                "keep exactly one of asset, primitive or generator",
            );
            return;
        }
        let is_room = e.generator == Some(GeneratorKind::Room);
        if !e.openings.is_empty() && !is_room {
            self.add(
                &format!("{path}.openings"),
                "UNEXPECTED_FIELD_FOR_SOURCE",
                "openings are only allowed on the room generator".to_owned(),
                "remove openings or use generator: \"room\"",
            );
        }
        if e.asset.is_some() {
            if e.color.is_some() {
                self.add(
                    &format!("{path}.color"),
                    "UNEXPECTED_FIELD_FOR_SOURCE",
                    "color is not allowed on an asset source".to_owned(),
                    "remove color; assets keep their own materials",
                );
            }
            return;
        }
        let valid_size = self.entry_size(&path, e);
        if is_room {
            for (j, o) in e.openings.iter().enumerate() {
                self.opening(&format!("{path}.openings[{j}]"), o, valid_size);
            }
        }
    }

    /// Checks `size_m`; returns it when present, finite and valid for the source.
    fn entry_size(&mut self, path: &str, e: &SetEntry) -> Option<[f32; 3]> {
        let size_path = format!("{path}.size_m");
        let Some(size) = e.size_m else {
            self.add(
                &size_path,
                "MISSING_SIZE",
                "primitives and generators need size_m".to_owned(),
                "add size_m: [x, y, z] in metres",
            );
            return None;
        };
        if !self.finite_f32(&size_path, &size) {
            return None;
        }
        let flat =
            e.primitive == Some(PrimitiveKind::Plane) || e.generator == Some(GeneratorKind::Ground);
        let valid = if flat {
            size[0] > 0.0 && size[1] == 0.0 && size[2] > 0.0
        } else {
            size.iter().all(|v| *v > 0.0)
        };
        if !valid {
            let (message, fix) = if flat {
                (
                    format!("size_m {size:?} is invalid for a flat shape"),
                    "use size_m [x, 0, z] with x and z greater than 0",
                )
            } else {
                (
                    format!("every size_m component must be greater than 0, got {size:?}"),
                    "use positive sizes in metres",
                )
            };
            self.add(&size_path, "INVALID_SIZE", message, fix);
        }
        valid.then_some(size)
    }

    fn opening(&mut self, path: &str, o: &Opening, size: Option<[f32; 3]>) {
        let sill = o.sill_m.unwrap_or(match o.kind {
            OpeningKind::Door => 0.0,
            OpeningKind::Window => 0.9,
        });
        let fields = [
            ("offset_m", o.offset_m),
            ("width_m", o.width_m),
            ("height_m", o.height_m),
            ("sill_m", sill),
        ];
        let mut all_finite = true;
        for (name, value) in fields {
            all_finite &= self.finite_f32(&format!("{path}.{name}"), &[value]);
        }
        let Some(size) = size.filter(|_| all_finite) else {
            return;
        };
        let length = match o.wall {
            Wall::North | Wall::South => size[0],
            Wall::East | Wall::West => size[2],
        };
        let half = f64::from(o.width_m) / 2.0;
        let offset = f64::from(o.offset_m);
        let half_len = f64::from(length) / 2.0;
        let fits = o.width_m > 0.0
            && o.height_m > 0.0
            && offset - half >= -half_len
            && offset + half <= half_len
            && sill >= 0.0
            && f64::from(sill) + f64::from(o.height_m) <= f64::from(size[1]);
        if !fits {
            self.add(
                path,
                "OPENING_OUTSIDE_WALL",
                format!(
                    "opening (offset {} m, width {} m, sill {} m, height {} m) does not fit the {:?} wall ({} m long, {} m high)",
                    o.offset_m, o.width_m, sill, o.height_m, o.wall, length, size[1]
                ),
                "use width_m and height_m > 0, reduce them, move offset_m toward the wall centre or lower sill_m so the opening lies within the wall",
            );
        }
    }

    fn frame_subjects(&mut self, shot: &Shot, ids: &BTreeSet<String>) {
        let mut seen = BTreeSet::new();
        for (i, id) in shot.require_in_frame.iter().enumerate() {
            let path = format!("require_in_frame[{i}]");
            if !ids.contains(id) {
                self.add(
                    &path,
                    "UNKNOWN_FRAME_SUBJECT",
                    format!("require_in_frame names {id:?}, which is not a set or cast ID"),
                    "use the ID of an existing set or cast entry",
                );
            } else if !seen.insert(id.as_str()) {
                self.add(
                    &path,
                    "DUPLICATE_FRAME_SUBJECT",
                    format!("subject {id:?} is listed more than once"),
                    "list each subject once",
                );
            }
        }
    }

    fn camera(&mut self, shot: &Shot, ids: &BTreeSet<String>) {
        let c = &shot.camera;
        self.finite_f32("camera.position_m", &c.position_m);
        match &c.look_at {
            LookAt::Point(p) => {
                self.finite_f32("camera.look_at", p);
            }
            LookAt::Object(id) => {
                if !ids.contains(id) {
                    self.add(
                        "camera.look_at",
                        "UNKNOWN_LOOK_AT_TARGET",
                        format!("look_at names {id:?}, which is not a set or cast ID"),
                        "use the ID of an existing set or cast entry, or a point [x, y, z]",
                    );
                }
            }
        }
        for (name, value) in [
            ("aperture_f", c.aperture_f),
            ("focus_distance_m", c.focus_distance_m),
        ] {
            if let Some(v) = value {
                self.finite_f32(&format!("camera.{name}"), &[v]);
            }
        }
        let focal_ok = self.finite_f32("camera.focal_length_mm", &[c.focal_length_mm]);
        let sensor_ok = self.finite_f32("camera.sensor_mm", &c.sensor_mm);
        let near_ok = self.finite_f32("camera.near_m", &[c.near_m]);
        let far_ok = self.finite_f32("camera.far_m", &[c.far_m]);
        let lens = |path: &str, bad: bool, message: String, fix: &str, v: &mut Self| {
            if bad {
                v.add(path, "INVALID_LENS", message, fix);
            }
        };
        let mut near_valid = near_ok;
        let mut far_valid = far_ok;
        if focal_ok {
            lens(
                "camera.focal_length_mm",
                c.focal_length_mm <= 0.0,
                format!(
                    "focal_length_mm must be greater than 0, got {}",
                    c.focal_length_mm
                ),
                "use a positive focal length in millimetres, for example 35",
                self,
            );
        }
        if sensor_ok {
            lens(
                "camera.sensor_mm",
                c.sensor_mm.iter().any(|v| *v <= 0.0),
                format!(
                    "sensor_mm must be positive in both dimensions, got {:?}",
                    c.sensor_mm
                ),
                "use a sensor size such as [36, 24]",
                self,
            );
        }
        if near_ok {
            near_valid = c.near_m > 0.0;
            lens(
                "camera.near_m",
                !near_valid,
                format!("near_m must be greater than 0, got {}", c.near_m),
                "use a positive near distance in metres, for example 0.05",
                self,
            );
        }
        if far_ok {
            far_valid = c.far_m > 0.0;
            lens(
                "camera.far_m",
                !far_valid,
                format!("far_m must be greater than 0, got {}", c.far_m),
                "use a positive far distance in metres, for example 500",
                self,
            );
        }
        if near_valid && far_valid {
            lens(
                "camera.near_m",
                c.near_m >= c.far_m,
                format!(
                    "near_m ({}) must be less than far_m ({})",
                    c.near_m, c.far_m
                ),
                "make near_m smaller than far_m",
                self,
            );
        }
    }

    fn lighting(&mut self, shot: &Shot) {
        let Some(l) = &shot.lighting else { return };
        if let Some(a) = &l.ambient {
            self.color("lighting.ambient.color", &a.color);
            self.finite_f32("lighting.ambient.intensity", &[a.intensity]);
        }
        for (i, light) in l.lights.iter().enumerate() {
            let LightSpec::Directional {
                direction,
                color,
                intensity,
            } = light;
            let path = format!("lighting.lights[{i}]");
            self.color(&format!("{path}.color"), color);
            self.finite_f32(&format!("{path}.intensity"), &[*intensity]);
            let dp = format!("{path}.direction");
            if self.finite_f32(&dp, direction) {
                let len = direction
                    .iter()
                    .map(|v| f64::from(*v).powi(2))
                    .sum::<f64>()
                    .sqrt();
                if len <= 1e-6 {
                    self.add(
                        &dp,
                        "ZERO_LIGHT_DIRECTION",
                        "light direction has zero length".to_owned(),
                        "use a non-zero direction such as [-0.4, -1.0, -0.3]",
                    );
                }
            }
        }
    }
}

/// Error from loading a shot: parsing or semantic validation failed.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    /// The text could not be parsed into a shot.
    #[error(transparent)]
    Schema(#[from] SchemaError),
    /// The shot parsed but violates semantic rules.
    #[error("shot has {} schema issue(s)", .0.len())]
    Invalid(Vec<SchemaIssue>),
}

/// Parses JSON text and validates the shot.
///
/// # Errors
/// [`LoadError::Schema`] for parse errors, [`LoadError::Invalid`] for semantic issues.
pub fn load_json(text: &str) -> Result<ValidShot, LoadError> {
    validate(&parse_json(text)?).map_err(LoadError::Invalid)
}

/// Parses RON text and validates the shot.
///
/// # Errors
/// [`LoadError::Schema`] for parse errors, [`LoadError::Invalid`] for semantic issues.
pub fn load_ron(text: &str) -> Result<ValidShot, LoadError> {
    validate(&parse_ron(text)?).map_err(LoadError::Invalid)
}

/// Reads a `.json` or `.ron` shot file, parses and validates it.
///
/// # Errors
/// [`LoadError::Schema`] for read, extension or parse errors, [`LoadError::Invalid`] for
/// semantic issues.
pub fn load_path(path: &Path) -> Result<ValidShot, LoadError> {
    validate(&parse_path(path)?).map_err(LoadError::Invalid)
}
