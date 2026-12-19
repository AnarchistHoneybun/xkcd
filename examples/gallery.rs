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
    // Scatter: lines off. A tiny deterministic LCG for fake data.
    let mut seed = 7u64;
    let mut rnd = move || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) as f64 / (1u64 << 31) as f64
    };
    let cats: Vec<(f64, f64)> = (0..40)
        .map(|_| {
            let x = rnd() * 10.0;
            (x, x * 0.8 + rnd() * 3.0)
        })
        .collect();
    let dogs: Vec<(f64, f64)> = (0..40)
        .map(|_| {
            let x = rnd() * 10.0;
            (x, 9.0 - x * 0.5 + rnd() * 3.0)
        })
        .collect();
    LineChart::new()
        .title("Pets: chaos vs. nap length")
        .series_xy("Cats", cats)
        .series_xy("Dogs", dogs)
        .lines(false)
        .x_label("Hours of nap")
        .y_label("Chaos caused")
        .save("out/gallery_scatter.png")?;
    Ok(())
}
