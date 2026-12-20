//! Legend boxes.

use crate::canvas::{Canvas, Stroke};
use crate::color::Color;
use crate::font::{Anchor, VAlign};
use crate::geom::{Rect, pt};
use crate::theme::FillStyle;

/// Where a legend goes. The corner variants sit inside the plot area;
/// `Right` puts the legend outside the plot, to its right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    feature = "spec",
    derive(serde::Deserialize),
    serde(rename_all = "kebab-case")
)]
pub enum LegendPosition {
    /// Pick the inside corner that covers the least data.
    Auto,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    /// Outside the plot area, on the right.
    Right,
    /// No legend.
    Hidden,
}

#[derive(Debug, Clone)]
pub(crate) enum Swatch {
    Fill(FillStyle),
    Line,
    Dot,
}

#[derive(Debug, Clone)]
pub(crate) struct LegendItem {
    pub label: String,
    pub color: Color,
    pub swatch: Swatch,
}

pub(crate) struct LegendLayout {
    pub w: f64,
    pub h: f64,
    row_h: f64,
    sw: f64,
    pad: f64,
}

pub(crate) fn measure(canvas: &Canvas, items: &[LegendItem]) -> LegendLayout {
    let size = canvas.theme.legend_size;
    let row_h = size * 1.35;
    let pad = 10.0;
    let sw = size * 1.6;
    let text_w = items
        .iter()
        .map(|i| canvas.measure(&i.label, size))
        .fold(0.0, f64::max);
    LegendLayout {
        w: pad * 2.0 + sw + 8.0 + text_w,
        h: pad * 2.0 + row_h * items.len() as f64 - (row_h - size),
        row_h,
        sw,
        pad,
    }
}

/// Top-left corner for a legend of `layout` size placed at `pos` in `plot`.
pub(crate) fn place(pos: LegendPosition, plot: Rect, layout: &LegendLayout) -> (f64, f64) {
    let m = 12.0;
    match pos {
        LegendPosition::TopLeft => (plot.left() + m + 6.0, plot.top() + m),
        LegendPosition::TopRight | LegendPosition::Hidden | LegendPosition::Auto => {
            (plot.right() - layout.w - m, plot.top() + m)
        }
        LegendPosition::BottomLeft => (plot.left() + m + 6.0, plot.bottom() - layout.h - m),
        LegendPosition::BottomRight => (plot.right() - layout.w - m, plot.bottom() - layout.h - m),
        LegendPosition::Right => (plot.right() + 16.0, plot.center().y - layout.h / 2.0),
    }
}

/// Like [`place`], but resolves [`LegendPosition::Auto`] by picking the
/// corner whose legend box overlaps `obstacles` (data marks) the least.
pub(crate) fn place_avoiding(
    pos: LegendPosition,
    plot: Rect,
    layout: &LegendLayout,
    obstacles: &[Rect],
) -> (f64, f64) {
    if pos != LegendPosition::Auto {
        return place(pos, plot, layout);
    }
    let candidates = [
        LegendPosition::TopRight,
        LegendPosition::TopLeft,
        LegendPosition::BottomRight,
        LegendPosition::BottomLeft,
    ];
    let mut best = (f64::INFINITY, place(LegendPosition::TopRight, plot, layout));
    for (rank, c) in candidates.iter().enumerate() {
        let (x, y) = place(*c, plot, layout);
        let r = Rect::new(x, y, layout.w, layout.h).inflate(4.0);
        let overlap: f64 = obstacles.iter().map(|o| r.overlap_area(o)).sum();
        // Tiny preference for earlier candidates when overlaps tie.
        let score = overlap + rank as f64 * 1e-3;
        if score < best.0 {
            best = (score, (x, y));
        }
    }
    best.1
}

pub(crate) fn draw(
    canvas: &mut Canvas,
    items: &[LegendItem],
    layout: &LegendLayout,
    x: f64,
    y: f64,
) {
    if items.is_empty() {
        return;
    }
    let size = canvas.theme.legend_size;
    let ink = canvas.theme.ink;
    let bg = canvas.theme.background;
    let box_r = Rect::new(x, y, layout.w, layout.h);
    let pts = Canvas::rounded_rect_pts(box_r, 5.0);
    let bw = (canvas.theme.stroke_width * 0.8).max(1.0);
    canvas.paint(&pts, bg.with_alpha(bg.a * 0.92));
    canvas.outline(&pts, &Stroke::new(ink, bw));

    let cap = canvas.theme.font.cap_height(size);
    for (i, item) in items.iter().enumerate() {
        let cy = y + layout.pad + cap / 2.0 + i as f64 * layout.row_h;
        let sx = x + layout.pad;
        match item.swatch {
            Swatch::Fill(style) => {
                let s = size * 0.8;
                let r = Rect::new(sx + (layout.sw - s) / 2.0, cy - s / 2.0, s, s);
                let p = Canvas::rect_pts(r);
                let style = match style {
                    FillStyle::Hatch { angle, .. } => FillStyle::Hatch {
                        angle,
                        spacing: 3.5,
                    },
                    FillStyle::CrossHatch { angle, .. } => FillStyle::CrossHatch {
                        angle,
                        spacing: 3.5,
                    },
                    s => s,
                };
                canvas.shape(
                    &p,
                    style,
                    item.color,
                    &Stroke::new(ink, bw * 0.8).wobble(0.3),
                );
            }
            Swatch::Dot => {
                let c = Canvas::circle_pts(pt(sx + layout.sw / 2.0, cy), size * 0.3);
                canvas.paint(&c, item.color);
                let st = Stroke::new(item.color, canvas.theme.stroke_width * 0.8).wobble(0.15);
                canvas.outline(&c, &st);
            }
            Swatch::Line => {
                let s = Stroke::new(item.color, canvas.theme.stroke_width).wobble(0.5);
                canvas.line(pt(sx, cy), pt(sx + layout.sw, cy), &s);
            }
        }
        let ts = canvas
            .text_style(size)
            .anchor(Anchor::Start)
            .valign(VAlign::Middle);
        canvas.text(&item.label, pt(sx + layout.sw + 8.0, cy), &ts);
    }
}
