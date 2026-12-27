//! RP2040 (Raspberry Pi Pico) + ST7789 240x240 example for embedded-charts.
//!
//! Draws a line, bar and pie chart in three regions of the screen, with NO
//! global allocator (see issue #50). Build-verified only; see README.md.
#![no_std]
#![no_main]

use embedded_charts::prelude::*;
use embedded_graphics::{pixelcolor::Rgb565, primitives::Rectangle};
use embedded_hal::delay::DelayNs;
use embedded_hal_bus::spi::ExclusiveDevice;
use fugit::RateExtU32;
use mipidsi::{
    interface::SpiInterface,
    models::ST7789,
    options::{ColorInversion, Orientation, Rotation},
    Builder,
};
// Not `cortex_m_rt::entry`: this one first releases the hardware spinlocks, which a
// software reset leaves held and `critical-section-impl` would then wait on forever.
use rp2040_hal::{
    clocks::init_clocks_and_plls, entry, gpio::FunctionSpi, pac, Clock, Sio, Spi, Timer, Watchdog,
};

#[link_section = ".boot2"]
#[used]
pub static BOOT2_FIRMWARE: [u8; 256] = rp2040_boot2::BOOT_LOADER_W25Q080;

const XTAL_FREQ_HZ: u32 = 12_000_000;

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        cortex_m::asm::wfe();
    }
}

#[entry]
fn main() -> ! {
    let mut pac = pac::Peripherals::take().unwrap();
    let mut watchdog = Watchdog::new(pac.WATCHDOG);
    let clocks = init_clocks_and_plls(
        XTAL_FREQ_HZ,
        pac.XOSC,
        pac.CLOCKS,
        pac.PLL_SYS,
        pac.PLL_USB,
        &mut pac.RESETS,
        &mut watchdog,
    )
    .unwrap();
    let mut timer = Timer::new(pac.TIMER, &mut pac.RESETS, &clocks);

    let sio = Sio::new(pac.SIO);
    let pins = rp2040_hal::gpio::Pins::new(
        pac.IO_BANK0,
        pac.PADS_BANK0,
        sio.gpio_bank0,
        &mut pac.RESETS,
    );

    // SPI0: GP18 = SCK, GP19 = MOSI (TX), GP17 = CS, GP16 = DC, GP20 = RST.
    let sck = pins.gpio18.into_function::<FunctionSpi>();
    let mosi = pins.gpio19.into_function::<FunctionSpi>();
    let cs = pins.gpio17.into_push_pull_output();
    let dc = pins.gpio16.into_push_pull_output();
    let rst = pins.gpio20.into_push_pull_output();

    let spi = Spi::<_, _, _, 8>::new(pac.SPI0, (mosi, sck)).init(
        &mut pac.RESETS,
        clocks.peripheral_clock.freq(),
        32.MHz(),
        embedded_hal::spi::MODE_0,
    );
    let spi_dev = ExclusiveDevice::new(spi, cs, timer).unwrap();

    // Row buffer used by mipidsi to batch pixel writes.
    let mut buffer = [0u8; 512];
    let di = SpiInterface::new(spi_dev, dc, &mut buffer);

    let mut display = Builder::new(ST7789, di)
        .reset_pin(rst)
        .display_size(240, 240)
        .invert_colors(ColorInversion::Inverted)
        .orientation(Orientation::new().rotate(Rotation::Deg0))
        .init(&mut timer)
        .unwrap();

    display.clear(Rgb565::BLACK).unwrap();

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
    line.draw(&line_data, line.config(), line_area, &mut display)
        .unwrap();
    let bar = BarChart::builder().spacing(4).build().unwrap();
    bar.draw(&bar_data, bar.config(), bar_area, &mut display)
        .unwrap();
    let pie = PieChart::builder().radius(45).build().unwrap();
    pie.draw(&pie_data, pie.config(), pie_area, &mut display)
        .unwrap();

    loop {
        timer.delay_ms(1000);
    }
}
