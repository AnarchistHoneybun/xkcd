//! Charts described as data, in TOML or JSON (the `spec` feature).
//!
//! This is what the `xkcd` command-line tool reads, and it works just as
//! well from Rust:
//!
//! ```
//! # #[cfg(feature = "spec")] {
//! use xkcd::spec::ChartSpec;
//!
//! let spec = ChartSpec::from_toml(r#"
//!     type = "bar"
//!     title = "Things I own"
//!     labels = ["Pens", "Mugs", "Cables"]
//!
//!     [[series]]
//!     name = "Count"
//!     values = [12, 7, 340]
//! "#).unwrap();
//! let svg = spec.to_svg(None).unwrap();
//! assert!(svg.starts_with("<svg"));
//! # }
//! ```
//!
//! Every chart accepts `title`, `width`, `height`, `theme`, `seed` and
//! `legend`. Bar and line charts also take the axis options (`x_label`,
//! `y_label`, `y_label_position`, `y_ticks`, `y_range`, `axis_arrows`,
//! `grid`, `y_axis`, `x_axis`, `x_ticks`, `y_tick_labels`, `x_tick_labels`,
//! `y_label_arrow`, `vlines`, `hlines`). Unknown keys are
//! errors, so typos don't go unnoticed. See `xkcd init <type>` for
//! commented templates.

use std::fmt;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use serde::Deserialize;
use serde::de::{self, Deserializer, MapAccess, Visitor};

use crate::chart::{
    BarChart, Chart, LegendPosition, LineChart, Marker, PieChart, PieLabels, RadarChart,
    YLabelPosition,
};
use crate::color::Color;
use crate::font::Font;
use crate::sketch::Sketch;
use crate::theme::{FillStyle, Theme};

/// An error reading or building a chart spec.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecError(String);

impl SpecError {
    fn new(msg: impl Into<String>) -> Self {
        SpecError(msg.into())
    }
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SpecError {}

/// A complete chart description. The `type` key picks the variant.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ChartSpec {
    Bar(BarSpec),
    Line(LineSpec),
    Pie(PieSpec),
    Radar(RadarSpec),
}

/// Fields shared by every chart, plus the chart's own fields.
macro_rules! spec_struct {
    ($(#[$m:meta])* $name:ident { $($body:tt)* }) => {
        $(#[$m])*
        #[derive(Debug, Clone, Default, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $name {
            pub title: Option<String>,
            pub width: Option<u32>,
            pub height: Option<u32>,
            /// A preset name (`"default"`, `"classic"`, `"crisp"`, `"dark"`)
            /// or a table of overrides.
            #[serde(default, deserialize_with = "str_or_table")]
            pub theme: Option<ThemeSpec>,
            pub seed: Option<u64>,
            /// `true`/`false`, or a position such as `"top-left"`.
            pub legend: Option<LegendSpec>,
            $($body)*
        }
    };
}

/// [`spec_struct!`] plus the axis options of bar and line charts.
macro_rules! axes_spec_struct {
    ($(#[$m:meta])* $name:ident { $($body:tt)* }) => {
        spec_struct! {
            $(#[$m])*
            $name {
                pub x_label: Option<String>,
                pub y_label: Option<String>,
                pub y_label_position: Option<YLabelPosition>,
                pub y_ticks: Option<usize>,
                pub y_range: Option<[f64; 2]>,
                pub axis_arrows: Option<bool>,
                pub grid: Option<bool>,
                pub y_axis: Option<bool>,
                pub x_axis: Option<bool>,
                pub x_ticks: Option<bool>,
                #[serde(default)]
                pub y_tick_labels: Vec<TickSpec>,
                #[serde(default)]
                pub x_tick_labels: Vec<TickSpec>,
                pub y_label_arrow: Option<bool>,
                #[serde(default)]
                pub vlines: Vec<RuleSpec>,
                #[serde(default)]
                pub hlines: Vec<RuleSpec>,
                $($body)*
            }
        }
    };
}

axes_spec_struct! {
    /// A [`BarChart`].
    BarSpec {
        #[serde(default)]
        pub labels: Vec<String>,
        #[serde(default)]
        pub series: Vec<SeriesSpec>,
        pub stacked: Option<bool>,
        pub show_values: Option<bool>,
        pub colorful: Option<bool>,
        #[serde(default, deserialize_with = "str_or_table")]
        pub fill: Option<FillSpec>,
        pub bar_width: Option<f64>,
    }
}

axes_spec_struct! {
    /// A [`LineChart`].
    LineSpec {
        #[serde(default)]
        pub labels: Vec<String>,
        #[serde(default)]
        pub series: Vec<LineSeriesSpec>,
        pub smooth: Option<bool>,
        pub lines: Option<bool>,
        pub markers: Option<Marker>,
        pub include_zero: Option<bool>,
        #[serde(default)]
        pub annotations: Vec<AnnotationSpec>,
    }
}

spec_struct! {
    /// A [`PieChart`].
    PieSpec {
        #[serde(default)]
        pub slices: Vec<SliceSpec>,
        pub inner_radius: Option<f64>,
        pub label_mode: Option<PieLabels>,
        pub show_percent: Option<bool>,
        pub start_angle: Option<f64>,
        #[serde(default, deserialize_with = "str_or_table")]
        pub fill: Option<FillSpec>,
    }
}

spec_struct! {
    /// A [`RadarChart`].
    RadarSpec {
        #[serde(default)]
        pub labels: Vec<String>,
        #[serde(default)]
        pub series: Vec<SeriesSpec>,
        pub max: Option<f64>,
        pub ticks: Option<usize>,
        pub tick_labels: Option<bool>,
        pub markers: Option<bool>,
        pub area_opacity: Option<f32>,
    }
}

/// A series of values (bar and radar charts).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeriesSpec {
    #[serde(default, alias = "label")]
    pub name: String,
    #[serde(default)]
    pub values: Vec<f64>,
    pub color: Option<HexColor>,
}

/// A line-chart series: either `values` (at x = 0, 1, 2, ...) or `points`
/// (`[[x, y], ...]`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LineSeriesSpec {
    #[serde(default, alias = "label")]
    pub name: String,
    pub values: Option<Vec<f64>>,
    pub points: Option<Vec<[f64; 2]>>,
    pub color: Option<HexColor>,
    #[serde(default)]
    pub dashed: bool,
}

/// One pie slice.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SliceSpec {
    #[serde(default, alias = "name")]
    pub label: String,
    pub value: f64,
    pub color: Option<HexColor>,
}

/// A dashed reference line (`vlines` / `hlines`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleSpec {
    pub at: f64,
    #[serde(default)]
    pub label: String,
}

/// A hand-placed axis tick (`y_tick_labels` / `x_tick_labels`). Without a
/// `label`, the value itself is shown.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TickSpec {
    pub at: f64,
    pub label: Option<String>,
}

impl TickSpec {
    fn pair(&self) -> (f64, String) {
        let text = self.label.clone().unwrap_or_else(|| self.at.to_string());
        (self.at, text)
    }
}

/// An xkcd-style note pointing at a data point.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnnotationSpec {
    pub text: String,
    /// The data point `[x, y]` the note points at.
    pub at: [f64; 2],
    /// Where the text goes, in pixels from the point (default `[40, -40]`).
    #[serde(default = "default_offset")]
    pub offset: [f64; 2],
}

fn default_offset() -> [f64; 2] {
    [40.0, -40.0]
}

/// Theme overrides on top of a preset.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeSpec {
    /// `"default"`, `"classic"`, `"crisp"` or `"dark"`.
    pub preset: Option<String>,
    pub background: Option<HexColor>,
    pub ink: Option<HexColor>,
    pub palette: Option<Vec<HexColor>>,
    /// Path to a TTF/OTF font, relative to the spec file.
    pub font: Option<PathBuf>,
    pub stroke_width: Option<f64>,
    pub title_size: Option<f64>,
    pub label_size: Option<f64>,
    pub tick_size: Option<f64>,
    pub legend_size: Option<f64>,
    /// How wobbly lines are (1 = default, 0 = straight).
    pub wobble: Option<f64>,
    /// How much letters jiggle (1 = default, 0 = none).
    pub text_wobble: Option<f64>,
    pub uppercase: Option<bool>,
    pub halo: Option<bool>,
    #[serde(default, deserialize_with = "str_or_table")]
    pub fill: Option<FillSpec>,
    pub fill_opacity: Option<f32>,
}

impl FromStr for ThemeSpec {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        preset_theme(s)?;
        Ok(ThemeSpec {
            preset: Some(s.to_string()),
            ..Default::default()
        })
    }
}

/// How areas are filled: `"none"`, `"solid"`, `"hatch"`, `"cross-hatch"`,
/// or a table `{ style = "hatch", angle = -45, spacing = 6 }`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FillSpec {
    pub style: FillKind,
    pub angle: Option<f64>,
    pub spacing: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FillKind {
    None,
    Solid,
    Hatch,
    #[serde(alias = "crosshatch")]
    CrossHatch,
}

impl FromStr for FillSpec {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let style = match s {
            "none" => FillKind::None,
            "solid" => FillKind::Solid,
            "hatch" => FillKind::Hatch,
            "cross-hatch" | "crosshatch" => FillKind::CrossHatch,
            _ => {
                return Err(format!(
                    "unknown fill {s:?} (expected none, solid, hatch or cross-hatch)"
                ));
            }
        };
        Ok(FillSpec {
            style,
            angle: None,
            spacing: None,
        })
    }
}

impl FillSpec {
    fn to_style(&self) -> FillStyle {
        let angle = self.angle.unwrap_or(-45.0);
        let spacing = self.spacing.unwrap_or(6.0);
        match self.style {
            FillKind::None => FillStyle::None,
            FillKind::Solid => FillStyle::Solid,
            FillKind::Hatch => FillStyle::Hatch { angle, spacing },
            FillKind::CrossHatch => FillStyle::CrossHatch { angle, spacing },
        }
    }
}

/// `legend = true`, `legend = false`, or `legend = "top-left"` etc.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegendSpec {
    Show(bool),
    At(LegendPosition),
}

impl<'de> Deserialize<'de> for LegendSpec {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = LegendSpec;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("true, false, or a legend position like \"top-left\"")
            }
            fn visit_bool<E: de::Error>(self, v: bool) -> Result<LegendSpec, E> {
                Ok(LegendSpec::Show(v))
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<LegendSpec, E> {
                LegendPosition::deserialize(de::value::StrDeserializer::<E>::new(v))
                    .map(LegendSpec::At)
            }
        }
        d.deserialize_any(V)
    }
}

/// A color written as a hex string, e.g. `"#dd4528"`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HexColor(pub Color);

impl<'de> Deserialize<'de> for HexColor {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Color::hex(&s).map(HexColor).ok_or_else(|| {
            de::Error::custom(format!(
                "invalid color {s:?} (expected hex like \"#dd4528\")"
            ))
        })
    }
}

/// Deserialize `Option<T>` from either a string (via `FromStr`) or a table.
fn str_or_table<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + FromStr<Err = String>,
{
    struct V<T>(PhantomData<T>);
    impl<'de, T: Deserialize<'de> + FromStr<Err = String>> Visitor<'de> for V<T> {
        type Value = T;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a name or a table")
        }
        fn visit_str<E: de::Error>(self, v: &str) -> Result<T, E> {
            v.parse().map_err(E::custom)
        }
        fn visit_map<M: MapAccess<'de>>(self, m: M) -> Result<T, M::Error> {
            T::deserialize(de::value::MapAccessDeserializer::new(m))
        }
    }
    d.deserialize_any(V(PhantomData)).map(Some)
}

fn preset_theme(name: &str) -> Result<Theme, String> {
    match name {
        "default" | "xkcd" => Ok(Theme::default()),
        "classic" | "comic" => Ok(Theme::classic()),
        "crisp" => Ok(Theme::crisp()),
        "dark" => Ok(Theme::dark()),
        _ => Err(format!(
            "unknown theme {name:?} (expected default, classic, crisp or dark)"
        )),
    }
}

impl ThemeSpec {
    /// Build the theme. Font paths are resolved against `base`.
    pub fn build(&self, base: Option<&Path>) -> Result<Theme, SpecError> {
        let mut t =
            preset_theme(self.preset.as_deref().unwrap_or("default")).map_err(SpecError::new)?;
        if let Some(c) = self.background {
            t.background = c.0;
        }
        if let Some(c) = self.ink {
            t.ink = c.0;
        }
        if let Some(p) = &self.palette {
            t.palette = p.iter().map(|c| c.0).collect();
        }
        if let Some(path) = &self.font {
            let full = match base {
                Some(b) if path.is_relative() => b.join(path),
                _ => path.clone(),
            };
            let bytes = std::fs::read(&full)
                .map_err(|e| SpecError::new(format!("can't read font {}: {e}", full.display())))?;
            t.font = Font::from_bytes(bytes)
                .map_err(|e| SpecError::new(format!("{}: {e}", full.display())))?;
        }
        macro_rules! set {
            ($($f:ident),*) => { $(if let Some(v) = self.$f { t.$f = v; })* };
        }
        set!(
            stroke_width,
            title_size,
            label_size,
            tick_size,
            legend_size,
            text_wobble,
            uppercase,
            halo,
            fill_opacity
        );
        if let Some(w) = self.wobble {
            t.sketch = Sketch::default().scaled(w.max(0.0));
        }
        if let Some(f) = &self.fill {
            t.fill = f.to_style();
        }
        Ok(t)
    }
}

/// Apply the fields every chart shares.
macro_rules! apply_common {
    ($chart:ident, $s:ident, $base:ident) => {{
        let mut c = $chart;
        if let Some(t) = &$s.theme {
            c = c.with_theme(t.build($base)?);
        }
        if let Some(t) = &$s.title {
            c = c.title(t.clone());
        }
        if $s.width.is_some() || $s.height.is_some() {
            c = c.size($s.width.unwrap_or(600), $s.height.unwrap_or(400));
        }
        if let Some(seed) = $s.seed {
            c = c.seed(seed);
        }
        match $s.legend {
            Some(LegendSpec::Show(on)) => c = c.show_legend(on),
            Some(LegendSpec::At(p)) => c = c.legend(p),
            None => {}
        }
        c
    }};
}

/// Apply the axis options of bar and line charts.
macro_rules! apply_axes {
    ($chart:ident, $s:ident) => {{
        let mut c = $chart;
        if let Some(v) = &$s.x_label {
            c = c.x_label(v.clone());
        }
        if let Some(v) = &$s.y_label {
            c = c.y_label(v.clone());
        }
        if let Some(v) = $s.y_label_position {
            c = c.y_label_position(v);
        }
        if let Some(v) = $s.y_ticks {
            c = c.y_ticks(v);
        }
        if let Some([lo, hi]) = $s.y_range {
            if lo.is_nan() || hi.is_nan() || lo >= hi {
                return Err(SpecError::new(format!(
                    "y_range must be [low, high], got [{lo}, {hi}]"
                )));
            }
            c = c.y_range(lo, hi);
        }
        if let Some(v) = $s.axis_arrows {
            c = c.axis_arrows(v);
        }
        if let Some(v) = $s.grid {
            c = c.grid(v);
        }
        if let Some(v) = $s.y_axis {
            c = c.y_axis(v);
        }
        if let Some(v) = $s.x_ticks {
            c = c.x_ticks(v);
        }
        if let Some(v) = $s.x_axis {
            c = c.x_axis(v);
        }
        if !$s.y_tick_labels.is_empty() {
            c = c.y_tick_labels($s.y_tick_labels.iter().map(TickSpec::pair));
        }
        if !$s.x_tick_labels.is_empty() {
            c = c.x_tick_labels($s.x_tick_labels.iter().map(TickSpec::pair));
        }
        if let Some(v) = $s.y_label_arrow {
            c = c.y_label_arrow(v);
        }
        for r in &$s.vlines {
            c = c.vline(r.at, r.label.clone());
        }
        for r in &$s.hlines {
            c = c.hline(r.at, r.label.clone());
        }
        c
    }};
}

impl ChartSpec {
    /// Parse a TOML spec.
    pub fn from_toml(s: &str) -> Result<Self, SpecError> {
        toml::from_str(s).map_err(|e| SpecError::new(e.to_string().trim_end().to_string()))
    }

    /// Parse a JSON spec.
    pub fn from_json(s: &str) -> Result<Self, SpecError> {
        serde_json::from_str(s).map_err(|e| SpecError::new(e.to_string()))
    }

    /// Parse a spec, guessing the format: JSON if it starts with `{`,
    /// otherwise TOML.
    pub fn parse(s: &str) -> Result<Self, SpecError> {
        if s.trim_start().starts_with('{') {
            Self::from_json(s)
        } else {
            Self::from_toml(s)
        }
    }

    /// Read a spec file (`.json`, or TOML for anything else).
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self, SpecError> {
        let path = path.as_ref();
        let text = std::fs::read_to_string(path)
            .map_err(|e| SpecError::new(format!("can't read {}: {e}", path.display())))?;
        let is_json = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("json"));
        let r = if is_json {
            Self::from_json(&text)
        } else {
            Self::from_toml(&text)
        };
        r.map_err(|e| SpecError::new(format!("{}: {e}", path.display())))
    }

    /// Build the chart. Relative font paths are resolved against `base`
    /// (normally the spec file's directory).
    pub fn build(&self, base: Option<&Path>) -> Result<Box<dyn Chart>, SpecError> {
        Ok(match self {
            ChartSpec::Bar(s) => Box::new(build_bar(s, base)?),
            ChartSpec::Line(s) => Box::new(build_line(s, base)?),
            ChartSpec::Pie(s) => Box::new(build_pie(s, base)?),
            ChartSpec::Radar(s) => Box::new(build_radar(s, base)?),
        })
    }

    /// Build and render to SVG.
    pub fn to_svg(&self, base: Option<&Path>) -> Result<String, SpecError> {
        Ok(self.build(base)?.to_svg())
    }
}

fn build_bar(s: &BarSpec, base: Option<&Path>) -> Result<BarChart, SpecError> {
    let c = BarChart::new();
    let c = apply_common!(c, s, base);
    let mut c = apply_axes!(c, s);
    c = c.labels(s.labels.clone());
    for series in &s.series {
        c = match series.color {
            Some(col) => c.series_colored(series.name.clone(), series.values.clone(), col.0),
            None => c.series(series.name.clone(), series.values.clone()),
        };
    }
    if let Some(v) = s.stacked {
        c = c.stacked(v);
    }
    if let Some(v) = s.show_values {
        c = c.show_values(v);
    }
    if let Some(v) = s.colorful {
        c = c.colorful(v);
    }
    if let Some(f) = &s.fill {
        c = c.fill(f.to_style());
    }
    if let Some(v) = s.bar_width {
        c = c.bar_width(v);
    }
    Ok(c)
}

fn build_line(s: &LineSpec, base: Option<&Path>) -> Result<LineChart, SpecError> {
    let c = LineChart::new();
    let c = apply_common!(c, s, base);
    let mut c = apply_axes!(c, s);
    if !s.labels.is_empty() {
        c = c.labels(s.labels.clone());
    }
    for (i, series) in s.series.iter().enumerate() {
        c = match (&series.values, &series.points) {
            (Some(v), None) => c.series(series.name.clone(), v.clone()),
            (None, Some(p)) => c.series_xy(series.name.clone(), p.iter().map(|[x, y]| (*x, *y))),
            _ => {
                return Err(SpecError::new(format!(
                    "line series {} ({:?}) needs exactly one of `values` or `points`",
                    i + 1,
                    series.name
                )));
            }
        };
        if let Some(col) = series.color {
            c = c.color(col.0);
        }
        if series.dashed {
            c = c.dashed();
        }
    }
    if let Some(v) = s.smooth {
        c = c.smooth(v);
    }
    if let Some(v) = s.lines {
        c = c.lines(v);
    }
    if let Some(v) = s.markers {
        c = c.markers(v);
    }
    if let Some(v) = s.include_zero {
        c = c.include_zero(v);
    }
    for a in &s.annotations {
        c = c.annotate(
            a.text.clone(),
            (a.at[0], a.at[1]),
            (a.offset[0], a.offset[1]),
        );
    }
    Ok(c)
}

fn build_pie(s: &PieSpec, base: Option<&Path>) -> Result<PieChart, SpecError> {
    let c = PieChart::new();
    let mut c = apply_common!(c, s, base);
    for slice in &s.slices {
        c = match slice.color {
            Some(col) => c.slice_colored(slice.label.clone(), slice.value, col.0),
            None => c.slice(slice.label.clone(), slice.value),
        };
    }
    if let Some(v) = s.inner_radius {
        c = c.inner_radius(v);
    }
    if let Some(v) = s.label_mode {
        c = c.labels(v);
    }
    if let Some(v) = s.show_percent {
        c = c.show_percent(v);
    }
    if let Some(v) = s.start_angle {
        c = c.start_angle(v);
    }
    if let Some(f) = &s.fill {
        c = c.fill(f.to_style());
    }
    Ok(c)
}

fn build_radar(s: &RadarSpec, base: Option<&Path>) -> Result<RadarChart, SpecError> {
    let c = RadarChart::new();
    let mut c = apply_common!(c, s, base);
    c = c.labels(s.labels.clone());
    for series in &s.series {
        c = c.series(series.name.clone(), series.values.clone());
        if let Some(col) = series.color {
            c = c.color(col.0);
        }
    }
    if let Some(v) = s.max {
        c = c.max(v);
    }
    if let Some(v) = s.ticks {
        c = c.ticks(v);
    }
    if let Some(v) = s.tick_labels {
        c = c.tick_labels(v);
    }
    if let Some(v) = s.markers {
        c = c.markers(v);
    }
    if let Some(v) = s.area_opacity {
        c = c.area_opacity(v);
    }
    Ok(c)
}

/// A commented starter spec for `kind` (`"bar"`, `"line"`, `"pie"` or
/// `"radar"`), as printed by `xkcd init`.
pub fn template(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "bar" => BAR_TEMPLATE,
        "line" => LINE_TEMPLATE,
        "pie" => PIE_TEMPLATE,
        "radar" => RADAR_TEMPLATE,
        _ => return None,
    })
}

const BAR_TEMPLATE: &str = r##"# xkcd bar chart. Render with: xkcd render this.toml -o chart.png
type = "bar"
title = "Olympic podium value over the years"
# width = 600
# height = 400
# theme = "classic"        # default | classic | crisp | dark, or a [theme] table
# seed = 1                 # change for a different wobble
legend = "top-left"        # true | false | "top-left" | "top-right" | "bottom-left" | "bottom-right" | "right"

labels = ["1912", "1948", "1984", "2020"]
# x_label = "Games"
y_label = "Metal value (2020 US$)"
# y_label_position = "side"  # rotated | side | top
# y_ticks = 5                # 0 hides the numbers
# y_range = [0, 800]
# grid = true
# axis_arrows = true
# stacked = true
show_values = true
# colorful = true            # one color per bar (single series only)
# fill = "hatch"             # none | solid | hatch | cross-hatch

[[series]]
name = "Silver"
values = [9, 15, 83, 363]
color = "#b4bcc8"

[[series]]
name = "Gold"
values = [417, 88, 255, 705]
color = "#f3db52"

[[series]]
name = "Bronze"
values = [0.2, 0.3, 0.4, 2.6]
color = "#dd4528"

# [[hlines]]
# at = 500
# label = "Worth melting down"
"##;

const LINE_TEMPLATE: &str = r##"# xkcd line chart. Render with: xkcd render this.toml -o chart.png
type = "line"
title = "Monthly income of an indie developer"
# theme = "classic"
# legend = "top-left"

labels = ["Jan", "Feb", "Mar", "Apr", "May", "Jun"]   # omit for a numeric x axis
x_label = "Month"
y_label = "Dollars"
markers = "dot"              # none | dot | circle
# smooth = false
# lines = false              # scatter plot
# include_zero = true
# y_label_position = "side"  # rotated | side | top
# y_label_arrow = true       # double arrow beside a side y label
# x_axis = false             # hide the x axis line
# y_tick_labels = [{ at = 0, label = "Broke" }, { at = 800, label = "Rich" }]
# x_tick_labels = [{ at = 0 }, { at = 5, label = "Now" }]

[[series]]
name = "Plan"
values = [30, 70, 200, 300, 500, 800]

[[series]]
name = "Reality"
values = [0, 1, 30, 70, 80, 100]
# dashed = true
# points = [[0, 1], [2.5, 4]]   # instead of values, for numeric x

[[annotations]]
text = "TOTALLY\nREALISTIC"
at = [5, 800]                # data point [x, y]; x is the label index here
offset = [-90, 30]           # where the text goes, in pixels

# [[vlines]]
# at = 3
# label = "Launched"
"##;

const PIE_TEMPLATE: &str = r##"# xkcd pie chart. Render with: xkcd render this.toml -o chart.png
type = "pie"
title = "Where my free time goes"
# inner_radius = 0.5         # donut
# label_mode = "auto"        # auto | outside | legend | none
# show_percent = true
# start_angle = 0            # degrees clockwise from 12 o'clock
# fill = "hatch"

slices = [
    { label = "Reddit", value = 35 },
    { label = "Youtube", value = 25 },
    { label = "Wikipedia rabbit holes", value = 18 },
    { label = "Side projects", value = 12 },
    { label = "Reading", value = 8, color = "#9179c0" },
]
"##;

const RADAR_TEMPLATE: &str = r##"# xkcd radar chart. Render with: xkcd render this.toml -o chart.png
type = "radar"
title = "Pets, rated honestly"
labels = ["Cuddliness", "Independence", "Noise", "Cost", "Judgment"]
max = 10
ticks = 5
# tick_labels = false
# markers = false
# area_opacity = 0.2

[[series]]
name = "Cat"
values = [6, 10, 4, 5, 10]

[[series]]
name = "Dog"
values = [10, 3, 8, 7, 2]
"##;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bar_toml() {
        let s = ChartSpec::from_toml(
            r##"
            type = "bar"
            title = "t"
            width = 300
            height = 200
            theme = "classic"
            legend = "top-left"
            labels = ["a", "b"]
            y_range = [0, 10]
            fill = { style = "hatch", spacing = 4 }

            [[series]]
            name = "x"
            values = [1, 2]
            color = "#123456"

            [[vlines]]
            at = 0.5
            label = "here"
        "##,
        )
        .unwrap();
        let svg = s.to_svg(None).unwrap();
        assert!(svg.contains(r#"width="300""#));
        assert!(svg.contains("<title>T</title>")); // classic = uppercase
    }

    #[test]
    fn line_json() {
        let s = ChartSpec::from_json(
            r##"{
                "type": "line",
                "series": [
                    {"name": "a", "points": [[0, 1], [2, 3]], "dashed": true},
                    {"name": "b", "values": [3, 1, 2], "color": "#ff0000"}
                ],
                "markers": "dot",
                "annotations": [{"text": "hi", "at": [1, 2]}],
                "theme": {"preset": "dark", "wobble": 2, "uppercase": true}
            }"##,
        )
        .unwrap();
        assert!(s.to_svg(None).unwrap().contains("HI"));
    }

    #[test]
    fn pie_and_radar() {
        let pie = ChartSpec::parse(
            r##"
            type = "pie"
            label_mode = "legend"
            show_percent = true
            slices = [{ label = "a", value = 1 }, { label = "b", value = 3, color = "#00ff00" }]
        "##,
        )
        .unwrap();
        pie.to_svg(None).unwrap();
        let radar = ChartSpec::parse(
            r#"{"type": "radar", "labels": ["a","b","c"], "series": [{"name": "s", "values": [1,2,3]}], "max": 5}"#,
        )
        .unwrap();
        radar.to_svg(None).unwrap();
    }

    #[test]
    fn word_ticks_and_arrow() {
        let svg = ChartSpec::parse(
            r#"
            type = "line"
            y_label = "Farting\nin\npublic"
            y_label_position = "side"
            y_label_arrow = true
            x_axis = false
            y_tick_labels = [{ at = 97, label = "Not cool" }, { at = 3, label = "Funny" }]
            x_tick_labels = [{ at = 0 }, { at = 45 }, { at = 90 }]
            [[series]]
            name = "f"
            points = [[0, 3], [10, 97], [85, 97], [95, 3]]
            "#,
        )
        .unwrap()
        .to_svg(None)
        .unwrap();
        assert!(svg.starts_with("<svg"));
        let err = ChartSpec::parse(
            "type = \"line\"\ny_tick_labels = [{ at = 1, text = \"x\" }]\n[[series]]\nname=\"a\"\nvalues=[1]",
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("text"), "{err}");
    }

    #[test]
    fn templates_render() {
        for kind in ["bar", "line", "pie", "radar"] {
            let spec = ChartSpec::from_toml(template(kind).unwrap())
                .unwrap_or_else(|e| panic!("{kind} template: {e}"));
            spec.to_svg(None).unwrap();
        }
        assert!(template("donut").is_none());
    }

    #[test]
    fn helpful_errors() {
        let e = ChartSpec::from_toml("type = \"bar\"\ntitel = \"oops\"").unwrap_err();
        assert!(e.to_string().contains("titel"), "{e}");
        let e = ChartSpec::from_toml("type = \"donut\"").unwrap_err();
        assert!(e.to_string().contains("donut"), "{e}");
        let e = ChartSpec::from_toml("type = \"bar\"\ntheme = \"neon\"").unwrap_err();
        assert!(e.to_string().contains("neon"), "{e}");
        let e = ChartSpec::from_toml("type = \"bar\"\n[[series]]\nvalues = [1]\ncolor = \"red\"")
            .unwrap_err();
        assert!(e.to_string().contains("invalid color"), "{e}");
        let e = ChartSpec::from_toml("type = \"bar\"\nlegend = \"middle\"").unwrap_err();
        assert!(e.to_string().contains("middle"), "{e}");
        let e = ChartSpec::from_toml("type = \"bar\"\n[theme]\nwobbel = 2").unwrap_err();
        assert!(e.to_string().contains("wobbel"), "{e}");
        let s = ChartSpec::from_toml("type = \"line\"\n[[series]]\nname = \"n\"").unwrap();
        assert!(s.build(None).is_err());
        let s = ChartSpec::from_toml("type = \"bar\"\ny_range = [5, 1]").unwrap();
        assert!(s.build(None).is_err());
        let s =
            ChartSpec::from_toml("type = \"bar\"\n[theme]\nfont = \"/nonexistent.ttf\"").unwrap();
        assert!(
            s.to_svg(None)
                .unwrap_err()
                .to_string()
                .contains("nonexistent")
        );
    }
}
