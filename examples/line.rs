//! Line chart examples. Writes into `out/`.
use xkcd::{Chart, LineChart, Marker};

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

    // The classic: unlabeled axes and a note.
    let health = LineChart::new()
        .title("Stove ownership")
        .series_xy(
            "health",
            (0..=100).map(|i| {
                let x = i as f64;
                (
                    x,
                    if x < 60.0 {
                        100.0
                    } else {
                        100.0 - (x - 60.0).powi(2) / 8.0
                    },
                )
            }),
        )
        .color("#000000")
        .y_ticks(0)
        .x_label("Time")
        .y_label("My overall health")
        .y_range(-60.0, 110.0)
        .axis_arrows(true)
        .annotate(
            "THE DAY I REALIZED\nI COULD COOK BACON\nWHENEVER I WANTED",
            (60.0, 100.0),
            (-30.0, 90.0),
        );
    health.save("out/line_health.png")?;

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
