//! Demonstrates logarithmic axis scales for data with large dynamic ranges
#![cfg(feature = "std")]

use embedded_charts::{
    axes::{
        scale::{AxisScale, AxisScaleType, ScaleConfig},
        AxisOrientation, AxisPosition, LinearAxis,
    },
    chart::{Chart, ChartBuilder, ChartConfig, LineChart, Margins},
    data::{Point2D, StaticDataSeries},
};
use embedded_graphics::{
    mono_font::{ascii::FONT_10X20, ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{Line, PrimitiveStyle, Rectangle},
    text::{Alignment, Baseline, Text, TextStyle, TextStyleBuilder},
};
use embedded_graphics_simulator::{OutputSettingsBuilder, SimulatorDisplay, Window};

/// Generate exponential growth data
fn generate_exponential_data() -> StaticDataSeries<Point2D, 256> {
    let mut series = StaticDataSeries::new();

    // Generate data from 1 to 10000 (4 orders of magnitude)
    for i in 0..=50 {
        let x = i as f32;
        let y = 10.0_f32.powf(i as f32 / 12.5); // Exponential growth from 1 to 10^4
        series.push(Point2D::new(x, y)).unwrap();
    }

    series
}

/// Generate frequency response data (dB scale)
fn generate_frequency_response() -> StaticDataSeries<Point2D, 256> {
    let mut series = StaticDataSeries::new();

    // Generate frequency response from 10 Hz to 100 kHz
    for i in 0..=100 {
        let freq = 10.0 * 10.0_f32.powf(i as f32 / 25.0); // 10 Hz to 100 kHz
                                                          // Simulate a low-pass filter response
        let cutoff = 1000.0;
        let magnitude = 1.0 / (1.0 + (freq / cutoff).powi(2)).sqrt();
        let db = 20.0 * magnitude.log10(); // Convert to dB

        series.push(Point2D::new(freq, db)).unwrap();
    }

    series
}

/// An invisible axis: it only fixes the range a `LineChart` maps to its area.
fn range_axis(
    min: f32,
    max: f32,
    orientation: AxisOrientation,
    position: AxisPosition,
) -> LinearAxis<f32, Rgb565> {
    LinearAxis::new(min, max, orientation, position)
        .show_line(false)
        .show_ticks(false)
        .show_labels(false)
}

/// Offset in pixels of `normalized` (0..=1) along `length` pixels, rounded the
/// same way as `LineChart` rounds its points.
fn offset(normalized: f32, length: u32) -> i32 {
    (normalized * (length - 1) as f32) as i32
}

fn text(
    display: &mut SimulatorDisplay<Rgb565>,
    content: &str,
    position: Point,
    alignment: Alignment,
) -> Result<(), core::convert::Infallible> {
    let character = MonoTextStyle::new(&FONT_6X10, Rgb565::BLACK);
    let layout: TextStyle = TextStyleBuilder::new()
        .alignment(alignment)
        .baseline(Baseline::Middle)
        .build();
    Text::with_text_style(content, position, character, layout).draw(display)?;
    Ok(())
}

fn title(
    display: &mut SimulatorDisplay<Rgb565>,
    content: &str,
    position: Point,
) -> Result<(), core::convert::Infallible> {
    let character = MonoTextStyle::new(&FONT_10X20, Rgb565::BLACK);
    Text::with_alignment(content, position, character, Alignment::Center).draw(display)?;
    Ok(())
}

fn line(
    display: &mut SimulatorDisplay<Rgb565>,
    start: Point,
    end: Point,
    color: Rgb565,
) -> Result<(), core::convert::Infallible> {
    Line::new(start, end)
        .into_styled(PrimitiveStyle::with_stroke(color, 1))
        .draw(display)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Create display
    let mut display = SimulatorDisplay::<Rgb565>::new(Size::new(800, 600));
    display.clear(Rgb565::WHITE)?;

    // Create two chart areas
    let chart1_area = Rectangle::new(Point::new(70, 80), Size::new(690, 220));
    let chart2_area = Rectangle::new(Point::new(70, 370), Size::new(690, 190));
    let grid_color = Rgb565::CSS_LIGHT_GRAY;
    let config = ChartConfig {
        margins: Margins::all(0),
        ..Default::default()
    };

    title(&mut display, "Logarithmic Scale Demo", Point::new(400, 24))?;

    // Example 1: Exponential growth with logarithmic Y-axis
    {
        let data = generate_exponential_data();

        // The scale maps 1..10^4 to 0..1, with every decade equally high
        let y_scale = AxisScale::new(
            AxisScaleType::Log10,
            ScaleConfig::new(1.0, 10_000.0).with_nice_bounds(false),
        )?;

        // Transform the data before plotting: the chart itself is linear
        let mut plotted = StaticDataSeries::<Point2D, 256>::new();
        for point in data.iter() {
            plotted.push(Point2D::new(point.x, y_scale.transform(point.y)?))?;
        }

        title(
            &mut display,
            "Exponential Growth (Log Y-Scale)",
            Point::new(400, 62),
        )?;

        let left = chart1_area.top_left.x;
        let right = left + chart1_area.size.width as i32 - 1;
        let bottom = chart1_area.top_left.y + chart1_area.size.height as i32 - 1;

        // One labelled tick and grid line per decade
        for (value, label) in [
            (1.0, "1"),
            (10.0, "10"),
            (100.0, "100"),
            (1_000.0, "1000"),
            (10_000.0, "10000"),
        ] {
            let y = bottom - offset(y_scale.transform(value)?, chart1_area.size.height);
            line(
                &mut display,
                Point::new(left, y),
                Point::new(right, y),
                grid_color,
            )?;
            line(
                &mut display,
                Point::new(left - 5, y),
                Point::new(left, y),
                Rgb565::BLACK,
            )?;
            text(
                &mut display,
                label,
                Point::new(left - 9, y),
                Alignment::Right,
            )?;
        }

        let chart = LineChart::<Rgb565>::builder()
            .line_color(Rgb565::BLUE)
            .line_width(2)
            .margins(Margins::all(0))
            .with_x_axis(range_axis(
                0.0,
                50.0,
                AxisOrientation::Horizontal,
                AxisPosition::Bottom,
            ))
            .with_y_axis(range_axis(
                0.0,
                1.0,
                AxisOrientation::Vertical,
                AxisPosition::Left,
            ))
            .build()?;
        chart.draw(&plotted, &config, chart1_area, &mut display)?;
    }

    // Example 2: Frequency response with logarithmic X-axis
    {
        let data = generate_frequency_response();

        // The scale maps 10 Hz..100 kHz to 0..1, with every decade equally wide
        let x_scale = AxisScale::new(
            AxisScaleType::Log10,
            ScaleConfig::new(10.0, 100_000.0).with_nice_bounds(false),
        )?;

        let mut plotted = StaticDataSeries::<Point2D, 256>::new();
        for point in data.iter() {
            plotted.push(Point2D::new(x_scale.transform(point.x)?, point.y))?;
        }

        title(
            &mut display,
            "Frequency Response (Log X-Scale)",
            Point::new(400, 352),
        )?;

        let left = chart2_area.top_left.x;
        let right = left + chart2_area.size.width as i32 - 1;
        let top = chart2_area.top_left.y;
        let bottom = top + chart2_area.size.height as i32 - 1;

        for (value, label) in [
            (10.0, "10 Hz"),
            (100.0, "100 Hz"),
            (1_000.0, "1 kHz"),
            (10_000.0, "10 kHz"),
            (100_000.0, "100 kHz"),
        ] {
            let x = left + offset(x_scale.transform(value)?, chart2_area.size.width);
            line(
                &mut display,
                Point::new(x, top),
                Point::new(x, bottom),
                grid_color,
            )?;
            line(
                &mut display,
                Point::new(x, bottom),
                Point::new(x, bottom + 5),
                Rgb565::BLACK,
            )?;
            text(
                &mut display,
                label,
                Point::new(x, bottom + 14),
                Alignment::Center,
            )?;
        }

        // Gain in dB is itself a logarithmic unit, so the Y-axis is linear
        for (db, label) in [
            (-40.0, "-40 dB"),
            (-30.0, "-30 dB"),
            (-20.0, "-20 dB"),
            (-10.0, "-10 dB"),
            (0.0, "0 dB"),
        ] {
            let y = bottom - offset((db + 40.0) / 40.0, chart2_area.size.height);
            line(
                &mut display,
                Point::new(left, y),
                Point::new(right, y),
                grid_color,
            )?;
            line(
                &mut display,
                Point::new(left - 5, y),
                Point::new(left, y),
                Rgb565::BLACK,
            )?;
            text(
                &mut display,
                label,
                Point::new(left - 9, y),
                Alignment::Right,
            )?;
        }

        let chart = LineChart::<Rgb565>::builder()
            .line_color(Rgb565::RED)
            .line_width(2)
            .margins(Margins::all(0))
            .with_x_axis(range_axis(
                0.0,
                1.0,
                AxisOrientation::Horizontal,
                AxisPosition::Bottom,
            ))
            .with_y_axis(range_axis(
                -40.0,
                0.0,
                AxisOrientation::Vertical,
                AxisPosition::Left,
            ))
            .build()?;
        chart.draw(&plotted, &config, chart2_area, &mut display)?;
    }

    // Show the display
    let output_settings = OutputSettingsBuilder::new().build();
    Window::new("Logarithmic Scale Demo", &output_settings).show_static(&display);

    Ok(())
}
