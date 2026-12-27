//! The chart code and driver configuration of the two board examples.
//!
//! Copied from `examples/boards/stm32f4-ssd1306/src/main.rs`, lines 33-36
//! (driver) and 38-89 (charts), and from
//! `examples/boards/rp2040-st7789/src/main.rs`, lines 78-86 (driver) and 88-121
//! (charts). The display is a parameter, so that the same calls also draw into
//! a plain frame, and `shown` is called where a picture is complete.
//! `tests/examples.rs` fails when an example no longer matches this copy.

use core::fmt::Debug;

use embedded_charts::prelude::*;
use embedded_graphics::{
    draw_target::DrawTarget,
    pixelcolor::{BinaryColor, Rgb565},
    primitives::{Circle, Primitive, PrimitiveStyle, Rectangle},
};
use embedded_hal::{delay::DelayNs, digital::OutputPin, i2c::I2c, spi::SpiDevice};
use mipidsi::{
    interface::SpiInterface,
    models::ST7789,
    options::{ColorInversion, Orientation, Rotation},
    Builder,
};
use ssd1306::{mode::BufferedGraphicsMode, prelude::*, I2CDisplayInterface, Ssd1306};

const W: u32 = 128;
const H: u32 = 64;

/// The display of the SSD1306 example.
pub type OledDisplay<I2C> =
    Ssd1306<I2CInterface<I2C>, DisplaySize128x64, BufferedGraphicsMode<DisplaySize128x64>>;

/// The display of the ST7789 example.
pub type TftDisplay<'a, SPI, DC, RST> = mipidsi::Display<SpiInterface<'a, SPI, DC>, ST7789, RST>;

/// Sets up the SSD1306 as the example does.
pub fn ssd1306_display<I2C: I2c>(i2c: I2C) -> OledDisplay<I2C> {
    let interface = I2CDisplayInterface::new(i2c);
    let mut display = Ssd1306::new(interface, DisplaySize128x64, DisplayRotation::Rotate0)
        .into_buffered_graphics_mode();
    display.init().unwrap();
    display
}

/// Sets up the ST7789 as the example does. The example's row buffer has 512
/// bytes.
pub fn st7789_display<'a, SPI, DC, RST>(
    spi_dev: SPI,
    dc: DC,
    rst: RST,
    buffer: &'a mut [u8; 512],
    mut timer: impl DelayNs,
) -> TftDisplay<'a, SPI, DC, RST>
where
    SPI: SpiDevice,
    DC: OutputPin,
    RST: OutputPin,
{
    let di = SpiInterface::new(spi_dev, dc, buffer);
    Builder::new(ST7789, di)
        .reset_pin(rst)
        .display_size(240, 240)
        .invert_colors(ColorInversion::Inverted)
        .orientation(Orientation::new().rotate(Rotation::Deg0))
        .init(&mut timer)
        .unwrap()
}

/// One round of the SSD1306 example's loop: three pictures. `shown` stands for
/// `display.flush()` and the delay.
pub fn ssd1306_charts<D>(display: &mut D, mut shown: impl FnMut(&'static str, &mut D))
where
    D: DrawTarget<Color = BinaryColor>,
    D::Error: Debug,
{
    let viewport = Rectangle::new(Point::zero(), Size::new(W, H));

    let mut line_data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for i in 0..8u8 {
        let _ = line_data.push(Point2D::new(f32::from(i), f32::from(i * i)));
    }
    let mut bar_data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for (i, v) in [3.0f32, 7.0, 5.0, 9.0, 4.0].iter().enumerate() {
        let _ = bar_data.push(Point2D::new(i as f32, *v));
    }
    let mut pie_data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for (i, v) in [40.0f32, 25.0, 20.0, 15.0].iter().enumerate() {
        let _ = pie_data.push(Point2D::new(i as f32, *v));
    }

    let line = LineChart::builder()
        .line_color(BinaryColor::On)
        .build()
        .unwrap();
    let bar = BarChart::builder()
        .colors(&[BinaryColor::On])
        .build()
        .unwrap();
    let pie = PieChart::builder()
        .radius(28)
        .colors(&[BinaryColor::On, BinaryColor::Off])
        .build()
        .unwrap();

    display.clear(BinaryColor::Off).unwrap();
    line.draw(&line_data, line.config(), viewport, display)
        .unwrap();
    shown("line", display);

    display.clear(BinaryColor::Off).unwrap();
    bar.draw(&bar_data, bar.config(), viewport, display)
        .unwrap();
    shown("bar", display);

    display.clear(BinaryColor::Off).unwrap();
    pie.draw(&pie_data, pie.config(), viewport, display)
        .unwrap();
    // The Off slices are invisible on a 1-bit panel without an outline.
    Circle::with_center(Point::new(64, 32), 57)
        .into_styled(PrimitiveStyle::with_stroke(BinaryColor::On, 1))
        .draw(display)
        .unwrap();
    shown("pie", display);
}

/// The ST7789 example's picture. `shown` is called after the screen was cleared
/// and after each chart, so each picture contains the ones before it.
pub fn st7789_charts<D>(display: &mut D, mut shown: impl FnMut(&'static str, &mut D))
where
    D: DrawTarget<Color = Rgb565>,
    D::Error: Debug,
{
    display.clear(Rgb565::BLACK).unwrap();
    shown("clear", display);

    // Three regions: line (top), bar (bottom-left), pie (bottom-right).
    let line_area = Rectangle::new(Point::new(0, 0), Size::new(240, 100));
    let bar_area = Rectangle::new(Point::new(0, 100), Size::new(120, 140));
    let pie_area = Rectangle::new(Point::new(120, 100), Size::new(120, 140));

    let mut line_data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for i in 0..16u8 {
        let x = f32::from(i);
        let _ = line_data.push(Point2D::new(x, 20.0 + x * 2.0 + f32::from((i * 7) % 11)));
    }
    let mut bar_data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for (i, v) in [30.0f32, 50.0, 20.0, 60.0, 40.0].iter().enumerate() {
        let _ = bar_data.push(Point2D::new(i as f32, *v));
    }
    let mut pie_data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for (i, v) in [30.0f32, 25.0, 20.0, 15.0, 10.0].iter().enumerate() {
        let _ = pie_data.push(Point2D::new((i + 1) as f32, *v));
    }

    let line = LineChart::builder()
        .line_color(Rgb565::GREEN)
        .line_width(2)
        .build()
        .unwrap();
    line.draw(&line_data, line.config(), line_area, display)
        .unwrap();
    shown("line", display);
    let bar = BarChart::builder().spacing(4).build().unwrap();
    bar.draw(&bar_data, bar.config(), bar_area, display)
        .unwrap();
    shown("line+bar", display);
    let pie = PieChart::builder().radius(45).build().unwrap();
    pie.draw(&pie_data, pie.config(), pie_area, display)
        .unwrap();
    shown("line+bar+pie", display);
}
