//! Pie chart examples. Writes into `out/`.
use xkcd::{Chart, FillStyle, PieChart, PieLabels};

fn main() -> Result<(), xkcd::Error> {
    std::fs::create_dir_all("out")?;

    let chart = PieChart::new()
        .title("What I am made of")
        .slices([
            ("Coffee", 50.0),
            ("Sleep", 25.0),
            ("Code", 20.0),
            ("Hopes", 5.0),
        ])
        .show_percent(true);
    chart.save("out/pie.svg")?;
    chart.save("out/pie.png")?;

    let donut = PieChart::new()
        .title("Where my free time goes")
        .slices([
            ("Reddit", 35.0),
            ("Youtube", 25.0),
            ("Wikipedia rabbit holes", 18.0),
            ("Side projects", 12.0),
            ("Exercise", 2.0),
            ("Reading", 8.0),
        ])
        .inner_radius(0.5);
    donut.save("out/pie_donut.png")?;

    let legend = PieChart::new()
        .title("Pie charts that are useful")
        .slices([("Not useful", 92.0), ("Useful", 8.0)])
        .labels(PieLabels::Legend)
        .fill(FillStyle::hatch());
    legend.save("out/pie_legend.png")?;
    Ok(())
}
