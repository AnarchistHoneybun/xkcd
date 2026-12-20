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
#[cfg_attr(
    feature = "spec",
    derive(serde::Deserialize),
    serde(rename_all = "kebab-case")
)]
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

    /// Turn the legend on or off. Off by default unless labels are
    /// [`PieLabels::Legend`]; `true` puts it on the right unless
    /// [`legend`](Self::legend) picked a spot.
    pub fn show_legend(mut self, on: bool) -> Self {
        self.legend = match (on, self.legend) {
            (false, _) => Some(LegendPosition::Hidden),
            (true, None | Some(LegendPosition::Hidden)) => Some(LegendPosition::Right),
            (true, keep) => keep,
        };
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
            top += th.block_size(t, th.title_size).1 + 20.0;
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
            // Corners of the whole chart area; Auto behaves like TopRight here.
            (Some(LegendPosition::Auto), _) => Some(LegendPosition::TopRight),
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
        // With a legend naming every slice, Auto keeps only the labels that
        // fit inside their slices; outside labels would just repeat the
        // legend and shrink the pie.
        let inside_only = self.labels == PieLabels::Auto && legend_pos.is_some();
        let outside_room = show_labels && !inside_only;
        let outside_w = if outside_room {
            placed
                .iter()
                .map(|p| th.measure(&p.text, size))
                .fold(0.0, f64::max)
        } else {
            0.0
        };
        let max_r_h = area.h / 2.0 - if outside_room { cap + 14.0 } else { 6.0 };
        let max_r_w = area.w / 2.0
            - if outside_room {
                (outside_w + 30.0).min(area.w * 0.28)
            } else {
                6.0
            };
        let c = area.center();

        // Decide which labels fit inside their slice and lay out the rest
        // outside. If an outside label would run off the canvas, shrink the
        // pie and try again.
        let layout_labels = |r: f64| {
            let ri = r * self.inner;
            let mut inside = Vec::new();
            let mut outside = Vec::new();
            if show_labels {
                for p in &placed {
                    let mid = (p.a0 + p.a1) / 2.0;
                    let tw = th.measure(&p.text, size);
                    let lr = if ri > 1.0 { (r + ri) / 2.0 } else { r * 0.62 };
                    let pos = c + pt(mid.sin(), -mid.cos()) * lr;
                    let fits = text_fits_in_slice(pos, tw, cap, c, r, ri, p.a0, p.a1);
                    if self.labels == PieLabels::Auto && fits {
                        inside.push((pos, p.text.clone()));
                    } else if !inside_only {
                        outside.push((mid, p.text.clone()));
                    }
                }
            }
            let labels = layout_outside_labels(th, c, r, size, &outside, top, self.height - pad);
            (inside, labels)
        };
        let mut r = max_r_h.min(max_r_w).max(10.0);
        let (mut inside, mut outside) = layout_labels(r);
        for _ in 0..12 {
            let overflow = outside
                .iter()
                .map(|l| (area.left() - l.bbox.left()).max(l.bbox.right() - area.right()))
                .fold(0.0, f64::max);
            if overflow <= 0.0 || r <= 20.0 {
                break;
            }
            r = (r - overflow.max(4.0)).max(20.0);
            (inside, outside) = layout_labels(r);
        }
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
        let ts = canvas
            .text_style(size)
            .anchor(Anchor::Middle)
            .valign(VAlign::Middle);
        for (pos, text) in &inside {
            canvas.text(text, *pos, &ts);
        }
        draw_outside_labels(&mut canvas, &outside);

        if let (Some(pos), Some(layout)) = (legend_pos, &legend_layout) {
            let (x, y) = match pos {
                LegendPosition::Right => (area.right() + 20.0, c.y - layout.h / 2.0),
                _ => legend::place(
                    pos,
                    Rect::new(pad, top, self.width - 2.0 * pad, self.height - top - pad),
                    layout,
                ),
            };
            legend::draw(&mut canvas, &legend_items, layout, x, y);
        }

        canvas.finish()
    }
}

/// Whether a `w`×`h` text box centred at `pos` lies inside the slice
/// (with a little margin): every corner and edge midpoint must be within
/// the ring and within the slice's angles.
#[allow(clippy::too_many_arguments)]
fn text_fits_in_slice(
    pos: Point,
    w: f64,
    h: f64,
    c: Point,
    r: f64,
    ri: f64,
    a0: f64,
    a1: f64,
) -> bool {
    let (hw, hh) = (w / 2.0 + 3.0, h / 2.0 + 3.0);
    let sweep = a1 - a0;
    let margin = 4.0;
    [
        (-1.0, -1.0),
        (0.0, -1.0),
        (1.0, -1.0),
        (1.0, 0.0),
        (1.0, 1.0),
        (0.0, 1.0),
        (-1.0, 1.0),
        (-1.0, 0.0),
    ]
    .iter()
    .all(|&(sx, sy)| {
        let q = pt(pos.x + sx * hw, pos.y + sy * hh) - c;
        let d = q.len();
        if d > r - margin || d < ri + margin {
            return false;
        }
        if sweep >= TAU - 1e-9 {
            return true;
        }
        // Angle clockwise from 12 o'clock, relative to the slice start.
        let ang = (q.x.atan2(-q.y) - a0).rem_euclid(TAU);
        // Keep away from the spokes too.
        let to_edge = (ang.min(sweep - ang)) * d;
        ang <= sweep && to_edge >= margin
    })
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

/// A label placed outside the pie, with its leader line.
#[derive(Debug, Clone)]
struct OutsideLabel {
    /// Leader line: from inside the slice, to an elbow, then a short tail.
    leader: [Point; 3],
    text_pos: Point,
    anchor: Anchor,
    size: f64,
    text: String,
    /// The text's bounding box.
    bbox: Rect,
}

/// Lay out labels around a pie of radius `r` at `c`, keeping them inside
/// `y_min..y_max`, apart from each other, and off the pie itself.
///
/// `items` are `(mid_angle, text)`. Labels go on the side of the pie their
/// slice is on, stacked vertically in angle order. Each label is then
/// pushed sideways until its whole text box clears the circle, so a label
/// nudged up or down never ends up over the pie.
fn layout_outside_labels(
    theme: &Theme,
    c: Point,
    r: f64,
    size: f64,
    items: &[(f64, String)],
    y_min: f64,
    y_max: f64,
) -> Vec<OutsideLabel> {
    let mut out = Vec::new();
    for right_side in [true, false] {
        let mut side: Vec<(f64, f64, &str)> = items
            .iter()
            .filter(|(m, _)| (m.rem_euclid(TAU) < PI) == right_side)
            .map(|(m, t)| (*m, c.y - (r + 18.0) * m.cos(), t.as_str()))
            .collect();
        if side.is_empty() {
            continue;
        }
        side.sort_by(|a, b| a.1.total_cmp(&b.1));

        // Shrink the text if this side can't fit every label at full size.
        let mut size = size;
        let mut cap = theme.font.cap_height(size);
        let avail = (y_max - y_min - cap).max(1.0);
        let need = (side.len() - 1) as f64 * cap * 1.7;
        if need > avail {
            let k = (avail / need).max(0.45);
            size *= k;
            cap *= k;
        }
        let gap = cap * 1.7;
        let (lo, hi) = (y_min + cap / 2.0, y_max - cap / 2.0);

        // Downward pass resolves overlaps; upward pass pulls back from the bottom.
        side[0].1 = side[0].1.max(lo);
        for i in 1..side.len() {
            side[i].1 = side[i].1.max(side[i - 1].1 + gap).max(lo);
        }
        let n = side.len();
        if side[n - 1].1 > hi {
            side[n - 1].1 = hi;
            for i in (0..n - 1).rev() {
                side[i].1 = side[i].1.min(side[i + 1].1 - gap);
            }
        }

        let sign = if right_side { 1.0 } else { -1.0 };
        let ring = r + 12.0;
        for (mid, ly, text) in side {
            // Vertical distance from the centre to the nearest edge of the text box.
            let (top, bot) = (ly - cap / 2.0 - 2.0, ly + cap / 2.0 + 2.0);
            let dy = if top <= c.y && bot >= c.y {
                0.0
            } else {
                (top - c.y).abs().min((bot - c.y).abs())
            };
            let clear = if dy < ring {
                (ring * ring - dy * dy).sqrt()
            } else {
                0.0
            };
            let x_off = clear.max(ring * mid.sin().abs().max(0.35));
            let dir = pt(mid.sin(), -mid.cos());
            let from = c + dir * (r * 0.9);
            let elbow = pt(c.x + sign * x_off, ly);
            let end = pt(elbow.x + sign * 10.0, ly);
            let tx = end.x + sign * 5.0;
            let w = theme.measure(text, size);
            let x0 = if right_side { tx } else { tx - w };
            out.push(OutsideLabel {
                leader: [from, elbow, end],
                text_pos: pt(tx, ly),
                anchor: if right_side {
                    Anchor::Start
                } else {
                    Anchor::End
                },
                size,
                text: text.to_string(),
                bbox: Rect::new(x0, ly - cap / 2.0, w, cap),
            });
        }
    }
    out
}

fn draw_outside_labels(canvas: &mut Canvas, labels: &[OutsideLabel]) {
    let sw = canvas.theme.stroke_width;
    let st = Stroke::new(canvas.theme.ink, sw * 0.6).wobble(0.4);
    for l in labels {
        canvas.polyline(&l.leader, &st);
        let ts = canvas
            .text_style(l.size)
            .anchor(l.anchor)
            .valign(VAlign::Middle);
        canvas.text(&l.text, l.text_pos, &ts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Distance from `c` to the nearest point of `r`.
    fn dist_to_rect(c: Point, r: &Rect) -> f64 {
        let dx = (r.left() - c.x).max(0.0).max(c.x - r.right());
        let dy = (r.top() - c.y).max(0.0).max(c.y - r.bottom());
        dx.hypot(dy)
    }

    fn check(n: usize) {
        let theme = Theme::default();
        let c = pt(300.0, 220.0);
        let r = 130.0;
        // Many thin slices bunched together near the top, like "browser tabs".
        let items: Vec<(f64, String)> = (0..n)
            .map(|i| {
                let a = -0.9 + 1.6 * i as f64 / n as f64;
                (a, format!("Label number {i}"))
            })
            .collect();
        let labels = layout_outside_labels(&theme, c, r, 16.0, &items, 40.0, 400.0);
        assert_eq!(labels.len(), n);
        for l in &labels {
            assert!(
                dist_to_rect(c, &l.bbox) > r,
                "{:?} overlaps the pie",
                l.text
            );
            assert!(l.bbox.top() >= 40.0 - 1e-6 && l.bbox.bottom() <= 400.0 + 1e-6);
        }
        for (i, a) in labels.iter().enumerate() {
            for b in &labels[i + 1..] {
                assert!(
                    a.bbox.overlap_area(&b.bbox) < 1e-6,
                    "{:?} overlaps {:?}",
                    a.text,
                    b.text
                );
            }
        }
    }

    #[test]
    fn outside_labels_clear_the_pie() {
        for n in [1, 3, 8, 14, 30] {
            check(n);
        }
    }
}
