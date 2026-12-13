//! embedded-charts on an M5Stack Core Basic: ESP32, ILI9342C 320x240 on SPI.
//!
//! Measurement firmware: one flash serves many measurements. After boot it
//! prints `READY m5stack-core-basic` and reads commands from UART0 (the USB
//! serial port esp-println writes to, 115200 8N1, RX = GPIO3).
//!
//! PROTOCOL (shared with the FRDM firmware). ASCII, one command per line,
//! ended by `\n` (`\r\n` accepted), case-sensitive:
//!   help            command list
//!   list            `SCN <name> <parameters>` per scenario and
//!                   `OPT <name> <v1|v2|..> default=<v> <description>` per switch
//!   scn <name>      -> `OK scn=<name>`
//!   opt <n> <value> -> `OK opt <n>=<value>`
//!   run <n>         n in 1..=1000; per run
//!                   `RUN scn=<s> platform=<v> renderer=<v> i=<k> us=<t> fnv=<8 hex>`
//!                   then `END n=<n>`
//!   anything bad    -> `ERR <reason>` (never panics)
//! Do not send a command while a `run` is in progress: the UART FIFO is
//! only 128 bytes and is not read until `END`.
//!
//! The charts are drawn straight to the panel through `mipidsi`: there is no
//! frame buffer and no allocator. `fnv` is an FNV-1a (32 bit) hash over the
//! pixel stream the scenario sends (x and y as little-endian i16, then the
//! raw Rgb565 u16, in draw order); float kernels fold their result bits.
//! `us` includes the hashing cost, which is the same for every variant.
//!
//! The top 16 rows (y 0..16) are a reserved strip. Charts draw below it
//! (y 16..240). After every run the strip is cleared and a label
//! `<scn> <platform> <renderer> fnv=<8 hex>` is drawn for the camera.
#![no_std]
#![no_main]

use core::cell::Cell;
use core::convert::Infallible;
use core::fmt::Write as _;
use core::sync::atomic::{AtomicU32, Ordering};

use embedded_charts::heapless::String;
use embedded_charts::platform::esp32::ESP32Platform;
use embedded_charts::platform::{GenericPlatform, PlatformOptimized};
use embedded_charts::prelude::*;
use embedded_charts::render::{OptimizedRenderer, TFTRenderer};
use embedded_charts::Math;
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::{raw::RawU16, Rgb565},
    prelude::*,
    primitives::{Line, PrimitiveStyle, Rectangle},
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

const FNV_BASIS: u32 = 0x811c_9dc5;
const FNV_PRIME: u32 = 0x0100_0193;
const STRIP_H: u32 = 16;
const WIDTH: u32 = 320;
const HEIGHT: u32 = 240;
const KERNEL_N: u32 = 2048;

fn fnv_bytes(mut h: u32, bytes: &[u8]) -> u32 {
    for &b in bytes {
        h = (h ^ u32::from(b)).wrapping_mul(FNV_PRIME);
    }
    h
}

fn fold_pixel(h: &Cell<u32>, x: i32, y: i32, raw: u16) {
    let (x, y) = ((x as i16).to_le_bytes(), (y as i16).to_le_bytes());
    let r = raw.to_le_bytes();
    h.set(fnv_bytes(h.get(), &[x[0], x[1], y[0], y[1], r[0], r[1]]));
}

/// A `DrawTarget` that forwards to `inner` and folds every pixel it receives
/// into the shared hash cell.
struct Hashed<'a, D> {
    inner: &'a mut D,
    hash: &'a Cell<u32>,
}

impl<D: DrawTarget<Color = Rgb565>> OriginDimensions for Hashed<'_, D> {
    fn size(&self) -> Size {
        self.inner.bounding_box().size
    }
}

impl<D: DrawTarget<Color = Rgb565>> DrawTarget for Hashed<'_, D> {
    type Color = Rgb565;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        let hash = self.hash;
        self.inner.draw_iter(pixels.into_iter().map(|p| {
            fold_pixel(hash, p.0.x, p.0.y, RawU16::from(p.1).into_inner());
            p
        }))
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        // Row-major over `area`, one hash step per colour actually consumed.
        let hash = self.hash;
        let w = area.size.width.max(1) as i32;
        let (x0, y0) = (area.top_left.x, area.top_left.y);
        let mut idx = 0i32;
        self.inner.fill_contiguous(
            area,
            colors.into_iter().map(|c| {
                fold_pixel(
                    hash,
                    x0 + idx % w,
                    y0 + idx / w,
                    RawU16::from(c).into_inner(),
                );
                idx += 1;
                c
            }),
        )
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        // Expanded row-major over the whole (unclipped) area.
        let raw = RawU16::from(color).into_inner();
        for p in area.points() {
            fold_pixel(self.hash, p.x, p.y, raw);
        }
        self.inner.fill_solid(area, color)
    }
}

/// A target that draws nothing: kernels hash their pixels without SPI cost.
struct Null;

impl OriginDimensions for Null {
    fn size(&self) -> Size {
        Size::new(WIDTH, HEIGHT)
    }
}

impl DrawTarget for Null {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Infallible>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        pixels.into_iter().for_each(drop);
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, _: &Rectangle, colors: I) -> Result<(), Infallible>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        colors.into_iter().for_each(drop);
        Ok(())
    }

    fn fill_solid(&mut self, _: &Rectangle, _: Rgb565) -> Result<(), Infallible> {
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Scn {
    Line,
    Bar,
    Pie,
    KSqrt,
    KSin,
    KCos,
    KLine,
    KRect,
}

const SCENARIOS: [(&str, Scn); 8] = [
    ("line", Scn::Line),
    ("bar", Scn::Bar),
    ("pie", Scn::Pie),
    ("k_sqrt", Scn::KSqrt),
    ("k_sin", Scn::KSin),
    ("k_cos", Scn::KCos),
    ("k_line", Scn::KLine),
    ("k_rect", Scn::KRect),
];

#[derive(Clone, Copy, PartialEq)]
enum Plat {
    Native,
    Generic,
    Math,
}

#[derive(Clone, Copy, PartialEq)]
enum Rend {
    None,
    Tft,
}

impl Scn {
    fn name(self) -> &'static str {
        SCENARIOS.iter().find(|s| s.1 == self).map_or("?", |s| s.0)
    }
    fn is_kernel(self) -> bool {
        !matches!(self, Scn::Line | Scn::Bar | Scn::Pie)
    }
    fn is_shape(self) -> bool {
        matches!(self, Scn::KLine | Scn::KRect)
    }
}

impl Plat {
    fn name(self) -> &'static str {
        match self {
            Plat::Native => "native",
            Plat::Generic => "generic",
            Plat::Math => "math",
        }
    }
}

impl Rend {
    fn name(self) -> &'static str {
        match self {
            Rend::None => "none",
            Rend::Tft => "tft",
        }
    }
}

/// The platform switch applies to the kernels, except when the renderer
/// wraps the primitives (k_line / k_rect with renderer=tft).
fn plat_applies(s: Scn, r: Rend) -> bool {
    s.is_kernel() && !(s.is_shape() && r == Rend::Tft)
}

fn rend_applies(s: Scn) -> bool {
    s.is_shape()
}

// ---------------------------------------------------------------- kernels

fn mix(acc: u32, v: f32) -> u32 {
    (acc.rotate_left(5) ^ v.to_bits()).wrapping_mul(0x9e37_79b1)
}

fn kernel_input(s: Scn, i: u32) -> f32 {
    match s {
        Scn::KSqrt => 0.25 + i as f32 * 0.731,
        _ => -10.0 + i as f32 * 0.0097,
    }
}

fn run_scalar<F: Fn(f32) -> f32>(s: Scn, f: F, hash: &Cell<u32>) {
    let mut acc = 0u32;
    for i in 0..KERNEL_N {
        acc = mix(acc, f(kernel_input(s, i)));
    }
    hash.set(fnv_bytes(hash.get(), &acc.to_le_bytes()));
}

fn scalar_platform<P: PlatformOptimized>(s: Scn, hash: &Cell<u32>) {
    match s {
        Scn::KSqrt => run_scalar(s, P::fast_sqrt, hash),
        Scn::KSin => run_scalar(s, P::fast_sin, hash),
        _ => run_scalar(s, P::fast_cos, hash),
    }
}

fn scalar_math(s: Scn, hash: &Cell<u32>) {
    match s {
        Scn::KSqrt => run_scalar(s, Math::sqrt, hash),
        Scn::KSin => run_scalar(s, Math::sin, hash),
        _ => run_scalar(s, Math::cos, hash),
    }
}

const LINES: i32 = 64;
const RECTS: i32 = 32;
const KCOLOR: Rgb565 = Rgb565::CSS_ORANGE;

fn line_pts(i: i32) -> (i32, i32, i32, i32) {
    (
        (i * 37) % 300,
        (i * 53) % 220,
        (i * 91 + 17) % 300,
        (i * 29 + 41) % 220,
    )
}

fn rect_geom(i: i32) -> (i32, i32, u32, u32) {
    (
        (i * 23) % 250,
        (i * 17) % 190,
        8 + ((i * 13) % 60) as u32,
        4 + ((i * 7) % 40) as u32,
    )
}

fn shapes_platform<P: PlatformOptimized>(s: Scn, hash: &Cell<u32>) {
    let raw = RawU16::from(KCOLOR).into_inner();
    let mut plot = |x: i32, y: i32| fold_pixel(hash, x, y, raw);
    if s == Scn::KLine {
        for i in 0..LINES {
            let (x0, y0, x1, y1) = line_pts(i);
            P::draw_line_optimized(
                Point2D::new(x0 as f32, y0 as f32),
                Point2D::new(x1 as f32, y1 as f32),
                &mut plot,
            );
        }
    } else {
        for i in 0..RECTS {
            let (x, y, w, h) = rect_geom(i);
            P::fill_rect_optimized(Point2D::new(x as f32, y as f32), w, h, &mut plot);
        }
    }
}

fn shapes_math(s: Scn, hash: &Cell<u32>) {
    let mut sink = Null;
    let mut t = Hashed {
        inner: &mut sink,
        hash,
    };
    if s == Scn::KLine {
        for i in 0..LINES {
            let (x0, y0, x1, y1) = line_pts(i);
            let _ = Line::new(Point::new(x0, y0), Point::new(x1, y1))
                .into_styled(PrimitiveStyle::with_stroke(KCOLOR, 1))
                .draw(&mut t);
        }
    } else {
        for i in 0..RECTS {
            let (x, y, w, h) = rect_geom(i);
            let _ = Rectangle::new(Point::new(x, y), Size::new(w, h))
                .into_styled(PrimitiveStyle::with_fill(KCOLOR))
                .draw(&mut t);
        }
    }
}

fn shapes_tft(s: Scn, hash: &Cell<u32>) {
    let mut sink = Null;
    let mut r = TFTRenderer::new(Hashed {
        inner: &mut sink,
        hash,
    });
    // No begin_batch: in batch mode horizontal lines are only buffered.
    if s == Scn::KLine {
        for i in 0..LINES {
            let (x0, y0, x1, y1) = line_pts(i);
            let _ = r.draw_line_optimized(Point::new(x0, y0), Point::new(x1, y1), KCOLOR, 1);
        }
    } else {
        for i in 0..RECTS {
            let (x, y, w, h) = rect_geom(i);
            let _ = r.draw_filled_rect_optimized(
                Rectangle::new(Point::new(x, y), Size::new(w, h)),
                KCOLOR,
            );
        }
    }
}

// ----------------------------------------------------------------- charts

fn chart_line<D: DrawTarget<Color = Rgb565>>(t: &mut D) -> bool {
    let mut line = Series::new();
    for i in 0..48u8 {
        let x = f32::from(i);
        let y = f32::from((i * 7) % 23) + x * 0.5;
        let _ = line.push(Point2D::new(x, y));
    }
    let t0 = Instant::now();
    let ok = match LineChart::builder().line_color(Rgb565::CSS_ORANGE).build() {
        Ok(chart) => chart
            .draw(
                &line,
                chart.config(),
                Rectangle::new(Point::new(8, 16), Size::new(304, 96)),
                t,
            )
            .is_ok(),
        Err(_) => false,
    };
    LAST_US.store(t0.elapsed().as_micros() as u32, Ordering::Relaxed);
    ok
}

fn chart_bar<D: DrawTarget<Color = Rgb565>>(t: &mut D) -> bool {
    let mut bars = Series::new();
    for (i, v) in [30.0f32, 50.0, 20.0, 60.0, 40.0, 55.0].iter().enumerate() {
        let _ = bars.push(Point2D::new(i as f32, *v));
    }
    let t0 = Instant::now();
    let ok = match BarChart::builder()
        .bar_width(BarWidth::Fixed(12))
        .colors(&[Rgb565::CSS_DEEP_SKY_BLUE])
        .build()
    {
        Ok(chart) => chart
            .draw(
                &bars,
                chart.config(),
                Rectangle::new(Point::new(8, 124), Size::new(148, 108)),
                t,
            )
            .is_ok(),
        Err(_) => false,
    };
    LAST_US.store(t0.elapsed().as_micros() as u32, Ordering::Relaxed);
    ok
}

fn chart_pie<D: DrawTarget<Color = Rgb565>>(t: &mut D) -> bool {
    let mut slices = Series::new();
    for (i, v) in [30.0f32, 25.0, 20.0, 15.0, 10.0].iter().enumerate() {
        let _ = slices.push(Point2D::new(i as f32 + 1.0, *v));
    }
    let t0 = Instant::now();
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
                t,
            )
            .is_ok(),
        Err(_) => false,
    };
    LAST_US.store(t0.elapsed().as_micros() as u32, Ordering::Relaxed);
    ok
}

/// Microseconds of the last timed region (set by the scenario functions;
/// chart data set-up is outside it).
static LAST_US: AtomicU32 = AtomicU32::new(0);

// ---------------------------------------------------------------- command

struct App<D> {
    display: D,
    scn: Scn,
    plat: Plat,
    rend: Rend,
}

impl<D: DrawTarget<Color = Rgb565>> App<D> {
    fn effective(&self) -> (&'static str, &'static str) {
        let p = if plat_applies(self.scn, self.rend) {
            self.plat.name()
        } else {
            "-"
        };
        let r = if rend_applies(self.scn) {
            self.rend.name()
        } else {
            "-"
        };
        (p, r)
    }

    /// One timed run; returns (ok, us, fnv).
    fn run_once(&mut self) -> (bool, u32, u32) {
        let strip_below = Rectangle::new(
            Point::new(0, STRIP_H as i32),
            Size::new(WIDTH, HEIGHT - STRIP_H),
        );
        let _ = self.display.fill_solid(&strip_below, Rgb565::BLACK);

        let hash = Cell::new(FNV_BASIS);
        let (s, p, r) = (self.scn, self.plat, self.rend);
        let mut ok = true;
        LAST_US.store(0, Ordering::Relaxed);
        match s {
            Scn::Line | Scn::Bar | Scn::Pie => {
                let mut t = Hashed {
                    inner: &mut self.display,
                    hash: &hash,
                };
                ok = match s {
                    Scn::Line => chart_line(&mut t),
                    Scn::Bar => chart_bar(&mut t),
                    _ => chart_pie(&mut t),
                };
            }
            _ => {
                let t0 = Instant::now();
                if s.is_shape() {
                    match (r, p) {
                        (Rend::Tft, _) => shapes_tft(s, &hash),
                        (Rend::None, Plat::Native) => shapes_platform::<ESP32Platform>(s, &hash),
                        (Rend::None, Plat::Generic) => shapes_platform::<GenericPlatform>(s, &hash),
                        (Rend::None, Plat::Math) => shapes_math(s, &hash),
                    }
                } else {
                    match p {
                        Plat::Native => scalar_platform::<ESP32Platform>(s, &hash),
                        Plat::Generic => scalar_platform::<GenericPlatform>(s, &hash),
                        Plat::Math => scalar_math(s, &hash),
                    }
                }
                LAST_US.store(t0.elapsed().as_micros() as u32, Ordering::Relaxed);
            }
        }
        (ok, LAST_US.load(Ordering::Relaxed), hash.get())
    }

    fn draw_label(&mut self, fnv: u32) {
        let strip = Rectangle::new(Point::zero(), Size::new(WIDTH, STRIP_H));
        let _ = self.display.fill_solid(&strip, Rgb565::BLACK);
        let (p, r) = self.effective();
        let mut text: String<64> = String::new();
        let _ = write!(text, "{} {} {} fnv={:08x}", self.scn.name(), p, r, fnv);
        let style = MonoTextStyle::new(&FONT_6X10, Rgb565::WHITE);
        let _ = Text::new(&text, Point::new(4, 11), style).draw(&mut self.display);
    }

    fn handle(&mut self, line: &str) {
        let mut it = line.split_ascii_whitespace();
        let Some(cmd) = it.next() else { return };
        let (a, b, extra) = (it.next(), it.next(), it.next());
        match (cmd, a, b, extra) {
            ("help", None, _, _) => {
                println!("CMD help | list | scn <name> | opt <name> <value> | run <n 1..=1000>");
            }
            ("list", None, _, _) => {
                println!("SCN line points=48 viewport=304x96 color=orange panel=320x240 Rgb565");
                println!("SCN bar bars=6 width=Fixed(12) viewport=148x108");
                println!("SCN pie slices=5 radius=50 viewport=148x108");
                println!("SCN k_sqrt n={} x=0.25+i*0.731 f32", KERNEL_N);
                println!("SCN k_sin n={} x=-10+i*0.0097 f32 rad", KERNEL_N);
                println!("SCN k_cos n={} x=-10+i*0.0097 f32 rad", KERNEL_N);
                println!(
                    "SCN k_line lines={} pixels hashed, panel not written",
                    LINES
                );
                println!(
                    "SCN k_rect rects={} pixels hashed, panel not written",
                    RECTS
                );
                println!(
                    "OPT platform native|generic|math default=native kernels: ESP32Platform | GenericPlatform | Math (micromath) or embedded-graphics primitive; - for charts and renderer=tft"
                );
                println!(
                    "OPT renderer none|tft default=none k_line/k_rect: embedded-graphics via platform/math | TFTRenderer over embedded-graphics; - elsewhere"
                );
            }
            ("scn", Some(n), None, _) => match SCENARIOS.iter().find(|s| s.0 == n) {
                Some(s) => {
                    self.scn = s.1;
                    println!("OK scn={}", n);
                }
                None => println!("ERR unknown scenario"),
            },
            ("opt", Some("platform"), Some(v), None) => {
                self.plat = match v {
                    "native" => Plat::Native,
                    "generic" => Plat::Generic,
                    "math" => Plat::Math,
                    _ => return println!("ERR bad value for platform"),
                };
                println!("OK opt platform={}", v);
            }
            ("opt", Some("renderer"), Some(v), None) => {
                self.rend = match v {
                    "none" => Rend::None,
                    "tft" => Rend::Tft,
                    _ => return println!("ERR bad value for renderer"),
                };
                println!("OK opt renderer={}", v);
            }
            ("opt", Some(_), Some(_), None) => println!("ERR unknown option"),
            ("run", Some(n), None, _) => match n.parse::<u32>() {
                Ok(n) if (1..=1000).contains(&n) => self.run(n),
                _ => println!("ERR run count must be 1..=1000"),
            },
            ("help" | "list" | "scn" | "opt" | "run", ..) => println!("ERR bad arguments"),
            _ => println!("ERR unknown command"),
        }
    }

    fn run(&mut self, n: u32) {
        let (p, r) = self.effective();
        let name = self.scn.name();
        let mut done = 0;
        for k in 0..n {
            let (ok, us, fnv) = self.run_once();
            self.draw_label(fnv);
            if ok {
                println!(
                    "RUN scn={} platform={} renderer={} i={} us={} fnv={:08x}",
                    name, p, r, k, us, fnv
                );
                done += 1;
            } else {
                println!("ERR draw failed i={}", k);
            }
        }
        println!("END n={}", done);
    }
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
    display.clear(Rgb565::BLACK).unwrap();

    // UART0 receive only; esp-println keeps writing the transmit side.
    let mut uart = Uart::new(p.UART0, UartConfig::default())
        .unwrap()
        .with_rx(p.GPIO3);

    let mut app = App {
        display,
        scn: Scn::Line,
        plat: Plat::Native,
        rend: Rend::None,
    };
    app.draw_label(0);
    println!("READY m5stack-core-basic");

    let mut line = [0u8; 64];
    let mut len = 0usize;
    let mut bad: Option<&str> = None;
    let mut chunk = [0u8; 16];
    loop {
        if !uart.read_ready() {
            continue;
        }
        match uart.read(&mut chunk) {
            Ok(got) => {
                for &c in &chunk[..got] {
                    if c != b'\n' {
                        if len < line.len() {
                            line[len] = c;
                            len += 1;
                        } else {
                            bad = Some("line too long");
                        }
                        continue;
                    }
                    let mut l = &line[..len];
                    if let [rest @ .., b'\r'] = l {
                        l = rest;
                    }
                    match (bad.take(), core::str::from_utf8(l)) {
                        (Some(why), _) => println!("ERR {}", why),
                        (None, Ok(s)) if s.is_ascii() => app.handle(s),
                        (None, _) => println!("ERR not ascii"),
                    }
                    len = 0;
                }
            }
            Err(_) => {
                bad = Some("uart rx error");
            }
        }
    }
}
