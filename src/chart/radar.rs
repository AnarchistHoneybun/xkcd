//! Radar (spider) charts.

use std::f64::consts::TAU;

use crate::canvas::{Canvas, Stroke};
use crate::color::Color;
use crate::font::{Anchor, VAlign};
use crate::geom::{Point, Rect, pt};
use crate::scale::{format_tick, nice_domain, ticks};
use crate::theme::Theme;

use super::legend::{self, LegendItem, LegendPosition, Swatch};
use super::{Chart, common_builders};

#[derive(Debug, Clone)]
struct Series {
    label: String,
    values: Vec<f64>,
    color: Option<Color>,
}

/// A radar chart: one spoke per label, one closed shape per series.
///
/// ```
/// use xkcd::{Chart, RadarChart};
///
/// let svg = RadarChart::new()
///     .title("Programming languages")
///     .labels(["Speed", "Safety", "Fun", "Docs", "Hype"])
///     .series("Rust", [9.0, 10.0, 7.0, 8.0, 10.0])
///     .series("Python", [3.0, 5.0, 9.0, 9.0, 7.0])
///     .to_svg();
/// assert!(svg.starts_with("<svg"));
/// ```
#[derive(Debug, Clone)]
pub struct RadarChart {
    title: Option<String>,
    width: f64,
    height: f64,
    theme: Theme,
    labels: Vec<String>,
    series: Vec<Series>,
    max: Option<f64>,
    ticks: usize,
    tick_labels: bool,
    markers: bool,
    area_opacity: f32,
    legend: Option<LegendPosition>,
}

impl Default for RadarChart {
    fn default() -> Self {
        Self::new()
    }
}

impl RadarChart {
    pub fn new() -> Self {
        RadarChart {
            title: None,
            width: 600.0,
            height: 400.0,
            theme: Theme::default(),
            labels: Vec::new(),
            series: Vec::new(),
            max: None,
            ticks: 3,
            tick_labels: true,
            markers: true,
            area_opacity: 0.2,
            legend: None,
        }
    }

    common_builders!();

    /// One spoke per label, clockwise from 12 o'clock.
    pub fn labels<I, S>(mut self, labels: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.labels = labels.into_iter().map(Into::into).collect();
        self
    }

    /// Add a series: one value per spoke. Negative values are drawn at the
    /// centre.
    pub fn series(
        mut self,
        label: impl Into<String>,
        values: impl IntoIterator<Item = f64>,
    ) -> Self {
        self.series.push(Series {
            label: label.into(),
            values: values.into_iter().collect(),
            color: None,
        });
        self
    }

    /// Set the color of the most recently added series.
    pub fn color(mut self, color: impl Into<Color>) -> Self {
        if let Some(s) = self.series.last_mut() {
            s.color = Some(color.into());
        }
        self
    }

    /// Value at the outer ring (default: fitted to the data).
    pub fn max(mut self, max: f64) -> Self {
        self.max = Some(max).filter(|m| m.is_finite() && *m > 0.0);
        self
    }

    /// Roughly how many grid rings to draw (default 3, 0 for none).
    pub fn ticks(mut self, n: usize) -> Self {
        self.ticks = n;
        self
    }

    /// Write the ring values along the top spoke (default on).
    pub fn tick_labels(mut self, on: bool) -> Self {
        self.tick_labels = on;
        self
    }

    /// Dots at each value (default on).
    pub fn markers(mut self, on: bool) -> Self {
        self.markers = on;
        self
    }

    /// Opacity of each series' filled area, `0.0..=1.0` (default 0.2).
    pub fn area_opacity(mut self, a: f32) -> Self {
        self.area_opacity = a.clamp(0.0, 1.0);
        self
    }

    /// Turn the legend on or off. By default it appears only when there is
    /// more than one series.
    pub fn show_legend(mut self, on: bool) -> Self {
        self.legend = match (on, self.legend) {
            (false, _) => Some(LegendPosition::Hidden),
            (true, None | Some(LegendPosition::Hidden)) => Some(LegendPosition::Auto),
            (true, keep) => keep,
        };
        self
    }

    /// Where to put the legend.
    pub fn legend(mut self, pos: LegendPosition) -> Self {
        self.legend = Some(pos);
        self
    }

    fn color_of(&self, i: usize) -> Color {
        self.series[i].color.unwrap_or_else(|| self.theme.color(i))
    }

    fn spokes(&self) -> usize {
        self.series
            .iter()
            .map(|s| s.values.len())
            .max()
            .unwrap_or(0)
            .max(self.labels.len())
    }
}

/// Direction of spoke `i` of `n` (clockwise from 12 o'clock, y down).
fn spoke_dir(i: usize, n: usize) -> Point {
    let a = TAU * i as f64 / n as f64;
    pt(a.sin(), -a.cos())
}

impl Chart for RadarChart {
    fn theme(&self) -> &Theme {
        &self.theme
    }

    fn to_svg(&self) -> String {
        let mut canvas = Canvas::new(self.width, self.height, &self.theme);
        if let Some(t) = &self.title {
            canvas.set_title(t);
        }
        let th = &self.theme;
        let (ink, sw) = (th.ink, th.stroke_width);
        let pad = 14.0;
        let n = self.spokes();

        let mut top = pad;
        if let Some(t) = &self.title {
            let ts = canvas
                .text_style(th.title_size)
                .anchor(Anchor::Middle)
                .valign(VAlign::Top);
            canvas.text(t, pt(self.width / 2.0, pad), &ts);
            top += th.block_size(t, th.title_size).1 + 20.0;
        }
        if n < 3 {
            // Fewer than three spokes doesn't make a shape.
            return canvas.finish();
        }

        // ---- value range
        let data_max = self
            .series
            .iter()
            .flat_map(|s| &s.values)
            .filter(|v| v.is_finite())
            .fold(0.0f64, |a, &b| a.max(b));
        let want = self.ticks.max(1);
        let (max, step) = match self.max {
            Some(m) => (m, crate::scale::nice_step(m, want)),
            None => {
                let (_, hi, step) = nice_domain(0.0, data_max, want);
                (hi, step)
            }
        };
        let rings: Vec<f64> = if self.ticks == 0 {
            Vec::new()
        } else {
            ticks(0.0, max, step)
                .into_iter()
                .filter(|v| *v > 0.0)
                .collect()
        };

        // ---- legend
        let items: Vec<LegendItem> = self
            .series
            .iter()
            .enumerate()
            .map(|(i, s)| LegendItem {
                label: s.label.clone(),
                color: self.color_of(i),
                swatch: Swatch::Fill(crate::theme::FillStyle::Solid),
            })
            .collect();
        let legend_pos = self
            .legend
            .or(if self.series.len() > 1 {
                Some(LegendPosition::Auto)
            } else {
                None
            })
            .filter(|p| *p != LegendPosition::Hidden);
        let legend_layout = legend_pos.map(|_| legend::measure(&canvas, &items));

        // ---- geometry: leave room for spoke labels around the outside
        let mut area = Rect::new(pad, top, self.width - 2.0 * pad, self.height - top - pad);
        if let (Some(LegendPosition::Right), Some(l)) = (legend_pos, &legend_layout) {
            area.w -= l.w + 20.0;
        }
        let size = th.label_size * 0.85;
        let cap = th.font.cap_height(size);
        let mut labels = self.labels.clone();
        labels.resize(n, String::new());
        let label_w = labels
            .iter()
            .map(|l| th.measure(l, size))
            .fold(0.0, f64::max);
        let label_h = labels
            .iter()
            .map(|l| th.block_size(l, size).1)
            .fold(cap, f64::max);
        let r_w = area.w / 2.0 - label_w - 16.0;
        let r_h = area.h / 2.0 - label_h - 12.0;
        let r = r_w.min(r_h).max(20.0);
        let c = area.center();
        let vertex = |i: usize, v: f64| c + spoke_dir(i, n) * (r * (v.max(0.0) / max).min(1.15));

        // ---- grid: rings, outer ring, spokes
        let grid = Stroke::new(ink.with_alpha(0.35), sw * 0.5).wobble(0.6);
        for v in &rings {
            if (*v - max).abs() > 1e-9 {
                let poly: Vec<Point> = (0..n).map(|i| vertex(i, *v)).collect();
                canvas.outline(&poly, &grid);
            }
        }
        let outer: Vec<Point> = (0..n).map(|i| vertex(i, max)).collect();
        let ink_stroke = canvas.ink();
        canvas.outline(&outer, &ink_stroke);
        let spoke = Stroke::new(ink, sw * 0.6).wobble(0.5);
        for p in &outer {
            canvas.line(c, *p, &spoke);
        }

        // ---- series
        let mut obstacles: Vec<Rect> = Vec::new();
        for (si, s) in self.series.iter().enumerate() {
            let color = self.color_of(si);
            let poly: Vec<Point> = (0..n)
                .map(|i| {
                    let v = s
                        .values
                        .get(i)
                        .copied()
                        .filter(|v| v.is_finite())
                        .unwrap_or(0.0);
                    vertex(i, v)
                })
                .collect();
            canvas.begin_group(&format!("series series-{si}"));
            canvas.paint(&poly, color.with_alpha(color.a * self.area_opacity));
            canvas.outline(&poly, &Stroke::new(color, sw));
            if self.markers {
                for p in &poly {
                    let dot = Canvas::circle_pts(*p, sw * 1.4);
                    canvas.paint(&dot, color);
                    canvas.outline(&dot, &Stroke::new(color, sw * 0.6).wobble(0.15));
                }
            }
            canvas.end_group();
            obstacles.extend(
                poly.iter()
                    .map(|p| Rect::new(p.x, p.y, 0.0, 0.0).inflate(6.0)),
            );
        }

        // ---- ring values along the top spoke
        if self.tick_labels {
            let ts = canvas
                .text_style(th.tick_size * 0.9)
                .anchor(Anchor::Start)
                .valign(VAlign::Middle);
            // The outermost ring is skipped: it would collide with the top
            // spoke's label, and its value follows from the others.
            for v in rings.iter().filter(|v| (**v - max).abs() > 1e-9) {
                let p = vertex(0, *v);
                canvas.text(&format_tick(*v, step), pt(p.x + 6.0, p.y), &ts);
            }
        }

        // ---- spoke labels
        for (i, label) in labels.iter().enumerate() {
            if label.is_empty() {
                continue;
            }
            let d = spoke_dir(i, n);
            let p = c + d * (r + 10.0);
            let anchor = if d.x > 0.15 {
                Anchor::Start
            } else if d.x < -0.15 {
                Anchor::End
            } else {
                Anchor::Middle
            };
            let valign = if d.y < -0.5 {
                VAlign::Bottom
            } else if d.y > 0.5 {
                VAlign::Top
            } else {
                VAlign::Middle
            };
            let ts = canvas.text_style(size).anchor(anchor).valign(valign);
            canvas.text(label, p, &ts);
            let (bw, bh) = th.block_size(label, size);
            let x0 = match anchor {
                Anchor::Start => p.x,
                Anchor::Middle => p.x - bw / 2.0,
                Anchor::End => p.x - bw,
            };
            let y0 = match valign {
                VAlign::Bottom => p.y - bh,
                VAlign::Top => p.y,
                _ => p.y - bh / 2.0,
            };
            obstacles.push(Rect::new(x0, y0, bw, bh));
        }
        // The outer ring itself.
        obstacles.extend(
            outer
                .iter()
                .map(|p| Rect::new(p.x, p.y, 0.0, 0.0).inflate(8.0)),
        );
        obstacles.push(Rect::new(c.x - r * 0.7, c.y - r * 0.7, r * 1.4, r * 1.4));

        if let (Some(pos), Some(layout)) = (legend_pos, &legend_layout) {
            let (x, y) = match pos {
                LegendPosition::Right => (area.right() + 20.0, c.y - layout.h / 2.0),
                p => legend::place_avoiding(p, area, layout, &obstacles),
            };
            legend::draw(&mut canvas, &items, layout, x, y);
        }
        canvas.finish()
    }
}
