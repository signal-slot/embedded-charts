//! embedded-charts on an M5Stack Core Basic: ESP32, ILI9342C 320x240 on SPI.
//!
//! Measurement firmware: one flash serves many measurements. The command
//! protocol, the scenarios (profile `m5stack-core-basic` of
//! hardware/chart-bench: standard set line48, bar6, pie5r50), the result
//! lines and the draw-stream checksum all come from chart-bench; this file
//! only adds the panel, the clock and the serial port.
//!
//! After boot it prints `READY board=m5stack-core-basic backend=<backend>`
//! and reads commands from UART0 (the USB serial port, 115200 8N1, RX =
//! GPIO3). All output goes through esp-println, which writes UART0 TX
//! itself; the `Uart` here only receives. Every non-empty command ends with
//! `END`; see hardware/README.md for the commands and the `RUN` line.
//!
//! Send one command (at most 80 bytes) at a time and wait for `END`: bytes
//! that arrive during a draw wait in the 128-byte hardware RX FIFO.
//!
//! The charts are drawn straight to the panel through `mipidsi`: there is no
//! frame buffer and no allocator. `us` is the mean of `reps` timed draws;
//! `draw` is the FNV-1a checksum of the calls the chart made on its target
//! (chart-bench's `HashTarget`), taken on one extra, untimed draw, and equals
//! the host reference (`NullTarget`) for the same scenario. `stack`, `fnv`
//! and `lit` are `-`: the panel keeps no frame and the stack is not measured.
//!
//! The top 16 rows (y 0..16) are a strip no chart draws in. After every
//! command that printed a `RUN` line it shows `<name> us=<us> draw=<hex>` of
//! the last one.
#![no_std]
#![no_main]

use chart_bench::{
    write_banner, write_line_too_long, BenchTarget, LineBuffer, Probe, Push, Sink, TimeUnit,
    M5STACK_CORE_BASIC,
};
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
    uart::{Config as UartConfig, Uart},
};
use esp_println::Printer;
use mipidsi::{
    interface::SpiInterface,
    models::ILI9342CRgb565,
    options::{ColorInversion, ColorOrder},
    Builder,
};

esp_bootloader_esp_idf::esp_app_desc!();

const BOARD: &str = "m5stack-core-basic";
const STRIP: Rectangle = Rectangle::new(Point::new(0, 0), Size::new(320, 16));

/// `PANIC <file>:<line>` without `core::fmt`.
#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    Printer::write_bytes(b"PANIC ");
    if let Some(loc) = info.location() {
        Printer::write_bytes(loc.file().as_bytes());
        Printer::write_bytes(b":");
        let mut digits = [0u8; 10];
        let mut i = digits.len();
        let mut v = loc.line();
        loop {
            i -= 1;
            digits[i] = b'0' + (v % 10) as u8;
            v /= 10;
            if v == 0 {
                break;
            }
        }
        Printer::write_bytes(&digits[i..]);
    }
    Printer::write_bytes(b"\n");
    loop {}
}

// ------------------------------------------------------------------ output

/// Collects output into lines and writes each whole line through
/// esp-println; keeps a copy of the last `RUN` line for the screen label.
struct Out {
    line: [u8; 192],
    len: usize,
    last_run: [u8; 192],
    last_run_len: usize,
}

impl Out {
    const fn new() -> Self {
        Self {
            line: [0; 192],
            len: 0,
            last_run: [0; 192],
            last_run_len: 0,
        }
    }

    fn flush(&mut self) {
        if self.len == 0 {
            return;
        }
        Printer::write_bytes(&self.line[..self.len]);
        if self.line[..self.len].starts_with(b"RUN ") {
            self.last_run[..self.len].copy_from_slice(&self.line[..self.len]);
            self.last_run_len = self.len;
        }
        self.len = 0;
    }

    /// Value of ` <key>=` in the last `RUN` line, or an empty slice.
    fn run_field(&self, key: &[u8]) -> &[u8] {
        let line = &self.last_run[..self.last_run_len];
        for tok in line.split(|&b| b == b' ' || b == b'\n') {
            if tok.len() > key.len() && tok.starts_with(key) && tok[key.len()] == b'=' {
                return &tok[key.len() + 1..];
            }
        }
        &[]
    }

    /// Forgets the last `RUN` line (before each command).
    fn forget_run(&mut self) {
        self.last_run_len = 0;
    }
}

impl Sink for Out {
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            if self.len == self.line.len() {
                // Longer than any line chart-bench writes; never splits a
                // RUN line in practice.
                self.flush();
            }
            self.line[self.len] = b;
            self.len += 1;
            if b == b'\n' {
                self.flush();
            }
        }
    }
}

// ------------------------------------------------------------------- panel

/// The panel as a chart-bench target. Forwards to the display, but clips
/// every call to the panel itself and always consumes the whole pixel or
/// colour iterator, so that the `HashTarget` around it sees exactly what it
/// sees around the host's `NullTarget` (mipidsi's `draw_iter` does not clip,
/// and its `fill_contiguous` stops reading colours at the clipped area).
struct Panel<D> {
    display: D,
}

impl<D: DrawTarget<Color = Rgb565>> Dimensions for Panel<D> {
    fn bounding_box(&self) -> Rectangle {
        self.display.bounding_box()
    }
}

impl<D: DrawTarget<Color = Rgb565>> DrawTarget for Panel<D> {
    type Color = Rgb565;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        let bb = self.display.bounding_box();
        self.display
            .draw_iter(pixels.into_iter().filter(|p| bb.contains(p.0)))
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        let bb = self.display.bounding_box();
        if area.intersection(&bb) == *area {
            // Inside the panel: mipidsi reads exactly width * height colours.
            self.display.fill_contiguous(area, colors)
        } else {
            self.draw_iter(area.points().zip(colors).map(|(p, c)| Pixel(p, c)))
        }
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        // mipidsi clips fill_solid itself.
        self.display.fill_solid(area, color)
    }
}

impl<D: DrawTarget<Color = Rgb565>> BenchTarget for Panel<D> {
    /// Clears the chart's viewport (outside the timing and the checksum), so
    /// the other charts of a `std` run stay on screen.
    fn prepare(&mut self, viewport: Rectangle) {
        let _ = self.display.fill_solid(&viewport, Rgb565::BLACK);
    }

    fn fnv(&self) -> Option<u32> {
        None
    }

    fn lit(&self) -> Option<u32> {
        None
    }
}

impl<D: DrawTarget<Color = Rgb565>> Panel<D> {
    /// `<name> us=<us> draw=<hex>` of the last `RUN` line in the top strip.
    fn label(&mut self, out: &Out) {
        let _ = self.display.fill_solid(&STRIP, Rgb565::BLACK);
        let mut text = [0u8; 53]; // 320 / 6 columns
        let mut n = 0;
        let parts: [&[u8]; 5] = [
            out.run_field(b"name"),
            b" us=",
            out.run_field(b"us"),
            b" draw=",
            out.run_field(b"draw"),
        ];
        for part in parts {
            for &b in part {
                if n < text.len() {
                    text[n] = b;
                    n += 1;
                }
            }
        }
        // Only ASCII bytes reach here (chart-bench output).
        if let Ok(s) = core::str::from_utf8(&text[..n]) {
            let style = MonoTextStyle::new(&FONT_6X10, Rgb565::WHITE);
            let _ = Text::new(s, Point::new(4, 11), style).draw(&mut self.display);
        }
    }
}

// ------------------------------------------------------------------- probe

/// Microseconds from the esp-hal system timer; the stack is not measured.
struct Clock {
    t0: Instant,
}

impl Probe for Clock {
    const TIME: TimeUnit = TimeUnit::Micros;

    fn start(&mut self) {
        self.t0 = Instant::now();
    }

    fn stop(&mut self) -> u64 {
        self.t0.elapsed().as_micros()
    }

    fn stack_begin(&mut self) {}

    fn stack_end(&mut self) -> Option<u32> {
        None
    }
}

// -------------------------------------------------------------------- main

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
    display.clear(Rgb565::BLACK).unwrap();

    // UART0 receive only (default config: 115200 8N1); esp-println keeps
    // writing the transmit side. The config is never changed afterwards.
    let mut uart = Uart::new(p.UART0, UartConfig::default())
        .unwrap()
        .with_rx(p.GPIO3);

    let mut panel = Panel { display };
    let mut clock = Clock { t0: Instant::now() };
    let mut out = Out::new();
    let mut lines = LineBuffer::new();
    // An RX error (FIFO overflow, framing, glitch) spoils the line it hit.
    let mut rx_error = false;
    let mut chunk = [0u8; 16];

    // The host waits for this line: opening the port may reset the board.
    write_banner(BOARD, &mut out);

    loop {
        if !uart.read_ready() {
            continue;
        }
        let got = match uart.read(&mut chunk) {
            Ok(got) => got,
            Err(_) => {
                rx_error = true;
                continue;
            }
        };
        for &b in &chunk[..got] {
            match lines.push(b) {
                Push::Pending => {}
                Push::TooLong => {
                    rx_error = false;
                    write_line_too_long(&mut out);
                }
                Push::Line(_) if rx_error => {
                    rx_error = false;
                    out.write(b"ERR uart rx error\nEND\n");
                }
                Push::Line(line) => {
                    out.forget_run();
                    chart_bench::run_command(
                        line,
                        &M5STACK_CORE_BASIC,
                        &mut panel,
                        &mut clock,
                        &mut out,
                    );
                    if out.last_run_len > 0 {
                        panel.label(&out);
                    }
                }
            }
        }
    }
}
