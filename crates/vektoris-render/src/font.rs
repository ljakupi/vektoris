//! Built-in 5×7 bitmap font for captions and labels (crate-private).
//!
//! Glyphs cover `a–z 0–9 space . , : = + - _ ( ) /`; uppercase maps to lowercase and any
//! other character draws as a filled 5×7 box.

/// Glyph width in font pixels.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the contact sheet once implemented")
)]
pub(crate) const GLYPH_W: u32 = 5;

/// Glyph height in font pixels (rows).
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the contact sheet once implemented")
)]
pub(crate) const GLYPH_H: usize = 7;

/// The 7 row bitmaps of `c`, top row first. In each row bit 4 is the leftmost column and
/// bit 0 the rightmost; bits 5–7 are always zero. Uppercase letters map to lowercase;
/// unsupported characters give the filled box `[0b1_1111; 7]`.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "used by the contact sheet once implemented")
)]
pub(crate) fn glyph(c: char) -> [u8; GLYPH_H] {
    let _ = c;
    todo!()
}

#[cfg(test)]
mod tests;
