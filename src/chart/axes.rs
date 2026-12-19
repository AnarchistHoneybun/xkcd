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
    y_ticks: Vec<f64>,
    y_step: f64,
    x_ticks: Vec<(f64, String)>,
    x_rotate: bool,
    legend: Option<(LegendPosition, LegendLayout)>,
}

const PAD: f64 = 14.0;
const TICK_LEN: f64 = 6.0;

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
    let font = &th.font;

    // ---- y domain + ticks
    let (mut dlo, mut dhi) = y_data;
    if !dlo.is_finite() || !dhi.is_finite() {
        (dlo, dhi) = (0.0, 1.0);
    }
    if include_zero {
        dlo = dlo.min(0.0);
        dhi = dhi.max(0.0);
    }
    let want = cfg.y_ticks.max(2);
    let (ylo, yhi, ystep) = match cfg.y_range {
        Some((lo, hi)) => (lo, hi, nice_step(hi - lo, want)),
        None => nice_domain(dlo, dhi, want),
    };
    let y_ticks = if cfg.y_ticks == 0 {
        Vec::new()
    } else {
        let first = (ylo / ystep - 1e-9).ceil() * ystep;
        ticks(first, yhi, ystep)
            .into_iter()
            .filter(|v| *v >= ylo - 1e-9 && *v <= yhi + 1e-9)
            .collect()
    };
    let ytick_w = y_ticks
        .iter()
        .map(|v| font.measure(&format_tick(*v, ystep), th.tick_size))
        .fold(0.0, f64::max);

    // ---- legend
    let legend = match legend_pos {
        Some(LegendPosition::Hidden) | None => None,
        Some(p) if !legend_items.is_empty() => Some((p, legend::measure(canvas, legend_items))),
        _ => None,
    };

    // ---- margins
    let mut top = PAD + font.cap_height(th.tick_size);
    if let Some(t) = title {
        top = PAD + font.block_size(t, th.title_size).1 + 24.0;
    }
    let mut left = PAD + ytick_w + TICK_LEN + 8.0;
    if cfg.y_label.is_some() {
        left += font.cap_height(th.label_size) + 16.0;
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
            let (lo, hi, step) = nice_domain(*lo, *hi, want);
            let sc = LinearScale::new((lo, hi), (left, left + plot_w));
            let t = ticks(lo, hi, step)
                .into_iter()
                .map(|v| (v, format_tick(v, step)))
                .collect();
            (sc, 0.0, t)
        }
    };
    let x_rotate = matches!(x_axis, XAxis::Categories(_))
        && x_ticks
            .iter()
            .any(|(_, l)| font.measure(l, th.tick_size) > band * 0.92);
    let xtick_h = if x_rotate {
        let maxw = x_ticks
            .iter()
            .map(|(_, l)| font.measure(l, th.tick_size))
            .fold(0.0, f64::max);
        maxw * 0.574 + font.cap_height(th.tick_size) // sin(35°)
    } else {
        x_ticks
            .iter()
            .map(|(_, l)| font.block_size(l, th.tick_size).1)
            .fold(font.cap_height(th.tick_size), f64::max)
    };
    let mut bottom = PAD + xtick_h + 12.0;
    if let Some(xl) = &cfg.x_label {
        bottom += font.block_size(xl, th.label_size).1 + 14.0;
    }
    let plot_h = (canvas.height - top - bottom).max(10.0);
    let plot = Rect::new(left, top, plot_w, plot_h);

    Frame {
        plot,
        x: x_scale,
        y: LinearScale::new((ylo, yhi), (plot.bottom(), plot.top())),
        band,
        y_ticks,
        y_step: ystep,
        x_ticks,
        x_rotate,
        legend,
    }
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
            let ts = canvas
                .text_style(label_size)
                .anchor(Anchor::Middle)
                .valign(VAlign::Top)
                .angle(-std::f64::consts::FRAC_PI_2);
            // Rotated -90°: "top" of the text faces left, so x = PAD.
            canvas.text(yl, pt(PAD, self.plot.center().y), &ts);
        }
        if cfg.grid {
            let s = Stroke::new(ink.with_alpha(0.18), sw * 0.5).wobble(0.6);
            for v in self.y_ticks.clone() {
                let y = self.y.map(v);
                if (y - self.plot.bottom()).abs() > 1.0 {
                    canvas.line(pt(self.plot.left(), y), pt(self.plot.right(), y), &s);
                }
            }
        }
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
        canvas.line(origin, y_end, &axis);
        canvas.line(origin, x_end, &axis);
        if cfg.arrows {
            canvas.arrowhead(y_end, pt(0.0, -1.0), 10.0, &axis);
            canvas.arrowhead(x_end, pt(1.0, 0.0), 10.0, &axis);
        }

        // zero line if the domain spans zero
        if cfg.zero_line && self.y.d0 < 0.0 && self.y.d1 > 0.0 {
            let y0 = self.y.map(0.0);
            let s = Stroke::new(ink, sw * 0.6).dash(6.0, 5.0).wobble(0.5);
            canvas.line(pt(p.left(), y0), pt(p.right(), y0), &s);
        }

        let tick = Stroke::new(ink, sw * 0.8).wobble(0.2);
        let ts = canvas.text_style(tick_size);
        for v in self.y_ticks.clone() {
            let y = self.y.map(v);
            canvas.line(pt(p.left() - TICK_LEN, y), pt(p.left(), y), &tick);
            let label = format_tick(v, self.y_step);
            canvas.text(
                &label,
                pt(p.left() - TICK_LEN - 6.0, y),
                &ts.anchor(Anchor::End).valign(VAlign::Middle),
            );
        }

        let numeric = self.band == 0.0;
        for (v, label) in self.x_ticks.clone() {
            let x = self.x.map(v);
            if numeric {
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

    /// The legend, if one is configured.
    pub fn draw_legend(&self, canvas: &mut Canvas, items: &[LegendItem], obstacles: &[Rect]) {
        if let Some((pos, layout)) = &self.legend {
            let (x, y) = legend::place_avoiding(*pos, self.plot, layout, obstacles);
            legend::draw(canvas, items, layout, x, y);
        }
    }
}
