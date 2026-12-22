//! Simple bar chart example that needs no window
//! This example draws a bar chart into a 320x240 frame buffer.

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
    data.push(Point2D::new(0.0, 30.0))?;
    data.push(Point2D::new(1.0, 50.0))?;
    data.push(Point2D::new(2.0, 20.0))?;
    data.push(Point2D::new(3.0, 60.0))?;
    data.push(Point2D::new(4.0, 40.0))?;

    // Create bar chart
    let chart = BarChart::builder()
        .bar_width(BarWidth::Fixed(40))
        .spacing(10)
        .with_title("Simple Bar Chart")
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
    println!("Bar chart drawn: {drawn} pixels differ from the background");

    Ok(())
}
