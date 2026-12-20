//! Line charts.

use crate::canvas::{Canvas, Stroke};
use crate::color::Color;
use crate::font::{Anchor, VAlign};
use crate::geom::{Point, Rect, monotone_curve, pt};
use crate::theme::{FillStyle, Theme};

use super::axes::{self, AxesConfig, XAxis};
use super::legend::{LegendItem, LegendPosition, Swatch};
use super::{Chart, axes_builders, common_builders};

/// Markers drawn at each data point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(
    feature = "spec",
    derive(serde::Deserialize),
    serde(rename_all = "kebab-case")
)]
pub enum Marker {
    #[default]
    None,
    /// Small filled dot.
    Dot,
    /// Small open circle.
    Circle,
}

#[derive(Debug, Clone)]
struct Series {
    label: String,
    points: Vec<(f64, f64)>,
    color: Option<Color>,
    dashed: bool,
}

#[derive(Debug, Clone)]
struct Annotation {
    text: String,
    target: (f64, f64),
    offset: (f64, f64),
}

/// A line chart. The x axis is either categorical ([`LineChart::labels`] +
/// [`LineChart::series`]) or numeric ([`LineChart::series_xy`]).
///
/// ```
/// use xkcd::{Chart, LineChart};
///
/// let svg = LineChart::new()
///     .title("Productivity")
///     .labels(["Mon", "Tue", "Wed", "Thu", "Fri"])
///     .series("Me", [5.0, 6.0, 4.0, 2.0, 0.5])
///     .annotate("COFFEE RAN OUT", (2.0, 4.0), (40.0, -60.0))
///     .to_svg();
/// assert!(svg.contains("<path"));
/// ```
#[derive(Debug, Clone)]
pub struct LineChart {
    title: Option<String>,
    width: f64,
    height: f64,
    theme: Theme,
    axes: AxesConfig,
    legend: Option<LegendPosition>,
    labels: Vec<String>,
    series: Vec<Series>,
    smooth: bool,
    lines: bool,
    marker: Marker,
    zero: bool,
    annotations: Vec<Annotation>,
}

impl Default for LineChart {
    fn default() -> Self {
        Self::new()
    }
}

impl LineChart {
    pub fn new() -> Self {
        LineChart {
            title: None,
            width: 600.0,
            height: 400.0,
            theme: Theme::default(),
            axes: AxesConfig::default(),
            legend: None,
            labels: Vec::new(),
            series: Vec::new(),
            smooth: true,
            lines: true,
            marker: Marker::None,
            zero: false,
            annotations: Vec::new(),
        }
    }

    common_builders!();
    axes_builders!();

    /// Category names along the x axis. Value `i` of every series is
    /// plotted above label `i`.
    pub fn labels<I, S>(mut self, labels: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.labels = labels.into_iter().map(Into::into).collect();
        self
    }

    /// Add a series of y values at x = 0, 1, 2, ...
    pub fn series(self, label: impl Into<String>, values: impl IntoIterator<Item = f64>) -> Self {
        let pts = values.into_iter().enumerate().map(|(i, v)| (i as f64, v));
        self.series_xy(label, pts)
    }

    /// Add a series of `(x, y)` points.
    pub fn series_xy(
        mut self,
        label: impl Into<String>,
        points: impl IntoIterator<Item = (f64, f64)>,
    ) -> Self {
        self.series.push(Series {
            label: label.into(),
            points: points.into_iter().collect(),
            color: None,
            dashed: false,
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

    /// Make the most recently added series dashed.
    pub fn dashed(mut self) -> Self {
        if let Some(s) = self.series.last_mut() {
            s.dashed = true;
        }
        self
    }

    /// Smooth lines with monotone curves (default) or join points with
    /// straight segments.
    pub fn smooth(mut self, on: bool) -> Self {
        self.smooth = on;
        self
    }

    /// Draw connecting lines (default). Turn off for a scatter plot; points
    /// then get [`Marker::Dot`] unless another marker is set.
    pub fn lines(mut self, on: bool) -> Self {
        self.lines = on;
        self
    }

    /// Markers at each data point.
    pub fn markers(mut self, m: Marker) -> Self {
        self.marker = m;
        self
    }

    /// Always include y = 0 in the y range.
    pub fn include_zero(mut self, on: bool) -> Self {
        self.zero = on;
        self
    }

    /// The classic xkcd note: `text` placed `offset` pixels away from the
    /// data point `target`, joined to it by a curved hand-drawn line.
    pub fn annotate(
        mut self,
        text: impl Into<String>,
        target: (f64, f64),
        offset: (f64, f64),
    ) -> Self {
        self.annotations.push(Annotation {
            text: text.into(),
            target,
            offset,
        });
        self
    }

    fn color_of(&self, i: usize) -> Color {
        self.series[i].color.unwrap_or_else(|| self.theme.color(i))
    }

    fn extent(&self) -> ((f64, f64), (f64, f64)) {
        let mut xs = (f64::INFINITY, f64::NEG_INFINITY);
        let mut ys = (f64::INFINITY, f64::NEG_INFINITY);
        for (x, y) in self.series.iter().flat_map(|s| &s.points) {
            if x.is_finite() && y.is_finite() {
                xs = (xs.0.min(*x), xs.1.max(*x));
                ys = (ys.0.min(*y), ys.1.max(*y));
            }
        }
        if !xs.0.is_finite() {
            xs = (0.0, 1.0);
            ys = (0.0, 1.0);
        }
        (xs, ys)
    }
}

impl Chart for LineChart {
    fn theme(&self) -> &Theme {
        &self.theme
    }

    fn to_svg(&self) -> String {
        let mut canvas = Canvas::new(self.width, self.height, &self.theme);
        if let Some(t) = &self.title {
            canvas.set_title(t);
        }
        let (xr, yr) = self.extent();
        let x_axis = if self.labels.is_empty() {
            XAxis::Numeric { lo: xr.0, hi: xr.1 }
        } else {
            let n = self.labels.len().max(xr.1.max(0.0).ceil() as usize + 1);
            let mut l = self.labels.clone();
            l.resize(n, String::new());
            XAxis::Categories(l)
        };
        let items: Vec<LegendItem> = self
            .series
            .iter()
            .enumerate()
            .map(|(i, s)| LegendItem {
                label: s.label.clone(),
                color: self.color_of(i),
                swatch: if self.lines {
                    Swatch::Line
                } else {
                    Swatch::Dot
                },
            })
            .collect();
        let legend_pos = self.legend.or(if items.len() > 1 {
            Some(LegendPosition::Auto)
        } else {
            None
        });

        let frame = axes::layout(
            &canvas,
            self.title.as_deref(),
            &self.axes,
            &x_axis,
            yr,
            self.zero,
            legend_pos,
            &items,
        );
        frame.draw_background(&mut canvas, self.title.as_deref(), &self.axes);
        frame.draw_axes(&mut canvas, &self.axes);

        let sw = self.theme.stroke_width;
        let halo = if self.theme.halo { sw * 0.9 } else { 0.0 };
        let mut screen_series: Vec<Vec<Point>> = Vec::new();
        let mut obstacles: Vec<Rect> = Vec::new();
        // Keep data inside the plot (with a little slack for wobble).
        canvas.begin_clip(frame.plot.inflate(sw * 2.0));
        for (i, s) in self.series.iter().enumerate() {
            let mut pts: Vec<Point> = s
                .points
                .iter()
                .filter(|(x, y)| x.is_finite() && y.is_finite())
                .map(|(x, y)| pt(frame.x.map(*x), frame.y.map(*y)))
                .collect();
            pts.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap());
            canvas.begin_group(&format!("series series-{i}"));
            let path = if self.smooth {
                monotone_curve(&pts, 12)
            } else {
                pts.clone()
            };
            let mut st = Stroke::new(self.color_of(i), sw).halo(halo);
            if s.dashed {
                st = st.dash(sw * 4.0, sw * 3.0);
            }
            if self.lines && path.len() >= 2 {
                canvas.polyline(&path, &st);
            }
            let path = if self.lines { path } else { Vec::new() };
            obstacles.extend(
                pts.iter()
                    .map(|p| Rect::new(p.x, p.y, 0.0, 0.0).inflate(sw * 2.5)),
            );
            obstacles.extend(path.windows(2).map(|w| {
                Rect::new(
                    w[0].x.min(w[1].x),
                    w[0].y.min(w[1].y),
                    (w[0].x - w[1].x).abs(),
                    (w[0].y - w[1].y).abs(),
                )
                .inflate(sw * 2.0)
            }));
            canvas.end_group();
            screen_series.push(pts);
        }

        let marker = match (self.marker, self.lines) {
            (Marker::None, false) => Marker::Dot,
            (m, _) => m,
        };
        if marker != Marker::None {
            for (i, pts) in screen_series.iter().enumerate() {
                let color = self.color_of(i);
                for p in pts {
                    let r = if self.lines { sw * 1.5 } else { sw * 1.9 };
                    let c = Canvas::circle_pts(*p, r);
                    let outline = Stroke::new(color, sw * 0.8).wobble(0.15);
                    match marker {
                        Marker::Dot => {
                            let ring = Canvas::circle_pts(*p, r + sw * 0.8);
                            canvas.paint(&ring, self.theme.background);
                            canvas.fill(&c, FillStyle::Solid, color);
                            canvas.outline(&c, &outline);
                        }
                        Marker::Circle => {
                            canvas.paint(&c, self.theme.background);
                            canvas.outline(&c, &outline);
                        }
                        Marker::None => {}
                    }
                }
            }
        }

        canvas.end_clip();
        obstacles.extend(frame.draw_rules(&mut canvas, &self.axes));

        for a in &self.annotations {
            let target = pt(frame.x.map(a.target.0), frame.y.map(a.target.1));
            let tp = target + pt(a.offset.0, a.offset.1);
            let size = self.theme.label_size * 0.9;
            let anchor = if a.offset.0 < -1.0 {
                Anchor::End
            } else if a.offset.0 > 1.0 {
                Anchor::Start
            } else {
                Anchor::Middle
            };
            let (bw, bh) = self.theme.block_size(&a.text, size);
            // Start the leader at the edge of the text block facing the target.
            let start = match anchor {
                Anchor::End => tp + pt(6.0, 0.0),
                Anchor::Start => tp - pt(6.0, 0.0),
                Anchor::Middle => {
                    tp + pt(
                        0.0,
                        if a.offset.1 < 0.0 {
                            bh / 2.0 + 8.0
                        } else {
                            -bh / 2.0 - 8.0
                        },
                    )
                }
            };
            let dir = target - start;
            let len = dir.len();
            if len > 12.0 {
                let end = target - dir.normalized() * 7.0;
                // Bend the leader a little, like a quick flick of the pen.
                let bend = dir.perp().normalized()
                    * (len * 0.18)
                    * if a.offset.0 >= 0.0 { 1.0 } else { -1.0 };
                let ctrl = start.lerp(end, 0.5) + bend;
                let curve: Vec<Point> = (0..=24)
                    .map(|k| {
                        let t = k as f64 / 24.0;
                        start * ((1.0 - t) * (1.0 - t))
                            + ctrl * (2.0 * t * (1.0 - t))
                            + end * (t * t)
                    })
                    .collect();
                let st = Stroke::new(self.theme.ink, sw * 0.7).wobble(0.4);
                canvas.polyline(&curve, &st);
            }
            let ts = canvas
                .text_style(size)
                .anchor(anchor)
                .valign(VAlign::Middle);
            canvas.text(&a.text, tp, &ts);
            let x0 = match anchor {
                Anchor::Start => tp.x,
                Anchor::Middle => tp.x - bw / 2.0,
                Anchor::End => tp.x - bw,
            };
            obstacles.push(Rect::new(x0, tp.y - bh / 2.0, bw, bh));
        }

        frame.draw_legend(&mut canvas, &items, &obstacles);
        canvas.finish()
    }
}
