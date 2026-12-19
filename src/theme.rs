//! Visual styling shared by all charts.

use crate::color::{Color, PALETTE};
use crate::font::Font;
use crate::sketch::Sketch;

/// How a filled area (bar, pie slice, legend swatch) is painted.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FillStyle {
    /// Outline only.
    None,
    /// Solid color, roughly "colored in": the fill wobbles independently
    /// of its outline.
    Solid,
    /// Parallel pen strokes, like shading in a comic.
    Hatch {
        /// Angle of the hatch lines in degrees (0 = horizontal).
        angle: f64,
        /// Distance between hatch lines in px.
        spacing: f64,
    },
    /// Two crossing sets of hatch lines.
    CrossHatch { angle: f64, spacing: f64 },
}

impl FillStyle {
    pub fn hatch() -> Self {
        FillStyle::Hatch {
            angle: -45.0,
            spacing: 6.0,
        }
    }
}

/// Visual settings: colors, font, sizes, and how wobbly things are.
///
/// Every chart owns a `Theme` (reachable via its `theme` / `theme_mut`
/// methods). [`Theme::default`] gives the classic xkcd look; [`Theme::crisp`]
/// turns off all the hand-drawn effects.
#[derive(Debug, Clone)]
pub struct Theme {
    pub background: Color,
    /// Color of lines and text.
    pub ink: Color,
    /// Series colors, used in order and repeated if needed.
    pub palette: Vec<Color>,
    pub font: Font,
    /// Width of the main strokes (axes, outlines).
    pub stroke_width: f64,
    pub title_size: f64,
    pub label_size: f64,
    pub tick_size: f64,
    pub legend_size: f64,
    /// How lines are wobbled. [`Sketch::none`] for straight lines.
    pub sketch: Sketch,
    /// How much individual glyphs jiggle (0 = none, 1 = default).
    pub text_wobble: f64,
    /// Random seed: the same seed always gives the same picture.
    pub seed: u64,
    /// Draw a background-colored halo under data lines so crossing lines
    /// stay readable (as matplotlib's xkcd mode does).
    pub halo: bool,
    /// Default fill style for bars, slices and swatches.
    pub fill: FillStyle,
    /// Opacity of solid fills.
    pub fill_opacity: f32,
    /// Write all text in capitals, as Randall does.
    pub uppercase: bool,
}

impl Default for Theme {
    fn default() -> Self {
        Theme {
            background: Color::WHITE,
            ink: Color::BLACK,
            palette: PALETTE.to_vec(),
            font: Font::xkcd_script(),
            stroke_width: 2.5,
            title_size: 24.0,
            label_size: 18.0,
            tick_size: 15.0,
            legend_size: 15.0,
            sketch: Sketch::default(),
            text_wobble: 1.0,
            seed: 0x5EED_1337,
            halo: true,
            fill: FillStyle::Solid,
            fill_opacity: 0.9,
            uppercase: false,
        }
    }
}

impl Theme {
    /// No wobble, no glyph jitter: still the xkcd font, but ruler-straight.
    pub fn crisp() -> Self {
        Theme {
            sketch: Sketch::none(),
            text_wobble: 0.0,
            ..Theme::default()
        }
    }

    /// White ink on a dark background.
    pub fn dark() -> Self {
        Theme {
            background: Color::hex("#1e1e1e").unwrap(),
            ink: Color::hex("#eeeeee").unwrap(),
            ..Theme::default()
        }
    }

    /// Closest to the comic: all-caps text, black-and-white-friendly.
    pub fn classic() -> Self {
        Theme {
            uppercase: true,
            fill_opacity: 1.0,
            ..Theme::default()
        }
    }

    /// Apply text transforms (e.g. [`Theme::uppercase`]).
    pub fn case<'a>(&self, s: &'a str) -> std::borrow::Cow<'a, str> {
        if self.uppercase {
            std::borrow::Cow::Owned(s.to_uppercase())
        } else {
            std::borrow::Cow::Borrowed(s)
        }
    }

    /// Width in px of `s` at `size`, as it will be drawn.
    pub fn measure(&self, s: &str, size: f64) -> f64 {
        self.font.measure(&self.case(s), size)
    }

    /// `(width, height)` of a text block as it will be drawn.
    pub fn block_size(&self, s: &str, size: f64) -> (f64, f64) {
        self.font.block_size(&self.case(s), size)
    }

    /// Color for series `i`.
    pub fn color(&self, i: usize) -> Color {
        if self.palette.is_empty() {
            self.ink
        } else {
            self.palette[i % self.palette.len()]
        }
    }
}
