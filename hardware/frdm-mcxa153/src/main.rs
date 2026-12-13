//! Measures embedded-charts on a real Cortex-M33 without an allocator.
//!
//! Each scenario draws one chart into a 128x64 one-bit frame buffer (the size
//! of an SSD1306 panel) and reports, over RTT:
//!
//! - `cycles`: core clock cycles the draw took (SysTick, wraps counted);
//! - `stack`: bytes of stack the draw used (the free stack is painted first
//!   and scanned afterwards);
//! - `fnv`: FNV-1a of the frame buffer, to compare with a host render;
//! - `lit`: pixels set.
//!
//! Flash and static RAM come from the ELF (`cargo size --release`).
//!
//! After the boot output the firmware prints `READY frdm-mcxa153` and takes
//! commands on RTT down channel 0 (see `hardware/MEASURING.md`):
//! `help`, `list`, `scn <name>`, `opt <name> <value>`, `run <n>`. One flash
//! then serves many measurements. The `opt` switches act on the kernel
//! scenarios only (`src/platform` versus the generic code path): no chart
//! calls the platform module or `render/optimized.rs`.
#![no_std]
#![no_main]

use core::hint::black_box;
use core::sync::atomic::{AtomicU32, Ordering};
use cortex_m::peripheral::syst::SystClkSource;
use cortex_m_rt::{entry, exception};
use embedded_charts::math::Math;
use embedded_charts::platform::{get_platform, PlatformOptimized};
use embedded_charts::prelude::*;
use embedded_graphics::prelude::Primitive;
use embedded_graphics::primitives::{Line, PrimitiveStyle};
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Size},
    pixelcolor::BinaryColor,
    primitives::Rectangle,
    Pixel,
};
use rtt_target::{rprintln, rtt_init, set_print_channel, ChannelMode, DownChannel};

const W: usize = 128;
const H: usize = 64;
const RELOAD: u32 = 0x00FF_FFFF;
/// Longest accepted command line, without the line end.
const LINE_MAX: usize = 64;
const PAINT: u32 = 0xA5A5_A5A5;

static WRAPS: AtomicU32 = AtomicU32::new(0);

#[exception]
fn SysTick() {
    WRAPS.fetch_add(1, Ordering::Relaxed);
}

#[exception]
unsafe fn HardFault(ef: &cortex_m_rt::ExceptionFrame) -> ! {
    let cfsr = (0xE000_ED28 as *const u32).read_volatile();
    let bfar = (0xE000_ED38 as *const u32).read_volatile();
    rprintln!(
        "HARDFAULT pc={:08x} lr={:08x} cfsr={:08x} bfar={:08x} frame={:08x}",
        ef.pc(),
        ef.lr(),
        cfsr,
        bfar,
        ef as *const _ as u32
    );
    loop {
        cortex_m::asm::nop();
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    rprintln!("PANIC");
    loop {
        cortex_m::asm::nop();
    }
}

/// One bit per pixel, row-major, as an SSD1306 driver keeps it.
struct FrameBuffer {
    bits: [u8; W * H / 8],
}

impl FrameBuffer {
    fn clear(&mut self) {
        self.bits = [0; W * H / 8];
    }

    fn fnv(&self) -> u32 {
        let mut h: u32 = 0x811C_9DC5;
        for b in self.bits {
            h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
        }
        h
    }

    fn lit(&self) -> u32 {
        self.bits.iter().map(|b| b.count_ones()).sum()
    }
}

impl OriginDimensions for FrameBuffer {
    fn size(&self) -> Size {
        Size::new(W as u32, H as u32)
    }
}

impl DrawTarget for FrameBuffer {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < W && (p.y as usize) < H {
                let i = p.y as usize * W + p.x as usize;
                let mask = 1u8 << (i % 8);
                if c.is_on() {
                    self.bits[i / 8] |= mask;
                } else {
                    self.bits[i / 8] &= !mask;
                }
            }
        }
        Ok(())
    }
}

extern "C" {
    /// End of .data/.bss: the lowest address the stack may grow down to.
    static mut __sheap: u32;
}

/// Fills the free stack below the current stack pointer with a pattern.
#[inline(never)]
fn paint_stack() {
    // No exception may push a frame into the region while it is painted.
    cortex_m::interrupt::free(|_| {
        let low = core::ptr::addr_of_mut!(__sheap);
        // Leave a margin for this function's own frame.
        let high = (cortex_m::register::msp::read() - 128) as *mut u32;
        let mut p = low;
        while p < high {
            // SAFETY: [__sheap, MSP - 128) is unused stack space on this
            // single-stack, heap-less firmware, and interrupts are off.
            unsafe {
                p.write_volatile(PAINT);
                p = p.add(1);
            }
        }
    });
}

/// Bytes of stack used below `top` since the last `paint_stack`.
#[inline(never)]
fn stack_used(top: u32) -> u32 {
    let mut p = core::ptr::addr_of!(__sheap);
    // SAFETY: reads inside the stack region painted by `paint_stack`.
    unsafe {
        while (p as u32) < top && p.read_volatile() == PAINT {
            p = p.add(1);
        }
    }
    top.saturating_sub(p as u32)
}

fn now() -> u64 {
    loop {
        let w0 = WRAPS.load(Ordering::Relaxed);
        let v = cortex_m::peripheral::SYST::get_current();
        let w1 = WRAPS.load(Ordering::Relaxed);
        if w0 == w1 {
            return u64::from(w0) * u64::from(RELOAD + 1) + u64::from(RELOAD - v);
        }
    }
}

const SCNS: [&str; 8] = [
    "line", "bar", "pie", "k_sqrt", "k_sin", "k_cos", "k_line", "k_rect",
];
const OPTS: [&str; 5] = ["sqrt", "sin", "cos", "line", "rect"];

struct State {
    scn: usize,
    /// `true`: use `get_platform()`; `false`: the generic path.
    on: [bool; 5],
}

fn onoff(b: bool) -> &'static str {
    if b {
        "on"
    } else {
        "off"
    }
}

fn fold(h: u32, v: u32) -> u32 {
    let mut h = h;
    for b in v.to_le_bytes() {
        h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
    }
    h
}

const FNV0: u32 = 0x811C_9DC5;

/// 256 fixed inputs per float kernel, folded through `f`.
fn kernel(f: impl Fn(f32) -> f32, base: f32, step: f32) -> u32 {
    let mut h = FNV0;
    for i in 0..256u32 {
        let x = black_box(base + i as f32 * step);
        h = fold(h, black_box(f(x)).to_bits());
    }
    h
}

fn plot(fb: &mut FrameBuffer, x: i32, y: i32) {
    let _ = fb.draw_iter(core::iter::once(Pixel(
        embedded_graphics::geometry::Point::new(x, y),
        BinaryColor::On,
    )));
}

fn kernel_line<P: PlatformOptimized>(_p: &P, fb: &mut FrameBuffer, on: bool) {
    for i in 0..16i32 {
        let (x0, y0) = ((i * 29 + 3) % 128, (i * 13 + 7) % 64);
        let (x1, y1) = ((i * 53 + 90) % 128, (i * 41 + 11) % 64);
        if on {
            P::draw_line_optimized(
                Point2D::new(x0 as f32, y0 as f32),
                Point2D::new(x1 as f32, y1 as f32),
                |x, y| plot(fb, x, y),
            );
        } else {
            let _ = Line::new(
                embedded_graphics::geometry::Point::new(x0, y0),
                embedded_graphics::geometry::Point::new(x1, y1),
            )
            .into_styled(PrimitiveStyle::with_stroke(BinaryColor::On, 1))
            .draw(fb);
        }
    }
}

fn kernel_rect<P: PlatformOptimized>(_p: &P, fb: &mut FrameBuffer, on: bool) {
    for i in 0..8i32 {
        let (x, y) = ((i * 17 + 2) % 100, (i * 11 + 1) % 48);
        let (w, h) = (6 + i * 2, 4 + i);
        if on {
            P::fill_rect_optimized(
                Point2D::new(x as f32, y as f32),
                w as u32,
                h as u32,
                |x, y| plot(fb, x, y),
            );
        } else {
            let _ = Rectangle::new(
                embedded_graphics::geometry::Point::new(x, y),
                Size::new(w as u32, h as u32),
            )
            .into_styled(PrimitiveStyle::with_fill(BinaryColor::On))
            .draw(fb);
        }
    }
}

/// Runs scenario `st.scn` once. `Ok(Some(h))` replaces the frame checksum
/// with the fold of the kernel results.
fn dispatch(st: &State, fb: &mut FrameBuffer, vp: Rectangle) -> Result<Option<u32>, ()> {
    let p = get_platform();
    let o = st.on;
    let ok = |b: bool| if b { Ok(None) } else { Err(()) };
    match st.scn {
        0 => ok(draw_line(fb, vp)),
        1 => ok(draw_bars(fb, vp)),
        2 => ok(draw_pie(fb, vp)),
        3 if o[0] => Ok(Some(kernel(|x| get_platform_sqrt(&p, x), 0.5, 0.37))),
        3 => Ok(Some(kernel(Math::sqrt, 0.5, 0.37))),
        4 if o[1] => Ok(Some(kernel(|x| get_platform_sin(&p, x), -6.4, 0.05))),
        4 => Ok(Some(kernel(Math::sin, -6.4, 0.05))),
        5 if o[2] => Ok(Some(kernel(|x| get_platform_cos(&p, x), -6.4, 0.05))),
        5 => Ok(Some(kernel(Math::cos, -6.4, 0.05))),
        6 => {
            kernel_line(&p, fb, o[3]);
            Ok(None)
        }
        _ => {
            kernel_rect(&p, fb, o[4]);
            Ok(None)
        }
    }
}

fn get_platform_sqrt<P: PlatformOptimized>(_p: &P, x: f32) -> f32 {
    P::fast_sqrt(x)
}
fn get_platform_sin<P: PlatformOptimized>(_p: &P, x: f32) -> f32 {
    P::fast_sin(x)
}
fn get_platform_cos<P: PlatformOptimized>(_p: &P, x: f32) -> f32 {
    P::fast_cos(x)
}

/// Draws once and prints one `RUN` line; `false` if the draw failed.
fn run_once(st: &State, fb: &mut FrameBuffer, vp: Rectangle, i: u32) -> bool {
    fb.clear();
    paint_stack();
    let top = cortex_m::register::msp::read();
    let t0 = now();
    let r = dispatch(st, black_box(fb), vp);
    let t1 = now();
    let stack = stack_used(top);
    let Ok(h) = r else { return false };
    rprintln!(
        "RUN scn={} sqrt={} sin={} cos={} line={} rect={} i={} cycles={} stack={} fnv={:08x} lit={}",
        SCNS[st.scn],
        onoff(st.on[0]),
        onoff(st.on[1]),
        onoff(st.on[2]),
        onoff(st.on[3]),
        onoff(st.on[4]),
        i,
        t1 - t0,
        stack,
        h.unwrap_or_else(|| fb.fnv()),
        fb.lit()
    );
    true
}

fn parse_n(s: &str) -> Option<u32> {
    if s.is_empty() || s.len() > 4 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok().filter(|n| (1..=1000).contains(n))
}

fn list() {
    rprintln!("SCN line points=32");
    rprintln!("SCN bar bars=6 width=Fixed(12)");
    rprintln!("SCN pie slices=5 radius=28");
    rprintln!("SCN k_sqrt inputs=256 range=0.5..94");
    rprintln!("SCN k_sin inputs=256 range=-6.4..6.4");
    rprintln!("SCN k_cos inputs=256 range=-6.4..6.4");
    rprintln!("SCN k_line segments=16 frame=128x64");
    rprintln!("SCN k_rect rects=8 frame=128x64");
    for (n, d) in OPTS.iter().zip([
        "sqrt kernel: on=get_platform().fast_sqrt, off=Math::sqrt (micromath)",
        "sin kernel: on=get_platform().fast_sin, off=Math::sin (micromath)",
        "cos kernel: on=get_platform().fast_cos, off=Math::cos (micromath)",
        "line kernel: on=draw_line_optimized, off=embedded-graphics Line",
        "rect kernel: on=fill_rect_optimized, off=embedded-graphics Rectangle fill",
    ]) {
        rprintln!("OPT {} off|on default=off {}", n, d);
    }
}

fn command(line: &str, st: &mut State, fb: &mut FrameBuffer, vp: Rectangle) {
    let mut it = line.split(' ');
    let (cmd, a, b) = (it.next(), it.next(), it.next());
    if it.next().is_some() {
        rprintln!("ERR too many arguments");
        return;
    }
    match (cmd, a, b) {
        (Some("help"), None, None) => {
            rprintln!("help | list | scn <name> | opt <name> <off|on> | run <1..1000>");
            rprintln!("opt acts on the k_* scenarios only");
        }
        (Some("list"), None, None) => list(),
        (Some("scn"), Some(n), None) => match SCNS.iter().position(|s| *s == n) {
            Some(i) => {
                st.scn = i;
                rprintln!("OK scn={}", n);
            }
            None => {
                rprintln!("ERR unknown scenario");
            }
        },
        (Some("opt"), Some(n), Some(v)) => {
            let Some(i) = OPTS.iter().position(|s| *s == n) else {
                rprintln!("ERR unknown option");
                return;
            };
            match v {
                "on" | "off" => {
                    st.on[i] = v == "on";
                    rprintln!("OK opt {}={}", n, v);
                }
                _ => {
                    rprintln!("ERR bad value");
                }
            }
        }
        (Some("run"), Some(n), None) => match parse_n(n) {
            Some(n) => {
                for i in 0..n {
                    if !run_once(st, fb, vp, i) {
                        rprintln!("ERR draw failed");
                        return;
                    }
                }
                rprintln!("END n={}", n);
            }
            None => {
                rprintln!("ERR bad count");
            }
        },
        (Some("help" | "list" | "scn" | "opt" | "run"), ..) => {
            rprintln!("ERR bad arguments");
        }
        _ => {
            rprintln!("ERR unknown command");
        }
    }
}

type Series = StaticDataSeries<Point2D, 256>;

/// Builds the data and the chart and draws it: what an application does for
/// one frame. Kept out of line so that its stack is measured on its own.
#[inline(never)]
fn draw_line(fb: &mut FrameBuffer, viewport: Rectangle) -> bool {
    let mut data = Series::new();
    for i in 0..32u8 {
        let x = f32::from(i);
        let y = f32::from((i * 7) % 23) + x * 0.5;
        let _ = data.push(Point2D::new(x, y));
    }
    match LineChart::builder().line_color(BinaryColor::On).build() {
        Ok(chart) => chart
            .draw(black_box(&data), chart.config(), viewport, fb)
            .is_ok(),
        Err(_) => false,
    }
}

#[inline(never)]
fn draw_bars(fb: &mut FrameBuffer, viewport: Rectangle) -> bool {
    let mut data = Series::new();
    for (i, v) in [30.0f32, 50.0, 20.0, 60.0, 40.0, 55.0].iter().enumerate() {
        let _ = data.push(Point2D::new(i as f32, *v));
    }
    match BarChart::builder()
        .bar_width(BarWidth::Fixed(12))
        .colors(&[BinaryColor::On])
        .build()
    {
        Ok(chart) => chart
            .draw(black_box(&data), chart.config(), viewport, fb)
            .is_ok(),
        Err(_) => false,
    }
}

#[inline(never)]
fn draw_pie(fb: &mut FrameBuffer, viewport: Rectangle) -> bool {
    let mut data = Series::new();
    for (i, v) in [30.0f32, 25.0, 20.0, 15.0, 10.0].iter().enumerate() {
        let _ = data.push(Point2D::new(i as f32 + 1.0, *v));
    }
    match PieChart::builder()
        .radius(28)
        .colors(&[BinaryColor::On, BinaryColor::Off])
        .build()
    {
        Ok(chart) => chart
            .draw(black_box(&data), chart.config(), viewport, fb)
            .is_ok(),
        Err(_) => false,
    }
}

#[entry]
fn main() -> ! {
    let ch = rtt_init! {
        up: { 0: { size: 1024, mode: ChannelMode::BlockIfFull, name: "Terminal" } }
        down: { 0: { size: 64, name: "Terminal" } }
    };
    set_print_channel(ch.up.0);
    let mut down: DownChannel = ch.down.0;
    let mut cp = cortex_m::Peripherals::take().unwrap();
    cp.SYST.set_clock_source(SystClkSource::Core);
    cp.SYST.set_reload(RELOAD);
    cp.SYST.clear_current();
    cp.SYST.enable_interrupt();
    cp.SYST.enable_counter();

    static mut FB: FrameBuffer = FrameBuffer {
        bits: [0; W * H / 8],
    };
    // SAFETY: `main` runs once and is the only user of `FB`.
    let fb = unsafe { &mut *core::ptr::addr_of_mut!(FB) };
    let viewport = Rectangle::new(Point::zero(), Size::new(W as u32, H as u32));

    rprintln!("embedded-charts on FRDM-MCXA153, {}x{} 1bpp", W, H);
    rprintln!(
        "sizes series256={} line={} bar={} pie={} msp={:08x}",
        core::mem::size_of::<StaticDataSeries<Point2D, 256>>(),
        core::mem::size_of::<LineChart<BinaryColor>>(),
        core::mem::size_of::<BarChart<BinaryColor>>(),
        core::mem::size_of::<PieChart<BinaryColor>>(),
        cortex_m::register::msp::read()
    );

    let mut st = State {
        scn: 0,
        on: [false; 5],
    };
    // One-shot run of the three chart scenarios, as before.
    for s in 0..3 {
        st.scn = s;
        run_once(&st, fb, viewport, 0);
    }
    st.scn = 0;
    rprintln!("READY frdm-mcxa153");

    let mut buf = [0u8; LINE_MAX];
    let mut len = 0usize;
    let mut over = false;
    loop {
        let mut chunk = [0u8; 16];
        let n = down.read(&mut chunk);
        if n == 0 {
            cortex_m::asm::wfi();
            continue;
        }
        for &c in &chunk[..n] {
            match c {
                b'\r' => {}
                b'\n' => {
                    match core::str::from_utf8(&buf[..len]) {
                        _ if over => {
                            rprintln!("ERR line too long");
                        }
                        Ok(l) if l.is_ascii() => command(l, &mut st, fb, viewport),
                        _ => {
                            rprintln!("ERR not ascii");
                        }
                    }
                    len = 0;
                    over = false;
                }
                _ if len < LINE_MAX => {
                    buf[len] = c;
                    len += 1;
                }
                _ => over = true,
            }
        }
    }
}
