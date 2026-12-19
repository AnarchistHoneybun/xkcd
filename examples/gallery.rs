//! A wider set of charts, useful for eyeballing the style. Writes into `out/`.
use xkcd::{BarChart, Chart, LineChart, Marker, PieChart, Theme};

fn main() -> Result<(), xkcd::Error> {
    std::fs::create_dir_all("out")?;

    BarChart::new()
        .title("Net happiness by day")
        .labels([
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
            "Sunday",
        ])
        .series("Happiness", [-3.0, -1.5, -0.5, 1.0, 4.0, 6.0, 2.5])
        .y_label("Happiness units")
        .size(500, 380)
        .save("out/gallery_negative.png")?;

    PieChart::new()
        .title("Browser tabs I have open")
        .slices((1..=14).map(|i| (format!("Tab {i}"), 30.0 / i as f64)))
        .save("out/gallery_many_slices.png")?;

    LineChart::new()
        .title("Dark mode")
        .labels(["a", "b", "c", "d", "e", "f"])
        .series("this", [1.0, 3.0, 2.0, 5.0, 4.0, 6.0])
        .series("that", [2.0, 2.5, 4.0, 3.0, 1.0, 0.5])
        .markers(Marker::Circle)
        .with_theme(Theme::dark())
        .save("out/gallery_dark.png")?;

    BarChart::new()
        .title("Crisp theme, for the boring")
        .labels(["a", "b", "c"])
        .series("s", [3.0, 1.0, 2.0])
        .with_theme(Theme::crisp())
        .save("out/gallery_crisp.png")?;
    Ok(())
}
