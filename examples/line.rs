//! Line chart examples. Writes into `out/`.
use xkcd::{Chart, LineChart, Marker, YLabelPosition};

fn main() -> Result<(), xkcd::Error> {
    std::fs::create_dir_all("out")?;

    let chart = LineChart::new()
        .title("Monthly income of an indie developer")
        .labels([
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct",
        ])
        .series(
            "Plan",
            [
                30.0, 70.0, 200.0, 300.0, 500.0, 800.0, 1500.0, 2900.0, 5000.0, 8000.0,
            ],
        )
        .series(
            "Reality",
            [0.0, 1.0, 30.0, 70.0, 80.0, 100.0, 50.0, 80.0, 40.0, 150.0],
        )
        .x_label("Month")
        .y_label("$ Dollars")
        .markers(Marker::Dot)
        .annotate("HOLIDAY SALE\nDID NOT HELP", (6.0, 50.0), (-20.0, -110.0));
    chart.save("out/line.svg")?;
    chart.save("out/line.png")?;

    // The comic look: capitals, words instead of numbers on the y axis, an
    // upright y label with an arrow, and hand-picked x ticks.
    let comic = LineChart::new()
        .with_theme(xkcd::Theme::classic())
        .series_xy(
            "farting",
            // Flat, a steep climb in early childhood, flat for decades, then
            // a steep drop once you're old enough not to care.
            // Starts at 3 rather than 0 so it doesn't run into the y axis,
            // and sits a little above the x axis.
            (6..=194).map(|i| {
                let x = i as f64 / 2.0;
                let step = |t: f64| 1.0 / (1.0 + (-t / 0.9).exp());
                (x, 6.0 + 91.0 * step(x - 8.0) * step(90.5 - x))
            }),
        )
        .color("#ff0000")
        .smooth(false)
        .y_range(0.0, 100.0)
        .y_tick_labels([(97.0, "Not cool"), (6.0, "Actually\npretty\nfunny")])
        .y_label("Farting\nin\npublic")
        .y_label_position(YLabelPosition::Side)
        .y_label_arrow(true)
        .x_tick_labels([(0.0, "0"), (45.0, "45"), (90.0, "90")])
        .x_label("Age");
    comic.save("out/line_comic.png")?;

    let xy = LineChart::new()
        .title("Some functions")
        .series_xy(
            "sin",
            (0..=60).map(|i| (i as f64 / 10.0, (i as f64 / 10.0).sin())),
        )
        .series_xy(
            "cos",
            (0..=60).map(|i| (i as f64 / 10.0, (i as f64 / 10.0).cos())),
        )
        .dashed()
        .grid(true);
    xy.save("out/line_xy.png")?;
    Ok(())
}
