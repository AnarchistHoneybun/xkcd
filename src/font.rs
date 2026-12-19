//! Fonts, text shaping, and text-to-path conversion.
//!
//! Text is drawn as glyph outlines, not `<text>` elements. That way the
//! output looks the same everywhere, PNG rendering needs no font
//! database, and every glyph can get a tiny bit of handwritten wobble.

use std::sync::{Arc, OnceLock};

use rustybuzz::ttf_parser::{GlyphId, OutlineBuilder};
use rustybuzz::{Face, UnicodeBuffer};

use crate::geom::{Point, pt};
use crate::rng::Rng;
use crate::svg::num;

static XKCD_SCRIPT: &[u8] = include_bytes!("../assets/fonts/xkcd-script.ttf");

/// A font used for chart text.
///
/// The default is **xkcd Script** (by the iPython xkcd-font project, from
/// Randall Munroe's handwriting), licensed CC BY-NC 3.0. Please respect
/// that license, or supply your own font with [`Font::from_bytes`].
#[derive(Clone)]
pub struct Font {
    data: Arc<dyn AsRef<[u8]> + Send + Sync>,
    index: u32,
}

impl std::fmt::Debug for Font {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Font")
            .field("bytes", &self.bytes().len())
            .field("index", &self.index)
            .finish()
    }
}

/// Errors from loading a font.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontError;

impl std::fmt::Display for FontError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("could not parse font data (expected TrueType/OpenType)")
    }
}

impl std::error::Error for FontError {}

/// Horizontal text anchor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Anchor {
    #[default]
    Start,
    Middle,
    End,
}

/// Vertical alignment of a text block relative to its position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VAlign {
    /// Position is the baseline of the first line.
    #[default]
    Baseline,
    /// Position is the top of the capital letters of the first line.
    Top,
    /// Position is the vertical middle of the whole block.
    Middle,
    /// Position is the baseline of the last line.
    Bottom,
}

impl Font {
    /// The bundled xkcd Script font.
    pub fn xkcd_script() -> Font {
        static F: OnceLock<Font> = OnceLock::new();
        F.get_or_init(|| Font {
            data: Arc::new(XKCD_SCRIPT),
            index: 0,
        })
        .clone()
    }

    /// Load a TrueType/OpenType font from bytes.
    pub fn from_bytes(data: Vec<u8>) -> Result<Font, FontError> {
        Self::from_bytes_index(data, 0)
    }

    /// Load face `index` of a font collection.
    pub fn from_bytes_index(data: Vec<u8>, index: u32) -> Result<Font, FontError> {
        Face::from_slice(&data, index).ok_or(FontError)?;
        Ok(Font {
            data: Arc::new(data),
            index,
        })
    }

    fn bytes(&self) -> &[u8] {
        (*self.data).as_ref()
    }

    fn face(&self) -> Face<'_> {
        Face::from_slice(self.bytes(), self.index).expect("font validated at construction")
    }

    /// Shape a single line of text. Returns `(glyph, x, y)` in font units
    /// and the total advance.
    fn shape(&self, face: &Face<'_>, line: &str) -> (Vec<(GlyphId, f64, f64)>, f64) {
        let mut buf = UnicodeBuffer::new();
        buf.push_str(line);
        let out = rustybuzz::shape(face, &[], buf);
        let mut x = 0.0;
        let mut glyphs = Vec::with_capacity(out.len());
        for (info, pos) in out.glyph_infos().iter().zip(out.glyph_positions()) {
            glyphs.push((
                GlyphId(info.glyph_id as u16),
                x + pos.x_offset as f64,
                pos.y_offset as f64,
            ));
            x += pos.x_advance as f64;
        }
        (glyphs, x)
    }

    /// Width in px of the widest line of `text` at `size` px.
    pub fn measure(&self, text: &str, size: f64) -> f64 {
        let face = self.face();
        let scale = size / face.units_per_em() as f64;
        text.lines()
            .map(|l| self.shape(&face, l).1 * scale)
            .fold(0.0, f64::max)
    }

    /// Height in px of capital letters at `size` px.
    pub fn cap_height(&self, size: f64) -> f64 {
        let face = self.face();
        let upem = face.units_per_em() as f64;
        let ch = face
            .capital_height()
            .filter(|&h| h > 0)
            .map(|h| h as f64)
            .unwrap_or_else(|| {
                face.glyph_index('H')
                    .and_then(|g| face.glyph_bounding_box(g))
                    .map(|b| b.y_max as f64)
                    .unwrap_or(upem * 0.7)
            });
        ch / upem * size
    }

    /// Distance between baselines for multi-line text.
    pub fn line_height(&self, size: f64) -> f64 {
        size * 1.15
    }

    /// Size in px of the block `text` would occupy: `(width, height)`,
    /// with height measured from cap-top of the first line to the
    /// baseline of the last.
    pub fn block_size(&self, text: &str, size: f64) -> (f64, f64) {
        let n = text.lines().count().max(1) as f64;
        (
            self.measure(text, size),
            self.cap_height(size) + (n - 1.0) * self.line_height(size),
        )
    }

    /// SVG path data for one glyph, in font units with y pointing up
    /// (the transform from [`Font::layout`] maps it into place).
    pub(crate) fn glyph_outline(&self, id: u16) -> Option<String> {
        let face = self.face();
        let mut b = PathWriter {
            d: String::new(),
            xf: Affine::identity(),
        };
        face.outline_glyph(GlyphId(id), &mut b)?;
        Some(b.d)
    }

    /// Lay out text: which glyphs go where. Each glyph gets its own small
    /// random rotation and offset so the text looks handwritten.
    pub(crate) fn layout(&self, text: &str, opts: &TextLayout, rng: &mut Rng) -> Vec<PlacedGlyph> {
        let face = self.face();
        let upem = face.units_per_em() as f64;
        let scale = opts.size / upem;
        let lines: Vec<&str> = text.lines().collect();
        if lines.is_empty() {
            return Vec::new();
        }
        let lh = self.line_height(opts.size);
        let cap = self.cap_height(opts.size);
        let block_h = (lines.len() - 1) as f64 * lh;
        let first_baseline = match opts.valign {
            VAlign::Baseline => 0.0,
            VAlign::Top => cap,
            VAlign::Middle => cap / 2.0 - block_h / 2.0,
            VAlign::Bottom => -block_h,
        };

        let mut out = Vec::new();
        let outer = Affine::rotate(opts.angle).then(&Affine::translate(opts.pos));
        for (li, line) in lines.iter().enumerate() {
            let (glyphs, adv) = self.shape(&face, line);
            let width = adv * scale;
            let x0 = match opts.anchor {
                Anchor::Start => 0.0,
                Anchor::Middle => -width / 2.0,
                Anchor::End => -width,
            };
            let baseline = first_baseline + li as f64 * lh;
            // A line of handwriting drifts a little as a whole, too.
            let line_tilt = rng.signed() * opts.wobble * 0.012;
            for (gid, gx, gy) in glyphs {
                let gx_px = x0 + gx * scale;
                let center = pt(gx_px + opts.size * 0.25, baseline - cap / 2.0);
                let w = opts.wobble;
                let glyph_xf = Affine::scale(scale, -scale)
                    .then(&Affine::translate(pt(gx_px, baseline - gy * scale)))
                    .then(&Affine::rotate_around(
                        center,
                        rng.signed() * 0.05 * w + line_tilt,
                    ))
                    .then(&Affine::translate(pt(
                        rng.signed() * 0.03 * w * opts.size,
                        rng.signed() * 0.035 * w * opts.size,
                    )));
                out.push(PlacedGlyph {
                    id: gid.0,
                    xf: glyph_xf.then(&outer),
                });
            }
        }
        out
    }
}

/// Where and how to lay out a piece of text.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TextLayout {
    pub pos: Point,
    pub size: f64,
    pub anchor: Anchor,
    pub valign: VAlign,
    /// Rotation in radians (clockwise, y-down).
    pub angle: f64,
    /// 0 = typeset, 1 = default handwritten jitter.
    pub wobble: f64,
}

/// A glyph and the transform placing it (font units -> output px).
#[derive(Debug, Clone, Copy)]
pub(crate) struct PlacedGlyph {
    pub id: u16,
    pub xf: Affine,
}

/// 2-D affine transform `[a c e; b d f]`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Affine {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    e: f64,
    f: f64,
}

impl Affine {
    fn identity() -> Self {
        Affine {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            e: 0.0,
            f: 0.0,
        }
    }
    fn translate(p: Point) -> Self {
        Affine {
            e: p.x,
            f: p.y,
            ..Self::identity()
        }
    }
    fn scale(sx: f64, sy: f64) -> Self {
        Affine {
            a: sx,
            d: sy,
            ..Self::identity()
        }
    }
    fn rotate(angle: f64) -> Self {
        let (s, c) = angle.sin_cos();
        Affine {
            a: c,
            b: s,
            c: -s,
            d: c,
            e: 0.0,
            f: 0.0,
        }
    }
    fn rotate_around(p: Point, angle: f64) -> Self {
        Self::translate(pt(-p.x, -p.y))
            .then(&Self::rotate(angle))
            .then(&Self::translate(p))
    }
    /// `self` followed by `o`.
    fn then(&self, o: &Affine) -> Affine {
        Affine {
            a: o.a * self.a + o.c * self.b,
            b: o.b * self.a + o.d * self.b,
            c: o.a * self.c + o.c * self.d,
            d: o.b * self.c + o.d * self.d,
            e: o.a * self.e + o.c * self.f + o.e,
            f: o.b * self.e + o.d * self.f + o.f,
        }
    }
    /// As an SVG `transform` attribute value.
    pub(crate) fn to_svg(self) -> String {
        let k = |v: f64| {
            let s = format!("{v:.6}");
            let s = s.trim_end_matches('0').trim_end_matches('.');
            if s == "-0" || s.is_empty() {
                "0".to_string()
            } else {
                s.to_string()
            }
        };
        format!(
            "matrix({} {} {} {} {} {})",
            k(self.a),
            k(self.b),
            k(self.c),
            k(self.d),
            num(self.e),
            num(self.f)
        )
    }

    fn apply(&self, x: f32, y: f32) -> (f64, f64) {
        let (x, y) = (x as f64, y as f64);
        (
            self.a * x + self.c * y + self.e,
            self.b * x + self.d * y + self.f,
        )
    }
}

struct PathWriter {
    d: String,
    xf: Affine,
}

impl PathWriter {
    fn pt(&mut self, x: f32, y: f32) {
        let (x, y) = self.xf.apply(x, y);
        self.d.push_str(&num(x));
        self.d.push(' ');
        self.d.push_str(&num(y));
    }
}

impl OutlineBuilder for PathWriter {
    fn move_to(&mut self, x: f32, y: f32) {
        self.d.push('M');
        self.pt(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.d.push('L');
        self.pt(x, y);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.d.push('Q');
        self.pt(x1, y1);
        self.d.push(' ');
        self.pt(x, y);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.d.push('C');
        self.pt(x1, y1);
        self.d.push(' ');
        self.pt(x2, y2);
        self.d.push(' ');
        self.pt(x, y);
    }
    fn close(&mut self) {
        self.d.push('Z');
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_font_measures() {
        let f = Font::xkcd_script();
        let w1 = f.measure("hello", 20.0);
        let w2 = f.measure("hello", 40.0);
        assert!(w1 > 10.0);
        assert!((w2 - 2.0 * w1).abs() < 1e-6);
        assert!(f.measure("hello world", 20.0) > w1);
        assert!(f.cap_height(20.0) > 5.0 && f.cap_height(20.0) < 20.0);
    }

    #[test]
    fn multiline_measure_is_widest_line() {
        let f = Font::xkcd_script();
        assert_eq!(
            f.measure("a\nlonger line", 16.0),
            f.measure("longer line", 16.0)
        );
    }

    #[test]
    fn text_path_nonempty() {
        let f = Font::xkcd_script();
        let mut r = Rng::new(0);
        let layout = TextLayout {
            pos: pt(10.0, 10.0),
            size: 16.0,
            anchor: Anchor::Middle,
            valign: VAlign::Baseline,
            angle: 0.0,
            wobble: 1.0,
        };
        let g = f.layout("Hi", &layout, &mut r);
        assert_eq!(g.len(), 2);
        assert!(f.glyph_outline(g[0].id).unwrap().starts_with('M'));
        assert!(g[0].xf.to_svg().starts_with("matrix("));
    }

    #[test]
    fn bad_font_rejected() {
        assert!(Font::from_bytes(vec![1, 2, 3]).is_err());
    }
}
