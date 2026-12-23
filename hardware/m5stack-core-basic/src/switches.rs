//! The optimization switches of hardware/MEASURING.md, next to chart-bench.
//!
//! Commands (one per line, case-sensitive, tokens separated by spaces):
//!
//! - `help`: `INFO` lines of these commands, then chart-bench's `help`;
//! - `list`: `SCN <name> <parameters>` per scenario and
//!   `OPT <name> <v1|v2|..> default=<v> <description>` per switch, then
//!   chart-bench's `list` (`SCENARIO` lines);
//! - `scn <name>` -> `OK scn=<name>`;
//! - `opt platform <native|generic|math>`, `opt renderer <none|tft>` ->
//!   `OK opt <name>=<value>`;
//! - `run <n>`, n in 1..=1000 and a bare number: per run
//!   `RUN scn=<s> platform=<v> renderer=<v> i=<k> us=<t> fnv=<8 hex>`, then
//!   `END n=<runs printed>`. `run kind=...` (any `=` in the argument) and
//!   `run` without an argument stay chart-bench's;
//! - anything bad -> `ERR <reason>`.
//!
//! Every command answered here ends with a line starting with `END`. A
//! switch that does not apply to the scenario prints `-` in the `RUN` line
//! and in the label.
//!
//! Scenarios:
//!
//! - `line`, `bar`, `pie`: chart-bench's standard scenarios of the
//!   `m5stack-core-basic` profile (the same charts as `run kind=<k>`), drawn
//!   to the panel. `us` is one timed draw; `fnv` is chart-bench's draw-call
//!   checksum from one extra, untimed draw, so it equals the `draw=` of
//!   `run kind=<k>` and of the host reference. No switch applies.
//! - `k_sqrt`, `k_sin`, `k_cos`: 2048 calls of `fast_sqrt`/`fast_sin`/
//!   `fast_cos` of `ESP32Platform` (`native`) or `GenericPlatform`
//!   (`generic`), or `Math::sqrt`/`sin`/`cos` (`math`); `fnv` hashes the
//!   folded result bits.
//! - `k_line` (64 lines), `k_rect` (32 rectangles): `renderer=none` draws
//!   them with the platform's `draw_line_optimized`/`fill_rect_optimized`
//!   (`native`, `generic`) or with embedded-graphics primitives (`math`);
//!   `renderer=tft` with `TFTRenderer` over embedded-graphics, outside batch
//!   mode (the platform switch then does not apply). The pixels are hashed
//!   (x and y as little-endian i16, then the raw Rgb565 u16, in draw order)
//!   and not sent to the panel, so all variants are comparable by `fnv`.
//!
//! Kernel `us` includes the hashing, which is the same for every variant.
//! After every run the label `<scn> <platform> <renderer> fnv=<8 hex>` is
//! drawn in the top strip.

use chart_bench::{draw_scenario, BenchTarget, Fnv1a, Kind, NullTarget, Sink, M5STACK_CORE_BASIC};
use core::convert::Infallible;
use embedded_charts::data::Point2D;
use embedded_charts::platform::esp32::ESP32Platform;
use embedded_charts::platform::{GenericPlatform, PlatformOptimized};
use embedded_charts::render::{OptimizedRenderer, TFTRenderer};
use embedded_charts::math::Math;
use embedded_graphics::{
    pixelcolor::{raw::RawU16, Rgb565},
    prelude::*,
    primitives::{Line, PrimitiveStyle, Rectangle},
};
use esp_hal::time::Instant;

use crate::{Out, Panel};

/// Largest `run <n>`.
const MAX_RUNS: u32 = 1000;
/// Calls per scalar kernel run.
const KERNEL_N: u32 = 2048;
/// Lines per `k_line` run.
const LINES: i32 = 64;
/// Rectangles per `k_rect` run.
const RECTS: i32 = 32;
const KCOLOR: Rgb565 = Rgb565::CSS_ORANGE;

/// What [`Switches::handle`] did with a line.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Handled {
    /// Answered completely, `END` included.
    Done,
    /// Hand the line to chart-bench (which ends it with `END`).
    ChartBench,
}

#[derive(Clone, Copy, PartialEq, Eq)]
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
    ("k_sqrt", Scn::KSqrt),
    ("k_sin", Scn::KSin),
    ("k_cos", Scn::KCos),
    ("k_line", Scn::KLine),
    ("k_rect", Scn::KRect),
    ("line", Scn::Line),
    ("bar", Scn::Bar),
    ("pie", Scn::Pie),
];

impl Scn {
    fn name(self) -> &'static str {
        SCENARIOS.iter().find(|s| s.1 == self).map_or("?", |s| s.0)
    }

    fn chart(self) -> Option<Kind> {
        match self {
            Scn::Line => Some(Kind::Line),
            Scn::Bar => Some(Kind::Bar),
            Scn::Pie => Some(Kind::Pie),
            _ => None,
        }
    }

    fn is_shape(self) -> bool {
        matches!(self, Scn::KLine | Scn::KRect)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Plat {
    Native,
    Generic,
    Math,
}

const PLATFORMS: [(&str, Plat); 3] = [
    ("native", Plat::Native),
    ("generic", Plat::Generic),
    ("math", Plat::Math),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Rend {
    None,
    Tft,
}

const RENDERERS: [(&str, Rend); 2] = [("none", Rend::None), ("tft", Rend::Tft)];

fn lookup<T: Copy>(table: &[(&'static str, T)], name: &[u8]) -> Option<T> {
    table.iter().find(|e| e.0.as_bytes() == name).map(|e| e.1)
}

fn name_of<T: Copy + PartialEq>(table: &[(&'static str, T)], v: T) -> &'static str {
    table.iter().find(|e| e.1 == v).map_or("?", |e| e.0)
}

// ----------------------------------------------------------------- output

fn dec(sink: &mut Out, mut v: u64) {
    let mut buf = [0u8; 20];
    let mut i = buf.len();
    loop {
        i -= 1;
        buf[i] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    sink.write(&buf[i..]);
}

fn hex8(v: u32) -> [u8; 8] {
    let mut buf = [0u8; 8];
    for (i, b) in buf.iter_mut().enumerate() {
        *b = b"0123456789abcdef"[((v >> (28 - 4 * i)) & 0xF) as usize];
    }
    buf
}

fn err(out: &mut Out, reason: &str) {
    out.write(b"ERR ");
    out.write(reason.as_bytes());
    out.write(b"\nEND\n");
}

/// `1..=MAX_RUNS` written as plain decimal digits.
fn run_count(v: &[u8]) -> Option<u32> {
    if v.is_empty() || v.len() > 4 || !v.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let n = v.iter().fold(0u32, |a, &d| a * 10 + u32::from(d - b'0'));
    (1..=MAX_RUNS).contains(&n).then_some(n)
}

// ------------------------------------------------------------ pixel hash

fn fold_pixel(h: &mut Fnv1a, x: i32, y: i32, raw: u16) {
    h.bytes(&(x as i16).to_le_bytes());
    h.bytes(&(y as i16).to_le_bytes());
    h.bytes(&raw.to_le_bytes());
}

/// Forwards to `inner` and hashes every pixel the calls cover, expanding
/// fills row-major, so that primitives and plotted pixels hash alike.
struct PixelHash<'a, D> {
    inner: &'a mut D,
    hash: &'a mut Fnv1a,
}

impl<D: DrawTarget<Color = Rgb565>> Dimensions for PixelHash<'_, D> {
    fn bounding_box(&self) -> Rectangle {
        self.inner.bounding_box()
    }
}

impl<D: DrawTarget<Color = Rgb565>> DrawTarget for PixelHash<'_, D> {
    type Color = Rgb565;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        let hash = &mut *self.hash;
        self.inner.draw_iter(pixels.into_iter().inspect(|p| {
            fold_pixel(hash, p.0.x, p.0.y, RawU16::from(p.1).into_inner());
        }))
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        let hash = &mut *self.hash;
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

// ---------------------------------------------------------------- kernels

fn mix(acc: u32, v: f32) -> u32 {
    (acc.rotate_left(5) ^ v.to_bits()).wrapping_mul(0x9e37_79b1)
}

fn scalar(s: Scn, f: impl Fn(f32) -> f32, hash: &mut Fnv1a) {
    let mut acc = 0u32;
    for i in 0..KERNEL_N {
        let x = match s {
            Scn::KSqrt => 0.25 + i as f32 * 0.731,
            _ => -10.0 + i as f32 * 0.0097,
        };
        acc = mix(acc, f(core::hint::black_box(x)));
    }
    hash.bytes(&acc.to_le_bytes());
}

fn scalar_platform<P: PlatformOptimized>(s: Scn, hash: &mut Fnv1a) {
    match s {
        Scn::KSqrt => scalar(s, P::fast_sqrt, hash),
        Scn::KSin => scalar(s, P::fast_sin, hash),
        _ => scalar(s, P::fast_cos, hash),
    }
}

fn scalar_math(s: Scn, hash: &mut Fnv1a) {
    match s {
        Scn::KSqrt => scalar(s, Math::sqrt, hash),
        Scn::KSin => scalar(s, Math::sin, hash),
        _ => scalar(s, Math::cos, hash),
    }
}

fn line_pts(i: i32) -> (Point, Point) {
    (
        Point::new((i * 37) % 300, (i * 53) % 220),
        Point::new((i * 91 + 17) % 300, (i * 29 + 41) % 220),
    )
}

fn rect_geom(i: i32) -> Rectangle {
    Rectangle::new(
        Point::new((i * 23) % 250, (i * 17) % 190),
        Size::new(8 + ((i * 13) % 60) as u32, 4 + ((i * 7) % 40) as u32),
    )
}

fn p2d(p: Point) -> Point2D {
    Point2D::new(p.x as f32, p.y as f32)
}

fn shapes_platform<P: PlatformOptimized>(s: Scn, hash: &mut Fnv1a) {
    let raw = RawU16::from(KCOLOR).into_inner();
    let mut plot = |x: i32, y: i32| fold_pixel(hash, x, y, raw);
    if s == Scn::KLine {
        for i in 0..LINES {
            let (a, b) = line_pts(i);
            P::draw_line_optimized(p2d(a), p2d(b), &mut plot);
        }
    } else {
        for i in 0..RECTS {
            let r = rect_geom(i);
            P::fill_rect_optimized(p2d(r.top_left), r.size.width, r.size.height, &mut plot);
        }
    }
}

fn shapes_math(s: Scn, hash: &mut Fnv1a) {
    let mut sink = NullTarget;
    let mut t = PixelHash {
        inner: &mut sink,
        hash,
    };
    if s == Scn::KLine {
        for i in 0..LINES {
            let (a, b) = line_pts(i);
            let _ = Line::new(a, b)
                .into_styled(PrimitiveStyle::with_stroke(KCOLOR, 1))
                .draw(&mut t);
        }
    } else {
        for i in 0..RECTS {
            let _ = rect_geom(i)
                .into_styled(PrimitiveStyle::with_fill(KCOLOR))
                .draw(&mut t);
        }
    }
}

fn shapes_tft(s: Scn, hash: &mut Fnv1a) {
    let mut sink = NullTarget;
    let mut r = TFTRenderer::new(PixelHash {
        inner: &mut sink,
        hash,
    });
    // No begin_batch: TFTRenderer draws straight through in either mode.
    let _: Result<(), Infallible> = if s == Scn::KLine {
        (0..LINES).try_for_each(|i| {
            let (a, b) = line_pts(i);
            r.draw_line_optimized(a, b, KCOLOR, 1)
        })
    } else {
        (0..RECTS).try_for_each(|i| r.draw_filled_rect_optimized(rect_geom(i), KCOLOR))
    };
}

// ---------------------------------------------------------------- session

/// The selected scenario and switches; kept across commands.
pub struct Switches {
    scn: Scn,
    plat: Plat,
    rend: Rend,
}

impl Switches {
    /// `line`, `platform native`, `renderer none`.
    pub const fn new() -> Self {
        Self {
            scn: Scn::Line,
            plat: Plat::Native,
            rend: Rend::None,
        }
    }

    /// The platform and renderer names as they apply to the scenario, `-`
    /// where a switch does not apply.
    fn effective(&self) -> (&'static str, &'static str) {
        let s = self.scn;
        let kernel = s.chart().is_none();
        let plat = if kernel && !(s.is_shape() && self.rend == Rend::Tft) {
            name_of(&PLATFORMS, self.plat)
        } else {
            "-"
        };
        let rend = if s.is_shape() {
            name_of(&RENDERERS, self.rend)
        } else {
            "-"
        };
        (plat, rend)
    }

    /// Answers `scn`, `opt` and `run <n>`; prints the switch part of `help`
    /// and `list` and hands those on to chart-bench.
    pub fn handle<D: DrawTarget<Color = Rgb565>>(
        &mut self,
        line: &[u8],
        panel: &mut Panel<D>,
        out: &mut Out,
    ) -> Handled {
        let mut t = line.split(|&b| b == b' ').filter(|t| !t.is_empty());
        let Some(cmd) = t.next() else {
            return Handled::ChartBench;
        };
        let (a, b, c) = (t.next(), t.next(), t.next());
        match (cmd, a, b, c) {
            (b"help", None, _, _) => {
                out.write(b"INFO commands: scn <name> | opt <name> <value> | run <n 1..1000>\n");
                out.write(b"INFO scn k_sqrt|k_sin|k_cos|k_line|k_rect|line|bar|pie\n");
                out.write(b"INFO opt platform native|generic|math; opt renderer none|tft\n");
                Handled::ChartBench
            }
            (b"list", None, _, _) => {
                self.list(out);
                Handled::ChartBench
            }
            (b"scn", Some(name), None, _) => {
                match lookup(&SCENARIOS, name) {
                    Some(s) => {
                        self.scn = s;
                        out.write(b"OK scn=");
                        out.write(s.name().as_bytes());
                        out.write(b"\nEND\n");
                    }
                    None => err(out, "unknown scenario"),
                }
                Handled::Done
            }
            (b"opt", Some(b"platform"), Some(v), None) => {
                match lookup(&PLATFORMS, v) {
                    Some(p) => {
                        self.plat = p;
                        out.write(b"OK opt platform=");
                        out.write(name_of(&PLATFORMS, p).as_bytes());
                        out.write(b"\nEND\n");
                    }
                    None => err(out, "bad value for platform"),
                }
                Handled::Done
            }
            (b"opt", Some(b"renderer"), Some(v), None) => {
                match lookup(&RENDERERS, v) {
                    Some(r) => {
                        self.rend = r;
                        out.write(b"OK opt renderer=");
                        out.write(name_of(&RENDERERS, r).as_bytes());
                        out.write(b"\nEND\n");
                    }
                    None => err(out, "bad value for renderer"),
                }
                Handled::Done
            }
            (b"opt", Some(_), Some(_), None) => {
                err(out, "unknown option");
                Handled::Done
            }
            // `run kind=...` and the other chart-bench forms carry a `=`.
            (b"run", Some(n), None, _) if !n.contains(&b'=') => {
                match run_count(n) {
                    Some(n) => self.run(n, panel, out),
                    None => err(out, "run count must be 1..1000"),
                }
                Handled::Done
            }
            (b"help" | b"list" | b"scn" | b"opt", ..) => {
                err(out, "bad arguments");
                Handled::Done
            }
            _ => Handled::ChartBench,
        }
    }

    fn list(&self, out: &mut Out) {
        out.write(b"SCN k_sqrt n=2048 x=0.25+i*0.731 f32\n");
        out.write(b"SCN k_sin n=2048 x=-10+i*0.0097 f32 rad\n");
        out.write(b"SCN k_cos n=2048 x=-10+i*0.0097 f32 rad\n");
        out.write(b"SCN k_line lines=64 pixels hashed, panel not written\n");
        out.write(b"SCN k_rect rects=32 pixels hashed, panel not written\n");
        for s in &M5STACK_CORE_BASIC.standard {
            out.write(b"SCN ");
            out.write(s.kind.as_str().as_bytes());
            out.write(b" chart-bench name=");
            s.write_name(out);
            out.write(b" kind=");
            out.write(s.kind.as_str().as_bytes());
            out.write(b" n=");
            dec(out, u64::from(s.n));
            out.write(b" radius=");
            dec(out, u64::from(s.radius));
            out.write(b"\n");
        }
        out.write(
            b"OPT platform native|generic|math default=native k_sqrt/k_sin/k_cos and k_line/k_rect with renderer=none: ESP32Platform | GenericPlatform | Math or embedded-graphics primitive\n",
        );
        out.write(
            b"OPT renderer none|tft default=none k_line/k_rect: platform/math path | TFTRenderer over embedded-graphics\n",
        );
    }

    fn run<D: DrawTarget<Color = Rgb565>>(&self, n: u32, panel: &mut Panel<D>, out: &mut Out) {
        let (plat, rend) = self.effective();
        let name = self.scn.name();
        let mut done = 0u64;
        for i in 0..n {
            let (ok, us, fnv) = self.run_once(panel);
            let fnv = hex8(fnv);
            panel.label(&[
                name.as_bytes(),
                b" ",
                plat.as_bytes(),
                b" ",
                rend.as_bytes(),
                b" fnv=",
                &fnv,
            ]);
            if ok {
                out.write(b"RUN scn=");
                out.write(name.as_bytes());
                out.write(b" platform=");
                out.write(plat.as_bytes());
                out.write(b" renderer=");
                out.write(rend.as_bytes());
                out.write(b" i=");
                dec(out, u64::from(i));
                out.write(b" us=");
                dec(out, us);
                out.write(b" fnv=");
                out.write(&fnv);
                out.write(b"\n");
                done += 1;
            } else {
                out.write(b"ERR draw failed i=");
                dec(out, u64::from(i));
                out.write(b"\n");
            }
        }
        out.write(b"END n=");
        dec(out, done);
        out.write(b"\n");
    }

    /// One timed run: (ok, us, fnv).
    fn run_once<D: DrawTarget<Color = Rgb565>>(&self, panel: &mut Panel<D>) -> (bool, u64, u32) {
        let (s, p, r) = (self.scn, self.plat, self.rend);
        if let Some(kind) = s.chart() {
            let profile = &M5STACK_CORE_BASIC;
            let scenario = profile.standard_for(kind);
            let viewport = profile.viewport(kind);
            panel.prepare(viewport);
            let t0 = Instant::now();
            let mut ok = draw_scenario(profile, &scenario, panel);
            let us = t0.elapsed().as_micros();
            // One extra, untimed draw through the checksum (Panel hashes
            // as chart-bench's HashTarget does, without a second copy of
            // the chart code for another target type).
            panel.prepare(viewport);
            panel.start_hash();
            ok &= draw_scenario(profile, &scenario, panel);
            return (ok, us, panel.take_hash());
        }
        let mut hash = Fnv1a::new();
        let t0 = Instant::now();
        if s.is_shape() {
            match (r, p) {
                (Rend::Tft, _) => shapes_tft(s, &mut hash),
                (Rend::None, Plat::Native) => shapes_platform::<ESP32Platform>(s, &mut hash),
                (Rend::None, Plat::Generic) => shapes_platform::<GenericPlatform>(s, &mut hash),
                (Rend::None, Plat::Math) => shapes_math(s, &mut hash),
            }
        } else {
            match p {
                Plat::Native => scalar_platform::<ESP32Platform>(s, &mut hash),
                Plat::Generic => scalar_platform::<GenericPlatform>(s, &mut hash),
                Plat::Math => scalar_math(s, &mut hash),
            }
        }
        (true, t0.elapsed().as_micros(), hash.value())
    }
}
