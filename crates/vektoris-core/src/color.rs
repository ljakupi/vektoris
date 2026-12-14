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
        let invalid = || ColorError::InvalidHex {
            input: s.to_owned(),
        };
        let digits = s.strip_prefix('#').ok_or_else(invalid)?;
        if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(invalid());
        }
        let channel = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).map_err(|_| invalid());
        Ok(Self {
            r: channel(0)?,
            g: channel(2)?,
            b: channel(4)?,
        })
    }
}

impl fmt::Display for Srgb8 {
    /// Prints `"#rrggbb"` with lowercase hex digits.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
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
        Self {
            r: srgb_to_linear(c.r),
            g: srgb_to_linear(c.g),
            b: srgb_to_linear(c.b),
        }
    }
}

impl LinearRgb {
    /// Encodes to 8-bit sRGB: clamps each channel to `[0, 1]`, applies the sRGB transfer
    /// function and rounds to the nearest integer.
    pub fn to_srgb8(self) -> Srgb8 {
        Srgb8 {
            r: linear_to_srgb(self.r),
            g: linear_to_srgb(self.g),
            b: linear_to_srgb(self.b),
        }
    }
}

fn srgb_to_linear(v: u8) -> f32 {
    let c = f64::from(v) / 255.0;
    let l = if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    };
    #[expect(clippy::cast_possible_truncation, reason = "result is in [0, 1]")]
    let l = l as f32;
    l
}

fn linear_to_srgb(v: f32) -> u8 {
    let l = if v.is_nan() {
        0.0
    } else {
        f64::from(v).clamp(0.0, 1.0)
    };
    let c = if l <= 0.003_130_8 {
        l * 12.92
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    };
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "value is rounded and within [0, 255]"
    )]
    let byte = (c * 255.0).round() as u8;
    byte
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
