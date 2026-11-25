//! Solid colors for spaces and calendars.
//!
//! Feature doc: docs/features/11-design.md

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A solid sRGB color, written `#RRGGBB`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Color {
    r: u8,
    g: u8,
    b: u8,
}

/// A color that is not written `#RRGGBB`.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("a color is written #RRGGBB, not {0:?}")]
pub struct ColorError(String);

fn channel(c: u8) -> f64 {
    let c = f64::from(c) / 255.0;
    if c <= 0.039_28 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

impl Color {
    /// A color from its red, green and blue parts.
    #[must_use]
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Relative luminance (WCAG 2), 0 for black to 1 for white.
    #[must_use]
    pub fn luminance(self) -> f64 {
        0.2126 * channel(self.r) + 0.7152 * channel(self.g) + 0.0722 * channel(self.b)
    }

    /// Black or white, whichever reads better on this color.
    #[must_use]
    pub fn text_on(self) -> Self {
        let l = self.luminance();
        let on_white = 1.05 / (l + 0.05);
        let on_black = (l + 0.05) / 0.05;
        if on_black > on_white { Self::rgb(0, 0, 0) } else { Self::rgb(255, 255, 255) }
    }
}

impl FromStr for Color {
    type Err = ColorError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let hex = s.strip_prefix('#').filter(|h| h.len() == 6 && h.is_ascii());
        let part = |i: usize| hex.and_then(|h| u8::from_str_radix(h.get(i..i + 2)?, 16).ok());
        match (part(0), part(2), part(4)) {
            (Some(r), Some(g), Some(b)) => Ok(Self::rgb(r, g, b)),
            _ => Err(ColorError(s.to_owned())),
        }
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }
}

impl Serialize for Color {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_prints() {
        let c: Color = "#c4314b".parse().unwrap();
        assert_eq!(c.to_string(), "#C4314B", "printed in upper case");
        assert!("C4314B".parse::<Color>().is_err(), "the # is required");
        assert!("#C4314".parse::<Color>().is_err(), "six digits are required");
    }

    #[test]
    fn text_contrast() {
        assert_eq!(Color::rgb(0x0F, 0x6C, 0xBD).text_on(), Color::rgb(255, 255, 255), "white on blue");
        assert_eq!(Color::rgb(0xC1, 0x9C, 0x00).text_on(), Color::rgb(0, 0, 0), "black on gold");
    }
}
