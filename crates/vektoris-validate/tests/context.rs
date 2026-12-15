//! #25 AC4 (input checks) and AC8 (running validators).

#[expect(dead_code, reason = "context tests do not edit the scene (scene_mut)")]
mod common;

use std::collections::BTreeMap;

use common::TestScene;
use vektoris_validate::{
    Diagnostic, ObjectKind, Report, Severity, TimeRange, ValidateError, ValidationContext,
    ValidationInput, Validator, default_validators, run_validators,
};

fn one_box() -> TestScene {
    let mut ts = TestScene::new([0.0, 2.0, 10.0], [0.0, 0.5, 0.0]);
    ts.add_box(
        "table",
        ObjectKind::Prop,
        [1.0, 1.0, 1.0],
        [0.0, 0.0, 0.0],
        0.0,
    );
    ts
}

fn expect_err(input: ValidationInput<'_>) -> ValidateError {
    match ValidationContext::new(input) {
        Ok(_) => panic!("expected ValidationContext::new to reject the input"),
        Err(e) => e,
    }
}

// AC4: two objects with the same ID.
#[test]
fn duplicate_object_id_is_rejected() {
    let ts = one_box();
    let mut input = ts.input(&[]);
    let copy = input.objects[0].clone();
    input.objects.push(copy);
    assert_eq!(
        expect_err(input),
        ValidateError::DuplicateObject {
            id: "table".to_owned()
        }
    );
}

// AC4: a required subject that is not an object.
#[test]
fn unknown_required_subject_is_rejected() {
    let ts = one_box();
    assert_eq!(
        expect_err(ts.input(&["table", "ghost"])),
        ValidateError::UnknownSubject {
            id: "ghost".to_owned()
        }
    );
}

// AC4: width or height 0.
#[test]
fn zero_output_size_is_rejected() {
    let ts = one_box();
    for size in [[0, 720], [1280, 0], [0, 0]] {
        let mut input = ts.input(&[]);
        input.output_px = size;
        assert_eq!(
            expect_err(input),
            ValidateError::InvalidOutputSize {
                width_px: size[0],
                height_px: size[1]
            },
            "output {size:?}"
        );
    }
}

// AC4: from_s >= to_s.
#[test]
fn empty_or_reversed_time_range_is_rejected() {
    let ts = one_box();
    for (from_s, to_s) in [(1.0, 1.0), (2.0, 1.0)] {
        let mut input = ts.input(&[]);
        input.time_range = TimeRange { from_s, to_s };
        assert_eq!(
            expect_err(input),
            ValidateError::InvalidTimeRange { from_s, to_s },
            "[{from_s}, {to_s})"
        );
    }
}

// AC4: a non-finite bound.
#[test]
fn non_finite_time_range_is_rejected() {
    let ts = one_box();
    for (from_s, to_s) in [
        (f64::NAN, 1.0),
        (0.0, f64::NAN),
        (0.0, f64::INFINITY),
        (f64::NEG_INFINITY, 1.0),
    ] {
        let mut input = ts.input(&[]);
        input.time_range = TimeRange { from_s, to_s };
        let err = expect_err(input);
        assert!(
            matches!(err, ValidateError::InvalidTimeRange { .. }),
            "[{from_s}, {to_s}) gave {err:?}"
        );
    }
}

// AC4: a valid input gives objects() sorted by ID; accessors return the input.
#[test]
fn valid_input_sorts_objects_by_id() {
    let mut ts = TestScene::new([0.0, 5.0, 12.0], [0.0, 0.0, 0.0]);
    ts.add_box(
        "zeta",
        ObjectKind::Prop,
        [1.0, 1.0, 1.0],
        [0.0, 0.0, 0.0],
        0.0,
    );
    ts.add_room("alpha", [4.0, 2.5, 3.0], [0.0, 0.0, 0.0]);
    ts.add_ground("mid", [10.0, 10.0]);
    ts.add_box(
        "beta",
        ObjectKind::Primitive,
        [0.5, 0.5, 0.5],
        [1.0, 0.0, 0.0],
        0.0,
    );
    let ctx = ValidationContext::new(ts.input(&["zeta"])).expect("valid input");

    let ids: Vec<&str> = ctx.objects().iter().map(|o| o.id.as_str()).collect();
    assert_eq!(ids, ["alpha", "beta", "mid", "zeta"]);
    let world_ids: Vec<&str> = ctx
        .world()
        .objects()
        .iter()
        .map(|o| o.id.as_str())
        .collect();
    assert_eq!(world_ids, ["alpha", "beta", "mid", "zeta"]);

    assert_eq!(ctx.object("mid").map(|o| o.kind), Some(ObjectKind::Ground));
    assert_eq!(ctx.object("alpha").map(|o| o.kind), Some(ObjectKind::Room));
    assert!(ctx.object("ghost").is_none());
    assert_eq!(ctx.required_in_frame(), ["zeta".to_owned()]);
    assert_eq!(ctx.output_px(), [1280, 720]);
    assert_eq!(
        ctx.time_range(),
        TimeRange {
            from_s: 0.0,
            to_s: 2.0
        }
    );
    // box + 5 room parts + ground + box
    assert_eq!(ctx.scene().draw_list().len(), 8);
}

fn d(from_s: f64, severity: Severity, code: &'static str, object: &str) -> Diagnostic {
    Diagnostic {
        code,
        severity,
        objects: vec![object.to_owned()],
        time_range: TimeRange { from_s, to_s: 2.0 },
        message: format!("{code} on {object}"),
        fix: "change the shot.".to_owned(),
        details: BTreeMap::new(),
    }
}

/// Pushes a warning at 1.0 s, then an error at 0.0 s (unsorted).
struct First;

impl Validator for First {
    fn name(&self) -> &'static str {
        "first"
    }
    fn codes(&self) -> &'static [&'static str] {
        &["FIRST_LATE", "FIRST_EARLY"]
    }
    fn check(&self, ctx: &ValidationContext<'_>, out: &mut Vec<Diagnostic>) {
        let id = &ctx.objects()[0].id;
        out.push(d(1.0, Severity::Warning, "FIRST_LATE", id));
        out.push(d(0.0, Severity::Error, "FIRST_EARLY", id));
    }
}

/// Pushes an info at 0.0 s, then an error at 0.5 s and an error at 0.0 s (unsorted).
struct Second;

impl Validator for Second {
    fn name(&self) -> &'static str {
        "second"
    }
    fn codes(&self) -> &'static [&'static str] {
        &["SECOND_INFO", "SECOND_MID", "A_SECOND_EARLY"]
    }
    fn check(&self, ctx: &ValidationContext<'_>, out: &mut Vec<Diagnostic>) {
        let id = &ctx.objects()[0].id;
        out.push(d(0.0, Severity::Info, "SECOND_INFO", id));
        out.push(d(0.5, Severity::Error, "SECOND_MID", id));
        out.push(d(0.0, Severity::Error, "A_SECOND_EARLY", id));
    }
}

// AC8: two validators pushing unsorted diagnostics give one sorted report with all.
#[test]
fn run_validators_merges_and_sorts_all_diagnostics() {
    let ts = one_box();
    let ctx = ValidationContext::new(ts.input(&["table"])).expect("valid input");
    let validators: Vec<Box<dyn Validator>> = vec![Box::new(First), Box::new(Second)];
    let report = run_validators(&ctx, &validators);

    // Hand-sorted: from_s, then severity, then code.
    let expected = vec![
        d(0.0, Severity::Error, "A_SECOND_EARLY", "table"),
        d(0.0, Severity::Error, "FIRST_EARLY", "table"),
        d(0.0, Severity::Info, "SECOND_INFO", "table"),
        d(0.5, Severity::Error, "SECOND_MID", "table"),
        d(1.0, Severity::Warning, "FIRST_LATE", "table"),
    ];
    assert_eq!(report.diagnostics(), expected.as_slice());

    // Validator order does not matter either.
    let reversed: Vec<Box<dyn Validator>> = vec![Box::new(Second), Box::new(First)];
    assert_eq!(run_validators(&ctx, &reversed), report);
}

// AC8: the registry is empty in this issue, and running it gives an empty report.
#[test]
fn default_validators_are_empty_and_give_an_empty_report() {
    assert!(default_validators().is_empty());
    let ts = one_box();
    let ctx = ValidationContext::new(ts.input(&[])).expect("valid input");
    let report = run_validators(&ctx, &default_validators());
    assert!(report.diagnostics().is_empty());
    assert_eq!(report, Report::default());
}
