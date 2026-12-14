//! Tests for sRGB hex colours and linear RGB (issue #2, criteria 4 and 5).
//!
//! The reference transfer function is IEC 61966-2-1 (sRGB), written out below in f64
//! independently of the code under test:
//! `c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055)^2.4`, with `c = v / 255`.

use super::{ColorError, LinearRgb, Srgb8};

fn invalid(input: &str) -> Result<Srgb8, ColorError> {
    Err(ColorError::InvalidHex {
        input: input.to_owned(),
    })
}

/// IEC 61966-2-1 sRGB to linear, in f64.
fn reference_to_linear(v: u8) -> f64 {
    let c = f64::from(v) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

// AC4: lowercase and uppercase hex parse to (0x33, 0x66, 0x99).
#[test]
fn parses_hex_case_insensitively() {
    let expected = Srgb8 {
        r: 0x33,
        g: 0x66,
        b: 0x99,
    };
    assert_eq!("#336699".parse::<Srgb8>(), Ok(expected));
    assert_eq!("#336699".to_uppercase().parse::<Srgb8>(), Ok(expected));
    // Digits alone do not exercise case; use letters too.
    let letters = Srgb8 {
        r: 0xab,
        g: 0xcd,
        b: 0xef,
    };
    assert_eq!("#abcdef".parse::<Srgb8>(), Ok(letters));
    assert_eq!("#ABCDEF".parse::<Srgb8>(), Ok(letters));
    assert_eq!("#aBcDeF".parse::<Srgb8>(), Ok(letters));
    assert_eq!("#000000".parse::<Srgb8>(), Ok(Srgb8 { r: 0, g: 0, b: 0 }));
    assert_eq!(
        "#ff0080".parse::<Srgb8>(),
        Ok(Srgb8 {
            r: 255,
            g: 0,
            b: 128
        })
    );
}

// AC4: `Display` prints `#rrggbb` in lowercase.
#[test]
fn displays_lowercase_hex() {
    let c = Srgb8 {
        r: 0x33,
        g: 0x66,
        b: 0x99,
    };
    assert_eq!(c.to_string(), "#336699");
    let c = Srgb8 {
        r: 0xab,
        g: 0xcd,
        b: 0xef,
    };
    assert_eq!(c.to_string(), "#abcdef");
    // Leading zeros are kept.
    let c = Srgb8 { r: 0, g: 5, b: 10 };
    assert_eq!(c.to_string(), "#00050a");
}

// AC4: missing `#`, 3 or 8 digits, and non-hex characters are `InvalidHex`.
#[test]
fn rejects_malformed_hex() {
    for input in [
        "336699",    // no '#'
        "x336699",   // wrong prefix
        "#369",      // 3 digits
        "#33669900", // 8 digits
        "#3366990",  // 7 digits
        "#33669",    // 5 digits
        "#33669g",   // non-hex character
        "#zzzzzz",   // non-hex characters
        "#+1+2+3",   // signs are not hex digits
        "#33 669",   // space
        " #336699",  // leading space
        "#éé12",     // non-ASCII (7 bytes, 5 chars)
        "#",         // empty digits
        "",          // empty
    ] {
        assert_eq!(input.parse::<Srgb8>(), invalid(input), "input {input:?}");
    }
}

// AC5: sRGB -> linear matches the IEC 61966-2-1 formula within 1e-6 for every value,
// on each channel independently.
#[test]
fn srgb_to_linear_matches_standard_formula() {
    for v in 0..=255u8 {
        let c = Srgb8 {
            r: v,
            g: 255 - v,
            b: v.wrapping_mul(7),
        };
        let lin = LinearRgb::from(c);
        for (name, got, src) in [("r", lin.r, c.r), ("g", lin.g, c.g), ("b", lin.b, c.b)] {
            let expected = reference_to_linear(src);
            assert!(
                (f64::from(got) - expected).abs() <= 1e-6,
                "channel {name} of {c:?}: expected {expected}, got {got}"
            );
        }
    }
}

// AC5: hand-checked anchors on both sides of the 0.04045 threshold.
#[test]
fn srgb_to_linear_anchor_values() {
    let lin = |v: u8| LinearRgb::from(Srgb8 { r: v, g: v, b: v }).r;
    let near = |got: f32, expected: f64| (f64::from(got) - expected).abs() <= 1e-6;
    assert_eq!(lin(0), 0.0);
    assert!(near(lin(255), 1.0), "255 -> {}", lin(255));
    // 10/255 = 0.0392157 <= 0.04045: linear segment, 0.0392157 / 12.92.
    assert!(near(lin(10), 0.003_035_27), "10 -> {}", lin(10));
    // 11/255 = 0.0431373 > 0.04045: power segment, ((c + 0.055) / 1.055)^2.4.
    assert!(near(lin(11), 0.003_346_54), "11 -> {}", lin(11));
    // 128/255 -> 0.2158605 (standard table value).
    assert!(near(lin(128), 0.215_860_5), "128 -> {}", lin(128));
}

// AC5: `LinearRgb::from(Srgb8).to_srgb8()` round-trips all 256 values exactly.
#[test]
fn linear_round_trips_every_channel_value() {
    for v in 0..=255u8 {
        let c = Srgb8 {
            r: v,
            g: 255 - v,
            b: v.wrapping_mul(7),
        };
        assert_eq!(LinearRgb::from(c).to_srgb8(), c, "value {v}");
    }
}

// AC5 (interface contract): `to_srgb8` clamps to [0, 1] before encoding.
#[test]
fn to_srgb8_clamps_out_of_range() {
    let c = LinearRgb {
        r: -0.5,
        g: 2.0,
        b: 1.0,
    };
    assert_eq!(
        c.to_srgb8(),
        Srgb8 {
            r: 0,
            g: 255,
            b: 255
        }
    );
    let c = LinearRgb {
        r: 0.0,
        g: 0.215_860_5,
        b: 0.003_035_27,
    };
    assert_eq!(
        c.to_srgb8(),
        Srgb8 {
            r: 0,
            g: 128,
            b: 10
        }
    );
}
