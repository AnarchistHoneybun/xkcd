//! Smoke tests: every chart renders to well-formed SVG (and PNG), including
//! awkward inputs.

use xkcd::{
    BarChart, Chart, FillStyle, LegendPosition, LineChart, Marker, PieChart, PieLabels, RadarChart,
    Theme,
};

fn assert_valid(svg: &str) {
    assert!(
        svg.starts_with("<svg"),
        "not an svg: {}",
        &svg[..svg.len().min(80)]
    );
    assert!(svg.trim_end().ends_with("</svg>"));
    assert!(
        !svg.contains("NaN") && !svg.contains("inf"),
        "non-finite number in output"
    );
    #[cfg(feature = "png")]
    {
        let png = xkcd::svg_to_png(svg, 0.5).expect("svg should rasterize");
        assert_eq!(&png[1..4], b"PNG");
    }
}

#[test]
fn empty_charts() {
    assert_valid(&BarChart::new().to_svg());
    assert_valid(&LineChart::new().to_svg());
    assert_valid(&PieChart::new().to_svg());
}

#[test]
fn bar_variants() {
    let base = BarChart::new()
        .title("t")
        .labels(["a", "b", "c"])
        .series("x", [1.0, -2.0, 3.0])
        .series("y", [2.0, 1.0, f64::NAN]);
    assert_valid(&base.clone().to_svg());
    assert_valid(&base.clone().stacked(true).show_values(true).to_svg());
    assert_valid(
        &base
            .clone()
            .fill(FillStyle::CrossHatch {
                angle: 30.0,
                spacing: 4.0,
            })
            .to_svg(),
    );
    assert_valid(
        &base
            .clone()
            .legend(LegendPosition::Right)
            .y_ticks(0)
            .axis_arrows(true)
            .to_svg(),
    );
    assert_valid(&base.with_theme(Theme::crisp()).to_svg());
}

#[test]
fn bar_more_values_than_labels() {
    let svg = BarChart::new()
        .labels(["only one"])
        .series("s", [1.0, 2.0, 3.0])
        .to_svg();
    assert_valid(&svg);
}

#[test]
fn bar_long_labels_rotate() {
    let svg = BarChart::new()
        .size(300, 300)
        .labels([
            "a very long category name",
            "another long one",
            "and a third",
        ])
        .series("s", [1.0, 2.0, 3.0])
        .to_svg();
    assert_valid(&svg);
}

#[test]
fn line_variants() {
    assert_valid(
        &LineChart::new()
            .series("one point", [5.0])
            .markers(Marker::Circle)
            .to_svg(),
    );
    assert_valid(&LineChart::new().series("flat", [2.0, 2.0, 2.0]).to_svg());
    assert_valid(
        &LineChart::new()
            .series_xy(
                "xy",
                [(3.0, 1.0), (1.0, 2.0), (2.0, f64::INFINITY), (0.0, -4.0)],
            )
            .smooth(false)
            .dashed()
            .grid(true)
            .annotate("note", (1.0, 2.0), (0.0, 0.0))
            .annotate("multi\nline", (0.0, -4.0), (50.0, -30.0))
            .to_svg(),
    );
    assert_valid(
        &LineChart::new()
            .labels(["a", "b"])
            .series("s", [1.0, 2.0])
            .series("t", [2.0, 1.0])
            .color("#123456")
            .y_range(0.0, 10.0)
            .include_zero(true)
            .with_theme(Theme::dark())
            .to_svg(),
    );
}

#[test]
fn pie_variants() {
    assert_valid(&PieChart::new().slice("all", 1.0).to_svg());
    assert_valid(
        &PieChart::new()
            .slice("zero", 0.0)
            .slice("neg", -1.0)
            .to_svg(),
    );
    assert_valid(
        &PieChart::new()
            .slices((0..20).map(|i| (format!("slice {i}"), 1.0 + i as f64)))
            .show_percent(true)
            .to_svg(),
    );
    assert_valid(
        &PieChart::new()
            .slices([("a", 1.0), ("b", 2.0)])
            .inner_radius(0.6)
            .labels(PieLabels::Outside)
            .start_angle(90.0)
            .to_svg(),
    );
    assert_valid(
        &PieChart::new()
            .slices([("a", 1.0), ("b", 2.0)])
            .labels(PieLabels::None)
            .to_svg(),
    );
}

#[test]
fn deterministic_and_seeded() {
    let c = BarChart::new().labels(["a"]).series("s", [1.0]);
    assert_eq!(c.to_svg(), c.to_svg());
    assert_ne!(c.to_svg(), c.clone().seed(99).to_svg());
}

#[test]
fn text_is_escaped_in_titles() {
    let svg = PieChart::new().title("<&>").slice("a & b", 1.0).to_svg();
    assert!(svg.contains("&lt;&amp;&gt;"));
    assert_valid(&svg);
}

#[test]
fn save_rejects_unknown_extension() {
    let dir = std::env::temp_dir();
    let err = BarChart::new().save(dir.join("x.bmp")).unwrap_err();
    assert!(matches!(err, xkcd::Error::UnsupportedFormat(_)));
}

#[test]
fn comic_options() {
    use xkcd::YLabelPosition;
    for pos in [
        YLabelPosition::Rotated,
        YLabelPosition::Side,
        YLabelPosition::Top,
    ] {
        let svg = LineChart::new()
            .with_theme(Theme::classic())
            .series("s", [1.0, 2.0, 3.0])
            .y_label("multi\nline label")
            .y_label_position(pos)
            .y_axis(false)
            .x_ticks(false)
            .vline(1.0, "a note")
            .vline(99.0, "off the chart, skipped")
            .hline(2.5, "target")
            .to_svg();
        assert_valid(&svg);
    }
}

#[test]
fn uppercase_theme_changes_text() {
    let lower = BarChart::new().title("hello").to_svg();
    let upper = BarChart::new()
        .title("hello")
        .with_theme(Theme::classic())
        .to_svg();
    assert!(lower.contains("<title>hello</title>"));
    assert!(upper.contains("<title>HELLO</title>"));
}

#[test]
fn scatter() {
    let svg = LineChart::new()
        .series_xy("a", [(1.0, 2.0), (3.0, 1.0)])
        .series_xy("b", [(2.0, 2.0)])
        .lines(false)
        .to_svg();
    assert_valid(&svg);
}

/// The legend box is the only element painted at 92% opacity.
fn has_legend(svg: &str) -> bool {
    svg.contains(r#"fill-opacity="0.920""#)
}

#[test]
fn legend_toggle() {
    let two = || {
        LineChart::new()
            .series("a", [1.0, 2.0])
            .series("b", [2.0, 1.0])
    };
    assert!(has_legend(&two().to_svg()));
    assert!(!has_legend(&two().show_legend(false).to_svg()));
    let one = || LineChart::new().series("a", [1.0, 2.0]);
    assert!(!has_legend(&one().to_svg()));
    assert!(has_legend(&one().show_legend(true).to_svg()));
    // An explicit position survives show_legend(true).
    let svg = two()
        .legend(LegendPosition::BottomLeft)
        .show_legend(true)
        .to_svg();
    assert!(has_legend(&svg));

    let bars = || {
        BarChart::new()
            .labels(["x", "y"])
            .series("a", [1.0, 2.0])
            .colorful(true)
    };
    assert!(!has_legend(&bars().to_svg()));
    assert!(has_legend(&bars().show_legend(true).to_svg()));

    let pie = || PieChart::new().slices([("a", 1.0), ("b", 2.0)]);
    assert!(!has_legend(&pie().to_svg()));
    assert!(has_legend(&pie().show_legend(true).to_svg()));
    assert!(!has_legend(
        &pie().labels(PieLabels::Legend).show_legend(false).to_svg()
    ));

    let radar = || {
        RadarChart::new()
            .labels(["a", "b", "c"])
            .series("s", [1.0, 2.0, 3.0])
    };
    assert!(!has_legend(&radar().to_svg()));
    assert!(has_legend(&radar().show_legend(true).to_svg()));
}

#[test]
fn radar_variants() {
    assert_valid(&RadarChart::new().to_svg());
    // Fewer than three spokes: nothing to draw, but still valid.
    assert_valid(
        &RadarChart::new()
            .labels(["a", "b"])
            .series("s", [1.0, 2.0])
            .to_svg(),
    );
    assert_valid(
        &RadarChart::new()
            .title("t")
            .labels(["a", "b", "c", "d"])
            .series("s", [1.0, -2.0, f64::NAN, 50.0])
            .series("t", [3.0])
            .max(10.0)
            .ticks(0)
            .markers(false)
            .area_opacity(0.0)
            .legend(LegendPosition::Right)
            .to_svg(),
    );
    assert_valid(
        &RadarChart::new()
            .labels((0..12).map(|i| format!("spoke {i}")))
            .series("s", (0..12).map(|i| i as f64))
            .with_theme(Theme::dark())
            .to_svg(),
    );
}

#[test]
fn pie_legend_drops_outside_labels() {
    let pie =
        || PieChart::new().slices([("A very long label that cannot fit", 1.0), ("Big", 30.0)]);
    // Without a legend the long label goes outside, with a leader line.
    let plain = pie().to_svg();
    assert!(plain.contains("<title>A very long label that cannot fit</title>"));
    // With a legend, Auto keeps only inside labels; the legend names it.
    let with_legend = pie().show_legend(true).to_svg();
    assert_eq!(
        with_legend
            .matches("<title>A very long label that cannot fit</title>")
            .count(),
        1
    );
    // Outside mode still forces them.
    let forced = pie().show_legend(true).labels(PieLabels::Outside).to_svg();
    assert_eq!(
        forced
            .matches("<title>A very long label that cannot fit</title>")
            .count(),
        2
    );
}
