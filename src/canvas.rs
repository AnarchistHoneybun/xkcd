//! The drawing surface charts render onto: hand-drawn primitives in, SVG out.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::color::Color;
use crate::font::{Anchor, TextLayout, VAlign};
use crate::geom::{Point, Rect, arc_points, pt};
use crate::rng::Rng;
use crate::sketch::hatch_segments;
use crate::svg::{escape, num, polyline_d};
use crate::theme::{FillStyle, Theme};

/// Stroke parameters for [`Canvas::line`] and friends.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Stroke {
    pub color: Color,
    pub width: f64,
    /// Paint a background-colored underlay this much wider than the line.
    pub halo: f64,
    /// Multiplier on the theme's wobble for this stroke.
    pub wobble: f64,
    pub dash: Option<(f64, f64)>,
}

impl Stroke {
    pub fn new(color: Color, width: f64) -> Self {
        Stroke {
            color,
            width,
            halo: 0.0,
            wobble: 1.0,
            dash: None,
        }
    }
    pub fn halo(mut self, extra: f64) -> Self {
        self.halo = extra;
        self
    }
    pub fn wobble(mut self, k: f64) -> Self {
        self.wobble = k;
        self
    }
    pub fn dash(mut self, on: f64, off: f64) -> Self {
        self.dash = Some((on, off));
        self
    }
}

/// Text parameters for [`Canvas::text`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct TextStyle {
    pub size: f64,
    pub color: Color,
    pub anchor: Anchor,
    pub valign: VAlign,
    pub angle: f64,
}

impl TextStyle {
    pub fn new(size: f64, color: Color) -> Self {
        TextStyle {
            size,
            color,
            anchor: Anchor::Start,
            valign: VAlign::Baseline,
            angle: 0.0,
        }
    }
    pub fn anchor(mut self, a: Anchor) -> Self {
        self.anchor = a;
        self
    }
    pub fn valign(mut self, v: VAlign) -> Self {
        self.valign = v;
        self
    }
    pub fn angle(mut self, a: f64) -> Self {
        self.angle = a;
        self
    }
}

pub(crate) struct Canvas<'t> {
    pub width: f64,
    pub height: f64,
    pub theme: &'t Theme,
    rng: Rng,
    body: String,
    title: Option<String>,
    clip_id: u32,
    /// Glyph outlines used so far (`None` = glyph has no outline, e.g. space).
    glyphs: BTreeMap<u16, Option<String>>,
}

impl<'t> Canvas<'t> {
    pub fn new(width: f64, height: f64, theme: &'t Theme) -> Self {
        Canvas {
            width,
            height,
            theme,
            rng: Rng::new(theme.seed),
            body: String::new(),
            title: None,
            clip_id: 0,
            glyphs: BTreeMap::new(),
        }
    }

    pub fn set_title(&mut self, t: &str) {
        self.title = Some(t.to_string());
    }

    /// Start clipping subsequent drawing to `r`, until [`Canvas::end_clip`].
    pub fn begin_clip(&mut self, r: Rect) {
        self.clip_id += 1;
        let id = self.clip_id;
        let _ = write!(
            self.body,
            r#"<clipPath id="clip{id}"><rect x="{}" y="{}" width="{}" height="{}"/></clipPath><g clip-path="url(#clip{id})">"#,
            num(r.x),
            num(r.y),
            num(r.w),
            num(r.h)
        );
    }

    pub fn end_clip(&mut self) {
        self.body.push_str("</g>");
    }

    /// Default stroke in ink color at theme width.
    pub fn ink(&self) -> Stroke {
        Stroke::new(self.theme.ink, self.theme.stroke_width)
    }

    pub fn text_style(&self, size: f64) -> TextStyle {
        TextStyle::new(size, self.theme.ink)
    }

    /// Start a group (e.g. for one series), closed by [`Canvas::end_group`].
    pub fn begin_group(&mut self, class: &str) {
        let _ = write!(self.body, r#"<g class="{}">"#, escape(class));
    }

    pub fn end_group(&mut self) {
        self.body.push_str("</g>");
    }

    fn sketch(&mut self, pts: &[Point], closed: bool, wobble: f64) -> Vec<Point> {
        let sk = self.theme.sketch.scaled(wobble);
        sk.apply(pts, closed, &mut self.rng)
    }

    fn emit_stroke(&mut self, d: &str, s: &Stroke) {
        if s.color.is_transparent() || s.width <= 0.0 {
            return;
        }
        let dash = s
            .dash
            .map(|(a, b)| format!(r#" stroke-dasharray="{} {}""#, num(a), num(b)))
            .unwrap_or_default();
        if s.halo > 0.0 && !self.theme.background.is_transparent() {
            let _ = write!(
                self.body,
                r#"<path d="{d}" fill="none" {} stroke-width="{}" stroke-linecap="round" stroke-linejoin="round"/>"#,
                self.theme.background.svg_attr("stroke"),
                num(s.width + 2.0 * s.halo),
            );
        }
        let _ = write!(
            self.body,
            r#"<path d="{d}" fill="none" {} stroke-width="{}" stroke-linecap="round" stroke-linejoin="round"{dash}/>"#,
            s.color.svg_attr("stroke"),
            num(s.width),
        );
    }

    /// A hand-drawn open polyline.
    pub fn polyline(&mut self, pts: &[Point], s: &Stroke) {
        let p = self.sketch(pts, false, s.wobble);
        let d = polyline_d(&p, false);
        self.emit_stroke(&d, s);
    }

    pub fn line(&mut self, a: Point, b: Point, s: &Stroke) {
        self.polyline(&[a, b], s);
    }

    /// A hand-drawn closed outline.
    pub fn outline(&mut self, pts: &[Point], s: &Stroke) {
        let p = self.sketch(pts, true, s.wobble);
        let d = polyline_d(&p, true);
        self.emit_stroke(&d, s);
    }

    /// Solid fill in exactly `color` (no theme opacity). The fill wobbles
    /// separately from any outline, as if colored in by hand afterwards.
    pub fn paint(&mut self, pts: &[Point], color: Color) {
        if color.is_transparent() {
            return;
        }
        let p = self.sketch(pts, true, 1.25);
        let _ = write!(
            self.body,
            r#"<path d="{}" {} stroke="none"/>"#,
            polyline_d(&p, true),
            color.svg_attr("fill"),
        );
    }

    /// Fill a closed polygon with the given style and color.
    pub fn fill(&mut self, pts: &[Point], style: FillStyle, color: Color) {
        match style {
            FillStyle::None => {}
            FillStyle::Solid => {
                let c = color.with_alpha(color.a * self.theme.fill_opacity);
                self.paint(pts, c);
            }
            FillStyle::Hatch { angle, spacing } => self.hatch(pts, angle, spacing, color),
            FillStyle::CrossHatch { angle, spacing } => {
                self.hatch(pts, angle, spacing, color);
                // A second pass by hand is never exactly perpendicular or at
                // the same pitch as the first, which keeps it from reading as
                // a printed mesh.
                let j = self.hatch_jitter();
                let turn = 90.0 + j * self.rng.range(-14.0, 14.0);
                let pitch = spacing * (1.0 + j * self.rng.range(0.05, 0.3));
                self.hatch(pts, angle + turn, pitch, color);
            }
        }
    }

    /// How irregular hatching should be: 1.0 at the default wobble, 0 when
    /// the theme is crisp.
    fn hatch_jitter(&self) -> f64 {
        let def = crate::sketch::Sketch::default().amplitude;
        (self.theme.sketch.amplitude / def).clamp(0.0, 1.5)
    }

    fn hatch(&mut self, pts: &[Point], angle_deg: f64, spacing: f64, color: Color) {
        let j = self.hatch_jitter();
        let strokes = hatch_segments(pts, angle_deg.to_radians(), spacing, j, &mut self.rng);
        if strokes.is_empty() {
            return;
        }
        let sk = self.theme.sketch.scaled(0.5);
        let base = (self.theme.stroke_width * 0.6).max(1.0);
        // Group strokes by pen pressure into a few widths, one path each.
        let mut paths = [String::new(), String::new(), String::new()];
        for st in strokes {
            let p = sk.apply(&[st.a, st.b], false, &mut self.rng);
            let bucket = if st.weight < 0.9 {
                0
            } else if st.weight > 1.1 {
                2
            } else {
                1
            };
            paths[bucket].push_str(&polyline_d(&p, false));
        }
        for (d, k) in paths.iter().zip([0.8, 1.0, 1.2]) {
            if !d.is_empty() {
                self.emit_stroke(d, &Stroke::new(color, base * k));
            }
        }
    }

    /// Filled + outlined closed shape.
    pub fn shape(&mut self, pts: &[Point], style: FillStyle, color: Color, s: &Stroke) {
        self.fill(pts, style, color);
        self.outline(pts, s);
    }

    pub fn rect_pts(r: Rect) -> Vec<Point> {
        r.corners().to_vec()
    }

    /// Rectangle with slightly rounded corners, as points.
    pub fn rounded_rect_pts(r: Rect, radius: f64) -> Vec<Point> {
        let rad = radius.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
        if rad < 0.5 {
            return Self::rect_pts(r);
        }
        use std::f64::consts::PI;
        let mut v = Vec::new();
        let corners = [
            (pt(r.right() - rad, r.top() + rad), 0.0),
            (pt(r.right() - rad, r.bottom() - rad), PI / 2.0),
            (pt(r.left() + rad, r.bottom() - rad), PI),
            (pt(r.left() + rad, r.top() + rad), 1.5 * PI),
        ];
        for (c, a) in corners {
            v.extend(arc_points(c, rad, a, a + PI / 2.0, 2.0));
        }
        v
    }

    pub fn circle_pts(c: Point, r: f64) -> Vec<Point> {
        let mut v = arc_points(c, r, 0.0, std::f64::consts::TAU, 3.0);
        v.pop();
        v
    }

    /// Hand-drawn text.
    pub fn text(&mut self, s: &str, pos: Point, style: &TextStyle) {
        if s.is_empty() || style.color.is_transparent() {
            return;
        }
        let layout = TextLayout {
            pos,
            size: style.size,
            anchor: style.anchor,
            valign: style.valign,
            angle: style.angle,
            wobble: self.theme.text_wobble,
        };
        let s = self.theme.case(s);
        let glyphs = self.theme.font.layout(&s, &layout, &mut self.rng);
        if glyphs.is_empty() {
            return;
        }
        // Each glyph outline is defined once in <defs> and placed with <use>.
        let _ = write!(
            self.body,
            r#"<g {} stroke="none"><title>{}</title>"#,
            style.color.svg_attr("fill"),
            escape(&s),
        );
        for g in glyphs {
            let defined = match self.glyphs.get(&g.id) {
                Some(d) => d.is_some(),
                None => {
                    let outline = self.theme.font.glyph_outline(g.id);
                    let ok = outline.is_some();
                    self.glyphs.insert(g.id, outline);
                    ok
                }
            };
            if defined {
                let _ = write!(
                    self.body,
                    r##"<use xlink:href="#g{}" transform="{}"/>"##,
                    g.id,
                    g.xf.to_svg()
                );
            }
        }
        self.body.push_str("</g>");
    }

    pub fn measure(&self, s: &str, size: f64) -> f64 {
        self.theme.measure(s, size)
    }

    /// An arrowhead at `tip`, pointing along `dir`.
    pub fn arrowhead(&mut self, tip: Point, dir: Point, size: f64, s: &Stroke) {
        let d = dir.normalized();
        let n = d.perp();
        let back = tip - d * size;
        let a = back + n * (size * 0.55);
        let b = back - n * (size * 0.55);
        let st = s.wobble(0.3);
        self.polyline(&[a, tip, b], &st);
    }

    /// Finish and return the SVG document.
    pub fn finish(self) -> String {
        let (w, h) = (num(self.width), num(self.height));
        let mut out = String::with_capacity(self.body.len() + 512);
        let _ = write!(
            out,
            r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{w}" height="{h}" viewBox="0 0 {w} {h}">"#
        );
        if let Some(t) = &self.title {
            let _ = write!(out, "<title>{}</title>", escape(t));
        }
        if self.glyphs.values().any(Option::is_some) {
            out.push_str("<defs>");
            for (id, d) in &self.glyphs {
                if let Some(d) = d {
                    let _ = write!(out, r#"<path id="g{id}" d="{d}"/>"#);
                }
            }
            out.push_str("</defs>");
        }
        if !self.theme.background.is_transparent() {
            let _ = write!(
                out,
                r#"<rect width="100%" height="100%" {}/>"#,
                self.theme.background.svg_attr("fill")
            );
        }
        out.push_str(&self.body);
        out.push_str("</svg>\n");
        out
    }
}
