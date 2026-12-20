//! Host renderer for the pictures the M5Stack Core Basic firmware
//! (`hardware/m5stack-core-basic/src/main.rs`) leaves on its 320x240 panel.
//! The FRDM-MCXA153 shield screen (also 320x240) is in [`frdm`].
//!
//! Mirrors the firmware's picture: same charts, same label strip, default
//! options (platform=native, renderer=none).
//!
//! The `fnv` is render's own picture hash (FNV-1a over the x, y and Rgb565
//! value of every pixel drawn, in draw order; for `k_*` the result bits,
//! hashed with `GenericPlatform` because the board's `ESP32Platform` is
//! xtensa only). It is **not** the checksum the board reports, and it is not
//! comparable with it: the board's `fnv` for `line`, `bar` and `pie` is
//! chart-bench's draw-stream checksum (the `draw=` of `std` / `run kind=...`),
//! and for `k_*` a hash of the kernel results on the board's platform. The
//! fnv has one use: it names render's own reference image and shows that
//! render is stable across runs. To check a board run against the host,
//! compare checksum lines instead: chart-bench's reference example prints the
//! expected `RUN board=... draw=...` lines (`cargo run --manifest-path
//! hardware/chart-bench/Cargo.toml --example reference --
//! m5stack-core-basic`), and `hardware/run.sh check m5stack-core-basic
//! <log>` matches a board log against them. See "Checksums" and "Checking a
//! run without a camera" in `hardware/README.md`.
use std::cell::Cell;
use std::convert::Infallible;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use embedded_charts::heapless::String as HString;
use embedded_charts::platform::{GenericPlatform, PlatformOptimized};
use embedded_charts::prelude::{
    BarChart, BarWidth, Chart, ChartBuilder, LineChart, PieChart, Point2D, StaticDataSeries,
};
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::{raw::RawU16, Rgb565},
    prelude::*,
    primitives::Rectangle,
    text::Text,
};

pub mod frdm;

pub const WIDTH: u32 = 320;
pub const HEIGHT: u32 = 240;
pub const STRIP_H: u32 = 16;

// The shield panel has the same size, so [`Frame`] serves both screens.
const _: () = assert!(WIDTH == frdm_shield::WIDTH && HEIGHT == frdm_shield::HEIGHT);

const FNV_BASIS: u32 = 0x811c_9dc5;
const FNV_PRIME: u32 = 0x0100_0193;
const KERNEL_N: u32 = 2048;
const LINES: i32 = 64;
const RECTS: i32 = 32;
const KCOLOR: Rgb565 = Rgb565::CSS_ORANGE;

type Series = StaticDataSeries<Point2D, 256>;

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

/// In-memory 320x240 Rgb565 panel.
pub struct Frame {
    pub px: Vec<Rgb565>,
}

impl Frame {
    pub fn new() -> Self {
        Self {
            px: vec![Rgb565::BLACK; (WIDTH * HEIGHT) as usize],
        }
    }

    pub fn get(&self, x: u32, y: u32) -> Rgb565 {
        self.px[(y * WIDTH + x) as usize]
    }

    /// 8-bit RGB, the logical colours (panel colour order / inversion are
    /// panel settings and not applied).
    pub fn to_rgb8(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.px.len() * 3);
        for c in &self.px {
            let (r, g, b) = (c.r(), c.g(), c.b());
            out.push((r << 3) | (r >> 2));
            out.push((g << 2) | (g >> 4));
            out.push((b << 3) | (b >> 2));
        }
        out
    }
}

impl Default for Frame {
    fn default() -> Self {
        Self::new()
    }
}

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        Size::new(WIDTH, HEIGHT)
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Infallible>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as u32) < WIDTH && (p.y as u32) < HEIGHT {
                self.px[(p.y as u32 * WIDTH + p.x as u32) as usize] = c;
            }
        }
        Ok(())
    }
}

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
        self.inner.draw_iter(pixels.into_iter().inspect(|p| {
            fold_pixel(hash, p.0.x, p.0.y, RawU16::from(p.1).into_inner());
        }))
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        let hash = self.hash;
        let w = area.size.width.max(1) as i32;
        let (x0, y0) = (area.top_left.x, area.top_left.y);
        let mut idx = 0i32;
        self.inner.fill_contiguous(
            area,
            colors.into_iter().inspect(|&c| {
                fold_pixel(
                    hash,
                    x0 + idx % w,
                    y0 + idx / w,
                    RawU16::from(c).into_inner(),
                );
                idx += 1;
            }),
        )
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        let raw = RawU16::from(color).into_inner();
        for p in area.points() {
            fold_pixel(self.hash, p.x, p.y, raw);
        }
        self.inner.fill_solid(area, color)
    }
}

/// Firmware scenario names, in the firmware's order.
pub const SCENARIOS: [&str; 8] = [
    "line", "bar", "pie", "k_sqrt", "k_sin", "k_cos", "k_line", "k_rect",
];

fn is_shape(s: &str) -> bool {
    matches!(s, "k_line" | "k_rect")
}

fn is_kernel(s: &str) -> bool {
    !matches!(s, "line" | "bar" | "pie")
}

fn mix(acc: u32, v: f32) -> u32 {
    (acc.rotate_left(5) ^ v.to_bits()).wrapping_mul(0x9e37_79b1)
}

fn kernel_input(s: &str, i: u32) -> f32 {
    match s {
        "k_sqrt" => 0.25 + i as f32 * 0.731,
        _ => -10.0 + i as f32 * 0.0097,
    }
}

fn run_scalar<F: Fn(f32) -> f32>(s: &str, f: F, hash: &Cell<u32>) {
    let mut acc = 0u32;
    for i in 0..KERNEL_N {
        acc = mix(acc, f(kernel_input(s, i)));
    }
    hash.set(fnv_bytes(hash.get(), &acc.to_le_bytes()));
}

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

/// k_line / k_rect with platform=native, renderer=none.
fn shapes_native(s: &str, hash: &Cell<u32>) {
    let raw = RawU16::from(KCOLOR).into_inner();
    let mut plot = |x: i32, y: i32| fold_pixel(hash, x, y, raw);
    if s == "k_line" {
        for i in 0..LINES {
            let (x0, y0, x1, y1) = line_pts(i);
            GenericPlatform::draw_line_optimized(
                Point2D::new(x0 as f32, y0 as f32),
                Point2D::new(x1 as f32, y1 as f32),
                &mut plot,
            );
        }
    } else {
        for i in 0..RECTS {
            let (x, y, w, h) = rect_geom(i);
            GenericPlatform::fill_rect_optimized(Point2D::new(x as f32, y as f32), w, h, &mut plot);
        }
    }
}

fn chart_line<D: DrawTarget<Color = Rgb565>>(t: &mut D) -> bool {
    let mut line = Series::new();
    for i in 0..48u8 {
        let x = f32::from(i);
        let y = f32::from(i.wrapping_mul(7) % 23) + x * 0.5;
        let _ = line.push(Point2D::new(x, y));
    }
    match LineChart::builder().line_color(Rgb565::CSS_ORANGE).build() {
        Ok(chart) => chart
            .draw(
                &line,
                chart.config(),
                Rectangle::new(Point::new(8, 16), Size::new(304, 96)),
                t,
            )
            .is_ok(),
        Err(_) => false,
    }
}

fn chart_bar<D: DrawTarget<Color = Rgb565>>(t: &mut D) -> bool {
    let mut bars = Series::new();
    for (i, v) in [30.0f32, 50.0, 20.0, 60.0, 40.0, 55.0].iter().enumerate() {
        let _ = bars.push(Point2D::new(i as f32, *v));
    }
    match BarChart::builder()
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
    }
}

fn chart_pie<D: DrawTarget<Color = Rgb565>>(t: &mut D) -> bool {
    let mut slices = Series::new();
    for (i, v) in [30.0f32, 25.0, 20.0, 15.0, 10.0].iter().enumerate() {
        let _ = slices.push(Point2D::new(i as f32 + 1.0, *v));
    }
    match PieChart::builder()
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
    }
}

/// Label text in the firmware's layout (default options). Its `fnv=` hex is
/// render's own picture hash, not the value the board's label shows (see the
/// module docs).
pub fn label_text(scn: &str, fnv: u32) -> String {
    let p = if is_kernel(scn) { "native" } else { "-" };
    let r = if is_shape(scn) { "none" } else { "-" };
    let mut text: HString<64> = HString::new();
    let _ = write!(text, "{} {} {} fnv={:08x}", scn, p, r, fnv);
    text.as_str().to_owned()
}

fn draw_label(f: &mut Frame, scn: &str, fnv: u32) {
    let strip = Rectangle::new(Point::zero(), Size::new(WIDTH, STRIP_H));
    let _ = f.fill_solid(&strip, Rgb565::BLACK);
    let style = MonoTextStyle::new(&FONT_6X10, Rgb565::WHITE);
    let _ = Text::new(&label_text(scn, fnv), Point::new(4, 11), style).draw(f);
}

/// Boot picture: black panel with `draw_label(0)` for scenario `line`.
pub fn render_boot() -> (Frame, u32) {
    let mut f = Frame::new();
    draw_label(&mut f, "line", 0);
    (f, 0)
}

/// One `run` of scenario `scn` with default options. Returns the frame and
/// render's own fnv for it — not a checksum the board reports (see the module
/// docs). `None` for an unknown scenario.
pub fn render_scenario(scn: &str) -> Option<(Frame, u32)> {
    if !SCENARIOS.contains(&scn) {
        return None;
    }
    let mut f = Frame::new();
    let below = Rectangle::new(
        Point::new(0, STRIP_H as i32),
        Size::new(WIDTH, HEIGHT - STRIP_H),
    );
    let _ = f.fill_solid(&below, Rgb565::BLACK);
    let hash = Cell::new(FNV_BASIS);
    match scn {
        "line" | "bar" | "pie" => {
            let mut t = Hashed {
                inner: &mut f,
                hash: &hash,
            };
            let ok = match scn {
                "line" => chart_line(&mut t),
                "bar" => chart_bar(&mut t),
                _ => chart_pie(&mut t),
            };
            if !ok {
                return None;
            }
        }
        "k_sqrt" => run_scalar(scn, GenericPlatform::fast_sqrt, &hash),
        "k_sin" => run_scalar(scn, GenericPlatform::fast_sin, &hash),
        "k_cos" => run_scalar(scn, GenericPlatform::fast_cos, &hash),
        _ => shapes_native(scn, &hash),
    }
    let fnv = hash.get();
    draw_label(&mut f, scn, fnv);
    Some((f, fnv))
}

pub fn write_png(path: &Path, f: &Frame) -> Result<(), Box<dyn std::error::Error>> {
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut enc = png::Encoder::new(file, WIDTH, HEIGHT);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(&f.to_rgb8())?;
    Ok(())
}

/// `(name, fnv, path)` of one written frame.
pub type FrameInfo = (String, u32, PathBuf);

/// Render every frame into `out` (created if missing). Returns
/// `(name, fnv, path)` per file: boot first, then the scenarios.
pub fn render_all(out: &Path) -> Result<Vec<FrameInfo>, Box<dyn std::error::Error>> {
    std::fs::create_dir_all(out)?;
    let mut res = Vec::new();
    let (f, h) = render_boot();
    let p = out.join("boot.png");
    write_png(&p, &f)?;
    res.push(("boot".to_owned(), h, p));
    for s in SCENARIOS {
        let (f, h) = render_scenario(s).ok_or_else(|| format!("scenario {s} failed to draw"))?;
        let p = out.join(format!("{s}.png"));
        write_png(&p, &f)?;
        res.push((s.to_owned(), h, p));
    }
    Ok(res)
}

/// `(name, shield fnv, chart-bench (fnv, lit) or None for boot, path)` of one
/// written shield frame.
pub type ShieldInfo = (String, u32, Option<(u32, u32)>, PathBuf);

/// Render the FRDM-MCXA153 shield frames into `out` (created if missing):
/// `boot.png`, then `line.png`, `bar.png`, `pie.png`.
pub fn render_frdm_all(out: &Path) -> Result<Vec<ShieldInfo>, Box<dyn std::error::Error>> {
    std::fs::create_dir_all(out)?;
    let mut res = Vec::new();
    let b = frdm::render_boot();
    let p = out.join("boot.png");
    write_png(&p, &b.frame)?;
    res.push(("boot".to_owned(), b.fnv, b.fb, p));
    for s in frdm::SCENARIOS {
        let f = frdm::render_scenario(s).ok_or_else(|| format!("scenario {s} failed to draw"))?;
        let p = out.join(format!("{s}.png"));
        write_png(&p, &f.frame)?;
        res.push((s.to_owned(), f.fnv, f.fb, p));
    }
    Ok(res)
}

/// The REF line of one shield frame:
/// `REF scn=<name> fnv=<8 hex> fb=<8 hex> lit=<n> file=<path>`, where `fb`
/// and `lit` are what the board's `RUN` line reports as `fnv`/`lit`, and
/// `fnv` is render's own shield frame checksum: the board does not print it
/// and it is not comparable with its checksums (see [`frdm`] and
/// "Checksums" in `hardware/README.md`). The boot frame has no `fb` and `lit`.
pub fn shield_ref_line(info: &ShieldInfo) -> String {
    let (name, fnv, fb, path) = info;
    match fb {
        Some((h, lit)) => format!(
            "REF scn={} fnv={:08x} fb={:08x} lit={} file={}",
            name,
            fnv,
            h,
            lit,
            path.display()
        ),
        None => format!("REF scn={} fnv={:08x} file={}", name, fnv, path.display()),
    }
}
