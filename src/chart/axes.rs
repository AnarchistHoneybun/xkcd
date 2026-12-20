//! Layout and drawing of x/y axes, shared by bar and line charts.

use crate::canvas::{Canvas, Stroke};
use crate::font::{Anchor, VAlign};
use crate::geom::{Rect, pt};
use crate::scale::{LinearScale, format_tick, nice_domain, nice_step, ticks};

use super::legend::{self, LegendItem, LegendLayout, LegendPosition};

/// User-facing axis options (set through chart builder methods).
#[derive(Debug, Clone)]
pub(crate) struct AxesConfig {
    pub x_label: Option<String>,
    pub y_label: Option<String>,
    pub y_ticks: usize,
    pub y_range: Option<(f64, f64)>,
    pub arrows: bool,
    pub grid: bool,
    /// Dashed line at y = 0 when the range spans zero.
    pub zero_line: bool,
    pub y_label_pos: YLabelPosition,
    /// Draw the y axis line and its tick marks.
    pub y_axis: bool,
    /// Show x tick labels.
    pub x_ticks: bool,
    /// Draw the x axis line (and tick marks on numeric axes).
    pub x_axis: bool,
    /// Hand-placed y ticks, replacing the automatic ones.
    pub y_tick_labels: Option<Vec<(f64, String)>>,
    /// Hand-placed x ticks, replacing the automatic ones.
    pub x_tick_labels: Option<Vec<(f64, String)>>,
    /// Double-headed arrow beside a [`YLabelPosition::Side`] label, for
    /// axes that read as a scale ("not cool" ↕ "pretty funny").
    pub y_label_arrow: bool,
    pub rules: Vec<Rule>,
}

/// Where the y-axis label goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(
    feature = "spec",
    derive(serde::Deserialize),
    serde(rename_all = "kebab-case")
)]
pub enum YLabelPosition {
    /// Rotated 90°, running up the left side (the usual chart style).
    #[default]
    Rotated,
    /// Upright, to the left of the axis (the comic style; use `\n` to wrap).
    Side,
    /// Upright, above the top of the y axis.
    Top,
}

/// A dashed reference line with an optional note.
#[derive(Debug, Clone)]
pub(crate) struct Rule {
    pub vertical: bool,
    pub at: f64,
    pub label: String,
}

impl Default for AxesConfig {
    fn default() -> Self {
        AxesConfig {
            x_label: None,
            y_label: None,
            y_ticks: 5,
            y_range: None,
            arrows: false,
            grid: false,
            zero_line: false,
            y_label_pos: YLabelPosition::Rotated,
            y_axis: true,
            x_ticks: true,
            x_axis: true,
            y_tick_labels: None,
            x_tick_labels: None,
            y_label_arrow: false,
            rules: Vec::new(),
        }
    }
}

/// What the x axis shows.
#[derive(Debug, Clone)]
pub(crate) enum XAxis {
    /// One slot per label; data index `i` sits in the middle of slot `i`.
    Categories(Vec<String>),
    /// Continuous values with nice ticks.
    Numeric { lo: f64, hi: f64 },
}

/// The computed layout for an XY chart.
pub(crate) struct Frame {
    pub plot: Rect,
    pub x: LinearScale,
    pub y: LinearScale,
    /// Pixel width of one category slot (categorical axes only).
    pub band: f64,
    y_ticks: Vec<(f64, String)>,
    /// The side y label shares its column with the y tick labels (they sit
    /// above and below it) instead of getting its own.
    y_label_shared: bool,
    x_ticks: Vec<(f64, String)>,
    x_rotate: bool,
    legend: Option<(LegendPosition, LegendLayout)>,
}

const PAD: f64 = 14.0;
const TICK_LEN: f64 = 6.0;
/// Horizontal room taken by the arrow beside a side y label.
const ARROW_W: f64 = 14.0;
/// Free space kept between the arrow tips and the text around them.
const ARROW_GAP: f64 = 8.0;

#[allow(clippy::too_many_arguments)]
pub(crate) fn layout(
    canvas: &Canvas,
    title: Option<&str>,
    cfg: &AxesConfig,
    x_axis: &XAxis,
    y_data: (f64, f64),
    include_zero: bool,
    legend_pos: Option<LegendPosition>,
    legend_items: &[LegendItem],
) -> Frame {
    let th = canvas.theme;

    // ---- y domain + ticks
    let (mut dlo, mut dhi) = y_data;
    if !dlo.is_finite() || !dhi.is_finite() {
        (dlo, dhi) = (0.0, 1.0);
    }
    if include_zero {
        dlo = dlo.min(0.0);
        dhi = dhi.max(0.0);
    }
    for (v, _) in cfg.y_tick_labels.iter().flatten() {
        dlo = dlo.min(*v);
        dhi = dhi.max(*v);
    }
    let want = cfg.y_ticks.max(2);
    let (ylo, yhi, ystep) = match cfg.y_range {
        Some((lo, hi)) => (lo, hi, nice_step(hi - lo, want)),
        None => nice_domain(dlo, dhi, want),
    };
    let in_range = |v: f64| v >= ylo - 1e-9 && v <= yhi + 1e-9;
    let y_ticks: Vec<(f64, String)> = if let Some(custom) = &cfg.y_tick_labels {
        custom
            .iter()
            .filter(|(v, _)| in_range(*v))
            .cloned()
            .collect()
    } else if cfg.y_ticks == 0 {
        Vec::new()
    } else {
        let first = (ylo / ystep - 1e-9).ceil() * ystep;
        ticks(first, yhi, ystep)
            .into_iter()
            .filter(|v| in_range(*v))
            .map(|v| (v, format_tick(v, ystep)))
            .collect()
    };
    let ytick_w = y_ticks
        .iter()
        .map(|(_, l)| th.block_size(l, th.tick_size).0)
        .fold(0.0, f64::max);

    // ---- legend
    let legend = match legend_pos {
        Some(LegendPosition::Hidden) | None => None,
        Some(p) if !legend_items.is_empty() => Some((p, legend::measure(canvas, legend_items))),
        _ => None,
    };

    // ---- margins
    let mut top = PAD + th.font.cap_height(th.tick_size);
    if let Some(t) = title {
        top = PAD + th.block_size(t, th.title_size).1 + 24.0;
    }
    let tick_gap = if ytick_w > 0.0 { TICK_LEN + 8.0 } else { 6.0 };
    let mut left = PAD + ytick_w + tick_gap;
    let mut y_label_shared = false;
    if let Some(yl) = &cfg.y_label {
        let (bw, bh) = th.block_size(yl, th.label_size);
        match cfg.y_label_pos {
            YLabelPosition::Rotated => left += th.font.cap_height(th.label_size) + 16.0,
            YLabelPosition::Side => {
                let col = bw
                    + if cfg.y_label_arrow {
                        ARROW_W + 6.0
                    } else {
                        0.0
                    };
                y_label_shared =
                    side_label_fits_between_ticks(canvas, cfg, &y_ticks, (ylo, yhi), bh, top);
                if y_label_shared {
                    left = PAD + ytick_w.max(col) + tick_gap;
                } else {
                    left += col + 16.0;
                }
            }
            YLabelPosition::Top => top += bh + 14.0,
        }
    }
    // Room for notes on vertical rules.
    if cfg.rules.iter().any(|r| r.vertical && !r.label.is_empty()) {
        let h = cfg
            .rules
            .iter()
            .filter(|r| r.vertical)
            .map(|r| th.block_size(&r.label, th.label_size * 0.85).1)
            .fold(0.0, f64::max);
        top += h * 0.3;
    }
    let mut right = PAD + 6.0;
    if let Some((LegendPosition::Right, l)) = &legend {
        right += l.w + 16.0;
    }
    if cfg.arrows {
        top += 6.0;
        right += 6.0;
    }
    let plot_w = (canvas.width - left - right).max(10.0);

    // ---- x ticks
    let (x_scale, band, x_ticks) = match x_axis {
        XAxis::Categories(labels) => {
            let n = labels.len().max(1) as f64;
            let sc = LinearScale::new((-0.5, n - 0.5), (left, left + plot_w));
            let ticks: Vec<(f64, String)> = labels
                .iter()
                .enumerate()
                .map(|(i, l)| (i as f64, l.clone()))
                .collect();
            (sc, plot_w / n, ticks)
        }
        XAxis::Numeric { lo, hi } => {
            let want = ((plot_w / 90.0) as usize).clamp(2, 10);
            let (mut lo, mut hi) = (*lo, *hi);
            for (v, _) in cfg.x_tick_labels.iter().flatten() {
                lo = lo.min(*v);
                hi = hi.max(*v);
            }
            let (lo, hi, step) = nice_domain(lo, hi, want);
            let sc = LinearScale::new((lo, hi), (left, left + plot_w));
            let t = ticks(lo, hi, step)
                .into_iter()
                .map(|v| (v, format_tick(v, step)))
                .collect();
            (sc, 0.0, t)
        }
    };
    let x_ticks = match (&cfg.x_tick_labels, cfg.x_ticks) {
        (_, false) => Vec::new(),
        (Some(custom), true) => custom.clone(),
        (None, true) => x_ticks,
    };
    let x_rotate = matches!(x_axis, XAxis::Categories(_))
        && x_ticks
            .iter()
            .any(|(_, l)| th.measure(l, th.tick_size) > band * 0.92);
    let xtick_h = if x_ticks.is_empty() {
        0.0
    } else if x_rotate {
        let maxw = x_ticks
            .iter()
            .map(|(_, l)| th.measure(l, th.tick_size))
            .fold(0.0, f64::max);
        maxw * 0.574 + th.font.cap_height(th.tick_size) // sin(35°)
    } else {
        x_ticks
            .iter()
            .map(|(_, l)| th.block_size(l, th.tick_size).1)
            .fold(th.font.cap_height(th.tick_size), f64::max)
    };
    let mut bottom = PAD + xtick_h + 12.0;
    if let Some(xl) = &cfg.x_label {
        bottom += th.block_size(xl, th.label_size).1 + 14.0;
    }
    let plot_h = (canvas.height - top - bottom).max(10.0);
    let plot = Rect::new(left, top, plot_w, plot_h);

    Frame {
        plot,
        x: x_scale,
        y: LinearScale::new((ylo, yhi), (plot.bottom(), plot.top())),
        band,
        y_ticks,
        y_label_shared,
        x_ticks,
        x_rotate,
        legend,
    }
}

/// Whether a side y label (plus its arrow) can sit in the same column as
/// hand-placed y tick labels, in the gap between the ticks above and below
/// the middle of the axis.
fn side_label_fits_between_ticks(
    canvas: &Canvas,
    cfg: &AxesConfig,
    y_ticks: &[(f64, String)],
    (ylo, yhi): (f64, f64),
    label_h: f64,
    top: f64,
) -> bool {
    let th = canvas.theme;
    if cfg.y_tick_labels.is_none() || y_ticks.is_empty() || yhi <= ylo {
        return false;
    }
    // Rough plot height: the exact value depends on the x tick layout,
    // which depends on this decision, so leave some slack instead.
    let mut bottom = PAD + th.font.cap_height(th.tick_size) * 2.0 + 12.0;
    if let Some(xl) = &cfg.x_label {
        bottom += th.block_size(xl, th.label_size).1 + 14.0;
    }
    let plot_h = canvas.height - top - bottom;
    // Everything in px up from the bottom of the plot.
    let mid = plot_h / 2.0;
    let arrow = if cfg.y_label_arrow {
        ARROW_GAP + 14.0
    } else {
        0.0
    };
    let (need_lo, need_hi) = (mid - label_h / 2.0 - arrow, mid + label_h / 2.0 + arrow);
    y_ticks.iter().all(|(v, l)| {
        let y = (v - ylo) / (yhi - ylo) * plot_h;
        let half = th.block_size(l, th.tick_size).1 / 2.0;
        if y < mid {
            y + half + ARROW_GAP <= need_lo
        } else {
            y - half - ARROW_GAP >= need_hi
        }
    })
}

impl Frame {
    /// Title, axis labels, and grid: things that go under the data.
    pub fn draw_background(&self, canvas: &mut Canvas, title: Option<&str>, cfg: &AxesConfig) {
        let th = canvas.theme;
        let (w, h) = (canvas.width, canvas.height);
        let (title_size, label_size, ink, sw) =
            (th.title_size, th.label_size, th.ink, th.stroke_width);
        if let Some(t) = title {
            let ts = canvas
                .text_style(title_size)
                .anchor(Anchor::Middle)
                .valign(VAlign::Top);
            canvas.text(t, pt(w / 2.0, PAD), &ts);
        }
        if let Some(xl) = &cfg.x_label {
            let ts = canvas
                .text_style(label_size)
                .anchor(Anchor::Middle)
                .valign(VAlign::Bottom);
            canvas.text(xl, pt(self.plot.center().x, h - PAD), &ts);
        }
        if let Some(yl) = &cfg.y_label {
            let ts = canvas.text_style(label_size);
            match cfg.y_label_pos {
                YLabelPosition::Rotated => {
                    let ts = ts
                        .anchor(Anchor::Middle)
                        .valign(VAlign::Top)
                        .angle(-std::f64::consts::FRAC_PI_2);
                    // Rotated -90°: "top" of the text faces left, so x = PAD.
                    canvas.text(yl, pt(PAD, self.plot.center().y), &ts);
                }
                YLabelPosition::Side => {
                    let (bw, bh) = th.block_size(yl, label_size);
                    let cy = self.plot.center().y;
                    let arrow_w = if cfg.y_label_arrow {
                        ARROW_W + 6.0
                    } else {
                        0.0
                    };
                    // Shared column: hug the tick labels; own column: hug the edge.
                    let x = if self.y_label_shared {
                        let col_right = self.plot.left() - TICK_LEN - 6.0;
                        (col_right - arrow_w - bw).max(PAD)
                    } else {
                        PAD
                    };
                    let ts = ts.anchor(Anchor::Start).valign(VAlign::Middle);
                    canvas.text(yl, pt(x, cy), &ts);
                    if cfg.y_label_arrow {
                        let ax = x + bw + 6.0 + ARROW_W / 2.0;
                        let (y0, y1) = self.y_arrow_span(canvas, bh);
                        let st = Stroke::new(ink, sw * 0.8).wobble(0.6);
                        canvas.line(pt(ax, y0), pt(ax, y1), &st);
                        canvas.arrowhead(pt(ax, y0), pt(0.0, -1.0), 9.0, &st);
                        canvas.arrowhead(pt(ax, y1), pt(0.0, 1.0), 9.0, &st);
                    }
                }
                YLabelPosition::Top => {
                    let ts = ts.anchor(Anchor::Start).valign(VAlign::Bottom);
                    let ext = if cfg.arrows { 10.0 } else { 0.0 };
                    let x = (self.plot.left() - 4.0).max(PAD);
                    canvas.text(yl, pt(x, self.plot.top() - ext - 12.0), &ts);
                }
            }
        }
        if cfg.grid {
            let s = Stroke::new(ink.with_alpha(0.18), sw * 0.5).wobble(0.6);
            for v in self.y_ticks.iter().map(|t| t.0).collect::<Vec<_>>() {
                let y = self.y.map(v);
                if (y - self.plot.bottom()).abs() > 1.0 {
                    canvas.line(pt(self.plot.left(), y), pt(self.plot.right(), y), &s);
                }
            }
        }
    }

    /// Top and bottom of the arrow beside a side y label.
    fn y_arrow_span(&self, canvas: &Canvas, label_h: f64) -> (f64, f64) {
        let th = canvas.theme;
        let p = self.plot;
        let cy = p.center().y;
        // At least long enough to stick out past the label.
        let min_half = label_h / 2.0 + ARROW_GAP + 14.0;
        let (mut y0, mut y1) = (p.top() + ARROW_GAP, p.bottom() - ARROW_GAP);
        if self.y_label_shared {
            // Stop short of the tick labels above and below.
            for (v, l) in &self.y_ticks {
                let y = self.y.map(*v);
                let half = th.block_size(l, th.tick_size).1 / 2.0;
                if y < cy {
                    y0 = y0.max(y + half + ARROW_GAP);
                } else {
                    y1 = y1.min(y - half - ARROW_GAP);
                }
            }
        }
        (y0.min(cy - min_half), y1.max(cy + min_half))
    }

    /// Axis lines, ticks, and tick labels.
    pub fn draw_axes(&self, canvas: &mut Canvas, cfg: &AxesConfig) {
        let th = canvas.theme;
        let (tick_size, ink, sw) = (th.tick_size, th.ink, th.stroke_width);
        let axis = canvas.ink();
        let p = self.plot;
        let ext = if cfg.arrows { 10.0 } else { 0.0 };
        let origin = pt(p.left(), p.bottom());
        let y_end = pt(p.left(), p.top() - ext);
        let x_end = pt(p.right() + ext, p.bottom());
        if cfg.y_axis {
            canvas.line(origin, y_end, &axis);
        }
        if cfg.x_axis {
            canvas.line(origin, x_end, &axis);
        }
        if cfg.arrows {
            if cfg.y_axis {
                canvas.arrowhead(y_end, pt(0.0, -1.0), 10.0, &axis);
            }
            if cfg.x_axis {
                canvas.arrowhead(x_end, pt(1.0, 0.0), 10.0, &axis);
            }
        }

        // zero line if the domain spans zero
        if cfg.zero_line && self.y.d0 < 0.0 && self.y.d1 > 0.0 {
            let y0 = self.y.map(0.0);
            let s = Stroke::new(ink, sw * 0.6).dash(6.0, 5.0).wobble(0.5);
            canvas.line(pt(p.left(), y0), pt(p.right(), y0), &s);
        }

        let tick = Stroke::new(ink, sw * 0.8).wobble(0.2);
        let ts = canvas.text_style(tick_size);
        for (v, label) in self.y_ticks.clone() {
            let y = self.y.map(v);
            if cfg.y_axis {
                canvas.line(pt(p.left() - TICK_LEN, y), pt(p.left(), y), &tick);
            }
            canvas.text(
                &label,
                pt(p.left() - TICK_LEN - 6.0, y),
                &ts.anchor(Anchor::End).valign(VAlign::Middle),
            );
        }

        let numeric = self.band == 0.0;
        for (v, label) in self.x_ticks.clone() {
            let x = self.x.map(v);
            if numeric && cfg.x_axis {
                canvas.line(pt(x, p.bottom()), pt(x, p.bottom() + TICK_LEN), &tick);
            }
            let y = p.bottom() + if numeric { TICK_LEN + 6.0 } else { 9.0 };
            if self.x_rotate {
                let st = ts
                    .anchor(Anchor::End)
                    .valign(VAlign::Top)
                    .angle(-35f64.to_radians());
                canvas.text(&label, pt(x + 4.0, y), &st);
            } else {
                canvas.text(
                    &label,
                    pt(x, y),
                    &ts.anchor(Anchor::Middle).valign(VAlign::Top),
                );
            }
        }
    }

    /// Dashed reference lines and their notes. Returns the note boxes so
    /// the legend can avoid them.
    pub fn draw_rules(&self, canvas: &mut Canvas, cfg: &AxesConfig) -> Vec<Rect> {
        let th = canvas.theme;
        let (ink, sw, size) = (th.ink, th.stroke_width, th.label_size * 0.85);
        let p = self.plot;
        let mut boxes = Vec::new();
        let st = Stroke::new(ink, sw * 0.8)
            .dash(sw * 4.0, sw * 3.0)
            .wobble(0.5);
        for r in &cfg.rules {
            let (bw, bh) = th.block_size(&r.label, size);
            if r.vertical {
                let x = self.x.map(r.at);
                if x < p.left() - 1.0 || x > p.right() + 1.0 {
                    continue;
                }
                canvas.line(pt(x, p.bottom()), pt(x, p.top() - bh * 0.3), &st);
                if !r.label.is_empty() {
                    // Note to the right of the line, unless that runs off the plot.
                    let right = x + 8.0 + bw <= p.right() + 4.0;
                    let (tx, anchor) = if right {
                        (x + 8.0, Anchor::Start)
                    } else {
                        (x - 8.0, Anchor::End)
                    };
                    let ts = canvas.text_style(size).anchor(anchor).valign(VAlign::Top);
                    canvas.text(&r.label, pt(tx, p.top() - bh * 0.3), &ts);
                    let x0 = if right { tx } else { tx - bw };
                    boxes.push(Rect::new(x0, p.top(), bw, bh));
                }
            } else {
                let y = self.y.map(r.at);
                if y < p.top() - 1.0 || y > p.bottom() + 1.0 {
                    continue;
                }
                canvas.line(pt(p.left(), y), pt(p.right(), y), &st);
                if !r.label.is_empty() {
                    let ts = canvas
                        .text_style(size)
                        .anchor(Anchor::End)
                        .valign(VAlign::Bottom);
                    canvas.text(&r.label, pt(p.right() - 4.0, y - 6.0), &ts);
                    boxes.push(Rect::new(p.right() - 4.0 - bw, y - 6.0 - bh, bw, bh));
                }
            }
        }
        boxes
    }

    /// The legend, if one is configured.
    pub fn draw_legend(&self, canvas: &mut Canvas, items: &[LegendItem], obstacles: &[Rect]) {
        if let Some((pos, layout)) = &self.legend {
            let (x, y) = legend::place_avoiding(*pos, self.plot, layout, obstacles);
            legend::draw(canvas, items, layout, x, y);
        }
    }
}
