//! Pins the public surface of `embedded_charts::fluent` by path.
//!
//! `fluent` is semver-covered (`docs/POLICY.md`, `docs/API_REVIEW.md` section
//! 15.2). Removing or renaming an item, or changing a signature, fails the
//! build here.

use embedded_charts::fluent::ChartPreset;

#[cfg(any(feature = "line", feature = "bar"))]
use embedded_charts::{error::ChartResult, fluent::Chart};
#[cfg(any(feature = "line", feature = "bar"))]
use embedded_graphics::pixelcolor::Rgb565;

#[cfg(any(feature = "line", feature = "bar"))]
const DATA: [(f32, f32); 3] = [(0.0, 10.0), (1.0, 20.0), (2.0, 15.0)];

#[cfg(any(feature = "line", feature = "bar"))]
const PRESETS: [ChartPreset; 5] = [
    ChartPreset::Professional,
    ChartPreset::Embedded,
    ChartPreset::Vibrant,
    ChartPreset::Pastel,
    ChartPreset::Dark,
];

#[test]
fn preset_is_non_exhaustive_and_comparable() {
    fn name(preset: ChartPreset) -> &'static str {
        match preset {
            ChartPreset::Professional => "professional",
            ChartPreset::Embedded => "embedded",
            ChartPreset::Vibrant => "vibrant",
            ChartPreset::Pastel => "pastel",
            ChartPreset::Dark => "dark",
            // `ChartPreset` is `#[non_exhaustive]`.
            _ => "unknown",
        }
    }
    let preset = ChartPreset::Dark;
    let copy = preset;
    assert_eq!(preset, copy);
    assert_eq!(name(copy), "dark");
}

#[test]
#[cfg(feature = "line")]
fn line_builder() {
    use embedded_charts::chart::LineChart;
    use embedded_charts::fluent::FluentLineChartBuilder;

    for preset in PRESETS {
        let builder: FluentLineChartBuilder<Rgb565> = Chart::line::<Rgb565>();
        let chart: ChartResult<LineChart<Rgb565>> = builder
            .data_from_tuples(&DATA)
            .series("first", &DATA)
            .series("second", &DATA)
            .color(Rgb565::new(0, 0, 31))
            .title("title")
            .preset(preset)
            .line_width(2)
            .with_markers()
            .marker_size(6)
            .build();
        assert!(chart.is_ok());
    }
}

#[test]
#[cfg(feature = "bar")]
fn bar_builder() {
    use embedded_charts::chart::BarChart;
    use embedded_charts::fluent::FluentBarChartBuilder;

    for preset in PRESETS {
        let builder: FluentBarChartBuilder<Rgb565> = Chart::bar::<Rgb565>();
        let chart: ChartResult<BarChart<Rgb565>> = builder
            .data_from_tuples(&DATA)
            .color(Rgb565::new(0, 0, 31))
            .title("title")
            .preset(preset)
            .bar_width(8)
            .build();
        assert!(chart.is_ok());
    }
}

#[test]
#[cfg(feature = "line")]
fn quick_line_charts() {
    use embedded_charts::chart::LineChart;
    use embedded_charts::fluent::quick;

    let charts: [ChartResult<LineChart<Rgb565>>; 3] = [
        quick::line_chart(&DATA),
        quick::professional_line_chart(&DATA),
        quick::embedded_line_chart(&DATA),
    ];
    assert!(charts.iter().all(|chart| chart.is_ok()));
}

#[test]
#[cfg(feature = "bar")]
fn quick_bar_chart() {
    use embedded_charts::chart::BarChart;
    use embedded_charts::fluent::quick;

    let chart: ChartResult<BarChart<Rgb565>> = quick::bar_chart(&DATA);
    assert!(chart.is_ok());
}
