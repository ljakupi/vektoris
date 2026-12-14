//! Colours: sRGB hex strings in files, linear RGB for shading (see `docs/conventions.md`,
//! "Colour").

use std::fmt;
use std::str::FromStr;

/// An 8-bit-per-channel sRGB colour, written in files as `"#rrggbb"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Srgb8 {
    /// Red channel (sRGB encoded).
    pub r: u8,
    /// Green channel (sRGB encoded).
    pub g: u8,
    /// Blue channel (sRGB encoded).
    pub b: u8,
}

impl FromStr for Srgb8 {
    type Err = ColorError;

    /// Parses `"#rrggbb"` (hex digits case-insensitive).
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let _ = s;
        todo!()
    }
}

impl fmt::Display for Srgb8 {
    /// Prints `"#rrggbb"` with lowercase hex digits.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let _ = f;
        todo!()
    }
}

/// A linear-light RGB colour, nominally in `[0, 1]` per channel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinearRgb {
    /// Red channel (linear).
    pub r: f32,
    /// Green channel (linear).
    pub g: f32,
    /// Blue channel (linear).
    pub b: f32,
}

impl From<Srgb8> for LinearRgb {
    /// Decodes with the IEC 61966-2-1 sRGB transfer function.
    fn from(c: Srgb8) -> Self {
        let _ = c;
        todo!()
    }
}

impl LinearRgb {
    /// Encodes to 8-bit sRGB: clamps each channel to `[0, 1]`, applies the sRGB transfer
    /// function and rounds to the nearest integer.
    pub fn to_srgb8(self) -> Srgb8 {
        todo!()
    }
}

/// Errors from colour parsing.
#[derive(Debug, thiserror::Error, PartialEq)]
pub enum ColorError {
    /// The input is not a `"#rrggbb"` hex colour.
    #[error("invalid colour {input:?}: expected \"#rrggbb\"")]
    InvalidHex {
        /// The rejected input.
        input: String,
    },
}

#[cfg(test)]
mod tests;
