//! Scale sanity: catalog objects have plausible real-world sizes and scale factors.

use crate::context::{ObjectKind, SceneObject, ValidationContext};
use crate::diagnostic::{Diagnostic, Severity};
use crate::validator::Validator;

/// A class of real-world objects and its plausible height range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReferenceSize {
    /// Class name, e.g. `"chair"`.
    pub class: &'static str,
    /// Lowercase words that put an object into the class.
    pub keywords: &'static [&'static str],
    /// Smallest plausible height in metres (inclusive).
    pub min_height_m: f32,
    /// Largest plausible height in metres (inclusive).
    pub max_height_m: f32,
}

const fn class(
    class: &'static str,
    keywords: &'static [&'static str],
    min_height_m: f32,
    max_height_m: f32,
) -> ReferenceSize {
    ReferenceSize {
        class,
        keywords,
        min_height_m,
        max_height_m,
    }
}

/// The reference table, most specific classes first.
pub const REFERENCE_SIZES: &[ReferenceSize] = &[
    class(
        "person",
        &["person", "character", "human", "man", "woman"],
        1.0,
        2.2,
    ),
    class("door", &["door"], 1.9, 2.6),
    class("lamp", &["lamp", "streetlight", "lantern"], 0.2, 6.0),
    class("chair", &["chair", "armchair"], 0.6, 1.3),
    class("stool", &["stool"], 0.4, 0.9),
    class("sofa", &["sofa", "couch"], 0.6, 1.1),
    class("bed", &["bed"], 0.3, 1.5),
    class("desk", &["desk"], 0.65, 0.9),
    class("bench", &["bench"], 0.35, 1.0),
    class("shelf", &["shelf", "bookcase", "bookshelf"], 0.2, 2.5),
    class("table", &["table"], 0.35, 1.2),
    class("tree", &["tree"], 1.5, 30.0),
    class("car", &["car"], 1.2, 2.2),
];

/// Smallest scale factor without an info hint (inclusive; characters are exempt).
pub const MIN_FACTOR: f32 = 0.8;

/// Largest scale factor without an info hint (inclusive; characters are exempt).
pub const MAX_FACTOR: f32 = 1.25;

const IMPLAUSIBLE_SIZE: &str = "SCALE_IMPLAUSIBLE_SIZE";
const UNUSUAL_FACTOR: &str = "SCALE_UNUSUAL_FACTOR";

/// The first class in table order with a keyword among `words`.
fn class_of_words(words: &[String]) -> Option<&'static ReferenceSize> {
    REFERENCE_SIZES
        .iter()
        .find(|r| r.keywords.iter().any(|k| words.iter().any(|w| w == k)))
}

/// The class of a catalog object: the first class in table order with a keyword among the
/// words of the name part of the catalog ID, else among the words of the tags, else
/// `person` for a character. `None` if unclassified or without catalog facts.
pub fn classify(object: &SceneObject) -> Option<&'static ReferenceSize> {
    let info = object.catalog.as_ref()?;
    let name = info
        .id
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_lowercase();
    let name_words: Vec<String> = name
        .split('_')
        .filter(|w| !w.is_empty() && !w.chars().all(|c| c.is_ascii_digit()))
        .map(str::to_owned)
        .collect();
    if let Some(found) = class_of_words(&name_words) {
        return Some(found);
    }
    let tag_words: Vec<String> = info
        .tags
        .iter()
        .flat_map(|t| t.split(|c: char| !c.is_alphanumeric()))
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    if let Some(found) = class_of_words(&tag_words) {
        return Some(found);
    }
    (object.kind == ObjectKind::Character)
        .then(|| REFERENCE_SIZES.iter().find(|r| r.class == "person"))
        .flatten()
}

/// The plural of a class name.
fn plural(class: &str) -> String {
    match class {
        "person" => "people".to_owned(),
        "bench" => "benches".to_owned(),
        "shelf" => "shelves".to_owned(),
        _ => format!("{class}s"),
    }
}

/// `height_m` with 2 decimals, or with more if the rounded text would equal a limit although
/// the height does not.
fn fmt_height(height_m: f32, limits: [f32; 2]) -> String {
    for decimals in 2..=6 {
        let text = format!("{height_m:.decimals$}");
        let rounded = text.parse::<f32>().unwrap_or(height_m);
        if limits.iter().all(|l| rounded != *l || height_m == *l) {
            return text;
        }
    }
    format!("{height_m}")
}

/// Catalog objects have plausible real-world sizes and scale factors.
#[derive(Debug, Clone, Copy, Default)]
pub struct ScaleSanity;

impl Validator for ScaleSanity {
    fn name(&self) -> &'static str {
        "scale"
    }

    fn codes(&self) -> &'static [&'static str] {
        &[IMPLAUSIBLE_SIZE, UNUSUAL_FACTOR]
    }

    fn check(&self, ctx: &ValidationContext<'_>, out: &mut Vec<Diagnostic>) {
        for object in ctx.objects() {
            let Some(info) = object.catalog.as_ref() else {
                continue;
            };
            let id = object.id.as_str();
            let scale = object.scale;
            if !scale.is_finite() {
                continue;
            }
            let is_character = object.kind == ObjectKind::Character;
            let usual = (MIN_FACTOR..=MAX_FACTOR).contains(&scale);

            if let Some(reference) = classify(object)
                && (is_character || !usual)
            {
                let own_m = info.dimensions_m[1];
                let (min_m, max_m) = (reference.min_height_m, reference.max_height_m);
                let height_m = own_m * scale;
                let fits_class = (min_m..=max_m).contains(&own_m);
                if fits_class && !(min_m..=max_m).contains(&height_m) {
                    let class = reference.class;
                    out.push(
                        Diagnostic::new(
                            IMPLAUSIBLE_SIZE,
                            Severity::Warning,
                            vec![id.to_owned()],
                            ctx.time_range(),
                            format!(
                                "{id}: {class} is {} m tall; {} are {min_m}-{max_m} m",
                                fmt_height(height_m, [min_m, max_m]),
                                plural(class),
                            ),
                            "use scale 1 (catalog assets are real-world size) or pick a different asset",
                        )
                        .with_detail("height_m", f64::from(height_m))
                        .with_detail("min_m", f64::from(min_m))
                        .with_detail("max_m", f64::from(max_m))
                        .with_detail("scale", f64::from(scale)),
                    );
                }
            }

            if !is_character && !usual {
                out.push(
                    Diagnostic::new(
                        UNUSUAL_FACTOR,
                        Severity::Info,
                        vec![id.to_owned()],
                        ctx.time_range(),
                        format!(
                            "{id}: scale {scale} is outside the usual {MIN_FACTOR}-{MAX_FACTOR}; catalog assets are already real-world size"
                        ),
                        "catalog assets are already real-world size; use scale 1 unless you need a different size",
                    )
                    .with_detail("scale", f64::from(scale)),
                );
            }
        }
    }
}
