//! embedded-charts on an M5Stack Core Basic: ESP32, ILI9342C 320x240 on SPI.
//!
//! The charts are drawn straight to the panel through `mipidsi`: there is no
//! frame buffer and no allocator. Draw times are printed on the serial port.
#![no_std]
#![no_main]

use embedded_charts::prelude::*;
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::Rgb565,
    prelude::*,
    primitives::Rectangle,
    text::Text,
};
use embedded_hal_bus::spi::ExclusiveDevice;
use esp_hal::{
    delay::Delay,
    gpio::{Level, Output, OutputConfig},
    main,
    spi::{
        master::{Config, Spi},
        Mode,
    },
    time::{Instant, Rate},
};
use esp_println::println;
use mipidsi::{
    interface::SpiInterface,
    models::ILI9342CRgb565,
    options::{ColorInversion, ColorOrder},
    Builder,
};

esp_bootloader_esp_idf::esp_app_desc!();

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    println!("PANIC {}", info);
    loop {}
}

type Series = StaticDataSeries<Point2D, 256>;

fn label<D: DrawTarget<Color = Rgb565>>(display: &mut D, at: Point, text: &str) {
    let style = MonoTextStyle::new(&FONT_6X10, Rgb565::WHITE);
    let _ = Text::new(text, at, style).draw(display);
}

#[main]
fn main() -> ! {
    let p = esp_hal::init(esp_hal::Config::default());
    let mut delay = Delay::new();

    // M5Stack Core Basic: SCK 18, MOSI 23, CS 14, DC 27, RST 33, backlight 32.
    let spi = Spi::new(
        p.SPI2,
        Config::default()
            .with_frequency(Rate::from_mhz(40))
            .with_mode(Mode::_0),
    )
    .unwrap()
    .with_sck(p.GPIO18)
    .with_mosi(p.GPIO23);
    let cs = Output::new(p.GPIO14, Level::High, OutputConfig::default());
    let dc = Output::new(p.GPIO27, Level::Low, OutputConfig::default());
    let rst = Output::new(p.GPIO33, Level::High, OutputConfig::default());
    let _backlight = Output::new(p.GPIO32, Level::High, OutputConfig::default());

    let device = ExclusiveDevice::new_no_delay(spi, cs).unwrap();
    let mut buffer = [0u8; 512];
    let di = SpiInterface::new(device, dc, &mut buffer);
    let mut display = Builder::new(ILI9342CRgb565, di)
        .reset_pin(rst)
        .color_order(ColorOrder::Bgr)
        .invert_colors(ColorInversion::Inverted)
        .init(&mut delay)
        .unwrap();

    println!("embedded-charts on M5Stack Core Basic, 320x240 RGB565");
    let bg = Rgb565::BLACK;
    display.clear(bg).unwrap();

    // Line chart: top half.
    let mut line = Series::new();
    for i in 0..48u8 {
        let x = f32::from(i);
        let y = f32::from((i * 7) % 23) + x * 0.5;
        let _ = line.push(Point2D::new(x, y));
    }
    let t = Instant::now();
    let ok = match LineChart::builder().line_color(Rgb565::CSS_ORANGE).build() {
        Ok(chart) => chart
            .draw(
                &line,
                chart.config(),
                Rectangle::new(Point::new(8, 16), Size::new(304, 96)),
                &mut display,
            )
            .is_ok(),
        Err(_) => false,
    };
    println!("line48 ok={} us={}", ok, t.elapsed().as_micros());
    label(
        &mut display,
        Point::new(8, 10),
        "embedded-charts 0.4.0  line / bar / pie",
    );

    // Bar chart: bottom left.
    let mut bars = Series::new();
    for (i, v) in [30.0f32, 50.0, 20.0, 60.0, 40.0, 55.0].iter().enumerate() {
        let _ = bars.push(Point2D::new(i as f32, *v));
    }
    let t = Instant::now();
    let ok = match BarChart::builder()
        .bar_width(BarWidth::Fixed(16))
        .colors(&[Rgb565::CSS_DEEP_SKY_BLUE])
        .build()
    {
        Ok(chart) => chart
            .draw(
                &bars,
                chart.config(),
                Rectangle::new(Point::new(8, 124), Size::new(148, 108)),
                &mut display,
            )
            .is_ok(),
        Err(_) => false,
    };
    println!("bar6 ok={} us={}", ok, t.elapsed().as_micros());

    // Pie chart: bottom right.
    let mut slices = Series::new();
    for (i, v) in [30.0f32, 25.0, 20.0, 15.0, 10.0].iter().enumerate() {
        let _ = slices.push(Point2D::new(i as f32 + 1.0, *v));
    }
    let t = Instant::now();
    let ok = match PieChart::builder()
        .radius(50)
        .colors(&[
            Rgb565::CSS_TOMATO,
            Rgb565::CSS_GOLD,
            Rgb565::CSS_LIME_GREEN,
            Rgb565::CSS_DEEP_SKY_BLUE,
            Rgb565::CSS_ORCHID,
        ])
        .build()
    {
        Ok(chart) => chart
            .draw(
                &slices,
                chart.config(),
                Rectangle::new(Point::new(164, 124), Size::new(148, 108)),
                &mut display,
            )
            .is_ok(),
        Err(_) => false,
    };
    println!("pie5 ok={} us={}", ok, t.elapsed().as_micros());
    println!("DONE");

    loop {
        delay.delay_millis(1000);
    }
}
