//! Tests for frame rates and frame/time conversion (issue #2, criteria 1 to 3).
//!
//! Expected values follow `docs/conventions.md` ("Time"): supported rates are
//! 24, 25, 30, 48, 50 and 60 fps; frame `n` is at `t = n / fps`; a shot has
//! `duration_s × fps` frames, which must be a whole number.

use super::{FrameRate, SUPPORTED_FPS, TimeError};

/// The supported rates, written out from the conventions doc (not read from the code).
const SPEC_FPS: [u32; 6] = [24, 25, 30, 48, 50, 60];

fn rate(fps: u32) -> FrameRate {
    FrameRate::new(fps).expect("supported rate")
}

// AC1: `FrameRate::new` accepts exactly the values in `SUPPORTED_FPS`.
#[test]
fn new_accepts_every_supported_rate() {
    assert_eq!(SUPPORTED_FPS, SPEC_FPS);
    for fps in SPEC_FPS {
        let r = FrameRate::new(fps);
        assert!(r.is_ok(), "{fps} fps must be accepted, got {r:?}");
        assert_eq!(rate(fps).get(), fps);
    }
}

// AC1: every other value is `UnsupportedFps`, e.g. 0, 23, 120.
#[test]
fn new_rejects_unsupported_rates() {
    for fps in [0, 1, 23, 29, 120, 240, u32::MAX] {
        assert_eq!(
            FrameRate::new(fps),
            Err(TimeError::UnsupportedFps { fps }),
            "{fps} fps must be rejected"
        );
    }
    for fps in 0..=1000u32 {
        let expected_ok = SPEC_FPS.contains(&fps);
        assert_eq!(
            FrameRate::new(fps).is_ok(),
            expected_ok,
            "FrameRate::new({fps}) accepted = {expected_ok} expected"
        );
    }
}

// AC2: 6 s at 24 fps is 144 frames.
#[test]
fn frame_count_whole_duration() {
    assert_eq!(rate(24).frame_count(6.0), Ok(144));
    assert_eq!(rate(60).frame_count(1.0), Ok(60));
    assert_eq!(rate(25).frame_count(0.04), Ok(1));
}

// AC2: 0.5 s at 25 fps is 12.5 frames, so `FractionalFrameCount`.
#[test]
fn frame_count_fractional() {
    assert_eq!(
        rate(25).frame_count(0.5),
        Err(TimeError::FractionalFrameCount {
            duration_s: 0.5,
            fps: 25
        })
    );
    // 0.01 s at 30 fps = 0.3 frames.
    assert_eq!(
        rate(30).frame_count(0.01),
        Err(TimeError::FractionalFrameCount {
            duration_s: 0.01,
            fps: 30
        })
    );
}

// AC2: zero and negative durations are `NonPositiveDuration`.
#[test]
fn frame_count_non_positive() {
    for d in [0.0, -0.0, -1.0, -6.0] {
        assert_eq!(
            rate(24).frame_count(d),
            Err(TimeError::NonPositiveDuration { duration_s: d }),
            "duration {d}"
        );
    }
}

// AC2: `1/3 s` at 30 fps is 10 frames despite floating-point error; likewise
// durations whose product with fps is not exact in binary floating point.
#[test]
fn frame_count_tolerates_float_error() {
    assert_eq!(rate(30).frame_count(1.0 / 3.0), Ok(10));
    // 4.1 * 30.0 == 122.99999999999999 in f64 (below the whole number).
    assert_eq!(rate(30).frame_count(4.1), Ok(123));
    // 0.1 * 3.0 == 0.30000000000000004 in f64; times 30 is 9.000000000000002 (above).
    assert_eq!(rate(30).frame_count(0.1 * 3.0), Ok(9));
    // 1/24 s at 24 fps is one frame; 2/48 s at 48 fps is two frames.
    assert_eq!(rate(24).frame_count(1.0 / 24.0), Ok(1));
    assert_eq!(rate(48).frame_count(2.0 / 48.0), Ok(2));
}

// AC3: `frame_time_s(n)` is exactly `n / fps` in f64.
#[test]
fn frame_time_is_exact_quotient() {
    for fps in SPEC_FPS {
        let r = rate(fps);
        for n in 0..10_000u32 {
            let expected = f64::from(n) / f64::from(fps);
            assert_eq!(
                r.frame_time_s(n).to_bits(),
                expected.to_bits(),
                "frame {n} at {fps} fps"
            );
        }
    }
    assert_eq!(rate(24).frame_time_s(0), 0.0);
    assert_eq!(rate(24).frame_time_s(24), 1.0);
    assert_eq!(rate(25).frame_time_s(1), 0.04);
}

// AC3: `frame_at_s(frame_time_s(n)) == n` for every n in 0..10_000 at every rate.
#[test]
fn frame_at_inverts_frame_time() {
    for fps in SPEC_FPS {
        let r = rate(fps);
        for n in 0..10_000u32 {
            assert_eq!(r.frame_at_s(r.frame_time_s(n)), n, "frame {n} at {fps} fps");
        }
    }
}

// AC3 (interface contract): `frame_at_s` floors between frame times.
#[test]
fn frame_at_floors_between_frames() {
    let r = rate(24);
    // 0.05 s * 24 = 1.2 -> frame 1.
    assert_eq!(r.frame_at_s(0.05), 1);
    // Just before frame 1 (1/24 s = 0.041666...) -> frame 0.
    assert_eq!(r.frame_at_s(0.0416), 0);
    // 2.99 s * 24 = 71.76 -> frame 71.
    assert_eq!(r.frame_at_s(2.99), 71);
    assert_eq!(rate(60).frame_at_s(1.0), 60);
}
