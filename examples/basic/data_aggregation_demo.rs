//! Demonstrates data aggregation and downsampling for large datasets
#![cfg(feature = "std")]

use embedded_charts::{
    chart::{Chart, ChartBuilder, ChartConfig, LineChart},
    data::{
        aggregation::{
            AggregationConfig, AggregationStrategy, DataAggregation, DownsamplingConfig,
        },
        DataSeries, Point2D, StaticDataSeries,
    },
};
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{Line, PrimitiveStyle, Rectangle},
    text::Text,
};
use embedded_graphics_simulator::{OutputSettingsBuilder, SimulatorDisplay, Window};

/// Generate a large dataset with noise and trends
fn generate_large_dataset() -> StaticDataSeries<Point2D, 1024> {
    let mut series = StaticDataSeries::new();

    for i in 0..1000 {
        let x = i as f32 * 0.1;

        // Create a signal with multiple components:
        // 1. Slow trend (sine wave with long period)
        let trend = 20.0 * (x * 0.05).sin();

        // 2. Medium frequency oscillation
        let oscillation = 10.0 * (x * 0.5).sin();

        // 3. High frequency noise
        let noise = 3.0 * (x * 5.0).sin() * (x * 7.0).cos();

        // 4. Occasional spikes
        let spike = if i % 200 == 0 { 15.0 } else { 0.0 };

        let y = 50.0 + trend + oscillation + noise + spike;

        series.push(Point2D::new(x, y)).unwrap();
    }

    series
}

/// Number of points and x range of a series, for the panel labels
fn describe<const N: usize>(
    series: &StaticDataSeries<Point2D, N>,
) -> Result<String, Box<dyn std::error::Error>> {
    let bounds = series.bounds()?;
    Ok(format!(
        "{} points, x {:.2} to {:.2}",
        series.len(),
        bounds.min_x,
        bounds.max_x
    ))
}

/// Draw a series of any length as a polyline.
///
/// `LineChart` takes at most 256 points, so the 1000 original points are drawn
/// here, scaled to their own bounds inside the same margins the charts use.
fn draw_all_points<const N: usize>(
    series: &StaticDataSeries<Point2D, N>,
    color: Rgb565,
    area: Rectangle,
    display: &mut SimulatorDisplay<Rgb565>,
) -> Result<(), Box<dyn std::error::Error>> {
    let bounds = series.bounds()?;
    let plot = ChartConfig::<Rgb565>::default().margins.apply_to(area);
    let to_screen = |p: Point2D| {
        let x = (p.x - bounds.min_x) / (bounds.max_x - bounds.min_x);
        let y = (p.y - bounds.min_y) / (bounds.max_y - bounds.min_y);
        Point::new(
            plot.top_left.x + (x * (plot.size.width - 1) as f32) as i32,
            plot.top_left.y + plot.size.height as i32
                - 1
                - (y * (plot.size.height - 1) as f32) as i32,
        )
    };

    for (start, end) in series.iter().zip(series.iter().skip(1)) {
        Line::new(to_screen(start), to_screen(end))
            .into_styled(PrimitiveStyle::with_stroke(color, 1))
            .draw(display)?;
    }

    Ok(())
}

/// Generate high-frequency sensor data
fn generate_sensor_data() -> StaticDataSeries<Point2D, 256> {
    let mut series = StaticDataSeries::new();

    for i in 0..250 {
        let time = i as f32 * 0.01; // 100Hz sampling

        // Simulate temperature sensor with:
        // - Daily cycle
        let daily = 5.0 * (time * 0.1).cos();
        // - Random noise
        let noise = 0.5 * (time * 50.0).sin() * (time * 73.0).cos();
        // - Sensor drift
        let drift = time * 0.02;

        let temperature = 22.0 + daily + noise + drift;

        series.push(Point2D::new(time, temperature)).unwrap();
    }

    series
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Create display
    let mut display = SimulatorDisplay::<Rgb565>::new(Size::new(1200, 800));
    display.clear(Rgb565::WHITE)?;

    // Create chart areas for comparison
    let chart_areas = [
        Rectangle::new(Point::new(50, 50), Size::new(500, 160)), // Original large dataset
        Rectangle::new(Point::new(650, 50), Size::new(500, 160)), // Mean aggregation
        Rectangle::new(Point::new(50, 270), Size::new(500, 160)), // MinMax aggregation
        Rectangle::new(Point::new(650, 270), Size::new(500, 160)), // LTTB downsampling
        Rectangle::new(Point::new(50, 490), Size::new(500, 160)), // Original sensor data
        Rectangle::new(Point::new(650, 490), Size::new(500, 160)), // Uniform downsampling
    ];

    // Panel labels, filled in with the real counts as the panels are drawn
    let mut labels: [String; 6] = Default::default();
    let original_len;
    let (mean_len, minmax_len, lttb_len);

    // Demo 1: Large noisy dataset with different aggregation strategies
    {
        let original_data = generate_large_dataset();
        original_len = original_data.len();
        println!("Original dataset: {original_len} points");

        // Chart 1: Original data, all points
        draw_all_points(&original_data, Rgb565::BLUE, chart_areas[0], &mut display)?;
        labels[0] = format!("Original: {}", describe(&original_data)?);

        let config = ChartConfig::default();

        // Chart 2: Mean aggregation
        let mean_config = AggregationConfig::new()
            .with_strategy(AggregationStrategy::Mean)
            .with_target_points(50)
            .with_preserve_endpoints(true);

        let mean_aggregated: StaticDataSeries<Point2D, 256> =
            original_data.aggregate(&mean_config)?;
        println!("Mean aggregated: {} points", mean_aggregated.len());

        let chart = LineChart::<Rgb565>::builder()
            .line_color(Rgb565::GREEN)
            .line_width(2)
            .build()?;

        chart.draw(&mean_aggregated, &config, chart_areas[1], &mut display)?;
        mean_len = mean_aggregated.len();
        labels[1] = format!(
            "Mean: {} - smooth, keeps trends",
            describe(&mean_aggregated)?
        );

        // Chart 3: MinMax aggregation (preserves extremes)
        let minmax_config = AggregationConfig::new()
            .with_strategy(AggregationStrategy::MinMax)
            .with_target_points(50)
            .with_preserve_endpoints(true);

        let minmax_aggregated: StaticDataSeries<Point2D, 256> =
            original_data.aggregate(&minmax_config)?;
        println!("MinMax aggregated: {} points", minmax_aggregated.len());

        let chart = LineChart::<Rgb565>::builder()
            .line_color(Rgb565::RED)
            .line_width(2)
            .build()?;

        chart.draw(&minmax_aggregated, &config, chart_areas[2], &mut display)?;
        minmax_len = minmax_aggregated.len();
        labels[2] = format!(
            "MinMax: {} - keeps peaks and valleys",
            describe(&minmax_aggregated)?
        );

        // Chart 4: LTTB downsampling (preserves visual characteristics)
        let lttb_config = DownsamplingConfig::new()
            .with_max_points(50)
            .with_preserve_endpoints(true)
            .with_min_reduction_ratio(1.0);

        let lttb_downsampled: StaticDataSeries<Point2D, 256> =
            original_data.downsample_lttb(&lttb_config)?;
        println!("LTTB downsampled: {} points", lttb_downsampled.len());

        let chart = LineChart::<Rgb565>::builder()
            .line_color(Rgb565::MAGENTA)
            .line_width(2)
            .build()?;

        chart.draw(&lttb_downsampled, &config, chart_areas[3], &mut display)?;
        lttb_len = lttb_downsampled.len();
        labels[3] = format!(
            "LTTB: {} - keeps the visual shape",
            describe(&lttb_downsampled)?
        );
    }

    // Demo 2: High-frequency sensor data
    let (sensor_len, uniform_len);
    {
        let sensor_data = generate_sensor_data();
        sensor_len = sensor_data.len();
        println!("Sensor data: {sensor_len} points");

        // Chart 5: Original sensor data
        let chart = LineChart::<Rgb565>::builder()
            .line_color(Rgb565::BLUE)
            .line_width(1)
            .build()?;

        let config = ChartConfig::default();
        chart.draw(&sensor_data, &config, chart_areas[4], &mut display)?;
        labels[4] = format!("High-freq sensor, raw: {}", describe(&sensor_data)?);

        // Chart 6: Uniform downsampling
        let uniform_config = DownsamplingConfig::new()
            .with_max_points(39)
            .with_preserve_endpoints(true)
            .with_min_reduction_ratio(1.0);

        let mut uniform_downsampled: StaticDataSeries<Point2D, 256> =
            sensor_data.downsample_uniform(&uniform_config)?;
        // Uniform downsampling stops short of the last sample: add it, so both
        // sensor panels cover the same time range.
        if let Some(&last) = sensor_data.as_slice().last() {
            uniform_downsampled.push(last)?;
        }
        println!("Uniform downsampled: {} points", uniform_downsampled.len());

        let chart = LineChart::<Rgb565>::builder()
            .line_color(Rgb565::CYAN)
            .line_width(2)
            .build()?;

        chart.draw(&uniform_downsampled, &config, chart_areas[5], &mut display)?;
        uniform_len = uniform_downsampled.len();
        labels[5] = format!("Uniform: {}", describe(&uniform_downsampled)?);
    }

    // Add labels explaining the benefits
    let label_positions = [
        Point::new(50, 230),
        Point::new(650, 230),
        Point::new(50, 450),
        Point::new(650, 450),
        Point::new(50, 670),
        Point::new(650, 670),
    ];

    let text_style = MonoTextStyle::new(&FONT_6X10, Rgb565::BLACK);
    for (pos, label) in label_positions.iter().zip(labels.iter()) {
        Text::new(label, *pos, text_style).draw(&mut display)?;
        println!("{label}");
    }

    // Performance comparison
    let reduction = |from: usize, to: usize| from as f32 / to as f32;
    println!("\n=== Performance Comparison ===");
    println!("Original data: {original_len} points");
    println!(
        "Mean aggregation: {mean_len} points, {:.0}x reduction, preserves overall trend",
        reduction(original_len, mean_len)
    );
    println!(
        "MinMax aggregation: {minmax_len} points, {:.0}x reduction, preserves extremes",
        reduction(original_len, minmax_len)
    );
    println!(
        "LTTB downsampling: {lttb_len} points, {:.0}x reduction, best visual fidelity",
        reduction(original_len, lttb_len)
    );
    println!(
        "Uniform downsampling: {sensor_len} to {uniform_len} points, {:.0}x reduction, fastest processing",
        reduction(sensor_len, uniform_len)
    );

    // Show the display
    let output_settings = OutputSettingsBuilder::new().build();
    Window::new("Data Aggregation & Downsampling Demo", &output_settings).show_static(&display);

    Ok(())
}
