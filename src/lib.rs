//! # xkcd
//!
//! Hand-drawn, [xkcd](https://xkcd.com)-style charts as static SVG or PNG
//! images, inspired by [chart.xkcd](https://github.com/timqian/chart.xkcd).
//!
//! ```no_run
//! use xkcd::{BarChart, Chart};
//!
//! BarChart::new()
//!     .title("What I actually do at work")
//!     .labels(["Meetings", "Email", "Coding"])
//!     .series("Hours", [20.0, 15.0, 5.0])
//!     .y_label("Hours per week")
//!     .save("work.png")
//!     .unwrap();
//! ```
//!
//! Every chart is a builder. Call [`Chart::to_svg`], [`Chart::to_png`]
//! (`png` feature, on by default), or [`Chart::save`] when you're done.
//! Rendering is deterministic: the wobble comes from a seeded generator
//! ([`Theme::seed`]), so the same chart always gives the same picture.
//!
//! ## Font
//!
//! Text uses the bundled **xkcd Script** font from the
//! [ipython/xkcd-font](https://github.com/ipython/xkcd-font) project,
//! licensed [CC BY-NC 3.0](https://creativecommons.org/licenses/by-nc/3.0/).
//! Supply your own via [`Theme::font`] and [`Font::from_bytes`] if that
//! license doesn't fit your use.

mod canvas;
pub mod chart;
mod color;
mod error;
mod font;
mod geom;
#[cfg(feature = "png")]
mod render;
mod rng;
mod scale;
mod sketch;
#[cfg(feature = "spec")]
pub mod spec;
mod svg;
mod theme;

pub use chart::{
    BarChart, Chart, LegendPosition, LineChart, Marker, PieChart, PieLabels, RadarChart,
    YLabelPosition,
};
pub use color::{Color, PALETTE};
pub use error::Error;
pub use font::{Font, FontError};
#[cfg(feature = "png")]
pub use render::svg_to_png;
pub use sketch::Sketch;
pub use theme::{FillStyle, Theme};
