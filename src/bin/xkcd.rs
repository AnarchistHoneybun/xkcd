//! `xkcd`: draw xkcd-style charts from the command line.

use std::error::Error;
use std::io::{IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::str::FromStr;

use clap::{Args, Parser, Subcommand, ValueEnum};
use xkcd::spec::{
    AnnotationSpec, BarSpec, ChartSpec, FillSpec, LegendSpec, LineSeriesSpec, LineSpec, PieSpec,
    RadarSpec, RuleSpec, SeriesSpec, SliceSpec, ThemeSpec, TickSpec,
};
use xkcd::{LegendPosition, Marker, PieLabels, YLabelPosition};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Parser)]
#[command(
    name = "xkcd",
    version,
    about = "Draw hand-drawn, xkcd-style charts as SVG or PNG",
    after_help = "Examples:\n  \
        xkcd bar --labels Mon,Tue,Wed --series Coffee=3,5,9 -o coffee.png\n  \
        xkcd line data.csv --title \"Downloads\" --theme classic -o downloads.svg\n  \
        xkcd pie --slice Work=8 --slice Sleep=6 --slice Internet=10 --donut 0.5 -o day.png\n  \
        xkcd init line > chart.toml && xkcd render chart.toml -o chart.png"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Render a chart spec file (TOML or JSON; "-" reads stdin).
    Render {
        spec: PathBuf,
        #[command(flatten)]
        out: OutArgs,
    },
    /// Print a commented starter spec for a chart type.
    Init { kind: Kind },
    /// Bar chart. CSV: first column = categories, other columns = series.
    Bar(BarArgs),
    /// Line chart. CSV: first column = x (labels or numbers), other columns = series.
    Line(LineArgs),
    /// Pie or donut chart. CSV: label,value rows.
    Pie(PieArgs),
    /// Radar chart. CSV: first column = spokes, other columns = series.
    Radar(RadarArgs),
}

#[derive(Clone, Copy, ValueEnum)]
enum Kind {
    Bar,
    Line,
    Pie,
    Radar,
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Svg,
    Png,
}

#[derive(Args)]
struct OutArgs {
    /// Output file; the extension (.svg or .png) picks the format.
    /// Without it, SVG is written to stdout.
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Output format, overriding the file extension.
    #[arg(short, long)]
    format: Option<Format>,
    /// PNG resolution multiplier (2 for high-DPI).
    #[arg(long, default_value_t = 1.0)]
    scale: f32,
}

#[derive(Args)]
struct CommonArgs {
    /// Chart title (\n starts a new line).
    #[arg(short, long, value_parser = parse_text)]
    title: Option<String>,
    /// default, classic (all caps), crisp (straight lines) or dark.
    #[arg(long)]
    theme: Option<String>,
    /// Size in pixels, e.g. 800x500.
    #[arg(long, value_parser = parse_size)]
    size: Option<(u32, u32)>,
    /// Random seed for the wobble.
    #[arg(long)]
    seed: Option<u64>,
    /// on, off, or a position: auto, top-left, top-right, bottom-left,
    /// bottom-right, right.
    #[arg(long, value_parser = parse_legend)]
    legend: Option<LegendSpec>,
    /// Write all text in capitals.
    #[arg(long)]
    uppercase: bool,
}

#[derive(Args)]
struct DataArgs {
    /// CSV file with the data ("-" reads stdin).
    data: Option<PathBuf>,
    /// Category labels, comma separated (when not using a CSV).
    #[arg(long, value_delimiter = ',')]
    labels: Vec<String>,
    /// A series as NAME=v1,v2,... (repeatable).
    #[arg(long = "series", value_parser = parse_series)]
    series: Vec<(String, Vec<f64>)>,
}

#[derive(Args)]
struct AxesArgs {
    /// Label under the x axis.
    #[arg(long, value_parser = parse_text)]
    x_label: Option<String>,
    /// Label beside the y axis (\n starts a new line).
    #[arg(long, value_parser = parse_text)]
    y_label: Option<String>,
    /// rotated, side or top.
    #[arg(long, value_parser = parse_ylabel_pos)]
    y_label_position: Option<YLabelPosition>,
    /// Roughly how many y ticks (0 hides the numbers).
    #[arg(long)]
    y_ticks: Option<usize>,
    /// Fixed y range as LOW,HIGH.
    #[arg(long, value_parser = parse_pair, allow_hyphen_values = true)]
    y_range: Option<[f64; 2]>,
    /// Faint horizontal grid lines.
    #[arg(long)]
    grid: bool,
    /// Arrowheads on the axes.
    #[arg(long)]
    arrows: bool,
    /// Hide the y axis line and tick marks.
    #[arg(long)]
    no_y_axis: bool,
    /// Hide the x tick labels.
    #[arg(long)]
    no_x_ticks: bool,
    /// Hide the x axis line.
    #[arg(long)]
    no_x_axis: bool,
    /// Y tick at a value, as Y or Y=LABEL (repeatable; replaces the
    /// automatic ticks).
    #[arg(long, value_parser = parse_tick, allow_hyphen_values = true)]
    y_tick: Vec<TickSpec>,
    /// X tick at a value, as X or X=LABEL (repeatable; replaces the
    /// automatic ticks).
    #[arg(long, value_parser = parse_tick, allow_hyphen_values = true)]
    x_tick: Vec<TickSpec>,
    /// Double arrow beside the y label (with --y-label-position side).
    #[arg(long)]
    y_label_arrow: bool,
    /// Dashed vertical line as X or X=LABEL (repeatable).
    #[arg(long, value_parser = parse_rule, allow_hyphen_values = true)]
    vline: Vec<RuleSpec>,
    /// Dashed horizontal line as Y or Y=LABEL (repeatable).
    #[arg(long, value_parser = parse_rule, allow_hyphen_values = true)]
    hline: Vec<RuleSpec>,
}

#[derive(Args)]
struct BarArgs {
    #[command(flatten)]
    data: DataArgs,
    #[command(flatten)]
    common: CommonArgs,
    #[command(flatten)]
    axes: AxesArgs,
    /// Stack series instead of grouping them.
    #[arg(long)]
    stacked: bool,
    /// Write values above the bars.
    #[arg(long)]
    values: bool,
    /// One color per bar (single series).
    #[arg(long)]
    colorful: bool,
    /// none, solid, hatch or cross-hatch.
    #[arg(long, value_parser = parse_fill)]
    fill: Option<FillSpec>,
    #[command(flatten)]
    out: OutArgs,
}

#[derive(Args)]
struct LineArgs {
    #[command(flatten)]
    data: DataArgs,
    #[command(flatten)]
    common: CommonArgs,
    #[command(flatten)]
    axes: AxesArgs,
    /// none, dot or circle.
    #[arg(long, value_parser = parse_marker)]
    markers: Option<Marker>,
    /// Straight segments instead of smooth curves.
    #[arg(long)]
    straight: bool,
    /// Points only, no lines.
    #[arg(long)]
    scatter: bool,
    /// Always include zero on the y axis.
    #[arg(long)]
    zero: bool,
    /// A note pointing at a data point, as X,Y=TEXT (repeatable). Use \n
    /// for line breaks.
    #[arg(long, value_parser = parse_note, allow_hyphen_values = true)]
    note: Vec<AnnotationSpec>,
    #[command(flatten)]
    out: OutArgs,
}

#[derive(Args)]
struct PieArgs {
    /// CSV file of label,value rows ("-" reads stdin).
    data: Option<PathBuf>,
    /// A slice as LABEL=VALUE (repeatable).
    #[arg(long, value_parser = parse_slice)]
    slice: Vec<SliceSpec>,
    #[command(flatten)]
    common: CommonArgs,
    /// Make a donut: hole size as a fraction of the radius.
    #[arg(long)]
    donut: Option<f64>,
    /// Append percentages to labels.
    #[arg(long)]
    percent: bool,
    /// auto, outside, legend or none.
    #[arg(long, value_parser = parse_label_mode)]
    label_mode: Option<PieLabels>,
    /// none, solid, hatch or cross-hatch.
    #[arg(long, value_parser = parse_fill)]
    fill: Option<FillSpec>,
    #[command(flatten)]
    out: OutArgs,
}

#[derive(Args)]
struct RadarArgs {
    #[command(flatten)]
    data: DataArgs,
    #[command(flatten)]
    common: CommonArgs,
    /// Value at the outer ring.
    #[arg(long)]
    max: Option<f64>,
    /// Number of grid rings.
    #[arg(long)]
    rings: Option<usize>,
    #[command(flatten)]
    out: OutArgs,
}

// ---------------------------------------------------------------- parsers

fn parse_size(s: &str) -> std::result::Result<(u32, u32), String> {
    let (w, h) = s
        .split_once(['x', 'X'])
        .ok_or_else(|| format!("expected WIDTHxHEIGHT, e.g. 800x500, got {s:?}"))?;
    let n = |v: &str| {
        v.trim()
            .parse::<u32>()
            .map_err(|_| format!("bad size {s:?}"))
    };
    Ok((n(w)?, n(h)?))
}

fn parse_legend(s: &str) -> std::result::Result<LegendSpec, String> {
    Ok(match s {
        "on" | "true" | "yes" | "show" => LegendSpec::Show(true),
        "off" | "false" | "no" | "hide" => LegendSpec::Show(false),
        "auto" => LegendSpec::At(LegendPosition::Auto),
        "top-left" => LegendSpec::At(LegendPosition::TopLeft),
        "top-right" => LegendSpec::At(LegendPosition::TopRight),
        "bottom-left" => LegendSpec::At(LegendPosition::BottomLeft),
        "bottom-right" => LegendSpec::At(LegendPosition::BottomRight),
        "right" => LegendSpec::At(LegendPosition::Right),
        _ => return Err(format!("unknown legend setting {s:?}")),
    })
}

fn parse_ylabel_pos(s: &str) -> std::result::Result<YLabelPosition, String> {
    match s {
        "rotated" => Ok(YLabelPosition::Rotated),
        "side" => Ok(YLabelPosition::Side),
        "top" => Ok(YLabelPosition::Top),
        _ => Err(format!("expected rotated, side or top, got {s:?}")),
    }
}

fn parse_marker(s: &str) -> std::result::Result<Marker, String> {
    match s {
        "none" => Ok(Marker::None),
        "dot" => Ok(Marker::Dot),
        "circle" => Ok(Marker::Circle),
        _ => Err(format!("expected none, dot or circle, got {s:?}")),
    }
}

fn parse_label_mode(s: &str) -> std::result::Result<PieLabels, String> {
    match s {
        "auto" => Ok(PieLabels::Auto),
        "outside" => Ok(PieLabels::Outside),
        "legend" => Ok(PieLabels::Legend),
        "none" => Ok(PieLabels::None),
        _ => Err(format!("expected auto, outside, legend or none, got {s:?}")),
    }
}

fn parse_fill(s: &str) -> std::result::Result<FillSpec, String> {
    FillSpec::from_str(s)
}

fn number(s: &str) -> std::result::Result<f64, String> {
    let t = s.trim();
    t.parse::<f64>()
        .map_err(|_| format!("{t:?} is not a number"))
}

fn parse_pair(s: &str) -> std::result::Result<[f64; 2], String> {
    let (a, b) = s
        .split_once(',')
        .ok_or_else(|| format!("expected LOW,HIGH, got {s:?}"))?;
    Ok([number(a)?, number(b)?])
}

fn parse_series(s: &str) -> std::result::Result<(String, Vec<f64>), String> {
    let (name, vals) = s
        .split_once('=')
        .ok_or_else(|| format!("expected NAME=v1,v2,..., got {s:?}"))?;
    let values = vals
        .split(',')
        .map(number)
        .collect::<std::result::Result<_, _>>()?;
    Ok((name.trim().to_string(), values))
}

fn parse_slice(s: &str) -> std::result::Result<SliceSpec, String> {
    let (label, value) = s
        .rsplit_once('=')
        .ok_or_else(|| format!("expected LABEL=VALUE, got {s:?}"))?;
    Ok(SliceSpec {
        label: label.trim().to_string(),
        value: number(value)?,
        color: None,
    })
}

fn parse_rule(s: &str) -> std::result::Result<RuleSpec, String> {
    let (at, label) = s.split_once('=').unwrap_or((s, ""));
    Ok(RuleSpec {
        at: number(at)?,
        label: label.replace("\\n", "\n"),
    })
}

/// Free text: a literal `\n` starts a new line, as in labels elsewhere.
fn parse_text(s: &str) -> std::result::Result<String, String> {
    Ok(s.replace("\\n", "\n"))
}

fn parse_tick(s: &str) -> std::result::Result<TickSpec, String> {
    let (at, label) = match s.split_once('=') {
        Some((at, label)) => (at, Some(label.replace("\\n", "\n"))),
        None => (s, None),
    };
    Ok(TickSpec {
        at: number(at)?,
        label,
    })
}

fn parse_note(s: &str) -> std::result::Result<AnnotationSpec, String> {
    let (point, text) = s
        .split_once('=')
        .ok_or_else(|| format!("expected X,Y=TEXT, got {s:?}"))?;
    let at = parse_pair(point).map_err(|_| format!("expected X,Y=TEXT, got {s:?}"))?;
    Ok(AnnotationSpec {
        text: text.replace("\\n", "\n"),
        at,
        offset: [40.0, -40.0],
    })
}

// ---------------------------------------------------------------- data

/// A CSV file: optional header row plus data rows.
struct Table {
    header: Option<Vec<String>>,
    rows: Vec<Vec<String>>,
}

fn read_input(path: &Path) -> Result<String> {
    if path.as_os_str() == "-" {
        let mut s = String::new();
        std::io::stdin().read_to_string(&mut s)?;
        Ok(s)
    } else {
        std::fs::read_to_string(path)
            .map_err(|e| format!("can't read {}: {e}", path.display()).into())
    }
}

fn read_table(path: &Path) -> Result<Table> {
    let text = read_input(path)?;
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .trim(csv::Trim::All)
        .comment(Some(b'#'))
        .from_reader(text.as_bytes());
    let mut rows = Vec::new();
    for rec in rdr.records() {
        let rec = rec.map_err(|e| format!("{}: {e}", path.display()))?;
        if rec.iter().all(str::is_empty) {
            continue;
        }
        rows.push(rec.iter().map(str::to_string).collect::<Vec<_>>());
    }
    if rows.is_empty() {
        return Err(format!("{}: no data", path.display()).into());
    }
    // A first row whose value columns aren't numbers is a header.
    let header = if rows[0]
        .iter()
        .skip(1)
        .any(|c| !c.is_empty() && c.parse::<f64>().is_err())
    {
        Some(rows.remove(0))
    } else {
        None
    };
    Ok(Table { header, rows })
}

impl Table {
    fn columns(&self) -> usize {
        self.rows.iter().map(Vec::len).max().unwrap_or(0)
    }

    fn name(&self, col: usize) -> String {
        self.header
            .as_ref()
            .and_then(|h| h.get(col).cloned())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| format!("Series {col}"))
    }

    /// Value at (row, col); empty cells are NaN (skipped when drawing).
    fn value(&self, row: usize, col: usize) -> Result<f64> {
        let cell = self.rows[row].get(col).map(String::as_str).unwrap_or("");
        if cell.is_empty() {
            return Ok(f64::NAN);
        }
        cell.parse::<f64>().map_err(|_| {
            let line = row + 1 + usize::from(self.header.is_some());
            format!("row {line}, column {}: {cell:?} is not a number", col + 1).into()
        })
    }

    fn first_column(&self) -> Vec<String> {
        self.rows.iter().map(|r| r[0].clone()).collect()
    }

    /// Categories from the first column, one series per other column.
    fn category_series(&self) -> Result<(Vec<String>, Vec<SeriesSpec>)> {
        if self.columns() < 2 {
            return Err("the CSV needs at least two columns: labels, then values".into());
        }
        let mut series = Vec::new();
        for col in 1..self.columns() {
            let values = (0..self.rows.len())
                .map(|r| self.value(r, col))
                .collect::<Result<_>>()?;
            series.push(SeriesSpec {
                name: self.name(col),
                values,
                color: None,
            });
        }
        Ok((self.first_column(), series))
    }
}

/// Labels and series from a CSV or from --labels/--series.
fn category_data(d: &DataArgs) -> Result<(Vec<String>, Vec<SeriesSpec>)> {
    match &d.data {
        Some(path) => {
            if !d.series.is_empty() || !d.labels.is_empty() {
                return Err("use either a CSV file or --labels/--series, not both".into());
            }
            read_table(path)?.category_series()
        }
        None => {
            if d.series.is_empty() {
                return Err(
                    "no data: pass a CSV file or at least one --series NAME=v1,v2,...".into(),
                );
            }
            let series = d
                .series
                .iter()
                .map(|(n, v)| SeriesSpec {
                    name: n.clone(),
                    values: v.clone(),
                    color: None,
                })
                .collect();
            Ok((d.labels.clone(), series))
        }
    }
}

// ---------------------------------------------------------------- specs

fn theme_spec(c: &CommonArgs) -> Result<Option<ThemeSpec>> {
    let mut theme = match &c.theme {
        Some(name) => Some(ThemeSpec::from_str(name)?),
        None => None,
    };
    if c.uppercase {
        theme.get_or_insert_with(ThemeSpec::default).uppercase = Some(true);
    }
    Ok(theme)
}

/// Fill the shared fields of any spec struct.
macro_rules! common_spec {
    ($c:expr, $T:ident { $($rest:tt)* }) => {{
        let c = $c;
        $T {
            title: c.title.clone(),
            width: c.size.map(|s| s.0),
            height: c.size.map(|s| s.1),
            theme: theme_spec(c)?,
            seed: c.seed,
            legend: c.legend,
            $($rest)*
        }
    }};
}

/// Fill the axis fields of bar and line specs.
macro_rules! axes_spec {
    ($c:expr, $a:expr, $T:ident { $($rest:tt)* }) => {{
        let a = $a;
        common_spec!($c, $T {
            x_label: a.x_label.clone(),
            y_label: a.y_label.clone(),
            y_label_position: a.y_label_position,
            y_ticks: a.y_ticks,
            y_range: a.y_range,
            axis_arrows: a.arrows.then_some(true),
            grid: a.grid.then_some(true),
            y_axis: a.no_y_axis.then_some(false),
            x_ticks: a.no_x_ticks.then_some(false),
            x_axis: a.no_x_axis.then_some(false),
            y_tick_labels: a.y_tick.clone(),
            x_tick_labels: a.x_tick.clone(),
            y_label_arrow: a.y_label_arrow.then_some(true),
            vlines: a.vline.clone(),
            hlines: a.hline.clone(),
            $($rest)*
        })
    }};
}

fn bar_spec(b: &BarArgs) -> Result<ChartSpec> {
    let (labels, series) = category_data(&b.data)?;
    Ok(ChartSpec::Bar(axes_spec!(
        &b.common,
        &b.axes,
        BarSpec {
            labels,
            series,
            stacked: b.stacked.then_some(true),
            show_values: b.values.then_some(true),
            colorful: b.colorful.then_some(true),
            fill: b.fill.clone(),
            bar_width: None,
        }
    )))
}

fn line_spec(l: &LineArgs) -> Result<ChartSpec> {
    let (labels, series) = match &l.data.data {
        Some(path) => {
            if !l.data.series.is_empty() || !l.data.labels.is_empty() {
                return Err("use either a CSV file or --labels/--series, not both".into());
            }
            let t = read_table(path)?;
            if t.columns() < 2 {
                return Err("the CSV needs at least two columns: x, then values".into());
            }
            let numeric_x = t.rows.iter().all(|r| r[0].parse::<f64>().is_ok());
            let mut series = Vec::new();
            for col in 1..t.columns() {
                let mut s = LineSeriesSpec {
                    name: t.name(col),
                    ..Default::default()
                };
                if numeric_x {
                    let pts = (0..t.rows.len())
                        .map(|r| Ok([t.value(r, 0)?, t.value(r, col)?]))
                        .collect::<Result<_>>()?;
                    s.points = Some(pts);
                } else {
                    let vals = (0..t.rows.len())
                        .map(|r| t.value(r, col))
                        .collect::<Result<_>>()?;
                    s.values = Some(vals);
                }
                series.push(s);
            }
            (
                if numeric_x {
                    Vec::new()
                } else {
                    t.first_column()
                },
                series,
            )
        }
        None => {
            let (labels, s) = category_data(&l.data)?;
            let series = s
                .into_iter()
                .map(|s| LineSeriesSpec {
                    name: s.name,
                    values: Some(s.values),
                    ..Default::default()
                })
                .collect();
            (labels, series)
        }
    };
    Ok(ChartSpec::Line(axes_spec!(
        &l.common,
        &l.axes,
        LineSpec {
            labels,
            series,
            smooth: l.straight.then_some(false),
            lines: l.scatter.then_some(false),
            markers: l.markers,
            include_zero: l.zero.then_some(true),
            annotations: l.note.clone(),
        }
    )))
}

fn pie_spec(p: &PieArgs) -> Result<ChartSpec> {
    let slices = match &p.data {
        Some(path) => {
            if !p.slice.is_empty() {
                return Err("use either a CSV file or --slice, not both".into());
            }
            let t = read_table(path)?;
            (0..t.rows.len())
                .map(|r| {
                    Ok(SliceSpec {
                        label: t.rows[r][0].clone(),
                        value: t.value(r, 1)?,
                        color: None,
                    })
                })
                .collect::<Result<_>>()?
        }
        None if p.slice.is_empty() => {
            return Err("no data: pass a CSV file or at least one --slice LABEL=VALUE".into());
        }
        None => p.slice.clone(),
    };
    Ok(ChartSpec::Pie(common_spec!(
        &p.common,
        PieSpec {
            slices,
            inner_radius: p.donut,
            label_mode: p.label_mode,
            show_percent: p.percent.then_some(true),
            start_angle: None,
            fill: p.fill.clone(),
        }
    )))
}

fn radar_spec(r: &RadarArgs) -> Result<ChartSpec> {
    let (labels, series) = category_data(&r.data)?;
    Ok(ChartSpec::Radar(common_spec!(
        &r.common,
        RadarSpec {
            labels,
            series,
            max: r.max,
            ticks: r.rings,
            tick_labels: None,
            markers: None,
            area_opacity: None,
        }
    )))
}

// ---------------------------------------------------------------- output

fn render(spec: &ChartSpec, base: Option<&Path>, out: &OutArgs) -> Result<()> {
    let chart = spec.build(base)?;
    let format = out.format.unwrap_or_else(|| {
        let ext = out
            .output
            .as_ref()
            .and_then(|p| p.extension())
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase);
        if ext.as_deref() == Some("png") {
            Format::Png
        } else {
            Format::Svg
        }
    });
    if let Some(ext) = out
        .output
        .as_ref()
        .and_then(|p| p.extension())
        .and_then(|e| e.to_str())
    {
        let ext = ext.to_ascii_lowercase();
        if out.format.is_none() && ext != "svg" && ext != "png" {
            return Err(format!(
                "don't know how to write .{ext} files (use .svg or .png, or --format)"
            )
            .into());
        }
    }
    let bytes = match format {
        Format::Svg => chart.to_svg().into_bytes(),
        Format::Png => chart.to_png(out.scale)?,
    };
    match &out.output {
        Some(path) if path.as_os_str() != "-" => {
            std::fs::write(path, bytes)
                .map_err(|e| format!("can't write {}: {e}", path.display()))?;
        }
        _ => {
            let mut stdout = std::io::stdout().lock();
            if matches!(format, Format::Png) && stdout.is_terminal() {
                return Err("refusing to write PNG data to a terminal; use -o FILE.png".into());
            }
            stdout.write_all(&bytes)?;
        }
    }
    Ok(())
}

fn run(cli: Cli) -> Result<()> {
    match cli.cmd {
        Cmd::Render { spec, out } => {
            let (parsed, base) = if spec.as_os_str() == "-" {
                (ChartSpec::parse(&read_input(&spec)?)?, None)
            } else {
                let base = spec.parent().map(Path::to_path_buf);
                (ChartSpec::from_path(&spec)?, base)
            };
            render(&parsed, base.as_deref(), &out)
        }
        Cmd::Init { kind } => {
            let name = match kind {
                Kind::Bar => "bar",
                Kind::Line => "line",
                Kind::Pie => "pie",
                Kind::Radar => "radar",
            };
            print!("{}", xkcd::spec::template(name).expect("template exists"));
            Ok(())
        }
        Cmd::Bar(a) => render(&bar_spec(&a)?, None, &a.out),
        Cmd::Line(a) => render(&line_spec(&a)?, None, &a.out),
        Cmd::Pie(a) => render(&pie_spec(&a)?, None, &a.out),
        Cmd::Radar(a) => render(&radar_spec(&a)?, None, &a.out),
    }
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("xkcd: error: {e}");
            ExitCode::FAILURE
        }
    }
}
