//! STM32F411 + SSD1306 (128x64, I2C) board example.
//! Draws a line, bar and pie chart one after another. No global allocator.
#![no_std]
#![no_main]

use cortex_m_rt::entry;
use embedded_charts::prelude::*;
use embedded_graphics::{
    pixelcolor::BinaryColor,
    primitives::{Circle, Primitive, PrimitiveStyle, Rectangle},
};
use panic_halt as _;
use ssd1306::{prelude::*, I2CDisplayInterface, Ssd1306};
use stm32f4xx_hal::{pac, prelude::*, rcc::Config};

const W: u32 = 128;
const H: u32 = 64;

#[entry]
fn main() -> ! {
    let dp = pac::Peripherals::take().unwrap();
    let cp = cortex_m::Peripherals::take().unwrap();

    // Black Pill: 25 MHz HSE crystal, 84 MHz SYSCLK.
    let mut rcc = dp.RCC.freeze(Config::hse(25.MHz()).sysclk(84.MHz()));
    let mut delay = cp.SYST.delay(&rcc.clocks);

    let gpiob = dp.GPIOB.split(&mut rcc);
    let scl = gpiob.pb8;
    let sda = gpiob.pb9;
    let i2c = dp.I2C1.i2c((scl, sda), 400.kHz(), &mut rcc);

    let interface = I2CDisplayInterface::new(i2c);
    let mut display = Ssd1306::new(interface, DisplaySize128x64, DisplayRotation::Rotate0)
        .into_buffered_graphics_mode();
    display.init().unwrap();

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

    loop {
        display.clear(BinaryColor::Off).unwrap();
        line.draw(&line_data, line.config(), viewport, &mut display)
            .unwrap();
        display.flush().unwrap();
        delay.delay_ms(2000u32);

        display.clear(BinaryColor::Off).unwrap();
        bar.draw(&bar_data, bar.config(), viewport, &mut display)
            .unwrap();
        display.flush().unwrap();
        delay.delay_ms(2000u32);

        display.clear(BinaryColor::Off).unwrap();
        pie.draw(&pie_data, pie.config(), viewport, &mut display)
            .unwrap();
        // The Off slices are invisible on a 1-bit panel without an outline.
        Circle::with_center(Point::new(64, 32), 57)
            .into_styled(PrimitiveStyle::with_stroke(BinaryColor::On, 1))
            .draw(&mut display)
            .unwrap();
        display.flush().unwrap();
        delay.delay_ms(2000u32);
    }
}
