//! Grid and axis setters, the axis builders' missing range and the
//! interpolation type setter, which no other test ran.

use embedded_charts::axes::{
    AxisConfig, AxisOrientation, AxisPosition, CustomAxisBuilder, LinearAxisBuilder, TickStyle,
};
use embedded_charts::error::ChartError;
use embedded_charts::grid::{
    GridLineStyle, GridStyle, GridVisibility, MajorGridStyle, MinorGridStyle,
};
use embedded_charts::math::interpolation::{InterpolationConfig, InterpolationType};
use embedded_charts::style::LineStyle;
use embedded_graphics::pixelcolor::{Gray8, Rgb565, RgbColor};

/// "Visibility defaults to `GridVisibility::default` and opacity to `1.0`.
/// Unlike `GridStyle::new`, this works for any colour type." `Gray8` has no
/// `From<Rgb565>`.
#[test]
fn grid_style_from_parts_works_for_any_colour() {
    let major = MajorGridStyle::new(LineStyle::solid(Gray8::new(200)));
    let minor = MinorGridStyle::new(LineStyle::solid(Gray8::new(100)));
    let style = GridStyle::from_parts(major, minor);
    assert_eq!(style.opacity, 1.0);
    assert_eq!(style.visibility, GridVisibility::default());
    assert_eq!(style.major.line.line_style.color, Gray8::new(200));
    assert_eq!(style.minor.line.line_style.color, Gray8::new(100));
}

#[test]
fn major_and_minor_styles_take_a_whole_line_style() {
    let line = GridLineStyle::new(LineStyle::solid(Rgb565::RED))
        .with_opacity(0.25)
        .with_anti_alias(true);
    let major = MajorGridStyle::new(LineStyle::solid(Rgb565::BLUE))
        .with_line(line.clone())
        .with_enabled(false);
    assert_eq!(major.line.line_style.color, Rgb565::RED);
    assert_eq!(major.line.opacity, 0.25);
    assert!(major.line.anti_alias);
    assert!(!major.enabled);
    assert!(major.with_enabled(true).enabled);

    let minor = MinorGridStyle::new(LineStyle::solid(Rgb565::BLUE)).with_line(line);
    assert_eq!(minor.line.line_style.color, Rgb565::RED);
    assert_eq!(minor.line.opacity, 0.25);
    assert!(minor.line.anti_alias);
}

#[test]
fn grid_line_style_replaces_only_the_base_line_style() {
    let style = GridLineStyle::new(LineStyle::solid(Rgb565::RED))
        .with_opacity(0.5)
        .with_line_style(LineStyle::solid(Rgb565::GREEN).width(3));
    assert_eq!(style.line_style.color, Rgb565::GREEN);
    assert_eq!(style.line_style.width, 3);
    assert_eq!(style.opacity, 0.5);
}

#[test]
fn grid_visibility_setters_change_one_flag_each() {
    let none = GridVisibility::new(false, false, false, false);
    let flags = |v: GridVisibility| [v.horizontal, v.vertical, v.major, v.minor];
    assert_eq!(
        flags(none.with_horizontal(true)),
        [true, false, false, false]
    );
    assert_eq!(flags(none.with_vertical(true)), [false, true, false, false]);
    assert_eq!(flags(none.with_major(true)), [false, false, true, false]);
    assert_eq!(flags(none.with_minor(true)), [false, false, false, true]);
    let all = GridVisibility::all();
    assert_eq!(flags(all.with_horizontal(false)), [false, true, true, true]);
}

type Setter = fn(AxisConfig<f32>, bool) -> AxisConfig<f32>;

#[test]
fn axis_config_show_setters_change_one_flag_each() {
    let flags = |c: &AxisConfig<f32>| [c.show_line, c.show_ticks, c.show_labels, c.show_grid];
    let base = flags(&AxisConfig::default());
    for value in [false, true] {
        let setters: [Setter; 4] = [
            AxisConfig::with_show_line,
            AxisConfig::with_show_ticks,
            AxisConfig::with_show_labels,
            AxisConfig::with_show_grid,
        ];
        for (index, set) in setters.into_iter().enumerate() {
            let mut expected = base;
            expected[index] = value;
            assert_eq!(
                flags(&set(AxisConfig::default(), value)),
                expected,
                "setter {index}"
            );
        }
    }
}

#[test]
fn tick_style_takes_a_whole_line_style() {
    let style = TickStyle::new(Rgb565::RED, 7).with_line(LineStyle::solid(Rgb565::BLUE).width(2));
    assert_eq!(style.line.color, Rgb565::BLUE);
    assert_eq!(style.line.width, 2);
    assert_eq!(style.length, 7);
}

#[test]
fn an_axis_without_a_whole_range_is_refused() {
    let x = (AxisOrientation::Horizontal, AxisPosition::Bottom);
    let linear = || LinearAxisBuilder::<f32, Rgb565>::new(x.0, x.1);
    let custom = || CustomAxisBuilder::<f32, Rgb565>::new(x.0, x.1);
    for result in [
        linear().build(),
        linear().min(0.0).build(),
        linear().max(1.0).build(),
        custom().build(),
    ] {
        assert!(matches!(result, Err(ChartError::InvalidConfiguration)));
    }
}

#[test]
fn interpolation_config_takes_another_type() {
    let config = InterpolationConfig::new(InterpolationType::Linear)
        .with_interpolation_type(InterpolationType::CatmullRom);
    assert_eq!(config.interpolation_type, InterpolationType::CatmullRom);
    assert_eq!(config.subdivisions, 8);
    assert_eq!(config.tension, 0.5);
    assert!(!config.closed);
}
