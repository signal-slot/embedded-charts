//! Pins the public surface of `embedded_charts::fluent` by path.
//!
//! `fluent` is semver-covered (`docs/POLICY.md`, `docs/API_REVIEW.md` section
//! 15.2). Removing or renaming an item, or changing a signature, fails the
//! build here. The builders and `fluent::quick` take style settings only
//! (section 15.4); `compile_fail` doctests in `src/fluent.rs` show that the data,
//! series and title inputs are gone.

use embedded_charts::fluent::ChartPreset;

#[cfg(any(feature = "line", feature = "bar"))]
use embedded_charts::{error::ChartResult, fluent::Chart};
#[cfg(any(feature = "line", feature = "bar"))]
use embedded_graphics::pixelcolor::Rgb565;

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
            .color(Rgb565::new(0, 0, 31))
            .preset(preset)
            .line_width(2)
            .with_markers()
            .marker_size(6)
            .build();
        let chart = chart.unwrap();
        let style = chart.style();
        assert_eq!(style.line_color, Rgb565::new(0, 0, 31));
        assert_eq!(style.line_width, 2);
        let markers = style.markers.unwrap();
        assert!(markers.visible);
        assert_eq!(markers.size, 6);
        assert_eq!(markers.color, Rgb565::new(0, 0, 31));
    }
}

#[test]
#[cfg(feature = "bar")]
fn bar_builder() {
    use embedded_charts::chart::{BarChart, BarWidth};
    use embedded_charts::fluent::FluentBarChartBuilder;

    for preset in PRESETS {
        let builder: FluentBarChartBuilder<Rgb565> = Chart::bar::<Rgb565>();
        let chart: ChartResult<BarChart<Rgb565>> = builder
            .color(Rgb565::new(0, 0, 31))
            .preset(preset)
            .bar_width(8)
            .build();
        let chart = chart.unwrap();
        assert_eq!(chart.style().bar_colors.as_slice(), [Rgb565::new(0, 0, 31)]);
        assert_eq!(chart.style().bar_width, BarWidth::Fixed(8));
    }
}

#[test]
#[cfg(feature = "line")]
fn quick_line_charts() {
    use embedded_charts::chart::LineChart;
    use embedded_charts::fluent::quick;

    let charts: [ChartResult<LineChart<Rgb565>>; 3] = [
        quick::line_chart(),
        quick::professional_line_chart(),
        quick::embedded_line_chart(),
    ];
    assert!(charts.iter().all(|chart| chart.is_ok()));
}

#[test]
#[cfg(feature = "bar")]
fn quick_bar_chart() {
    use embedded_charts::chart::BarChart;
    use embedded_charts::fluent::quick;

    let chart: ChartResult<BarChart<Rgb565>> = quick::bar_chart();
    assert!(chart.is_ok());
}

/// Draws `chart` with `data` passed to `draw`, the only way in for data.
#[cfg(any(feature = "line", feature = "bar"))]
fn drawn<T>(
    chart: &T,
    config: &T::Config,
    data: &T::Data,
) -> embedded_graphics::mock_display::MockDisplay<Rgb565>
where
    T: embedded_charts::chart::traits::Chart<Rgb565>,
{
    use embedded_graphics::{prelude::*, primitives::Rectangle};

    let mut display = embedded_graphics::mock_display::MockDisplay::new();
    display.set_allow_overdraw(true);
    display.set_allow_out_of_bounds_drawing(true);
    let viewport = Rectangle::new(Point::zero(), Size::new(64, 64));
    chart.draw(data, config, viewport, &mut display).unwrap();
    display
}

#[test]
#[cfg(feature = "line")]
fn line_chart_draws_the_data_passed_to_draw() {
    use embedded_charts::chart::{traits::ChartBuilder, LineChart};
    use embedded_charts::data_points;

    let color = Rgb565::new(0, 0, 31);
    let data = data_points![(0.0, 10.0), (1.0, 20.0), (2.0, 15.0)];
    let fluent = Chart::line().color(color).line_width(2).build().unwrap();
    let core = LineChart::builder()
        .line_color(color)
        .line_width(2)
        .build()
        .unwrap();

    let display = drawn(&fluent, fluent.config(), &data);
    assert!(display.affected_area().size.width > 1);
    display.assert_eq(&drawn(&core, core.config(), &data));
}

#[test]
#[cfg(feature = "bar")]
fn bar_chart_draws_the_data_passed_to_draw() {
    use embedded_charts::chart::{traits::ChartBuilder, BarChart, BarWidth};
    use embedded_charts::data_points;

    let color = Rgb565::new(0, 0, 31);
    let data = data_points![(0.0, 10.0), (1.0, 20.0), (2.0, 15.0)];
    let fluent = Chart::bar().color(color).bar_width(8).build().unwrap();
    let core = BarChart::builder()
        .colors(&[color])
        .bar_width(BarWidth::Fixed(8))
        .build()
        .unwrap();

    let display = drawn(&fluent, fluent.config(), &data);
    assert!(display.affected_area().size.width > 1);
    display.assert_eq(&drawn(&core, core.config(), &data));
}

/// The builders hold no data buffers, so they are cheap on a small stack.
#[test]
#[cfg(all(feature = "line", feature = "bar"))]
fn builders_are_small() {
    use core::mem::size_of;
    use embedded_charts::fluent::{FluentBarChartBuilder, FluentLineChartBuilder};

    assert!(size_of::<FluentLineChartBuilder<Rgb565>>() <= 64);
    assert!(size_of::<FluentBarChartBuilder<Rgb565>>() <= 64);
}
