//! Bar chart examples. Writes into `out/`.
use xkcd::{BarChart, Chart, FillStyle, LegendPosition, YLabelPosition};

fn main() -> Result<(), xkcd::Error> {
    std::fs::create_dir_all("out")?;

    let chart = BarChart::new()
        .title("How I spend my workday")
        .labels(["Meetings", "Email", "Coffee", "Actual work"])
        .series("Hours", [3.5, 2.0, 1.5, 0.5])
        .y_label("Hours")
        .colorful(true)
        .show_values(true);
    chart.save("out/bar.svg")?;
    chart.save("out/bar.png")?;

    let grouped = BarChart::new()
        .title("Things I said I'd do vs. did")
        .labels(["Q1", "Q2", "Q3", "Q4"])
        .series("Promised", [12.0, 15.0, 18.0, 22.0])
        .series("Delivered", [9.0, 7.0, 6.0, 2.0])
        .series("Excuses", [3.0, 8.0, 13.0, 21.0])
        .x_label("Quarter")
        .y_label("Things")
        .grid(true)
        .legend(LegendPosition::TopLeft);
    grouped.save("out/bar_grouped.png")?;

    let hatched = BarChart::new()
        .title("Snacks eaten, by honesty")
        .labels(["Mon", "Tue", "Wed", "Thu", "Fri"])
        .series("Reported", [2.0, 1.0, 2.0, 1.0, 3.0])
        .series("Actual", [5.0, 4.0, 6.0, 5.0, 9.0])
        .stacked(true)
        .fill(FillStyle::hatch())
        .y_ticks(0)
        .axis_arrows(true);
    hatched.save("out/bar_stacked.png")?;

    // Comic style: black bars, no y axis, a label on top.
    let ink = BarChart::new()
        .with_theme(xkcd::Theme::classic())
        .labels(["1", "2", "3"])
        .series_colored("ink", [7.0, 9.0, 4.0], "#000000")
        .y_ticks(0)
        .y_axis(false)
        .y_label("Pages of notes\nper meeting:")
        .y_label_position(YLabelPosition::Top)
        .bar_width(0.35)
        .size(360, 300);
    ink.save("out/bar_comic.png")?;
    Ok(())
}
