//! Glyph coverage of the built-in 5×7 font (issue #100, test plan "Font glyph coverage").

use super::{GLYPH_H, GLYPH_W, glyph};

/// Every supported character except space (spec: `a–z 0–9 space . , : = + - _ ( ) /`).
const SUPPORTED_NON_SPACE: &str = "abcdefghijklmnopqrstuvwxyz0123456789.,:=+-_()/";

/// The filled 5×7 box (bit 4 = leftmost column, bit 0 = rightmost).
const FILLED: [u8; GLYPH_H] = [0b1_1111; GLYPH_H];

/// Bits of a row that lie inside the 5-px glyph width.
const ROW_MASK: u8 = (1 << GLYPH_W) - 1;

// Font: every supported character has a non-empty bitmap that is not the fallback box and
// uses only the 5 glyph columns.
#[test]
fn every_supported_character_has_a_non_empty_glyph() {
    assert_eq!(SUPPORTED_NON_SPACE.chars().count(), 26 + 10 + 10);
    for c in SUPPORTED_NON_SPACE.chars() {
        let g = glyph(c);
        assert!(g.iter().any(|&row| row != 0), "glyph {c:?} is empty");
        assert_ne!(g, FILLED, "glyph {c:?} is the unsupported-character box");
        for (i, &row) in g.iter().enumerate() {
            assert_eq!(
                row & !ROW_MASK,
                0,
                "glyph {c:?} row {i} uses bits outside the 5 columns: {row:#010b}"
            );
        }
    }
}

// Font: distinct characters must stay distinguishable on the sheet (captions and IDs are
// read back by agents from the image).
#[test]
fn supported_glyphs_are_pairwise_distinct() {
    let chars: Vec<char> = SUPPORTED_NON_SPACE.chars().collect();
    for (i, &a) in chars.iter().enumerate() {
        for &b in &chars[i + 1..] {
            assert_ne!(glyph(a), glyph(b), "glyphs {a:?} and {b:?} are identical");
        }
    }
}

// Font: space is supported and empty.
#[test]
fn space_is_empty() {
    assert_eq!(glyph(' '), [0; GLYPH_H]);
}

// Font: any other character draws as a filled 5×7 box.
#[test]
fn unsupported_characters_give_the_filled_box() {
    for c in ['#', '!', '?', '*', '@', '\u{e9}', '\u{2192}', '\t'] {
        assert_eq!(glyph(c), FILLED, "unsupported {c:?}");
    }
}

// Font: uppercase maps to lowercase.
#[test]
fn uppercase_maps_to_lowercase() {
    for (upper, lower) in ('A'..='Z').zip('a'..='z') {
        assert_eq!(glyph(upper), glyph(lower), "{upper:?} vs {lower:?}");
    }
}
