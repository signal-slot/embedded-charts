//! What a program sees when it gives a bad range to an axis.

use embedded_charts::axes::range::{calculate_nice_range, RangeCalculationConfig};
use embedded_charts::axes::traits::TickGenerator;
use embedded_charts::axes::{
    Axis, AxisOrientation, AxisPosition, LinearAxisBuilder, LinearTickGenerator,
};
use embedded_charts::prelude::*;
use embedded_graphics::{mock_display::MockDisplay, pixelcolor::Rgb565, primitives::Rectangle};

pub fn run() {
    let cases = [
        // A correct range, to compare with.
        ("good", -5.0, 5.0),
        ("finite: span over f32::MAX", f32::MIN, f32::MAX),
        ("finite: max near f32::MAX", 0.0, 3.1e38),
        ("finite: equal, near f32::MAX", 3.0e38, 3.0e38),
        ("finite: subnormal width", 0.0, f32::from_bits(1)),
        ("infinite upper end", 0.0, f32::INFINITY),
        ("infinite lower end", f32::NEG_INFINITY, 10.0),
        ("NaN upper end", 0.0, f32::NAN),
    ];
    for (name, min, max) in cases {
        let (lo, hi) = calculate_nice_range(min, max, RangeCalculationConfig::default());
        println!("{name}: {min:e}..{max:e} -> {lo:e}..{hi:e}");
        chart(min, max, lo, hi);
    }
}

/// Draws a two-point line chart with the y axis `lo..hi` on 64 x 64 pixels.
fn chart(min: f32, max: f32, lo: f32, hi: f32) {
    let built =
        LinearAxisBuilder::<f32, Rgb565>::new(AxisOrientation::Vertical, AxisPosition::Left)
            .range(lo, hi)
            .build();
    let axis = match built {
        Ok(axis) => axis,
        Err(e) => return println!("    axis build(): Err({e:?})"),
    };
    let ticks = TickGenerator::<f32>::generate_ticks(&LinearTickGenerator::new(5), lo, hi, 32);
    let labels: Vec<String> = ticks
        .iter()
        .take(4)
        .map(|t| format!("{:?}={:e}", t.label.as_deref().unwrap_or("-"), t.value))
        .collect();
    println!("    axis build(): Ok; {} ticks {labels:?}", ticks.len());
    println!(
        "    transform_value on rows 0..=63: min -> {}, max -> {}",
        axis.transform_value(min, Rectangle::new(Point::zero(), Size::new(64, 64))),
        axis.transform_value(max, Rectangle::new(Point::zero(), Size::new(64, 64)))
    );
    // Data the range is meant to hold; non-finite ends are replaced.
    let finite = |v: f32, other: f32| if v.is_finite() { v } else { other };
    let (a, b) = (finite(min, 0.0), finite(max, 10.0));
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    data.push(Point2D::new(0.0, a)).unwrap();
    data.push(Point2D::new(1.0, b)).unwrap();
    let chart = LineChart::<Rgb565>::builder()
        .line_color(Rgb565::GREEN)
        .with_y_axis(axis)
        .build()
        .unwrap();
    let config: ChartConfig<Rgb565> = ChartConfig::default();
    let viewport = Rectangle::new(Point::zero(), Size::new(64, 64));
    let mut display = MockDisplay::<Rgb565>::new();
    display.set_allow_overdraw(true);
    display.set_allow_out_of_bounds_drawing(true);
    let result = chart.draw(&data, &config, viewport, &mut display);
    // The data line is green; the axis has its own colour.
    let line: Vec<Point> = (0..64)
        .flat_map(|y| (0..64).map(move |x| Point::new(x, y)))
        .filter(|&p| display.get_pixel(p) == Some(Rgb565::GREEN))
        .collect();
    let rows = |line: &[Point]| {
        line.iter()
            .map(|p| p.y)
            .min()
            .zip(line.iter().map(|p| p.y).max())
    };
    let columns = |line: &[Point]| {
        line.iter()
            .map(|p| p.x)
            .min()
            .zip(line.iter().map(|p| p.x).max())
    };
    println!(
        "    LineChart::draw: {result:?}; {} data pixels, rows {:?}, columns {:?} (plot rows and columns 10..=53)",
        line.len(),
        rows(&line),
        columns(&line)
    );
    if std::env::var_os("PICTURE").is_some() {
        for y in 0..64 {
            let row: String = (0..64)
                .map(|x| match display.get_pixel(Point::new(x, y)) {
                    None => '.',
                    Some(Rgb565::GREEN) => 'G',
                    Some(Rgb565::BLACK) => ' ',
                    Some(_) => '#',
                })
                .collect();
            println!("{row}");
        }
    }
}
