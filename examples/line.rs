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

    // The comic look: capitals, no tick labels, a side y label, and a
    // dashed marker with a note.
    let comic = LineChart::new()
        .with_theme(xkcd::Theme::classic())
        .series_xy(
            "sleep",
            (0..=100).map(|i| {
                let x = i as f64;
                let wiggle = (x * 0.7).sin() * 1.5 + (x * 1.9).cos();
                let y = if x < 55.0 {
                    80.0 + x * 0.1
                } else {
                    85.5 - (x - 55.0).powf(1.35) * 0.9
                };
                (x, y + wiggle)
            }),
        )
        .color("#ff0000")
        .smooth(false)
        .y_ticks(0)
        .x_ticks(false)
        .x_label("Time")
        .y_label("Hours of\nsleep I\nget")
        .y_label_position(YLabelPosition::Side)
        .y_range(0.0, 100.0)
        .vline(55.0, "The day I installed\na game on my phone");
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
