//! Colors.

use std::fmt;

/// An sRGB color with alpha.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    /// Opacity in `[0, 1]`.
    pub a: f32,
}

impl Color {
    pub const BLACK: Color = Color::rgb(0, 0, 0);
    pub const WHITE: Color = Color::rgb(255, 255, 255);
    pub const TRANSPARENT: Color = Color {
        r: 0,
        g: 0,
        b: 0,
        a: 0.0,
    };

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Color { r, g, b, a: 1.0 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Self {
        Color { r, g, b, a }
    }

    /// Parse `#rgb`, `#rrggbb` or `#rrggbbaa` (the `#` is optional).
    pub fn hex(s: &str) -> Option<Self> {
        let s = s.trim().trim_start_matches('#');
        let h = |i: usize| u8::from_str_radix(s.get(i..i + 2)?, 16).ok();
        match s.len() {
            3 => {
                let v: Vec<u8> = s
                    .chars()
                    .map(|c| c.to_digit(16).map(|d| (d * 17) as u8))
                    .collect::<Option<_>>()?;
                Some(Color::rgb(v[0], v[1], v[2]))
            }
            6 => Some(Color::rgb(h(0)?, h(2)?, h(4)?)),
            8 => Some(Color::rgba(h(0)?, h(2)?, h(4)?, h(6)? as f32 / 255.0)),
            _ => None,
        }
    }

    pub fn with_alpha(self, a: f32) -> Self {
        Color {
            a: a.clamp(0.0, 1.0),
            ..self
        }
    }

    pub fn is_transparent(&self) -> bool {
        self.a <= 0.0
    }

    /// `#rrggbb` without alpha.
    pub(crate) fn svg_rgb(&self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    /// SVG attribute fragment, e.g. `fill="#ff0000" fill-opacity="0.5"`.
    pub(crate) fn svg_attr(&self, name: &str) -> String {
        if self.is_transparent() {
            return format!(r#"{name}="none""#);
        }
        if self.a >= 1.0 {
            format!(r#"{name}="{}""#, self.svg_rgb())
        } else {
            format!(
                r#"{name}="{}" {name}-opacity="{:.3}""#,
                self.svg_rgb(),
                self.a
            )
        }
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.a >= 1.0 {
            write!(f, "{}", self.svg_rgb())
        } else {
            write!(f, "rgba({},{},{},{:.3})", self.r, self.g, self.b, self.a)
        }
    }
}

impl From<&str> for Color {
    /// Parses a hex color; panics on invalid input. Use [`Color::hex`] for
    /// fallible parsing.
    fn from(s: &str) -> Self {
        Color::hex(s).unwrap_or_else(|| panic!("invalid hex color: {s:?}"))
    }
}

impl From<(u8, u8, u8)> for Color {
    fn from((r, g, b): (u8, u8, u8)) -> Self {
        Color::rgb(r, g, b)
    }
}

/// The default series palette (borrowed from chart.xkcd).
pub const PALETTE: [Color; 9] = [
    Color::rgb(0xdd, 0x45, 0x28),
    Color::rgb(0x28, 0xa3, 0xdd),
    Color::rgb(0xf3, 0xdb, 0x52),
    Color::rgb(0xed, 0x84, 0xb5),
    Color::rgb(0x4a, 0xb7, 0x4e),
    Color::rgb(0x91, 0x79, 0xc0),
    Color::rgb(0x8e, 0x6d, 0x5a),
    Color::rgb(0xf1, 0x98, 0x39),
    Color::rgb(0x94, 0x94, 0x94),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse() {
        assert_eq!(Color::hex("#fff"), Some(Color::WHITE));
        assert_eq!(Color::hex("dd4528"), Some(PALETTE[0]));
        assert_eq!(Color::hex("#00000080").unwrap().a, 128.0 / 255.0);
        assert_eq!(Color::hex("#12345"), None);
        assert_eq!(Color::hex("#zzzzzz"), None);
    }
}
