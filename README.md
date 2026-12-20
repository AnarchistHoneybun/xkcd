# xkcd

Hand-drawn, [xkcd](https://xkcd.com)-style charts for Rust, rendered as static
SVG or PNG images. Inspired by [chart.xkcd](https://github.com/timqian/chart.xkcd),
but produces images instead of interactive browser widgets.

<table>
  <tr>
    <td><img src="assets/readme/bar.png" alt="Grouped bar chart" width="400"></td>
    <td><img src="assets/readme/line.png" alt="Comic-style line chart in dark mode" width="400"></td>
  </tr>
  <tr>
    <td><img src="assets/readme/dunning_kruger.png" alt="Line chart of confidence in explaining the Dunning-Kruger effect" width="400"></td>
    <td><img src="assets/readme/radar.png" alt="Radar chart" width="400"></td>
  </tr>
</table>

```rust
use xkcd::{BarChart, Chart};

BarChart::new()
    .title("How I spend my workday")
    .labels(["Meetings", "Email", "Coffee", "Actual work"])
    .series("Hours", [3.5, 2.0, 1.5, 0.5])
    .y_label("Hours")
    .colorful(true)
    .save("workday.png")?;
# Ok::<(), xkcd::Error>(())
```

## Chart types

- **`BarChart`**: one or more series, grouped or `.stacked(true)`, with solid,
  hatched, or cross-hatched fills and optional value labels.
- **`LineChart`**: categorical (`.labels` + `.series`) or numeric
  (`.series_xy`) x axis, monotone smoothing, markers, dashed series, scatter
  mode (`.lines(false)`), and xkcd-style annotations
  (`.annotate(text, point, offset)`).
- **`PieChart`**: pie or donut (`.inner_radius`), with labels inside the slice
  when they fit and outside with leader lines when they don't, optional
  percentages, or a legend.
- **`RadarChart`**: one spoke per label and one filled shape per series, with
  grid rings, ring values, and dot markers.

Every chart can turn its legend on or off with `.show_legend(bool)`, and pick
a spot with `.legend(LegendPosition::...)`.

Bar and line charts also support `vline`/`hline` reference lines with notes,
grid lines, axis arrows, hiding the y axis or tick labels, and three y-label
placements (rotated, upright at the side, or upright on top).

## Styling

Everything visual lives in `Theme`: colors, palette, font, sizes, stroke width,
fill style, and how wobbly lines and text are.

- `Theme::default()`: the chart.xkcd look.
- `Theme::classic()`: closer to the comic, with ALL-CAPS text and fully opaque fills.
- `Theme::crisp()`: the same font, but with straight lines.
- `Theme::dark()`: light ink on a dark background.

Output is deterministic. The wobble comes from a seeded generator, so the same
chart always renders the same way; change it with `.seed(n)`.

## How it works

chart.xkcd gets its look from an SVG `feTurbulence` displacement filter. This
crate bends the geometry itself instead:

1. Every line is resampled densely and pushed sideways by smooth, seeded
   multi-octave noise. Long straight segments also get a slight random bow,
   like a line drawn without a ruler.
2. Fills are wobbled separately from their outlines, so they look colored in
   by hand.
3. Text is shaped with `rustybuzz` and drawn as glyph outlines, with each glyph
   slightly rotated and offset. Outlines are defined once in `<defs>` and
   placed with `<use>`.

Because of this, the output looks the same in browsers, librsvg, Inkscape, and
`resvg`. `resvg` handles PNG output (the `png` feature, on by default), and no
system fonts are needed.

## Examples

```sh
cargo run --example bar
cargo run --example line
cargo run --example pie
cargo run --example radar
cargo run --example gallery
```

Images are written to `out/`. The README samples above come from
`cargo run --example readme`, which writes them to `assets/readme/`.

## Font license

The bundled font is **xkcd Script** from
[ipython/xkcd-font](https://github.com/ipython/xkcd-font), based on Randall
Munroe's handwriting. It is licensed
[CC BY-NC 3.0](https://creativecommons.org/licenses/by-nc/3.0/), which does not
allow commercial use. For commercial work, supply another font:

```rust
let mut theme = xkcd::Theme::default();
theme.font = xkcd::Font::from_bytes(std::fs::read("MyHandwriting.ttf")?)?;
# Ok::<(), Box<dyn std::error::Error>>(())
```
