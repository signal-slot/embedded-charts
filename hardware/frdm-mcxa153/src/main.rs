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
//! `help`, `list`, `scn <name>`, `opt <name> <off|on>`, `run <1..1000>`. One
//! flash then serves many measurements. The `opt` switches act on the kernel
//! scenarios only (`src/platform` versus the generic code path): no chart
//! calls the platform module or `render/optimized.rs`.
//!
//! Output is written with a few byte-level helpers instead of `core::fmt`:
//! that keeps the image under the 28 KiB flash budget (flashing over USB/IP
//! runs at about 21 KiB in 208 s).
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
use rtt_target::{rtt_init, ChannelMode, DownChannel, UpChannel};

const W: usize = 128;
const H: usize = 64;
const RELOAD: u32 = 0x00FF_FFFF;
/// Longest accepted command line, without the line end.
const LINE_MAX: usize = 64;
const PAINT: u32 = 0xA5A5_A5A5;

static WRAPS: AtomicU32 = AtomicU32::new(0);

// ---- Output: RTT up channel 0, no core::fmt -------------------------------

/// Writes raw bytes to RTT up channel 0 (blocks while the host is behind).
#[inline(never)]
fn out(b: &[u8]) {
    // SAFETY: `rtt_init!` has run before the first call (main does it first;
    // the fault handlers only run after main started). Only one writer is
    // alive at a time: everything runs in thread mode except HardFault and
    // the panic handler, which never return.
    if let Some(mut up) = unsafe { UpChannel::conjure(0) } {
        up.write(b);
    }
}

fn s(t: &str) {
    out(t.as_bytes());
}

/// Decimal, by subtracting powers of ten: no 64-bit division helper.
#[inline(never)]
fn dec(mut v: u64) {
    let mut buf = [0u8; 20];
    let mut n = 0;
    let mut p: u64 = 10_000_000_000_000_000_000;
    loop {
        let mut d = b'0';
        while v >= p {
            v -= p;
            d += 1;
        }
        if n > 0 || d != b'0' || p == 1 {
            buf[n] = d;
            n += 1;
        }
        if p == 1 {
            break;
        }
        // The next lower power of ten, without dividing.
        let mut q = 1;
        while q * 10 < p {
            q *= 10;
        }
        p = q;
    }
    out(&buf[..n]);
}

/// Eight lower-case hex digits.
#[inline(never)]
fn hex(v: u32) {
    let mut buf = [0u8; 8];
    for (i, b) in buf.iter_mut().enumerate() {
        let d = ((v >> (28 - 4 * i)) & 0xF) as u8;
        *b = if d < 10 { b'0' + d } else { b'a' + d - 10 };
    }
    out(&buf);
}

/// ` key=` followed by a decimal value.
#[inline(never)]
fn kv(k: &str, v: u64) {
    s(k);
    dec(v);
}

fn nl() {
    out(b"\n");
}

#[inline(never)]
fn line(t: &str) {
    s(t);
    nl();
}

extern "C" {
    fn DefaultHandler();
}

/// The device interrupt part of the vector table: one entry instead of the
/// generic 480 (cortex-m-rt "device" feature). `main` masks every NVIC line
/// before anything else, so no device interrupt can index past it.
#[link_section = ".vector_table.interrupts"]
#[no_mangle]
static __INTERRUPTS: [unsafe extern "C" fn(); 1] = [DefaultHandler];

#[exception]
fn SysTick() {
    WRAPS.fetch_add(1, Ordering::Relaxed);
}

#[exception]
unsafe fn HardFault(ef: &cortex_m_rt::ExceptionFrame) -> ! {
    let cfsr = (0xE000_ED28 as *const u32).read_volatile();
    let bfar = (0xE000_ED38 as *const u32).read_volatile();
    for (k, v) in [
        ("HARDFAULT pc=", ef.pc()),
        (" lr=", ef.lr()),
        (" cfsr=", cfsr),
        (" bfar=", bfar),
        (" frame=", ef as *const _ as u32),
    ] {
        s(k);
        hex(v);
    }
    nl();
    loop {
        cortex_m::asm::nop();
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    line("PANIC");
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
        let mut h: u32 = FNV0;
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
            plot_c(self, p.x, p.y, c.is_on());
        }
        Ok(())
    }
}

#[inline(never)]
fn plot_c(fb: &mut FrameBuffer, x: i32, y: i32, on: bool) {
    if x >= 0 && y >= 0 && (x as usize) < W && (y as usize) < H {
        let i = y as usize * W + x as usize;
        let mask = 1u8 << (i % 8);
        if on {
            fb.bits[i / 8] |= mask;
        } else {
            fb.bits[i / 8] &= !mask;
        }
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

/// Scenario names and their `list` description.
const SCNS: [(&str, &str); 8] = [
    ("line", "points=32"),
    ("bar", "bars=6 width=Fixed(12)"),
    ("pie", "slices=5 radius=28"),
    ("k_sqrt", "n=256"),
    ("k_sin", "n=256"),
    ("k_cos", "n=256"),
    ("k_line", "n=16"),
    ("k_rect", "n=8"),
];
/// Switch names and what `on` selects (`off` is the generic path).
const OPTS: [(&str, &str); 5] = [
    ("sqrt", "fast_sqrt"),
    ("sin", "fast_sin"),
    ("cos", "fast_cos"),
    ("line", "draw_line_optimized"),
    ("rect", "fill_rect_optimized"),
];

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

const FNV0: u32 = 0x811C_9DC5;

/// 256 fixed inputs per float kernel, folded through `f`.
#[inline(never)]
fn kernel(f: fn(f32) -> f32, base: f32, step: f32) -> u32 {
    let mut h = FNV0;
    for i in 0..256u32 {
        let x = black_box(base + i as f32 * step);
        for b in black_box(f(x)).to_bits().to_le_bytes() {
            h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
        }
    }
    h
}

fn plot(fb: &mut FrameBuffer, x: i32, y: i32) {
    plot_c(fb, x, y, true);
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

/// The float kernel of scenario `scn` (3..=5): the platform's fast path when
/// `on`, `Math` (micromath) otherwise. Also returns the input base and step.
fn float_kernel<P: PlatformOptimized>(_p: &P, scn: usize, on: bool) -> (fn(f32) -> f32, f32) {
    match (scn, on) {
        (3, true) => (P::fast_sqrt, 0.5),
        (3, false) => (Math::sqrt, 0.5),
        (4, true) => (P::fast_sin, -6.4),
        (4, false) => (Math::sin, -6.4),
        (_, true) => (P::fast_cos, -6.4),
        (_, false) => (Math::cos, -6.4),
    }
}

/// Runs scenario `st.scn` once. `Ok(Some(h))` replaces the frame checksum
/// with the fold of the kernel results.
#[inline(never)]
fn dispatch(st: &State, fb: &mut FrameBuffer, vp: Rectangle) -> Result<Option<u32>, ()> {
    let p = get_platform();
    let o = st.on;
    let ok = |b: bool| if b { Ok(None) } else { Err(()) };
    match st.scn {
        0 => ok(draw_line(fb, vp)),
        1 => ok(draw_bars(fb, vp)),
        2 => ok(draw_pie(fb, vp)),
        k @ 3..=5 => {
            let (f, base) = float_kernel(&p, k, o[k - 3]);
            let step = if k == 3 { 0.37 } else { 0.05 };
            Ok(Some(kernel(f, base, step)))
        }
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

/// Draws once and prints one `RUN` line; `false` if the draw failed.
#[inline(never)]
fn run_once(st: &State, fb: &mut FrameBuffer, vp: Rectangle, i: u32) -> bool {
    fb.clear();
    paint_stack();
    let top = cortex_m::register::msp::read();
    let t0 = now();
    let r = dispatch(st, black_box(fb), vp);
    let t1 = now();
    let stack = stack_used(top);
    let Ok(h) = r else { return false };
    s("RUN scn=");
    s(SCNS[st.scn].0);
    for (k, (name, _)) in OPTS.iter().enumerate() {
        s(" ");
        s(name);
        s("=");
        s(onoff(st.on[k]));
    }
    kv(" i=", u64::from(i));
    kv(" cycles=", t1 - t0);
    kv(" stack=", u64::from(stack));
    s(" fnv=");
    hex(h.unwrap_or_else(|| fb.fnv()));
    kv(" lit=", u64::from(fb.lit()));
    nl();
    true
}

/// `1..=1000`, decimal digits only.
fn parse_n(t: &[u8]) -> Option<u32> {
    if t.is_empty() || t.len() > 4 {
        return None;
    }
    let mut n = 0u32;
    for &b in t {
        if !b.is_ascii_digit() {
            return None;
        }
        n = n * 10 + u32::from(b - b'0');
    }
    (1..=1000).contains(&n).then_some(n)
}

#[inline(never)]
fn list() {
    for (n, d) in SCNS {
        s("SCN ");
        s(n);
        s(" ");
        line(d);
    }
    for (n, d) in OPTS {
        s("OPT ");
        s(n);
        s(" off|on default=off on=");
        line(d);
    }
}

fn find<const N: usize>(tab: &[(&str, &str); N], t: &[u8]) -> Option<usize> {
    tab.iter().position(|(n, _)| n.as_bytes() == t)
}

#[inline(never)]
fn err(t: &str) {
    s("ERR ");
    line(t);
}

#[inline(never)]
fn command(cmdline: &[u8], st: &mut State, fb: &mut FrameBuffer, vp: Rectangle) {
    let mut w: [&[u8]; 4] = [&[]; 4];
    let mut n = 0;
    for t in cmdline.split(|&c| c == b' ') {
        if n == w.len() {
            return err("too many arguments");
        }
        w[n] = t;
        n += 1;
    }
    let (a, b) = (w[1], w[2]);
    match (w[0], n) {
        (b"help", 1) => {
            line("help | list | scn <name> | opt <name> <off|on> | run <1..1000>");
            line("opt acts on the k_* scenarios only");
        }
        (b"list", 1) => list(),
        (b"scn", 2) => match find(&SCNS, a) {
            Some(i) => {
                st.scn = i;
                s("OK scn=");
                line(SCNS[i].0);
            }
            None => err("unknown scenario"),
        },
        (b"opt", 3) => {
            let Some(i) = find(&OPTS, a) else {
                return err("unknown option");
            };
            let v = match b {
                b"on" => true,
                b"off" => false,
                _ => return err("bad value"),
            };
            st.on[i] = v;
            s("OK opt ");
            s(OPTS[i].0);
            s("=");
            line(onoff(v));
        }
        (b"run", 2) => match parse_n(a) {
            Some(n) => {
                for i in 0..n {
                    if !run_once(st, fb, vp, i) {
                        return err("draw failed");
                    }
                }
                kv("END n=", u64::from(n));
                nl();
            }
            None => err("bad count"),
        },
        (b"help" | b"list" | b"scn" | b"opt" | b"run", _) => err("bad arguments"),
        _ => err("unknown command"),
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
    // Output goes through `out`, which conjures up channel 0 per write.
    let _: UpChannel = ch.up.0;
    let mut down: DownChannel = ch.down.0;
    let mut cp = cortex_m::Peripherals::take().unwrap();
    // Mask every device interrupt the boot ROM may have left enabled: the
    // vector table has no entries for them (see `__INTERRUPTS`).
    for icer in cp.NVIC.icer.iter() {
        // SAFETY: writing ones to ICER only disables interrupt lines.
        unsafe { icer.write(u32::MAX) };
    }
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

    line("embedded-charts on FRDM-MCXA153, 128x64 1bpp");
    kv(
        "sizes series256=",
        core::mem::size_of::<StaticDataSeries<Point2D, 256>>() as u64,
    );
    kv(
        " line=",
        core::mem::size_of::<LineChart<BinaryColor>>() as u64,
    );
    kv(
        " bar=",
        core::mem::size_of::<BarChart<BinaryColor>>() as u64,
    );
    kv(
        " pie=",
        core::mem::size_of::<PieChart<BinaryColor>>() as u64,
    );
    s(" msp=");
    hex(cortex_m::register::msp::read());
    nl();

    let mut st = State {
        scn: 0,
        on: [false; 5],
    };
    // One-shot run of the three chart scenarios, as before.
    for scn in 0..3 {
        st.scn = scn;
        run_once(&st, fb, viewport, 0);
    }
    st.scn = 0;
    line("READY frdm-mcxa153");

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
                    let l = &buf[..len];
                    if over {
                        err("line too long");
                    } else if l.is_ascii() {
                        command(l, &mut st, fb, viewport);
                    } else {
                        err("not ascii");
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
