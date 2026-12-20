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
        .title("Olympic podium value over the years")
        .labels(["1912", "1948", "1984", "2020"])
        .series_colored("Silver", [9.0, 15.0, 83.0, 363.0], "#b4bcc8")
        .series_colored("Gold", [417.0, 88.0, 255.0, 705.0], "#f3db52")
        .series_colored("Bronze", [0.2, 0.3, 0.4, 2.6], "#dd4528")
        .y_label("Metal value (2020 US$)")
        .show_values(true)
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
        .color("#ff5a4a")
        .smooth(false)
        .y_range(0.0, 100.0)
        .y_tick_labels([(97.0, "Not cool"), (6.0, "Actually\npretty\nfunny")])
        .y_label("Farting\nin\npublic")
        .y_label_position(YLabelPosition::Side)
        .y_label_arrow(true)
        .x_tick_labels([(0.0, "0"), (45.0, "45"), (90.0, "90")])
        .x_label("Age");
    save(&line, "line")?;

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
        .x_label("Time since first finding out about it")
        .y_label("Confidence")
        .annotate("SAW THE CHART\nON TWITTER", (9.0, 94.0), (60.0, 10.0))
        .annotate(
            "MISQUOTED IT\nIN A CONVERSATION",
            (30.0, 8.0),
            (45.0, -110.0),
        )
        .annotate(
            "SAVED A PICTURE\nOF THE CHART FOR REFERENCE",
            (95.0, 53.0),
            (-40.0, -60.0),
        );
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
