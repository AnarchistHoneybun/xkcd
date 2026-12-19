//! Pie and donut charts.

use std::f64::consts::{PI, TAU};

use crate::canvas::{Canvas, Stroke};
use crate::color::Color;
use crate::font::{Anchor, VAlign};
use crate::geom::{Point, Rect, arc_points, pt};
use crate::theme::{FillStyle, Theme};

use super::legend::{self, LegendItem, LegendPosition, Swatch};
use super::{Chart, common_builders};

/// How slices are labelled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PieLabels {
    /// Inside the slice if the label fits, otherwise outside with a
    /// leader line.
    #[default]
    Auto,
    /// Always outside, with leader lines.
    Outside,
    /// Only in a legend.
    Legend,
    /// No labels.
    None,
}

#[derive(Debug, Clone)]
struct Slice {
    label: String,
    value: f64,
    color: Option<Color>,
}

/// A pie chart, or a donut chart with [`PieChart::inner_radius`].
///
/// ```
/// use xkcd::{Chart, PieChart};
///
/// let svg = PieChart::new()
///     .title("Time spent")
///     .slice("Coding", 3.0)
///     .slice("Fixing what I coded", 7.0)
///     .to_svg();
/// assert!(svg.starts_with("<svg"));
/// ```
#[derive(Debug, Clone)]
pub struct PieChart {
    title: Option<String>,
    width: f64,
    height: f64,
    theme: Theme,
    slices: Vec<Slice>,
    inner: f64,
    labels: PieLabels,
    percent: bool,
    legend: Option<LegendPosition>,
    fill: Option<FillStyle>,
    start_angle: f64,
}

impl Default for PieChart {
    fn default() -> Self {
        Self::new()
    }
}

impl PieChart {
    pub fn new() -> Self {
        PieChart {
            title: None,
            width: 600.0,
            height: 400.0,
            theme: Theme::default(),
            slices: Vec::new(),
            inner: 0.0,
            labels: PieLabels::Auto,
            percent: false,
            legend: None,
            fill: None,
            start_angle: 0.0,
        }
    }

    common_builders!();

    /// Add a slice. Non-positive and non-finite values are skipped.
    pub fn slice(mut self, label: impl Into<String>, value: f64) -> Self {
        self.slices.push(Slice {
            label: label.into(),
            value,
            color: None,
        });
        self
    }

    /// Add a slice with an explicit color.
    pub fn slice_colored(
        mut self,
        label: impl Into<String>,
        value: f64,
        color: impl Into<Color>,
    ) -> Self {
        self.slices.push(Slice {
            label: label.into(),
            value,
            color: Some(color.into()),
        });
        self
    }

    /// Add many slices at once.
    pub fn slices<I, S>(mut self, slices: I) -> Self
    where
        I: IntoIterator<Item = (S, f64)>,
        S: Into<String>,
    {
        for (l, v) in slices {
            self = self.slice(l, v);
        }
        self
    }

    /// Donut hole size as a fraction of the radius (0 = pie, default).
    pub fn inner_radius(mut self, frac: f64) -> Self {
        self.inner = frac.clamp(0.0, 0.95);
        self
    }

    /// How slices are labelled.
    pub fn labels(mut self, mode: PieLabels) -> Self {
        self.labels = mode;
        self
    }

    /// Append the percentage to each label.
    pub fn show_percent(mut self, on: bool) -> Self {
        self.percent = on;
        self
    }

    /// Legend position (defaults to `Right` when labels are `Legend`).
    pub fn legend(mut self, pos: LegendPosition) -> Self {
        self.legend = Some(pos);
        self
    }

    /// How slices are filled (defaults to the theme's fill style).
    pub fn fill(mut self, style: FillStyle) -> Self {
        self.fill = Some(style);
        self
    }

    /// Where the first slice starts, in degrees clockwise from 12 o'clock.
    pub fn start_angle(mut self, degrees: f64) -> Self {
        self.start_angle = degrees;
        self
    }

    fn label_text(&self, s: &Slice, total: f64) -> String {
        if self.percent {
            let pct = s.value / total * 100.0;
            let p = if pct < 1.0 && pct > 0.0 {
                format!("{pct:.1}%")
            } else {
                format!("{pct:.0}%")
            };
            if s.label.is_empty() {
                p
            } else {
                format!("{} ({p})", s.label)
            }
        } else {
            s.label.clone()
        }
    }
}

struct Placed {
    a0: f64,
    a1: f64,
    color: Color,
    text: String,
}

impl Chart for PieChart {
    fn theme(&self) -> &Theme {
        &self.theme
    }

    fn to_svg(&self) -> String {
        let mut canvas = Canvas::new(self.width, self.height, &self.theme);
        if let Some(t) = &self.title {
            canvas.set_title(t);
        }
        let th = &self.theme;
        let font = &th.font;
        let fill = self.fill.unwrap_or(th.fill);
        let ink = canvas.ink();
        let pad = 14.0;

        let valid: Vec<(usize, &Slice)> = self
            .slices
            .iter()
            .enumerate()
            .filter(|(_, s)| s.value.is_finite() && s.value > 0.0)
            .collect();
        let total: f64 = valid.iter().map(|(_, s)| s.value).sum();

        // ---- title
        let mut top = pad;
        if let Some(t) = &self.title {
            let ts = canvas
                .text_style(th.title_size)
                .anchor(Anchor::Middle)
                .valign(VAlign::Top);
            canvas.text(t, pt(self.width / 2.0, pad), &ts);
            top += font.block_size(t, th.title_size).1 + 20.0;
        }

        // ---- slices
        let mut placed = Vec::new();
        let mut a = self.start_angle.to_radians();
        for (i, s) in &valid {
            let sweep = s.value / total * TAU;
            placed.push(Placed {
                a0: a,
                a1: a + sweep,
                color: s.color.unwrap_or_else(|| th.color(*i)),
                text: self.label_text(s, total),
            });
            a += sweep;
        }

        let legend_items: Vec<LegendItem> = placed
            .iter()
            .map(|p| LegendItem {
                label: p.text.clone(),
                color: p.color,
                swatch: Swatch::Fill(fill),
            })
            .collect();
        let legend_pos = match (self.legend, self.labels) {
            (Some(p), _) => Some(p),
            (None, PieLabels::Legend) => Some(LegendPosition::Right),
            _ => None,
        }
        .filter(|p| *p != LegendPosition::Hidden);
        let legend_layout = legend_pos.map(|_| legend::measure(&canvas, &legend_items));

        // ---- geometry: available area, minus room for outside labels / legend
        let mut area = Rect::new(pad, top, self.width - 2.0 * pad, self.height - top - pad);
        if let (Some(LegendPosition::Right), Some(l)) = (legend_pos, &legend_layout) {
            area.w -= l.w + 20.0;
        }
        let size = th.label_size * 0.9;
        let cap = font.cap_height(size);
        let show_labels = matches!(self.labels, PieLabels::Auto | PieLabels::Outside);
        let outside_w = if show_labels {
            placed
                .iter()
                .map(|p| font.measure(&p.text, size))
                .fold(0.0, f64::max)
        } else {
            0.0
        };
        let max_r_h = area.h / 2.0 - if show_labels { cap + 14.0 } else { 6.0 };
        let max_r_w = area.w / 2.0
            - if show_labels {
                (outside_w + 30.0).min(area.w * 0.28)
            } else {
                6.0
            };
        let r = max_r_h.min(max_r_w).max(10.0);
        let c = area.center();
        let ri = r * self.inner;

        // fills
        for p in &placed {
            let poly = slice_polygon(c, r, ri, p.a0, p.a1);
            canvas.fill(&poly, fill, p.color);
        }
        // outlines: circle(s) once, then a spoke per slice boundary, the
        // way you'd draw a pie by hand.
        if !placed.is_empty() {
            canvas.outline(&Canvas::circle_pts(c, r), &ink);
            if ri > 1.0 {
                canvas.outline(&Canvas::circle_pts(c, ri), &ink);
            }
            if placed.len() > 1 {
                for p in &placed {
                    let dir = pt(p.a0.sin(), -p.a0.cos());
                    canvas.line(c + dir * ri, c + dir * r, &ink.wobble(0.6));
                }
            }
        }

        // ---- labels
        if show_labels {
            let mut outside: Vec<(f64, &Placed)> = Vec::new();
            for p in &placed {
                let mid = (p.a0 + p.a1) / 2.0;
                let tw = font.measure(&p.text, size);
                let lr = if ri > 1.0 { (r + ri) / 2.0 } else { r * 0.62 };
                let chord = (p.a1 - p.a0).min(PI) * lr;
                let radial_room = if ri > 1.0 { r - ri } else { r * 0.8 };
                let fits = tw < chord * 0.85 && tw < radial_room * 1.6 && cap * 2.0 < chord;
                if self.labels == PieLabels::Auto && fits {
                    let pos = c + pt(mid.sin(), -mid.cos()) * lr;
                    let ts = canvas
                        .text_style(size)
                        .anchor(Anchor::Middle)
                        .valign(VAlign::Middle);
                    canvas.text(&p.text, pos, &ts);
                } else {
                    outside.push((mid, p));
                }
            }
            draw_outside_labels(&mut canvas, c, r, size, &outside);
        }

        if let (Some(pos), Some(layout)) = (legend_pos, &legend_layout) {
            let plot = Rect::new(c.x - r, c.y - r, 2.0 * r, 2.0 * r);
            let (x, y) = match pos {
                LegendPosition::Right => (area.right() + 20.0, c.y - layout.h / 2.0),
                _ => legend::place(
                    pos,
                    Rect::new(pad, top, self.width - 2.0 * pad, self.height - top - pad),
                    layout,
                ),
            };
            let _ = plot;
            legend::draw(&mut canvas, &legend_items, layout, x, y);
        }

        canvas.finish()
    }
}

fn slice_polygon(c: Point, r: f64, ri: f64, a0: f64, a1: f64) -> Vec<Point> {
    let mut poly = arc_points(c, r, a0, a1, 3.0);
    if ri > 1.0 {
        let mut inner = arc_points(c, ri, a0, a1, 3.0);
        inner.reverse();
        poly.extend(inner);
    } else if (a1 - a0) < TAU - 1e-6 {
        poly.push(c);
    }
    poly
}

/// Outside labels with leader lines, nudged apart vertically per side so
/// they don't overlap.
fn draw_outside_labels(canvas: &mut Canvas, c: Point, r: f64, size: f64, items: &[(f64, &Placed)]) {
    let cap = canvas.theme.font.cap_height(size);
    let min_gap = cap * 1.7;
    let sw = canvas.theme.stroke_width;
    for right_side in [true, false] {
        let mut side: Vec<(f64, f64, &Placed)> = items
            .iter()
            .filter(|(m, _)| (m.rem_euclid(TAU) < PI) == right_side)
            .map(|(m, p)| (*m, c.y - (r + 18.0) * m.cos(), *p))
            .collect();
        side.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
        // push down to resolve overlaps, then pull back up if we ran off
        for i in 1..side.len() {
            if side[i].1 - side[i - 1].1 < min_gap {
                side[i].1 = side[i - 1].1 + min_gap;
            }
        }
        let max_y = canvas.height - cap;
        if let Some(last) = side.last() {
            let overflow = last.1 - max_y;
            if overflow > 0.0 {
                for s in side.iter_mut() {
                    s.1 -= overflow;
                }
            }
        }
        for (mid, ly, p) in side {
            let dir = pt(mid.sin(), -mid.cos());
            let from = c + dir * (r * 0.9);
            let elbow_x =
                c.x + (r + 14.0) * mid.sin().abs().max(0.35) * if right_side { 1.0 } else { -1.0 };
            let elbow = pt(elbow_x, ly);
            let end = pt(elbow_x + if right_side { 10.0 } else { -10.0 }, ly);
            let st = Stroke::new(canvas.theme.ink, sw * 0.6).wobble(0.4);
            canvas.polyline(&[from, elbow, end], &st);
            let anchor = if right_side {
                Anchor::Start
            } else {
                Anchor::End
            };
            let tx = end.x + if right_side { 5.0 } else { -5.0 };
            let ts = canvas
                .text_style(size)
                .anchor(anchor)
                .valign(VAlign::Middle);
            canvas.text(&p.text, pt(tx, ly), &ts);
        }
    }
}
