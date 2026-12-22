//! Simple line chart example that needs no window
//! This example draws a line chart into a 320x240 frame buffer.

use embedded_charts::prelude::*;
use embedded_graphics::prelude::*;
use embedded_graphics::{
    framebuffer::{buffer_size, Framebuffer},
    image::GetPixel,
    pixelcolor::{
        raw::{LittleEndian, RawU16},
        Rgb565,
    },
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Create a white 320x240 frame buffer in memory (no window is opened)
    const BYTES: usize = buffer_size::<Rgb565>(320, 240);
    let mut display = Framebuffer::<Rgb565, RawU16, LittleEndian, 320, 240, BYTES>::new();
    display.clear(Rgb565::WHITE)?;

    // Create sample data
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    for i in 0..20 {
        let x = i as f32;
        let y = (x * 0.5).sin() * 20.0 + 50.0;
        data.push(Point2D::new(x, y))?;
    }

    // Create line chart
    let chart = LineChart::builder()
        .line_color(Rgb565::BLUE)
        .line_width(2)
        .with_title("Simple Line Chart")
        .build()?;

    // Define viewport
    let viewport = display.bounding_box();

    // Draw chart
    chart.draw(&data, chart.config(), viewport, &mut display)?;

    // Check that the chart is really there
    let drawn = viewport
        .points()
        .filter(|&p| display.pixel(p) != Some(Rgb565::WHITE))
        .count();
    if drawn == 0 {
        return Err("nothing was drawn".into());
    }
    println!("Line chart drawn: {drawn} pixels differ from the background");

    Ok(())
}
