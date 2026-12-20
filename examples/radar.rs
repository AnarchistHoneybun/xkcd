//! Radar chart examples. Writes into `out/`.
use xkcd::{Chart, RadarChart, Theme};

fn main() -> Result<(), xkcd::Error> {
    std::fs::create_dir_all("out")?;

    let chart = RadarChart::new()
        .title("Pets, rated honestly")
        .labels([
            "Cuddliness",
            "Independence",
            "Noise",
            "Cost",
            "Judgment",
            "Shedding",
        ])
        .series("Cat", [6.0, 10.0, 4.0, 5.0, 10.0, 8.0])
        .series("Dog", [10.0, 3.0, 8.0, 7.0, 2.0, 9.0])
        .series("Goldfish", [0.5, 6.0, 0.5, 1.0, 1.0, 0.0])
        .max(10.0)
        .ticks(5);
    chart.save("out/radar.svg")?;
    chart.save("out/radar.png")?;

    RadarChart::new()
        .with_theme(Theme::classic())
        .title("My skills, by my own estimate")
        .labels([
            "Coding",
            "Naming things",
            "Estimating",
            "Meetings",
            "Coffee",
        ])
        .series("Me", [7.0, 2.0, 1.0, 4.0, 10.0])
        .color("#000000")
        .tick_labels(false)
        .size(500, 420)
        .save("out/radar_classic.png")?;
    Ok(())
}
