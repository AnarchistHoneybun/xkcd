//! Chart types and their shared machinery.

mod axes;
mod bar;
mod legend;
mod line;
mod pie;
mod radar;

use std::path::Path;

pub use axes::YLabelPosition;
pub use bar::BarChart;
pub use legend::LegendPosition;
pub use line::{LineChart, Marker};
pub use pie::{PieChart, PieLabels};
pub use radar::RadarChart;

use crate::error::Error;
use crate::theme::Theme;

/// Behavior shared by every chart: render to SVG, PNG, or a file.
pub trait Chart {
    /// The chart's visual settings.
    fn theme(&self) -> &Theme;

    /// Render the chart as an SVG document.
    fn to_svg(&self) -> String;

    /// Render the chart as PNG bytes. `scale` multiplies the pixel size
    /// (use 2.0 for a high-DPI image).
    #[cfg(feature = "png")]
    fn to_png(&self, scale: f32) -> Result<Vec<u8>, Error> {
        crate::render::svg_to_png(&self.to_svg(), scale)
    }

    /// Write the chart to `path`. The format comes from the file extension:
    /// `.svg`, or `.png` (with the `png` feature).
    fn save(&self, path: impl AsRef<Path>) -> Result<(), Error>
    where
        Self: Sized,
    {
        let path = path.as_ref();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        let bytes = match ext.as_str() {
            "svg" => self.to_svg().into_bytes(),
            #[cfg(feature = "png")]
            "png" => self.to_png(1.0)?,
            _ => return Err(Error::UnsupportedFormat(ext)),
        };
        std::fs::write(path, bytes)?;
        Ok(())
    }
}

/// Generates the builder methods every chart shares (title, size, theme).
macro_rules! common_builders {
    () => {
        /// Set the chart title, drawn centered at the top.
        pub fn title(mut self, t: impl Into<String>) -> Self {
            self.title = Some(t.into());
            self
        }

        /// Output size in pixels (default 600×400).
        pub fn size(mut self, width: u32, height: u32) -> Self {
            self.width = width.max(50) as f64;
            self.height = height.max(50) as f64;
            self
        }

        /// Replace the whole theme.
        pub fn with_theme(mut self, theme: $crate::theme::Theme) -> Self {
            self.theme = theme;
            self
        }

        /// Change the random seed: same seed, same wobble.
        pub fn seed(mut self, seed: u64) -> Self {
            self.theme.seed = seed;
            self
        }

        /// Mutable access to the theme for fine-grained tweaks.
        pub fn theme_mut(&mut self) -> &mut $crate::theme::Theme {
            &mut self.theme
        }
    };
}
pub(crate) use common_builders;

/// Generates `x_label` / `y_label` / `y_ticks` / `y_range` / `legend`
/// builders for charts with axes.
macro_rules! axes_builders {
    () => {
        /// Label under the x axis.
        pub fn x_label(mut self, t: impl Into<String>) -> Self {
            self.axes.x_label = Some(t.into());
            self
        }

        /// Label beside the y axis (drawn rotated).
        pub fn y_label(mut self, t: impl Into<String>) -> Self {
            self.axes.y_label = Some(t.into());
            self
        }

        /// Roughly how many y ticks to show (0 hides tick labels, which is
        /// very xkcd).
        pub fn y_ticks(mut self, n: usize) -> Self {
            self.axes.y_ticks = n;
            self
        }

        /// Force the y range instead of fitting it to the data.
        pub fn y_range(mut self, lo: f64, hi: f64) -> Self {
            self.axes.y_range = Some((lo, hi));
            self
        }

        /// Draw arrowheads on the ends of the axes.
        pub fn axis_arrows(mut self, on: bool) -> Self {
            self.axes.arrows = on;
            self
        }

        /// Faint horizontal grid lines at each y tick.
        pub fn grid(mut self, on: bool) -> Self {
            self.axes.grid = on;
            self
        }

        /// Where the y-axis label goes.
        pub fn y_label_position(mut self, pos: $crate::chart::YLabelPosition) -> Self {
            self.axes.y_label_pos = pos;
            self
        }

        /// Hide the y axis line and tick marks (tick labels still follow
        /// [`y_ticks`](Self::y_ticks)).
        pub fn y_axis(mut self, on: bool) -> Self {
            self.axes.y_axis = on;
            self
        }

        /// Show or hide the x tick labels.
        pub fn x_ticks(mut self, on: bool) -> Self {
            self.axes.x_ticks = on;
            self
        }

        /// Show or hide the x axis line (and its tick marks on numeric
        /// axes). Tick labels still follow [`x_ticks`](Self::x_ticks).
        pub fn x_axis(mut self, on: bool) -> Self {
            self.axes.x_axis = on;
            self
        }

        /// Put y ticks at exactly these values, with your own text (use `\n`
        /// to wrap). Replaces the automatic numeric ticks, so you can label
        /// an axis with words: `[(0.0, "meh"), (10.0, "wow")]`.
        pub fn y_tick_labels<I, S>(mut self, ticks: I) -> Self
        where
            I: IntoIterator<Item = (f64, S)>,
            S: Into<String>,
        {
            self.axes.y_tick_labels = Some(ticks.into_iter().map(|(v, l)| (v, l.into())).collect());
            self
        }

        /// Put x ticks at exactly these values, with your own text. For
        /// categorical axes, the value is the category index.
        pub fn x_tick_labels<I, S>(mut self, ticks: I) -> Self
        where
            I: IntoIterator<Item = (f64, S)>,
            S: Into<String>,
        {
            self.axes.x_tick_labels = Some(ticks.into_iter().map(|(v, l)| (v, l.into())).collect());
            self
        }

        /// Draw a double-headed arrow beside the y label, so the axis reads
        /// as a scale between its two ends. Only applies with
        /// [`YLabelPosition::Side`](crate::chart::YLabelPosition::Side).
        pub fn y_label_arrow(mut self, on: bool) -> Self {
            self.axes.y_label_arrow = on;
            self
        }

        /// A dashed vertical line at `x` with an optional note (pass `""`
        /// for none). For categorical axes, `x` is the category index.
        pub fn vline(mut self, x: f64, label: impl Into<String>) -> Self {
            self.axes.rules.push($crate::chart::axes::Rule {
                vertical: true,
                at: x,
                label: label.into(),
            });
            self
        }

        /// A dashed horizontal line at `y` with an optional note.
        pub fn hline(mut self, y: f64, label: impl Into<String>) -> Self {
            self.axes.rules.push($crate::chart::axes::Rule {
                vertical: false,
                at: y,
                label: label.into(),
            });
            self
        }

        /// Turn the legend on or off. By default it appears only when there
        /// is more than one series; `true` forces it on (in the emptiest
        /// corner unless [`legend`](Self::legend) picked a spot), `false`
        /// hides it.
        pub fn show_legend(mut self, on: bool) -> Self {
            self.legend = match (on, self.legend) {
                (false, _) => Some($crate::chart::LegendPosition::Hidden),
                (true, None | Some($crate::chart::LegendPosition::Hidden)) => {
                    Some($crate::chart::LegendPosition::Auto)
                }
                (true, keep) => keep,
            };
            self
        }

        /// Where to put the legend. Defaults to the emptiest corner when
        /// there is more than one series.
        pub fn legend(mut self, pos: $crate::chart::LegendPosition) -> Self {
            self.legend = Some(pos);
            self
        }
    };
}
pub(crate) use axes_builders;
