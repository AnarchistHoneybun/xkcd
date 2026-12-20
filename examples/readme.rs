//! Renders the README sample images into `assets/readme/` at 2x
//! resolution, all the same size.
use std::fs;

use xkcd::{BarChart, Chart, LegendPosition, LineChart, RadarChart, Theme, YLabelPosition};

const W: u32 = 600;
const H: u32 = 400;

fn save(chart: &impl Chart, name: &str) -> Result<(), xkcd::Error> {
    fs::write(format!("assets/readme/{name}.png"), chart.to_png(2.0)?)?;
    Ok(())
}

fn main() -> Result<(), xkcd::Error> {
    fs::create_dir_all("assets/readme")?;

    let bar = BarChart::new()
        .size(W, H)
        .title("Things I said I'd do vs. did")
        .labels(["Q1", "Q2", "Q3", "Q4"])
        .series("Promised", [12.0, 15.0, 18.0, 22.0])
        .series("Delivered", [9.0, 7.0, 6.0, 2.0])
        .series("Excuses", [3.0, 8.0, 13.0, 21.0])
        .x_label("Quarter")
        .y_label("Things")
        .grid(true)
        .legend(LegendPosition::TopLeft);
    save(&bar, "bar")?;

    let line = LineChart::new()
        .size(W, H)
        // Dark mode, with the comic's all-caps lettering.
        .with_theme(Theme {
            uppercase: true,
            ..Theme::dark()
        })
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
        .color("#ff5a4a")
        .smooth(false)
        .y_ticks(0)
        .x_ticks(false)
        .x_label("Time")
        .y_label("Hours of\nsleep I\nget")
        .y_label_position(YLabelPosition::Side)
        .y_range(0.0, 100.0)
        .vline(55.0, "The day I installed\na game on my phone");
    save(&line, "line")?;

    // Meta Dunning-Kruger: the famous "Mount Stupid" curve isn't in the
    // original 1999 paper, so learning about the effect knocks you off the peak.
    let dk = LineChart::new()
        .size(W, H)
        .with_theme(Theme::classic())
        .title("My confidence explaining\nthe Dunning-Kruger effect")
        .series_xy(
            "confidence",
            [
                (0.0, 2.0),
                (4.0, 55.0),
                (9.0, 94.0),
                (14.0, 70.0),
                (22.0, 22.0),
                (30.0, 8.0),
                (45.0, 18.0),
                (65.0, 38.0),
                (85.0, 50.0),
                (100.0, 54.0),
            ],
        )
        .color("#000000")
        .y_ticks(0)
        .x_ticks(false)
        .y_range(0.0, 110.0)
        .x_label("How much I actually know about it")
        .y_label("Confidence")
        .annotate("SAW THE CHART\nON TWITTER", (9.0, 94.0), (60.0, 10.0))
        .annotate(
            "LEARNED THE ORIGINAL\nPAPER HAS NO SUCH CURVE",
            (30.0, 8.0),
            (45.0, -110.0),
        )
        .annotate("DREW THE CHART\nANYWAY", (95.0, 53.0), (-40.0, -60.0));
    save(&dk, "dunning_kruger")?;

    let radar = RadarChart::new()
        .size(W, H)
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
    save(&radar, "radar")?;
    Ok(())
}
