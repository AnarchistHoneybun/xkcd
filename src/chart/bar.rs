//! Bar charts.

use crate::canvas::Canvas;
use crate::color::Color;
use crate::font::{Anchor, VAlign};
use crate::geom::{Rect, pt};
use crate::scale::format_tick;
use crate::theme::{FillStyle, Theme};

use super::axes::{self, AxesConfig, XAxis};
use super::legend::{LegendItem, LegendPosition, Swatch};
use super::{Chart, axes_builders, common_builders};

#[derive(Debug, Clone)]
struct Series {
    label: String,
    values: Vec<f64>,
    color: Option<Color>,
}

/// A vertical bar chart with one or more series. Multiple series are
/// drawn grouped side by side, or stacked with [`BarChart::stacked`].
///
/// ```
/// use xkcd::{BarChart, Chart};
///
/// let svg = BarChart::new()
///     .title("Things I own")
///     .labels(["Pens", "Mugs", "Cables"])
///     .series("Count", [12.0, 7.0, 340.0])
///     .to_svg();
/// assert!(svg.starts_with("<svg"));
/// ```
#[derive(Debug, Clone)]
pub struct BarChart {
    title: Option<String>,
    width: f64,
    height: f64,
    theme: Theme,
    axes: AxesConfig,
    legend: Option<LegendPosition>,
    labels: Vec<String>,
    series: Vec<Series>,
    stacked: bool,
    show_values: bool,
    colorful: bool,
    fill: Option<FillStyle>,
    bar_width: f64,
}

impl Default for BarChart {
    fn default() -> Self {
        Self::new()
    }
}

impl BarChart {
    pub fn new() -> Self {
        BarChart {
            title: None,
            width: 600.0,
            height: 400.0,
            theme: Theme::default(),
            axes: AxesConfig {
                zero_line: true,
                ..AxesConfig::default()
            },
            legend: None,
            labels: Vec::new(),
            series: Vec::new(),
            stacked: false,
            show_values: false,
            colorful: false,
            fill: None,
            bar_width: 0.6,
        }
    }

    common_builders!();
    axes_builders!();

    /// Category names along the x axis.
    pub fn labels<I, S>(mut self, labels: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.labels = labels.into_iter().map(Into::into).collect();
        self
    }

    /// Add a series: one value per category.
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

    /// Add a series with an explicit color.
    pub fn series_colored(
        mut self,
        label: impl Into<String>,
        values: impl IntoIterator<Item = f64>,
        color: impl Into<Color>,
    ) -> Self {
        self.series.push(Series {
            label: label.into(),
            values: values.into_iter().collect(),
            color: Some(color.into()),
        });
        self
    }

    /// Stack series on top of each other instead of grouping them.
    pub fn stacked(mut self, on: bool) -> Self {
        self.stacked = on;
        self
    }

    /// Write each bar's value above it.
    pub fn show_values(mut self, on: bool) -> Self {
        self.show_values = on;
        self
    }

    /// With a single series, give each bar its own palette color.
    pub fn colorful(mut self, on: bool) -> Self {
        self.colorful = on;
        self
    }

    /// How bars are filled (defaults to the theme's fill style).
    pub fn fill(mut self, style: FillStyle) -> Self {
        self.fill = Some(style);
        self
    }

    /// Fraction of each category slot covered by bars, `0.1..=1.0`.
    pub fn bar_width(mut self, frac: f64) -> Self {
        self.bar_width = frac.clamp(0.1, 1.0);
        self
    }

    fn n_categories(&self) -> usize {
        self.series
            .iter()
            .map(|s| s.values.len())
            .max()
            .unwrap_or(0)
            .max(self.labels.len())
    }

    fn color_of(&self, si: usize, ci: usize) -> Color {
        if let Some(c) = self.series[si].color {
            return c;
        }
        if self.colorful && self.series.len() == 1 {
            self.theme.color(ci)
        } else {
            self.theme.color(si)
        }
    }

    fn legend_items(&self, fill: FillStyle) -> Vec<LegendItem> {
        if self.colorful && self.series.len() == 1 {
            // One entry per category, matching the per-bar colors.
            return (0..self.n_categories())
                .map(|c| LegendItem {
                    label: self.labels.get(c).cloned().unwrap_or_default(),
                    color: self.color_of(0, c),
                    swatch: Swatch::Fill(fill),
                })
                .collect();
        }
        self.series
            .iter()
            .enumerate()
            .map(|(i, s)| LegendItem {
                label: s.label.clone(),
                color: self.color_of(i, 0),
                swatch: Swatch::Fill(fill),
            })
            .collect()
    }

    fn y_extent(&self) -> (f64, f64) {
        let n = self.n_categories();
        let mut lo: f64 = 0.0;
        let mut hi: f64 = 0.0;
        if self.stacked {
            for c in 0..n {
                let (mut pos, mut neg) = (0.0, 0.0);
                for s in &self.series {
                    let v = s.values.get(c).copied().unwrap_or(0.0);
                    if !v.is_finite() {
                        continue;
                    }
                    if v >= 0.0 { pos += v } else { neg += v }
                }
                hi = hi.max(pos);
                lo = lo.min(neg);
            }
        } else {
            for v in self
                .series
                .iter()
                .flat_map(|s| &s.values)
                .filter(|v| v.is_finite())
            {
                hi = hi.max(*v);
                lo = lo.min(*v);
            }
        }
        (lo, hi)
    }
}

impl Chart for BarChart {
    fn theme(&self) -> &Theme {
        &self.theme
    }

    fn to_svg(&self) -> String {
        let mut canvas = Canvas::new(self.width, self.height, &self.theme);
        if let Some(t) = &self.title {
            canvas.set_title(t);
        }
        let n = self.n_categories();
        let mut labels = self.labels.clone();
        labels.resize(n, String::new());

        let fill = self.fill.unwrap_or(self.theme.fill);
        let items = self.legend_items(fill);
        let legend_pos = self.legend.or(if self.series.len() > 1 {
            Some(LegendPosition::Auto)
        } else {
            None
        });

        let frame = axes::layout(
            &canvas,
            self.title.as_deref(),
            &self.axes,
            &XAxis::Categories(labels),
            self.y_extent(),
            true,
            legend_pos,
            &items,
        );
        frame.draw_background(&mut canvas, self.title.as_deref(), &self.axes);

        let ink = canvas.ink();
        let groups = if self.stacked {
            1
        } else {
            self.series.len().max(1)
        };
        let slot = frame.band * self.bar_width;
        let bw = slot / groups as f64;
        let mut value_labels = Vec::new();
        let mut obstacles = Vec::new();

        for c in 0..n {
            let cx = frame.x.map(c as f64);
            let (mut pos_acc, mut neg_acc) = (0.0, 0.0);
            for (si, s) in self.series.iter().enumerate() {
                let v = s.values.get(c).copied().unwrap_or(0.0);
                if !v.is_finite() || v == 0.0 {
                    continue;
                }
                let (base, top, x) = if self.stacked {
                    let base = if v >= 0.0 { pos_acc } else { neg_acc };
                    if v >= 0.0 {
                        pos_acc += v
                    } else {
                        neg_acc += v
                    }
                    (base, base + v, cx - slot / 2.0)
                } else {
                    (0.0, v, cx - slot / 2.0 + si as f64 * bw)
                };
                let (ya, yb) = (frame.y.map(base), frame.y.map(top));
                let inset = if groups > 1 { bw * 0.06 } else { 0.0 };
                let r = Rect::new(x + inset, ya.min(yb), bw - 2.0 * inset, (ya - yb).abs());
                // Bars are open at the bottom: drawn as three sides,
                // the axis closes them.
                let pts = Canvas::rect_pts(r);
                obstacles.push(r);
                let color = self.color_of(si, c);
                canvas.fill(&pts, fill, color);
                let sides = if v >= 0.0 {
                    vec![pts[3], pts[0], pts[1], pts[2]]
                } else {
                    vec![pts[0], pts[3], pts[2], pts[1]]
                };
                if self.stacked && base != 0.0 {
                    canvas.outline(&pts, &ink);
                } else {
                    canvas.polyline(&sides, &ink);
                }
                if self.show_values && (!self.stacked || si == self.series.len() - 1) {
                    let shown = if self.stacked {
                        if v >= 0.0 { pos_acc } else { neg_acc }
                    } else {
                        v
                    };
                    let ty = if shown >= 0.0 {
                        frame.y.map(shown) - 6.0
                    } else {
                        frame.y.map(shown) + 6.0
                    };
                    let lx = if self.stacked { cx } else { r.center().x };
                    value_labels.push((lx, ty, shown, shown >= 0.0));
                }
            }
        }
        frame.draw_axes(&mut canvas, &self.axes);

        let size = self.theme.tick_size;
        for (x, y, v, up) in value_labels {
            let ts = canvas
                .text_style(size)
                .anchor(Anchor::Middle)
                .valign(if up { VAlign::Baseline } else { VAlign::Top });
            canvas.text(
                &format_tick(v, if v.fract() == 0.0 { 1.0 } else { 0.1 }),
                pt(x, y),
                &ts,
            );
        }

        obstacles.extend(frame.draw_rules(&mut canvas, &self.axes));
        frame.draw_legend(&mut canvas, &items, &obstacles);
        canvas.finish()
    }
}
