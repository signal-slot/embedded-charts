//! Measures embedded-charts on a real Cortex-M33 without an allocator.
//!
//! Charts are drawn into chart-bench's 128x64 one-bit frame buffer (the size
//! of an SSD1306 panel). Results go out over RTT up channel 0; commands come
//! in on RTT down channel 0 ("Terminal", 64 bytes), so one flash serves many
//! measurements. Flash and static RAM come from the ELF (`size`).
//!
//! Boot output: two information lines, the three chart scenarios once
//! (MEASURING.md `RUN scn=... i=0` lines), chart-bench's banner
//! `READY board=frdm-mcxa153 backend=<backend>`, then `READY frdm-mcxa153`.
//!
//! # Two protocols on one line reader
//!
//! Every received byte goes to chart-bench's [`LineBuffer`] (what
//! `chart_bench::handle_byte` does); each complete line is then dispatched by
//! [`dispatch`] on its first two space-separated tokens:
//!
//! | Line | Goes to | Output |
//! |---|---|---|
//! | `scn <name>`, `opt <name> <off\|on>` | MEASURING.md | `OK ...` or `ERR ...`, then `END` |
//! | `run <n>` (second token without `=`) | MEASURING.md | `RUN scn=...` lines, then `END n=<n>` (or `ERR ...`, `END`) |
//! | `help`, `list` | both, MEASURING.md first | its lines, then chart-bench's `INFO`/`SCENARIO` lines and `END` |
//! | anything else (`std`, `run kind=...`, unknown) | chart-bench | `RUN board=...` / `ERR ...` lines, then `END` |
//! | empty line | chart-bench | nothing |
//!
//! So every non-empty command ends with a line starting with `END`, and the
//! lines each protocol documents are unchanged; the two kinds of `RUN` line
//! differ in their first field (`scn=` versus `board=`). A line longer than
//! 80 bytes answers `ERR line too long`, `END`.
//!
//! The MEASURING.md switches (`opt`) act on the kernel scenarios only
//! (`src/platform` versus the generic code path): no chart calls the platform
//! module or `render/optimized.rs`.
//!
//! Cycles are core clock cycles from the DWT cycle counter (SysTick with
//! counted wraps if the core has none); stack bytes come from painting the
//! free stack before a draw and scanning it afterwards. Nothing here uses
//! `core::fmt`: numbers are written by hand.
#![no_std]
#![no_main]

#[cfg(feature = "shield")]
mod shield;

use chart_bench::{
    draw_scenario, run_command, write_banner, write_line_too_long, FrameBuffer, LineBuffer, Probe,
    Push, Sink, TimeUnit, FRDM_MCXA153,
};
use core::hint::black_box;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use cortex_m::peripheral::{syst::SystClkSource, DWT};
use cortex_m_rt::{entry, exception};
use embedded_charts::math::Math;
use embedded_charts::platform::{get_platform, PlatformOptimized};
use embedded_charts::prelude::*;
use embedded_graphics::prelude::Primitive;
use embedded_graphics::primitives::{Line, PrimitiveStyle};
use embedded_graphics::{
    draw_target::DrawTarget, geometry::Size, pixelcolor::BinaryColor, primitives::Rectangle, Pixel,
};
use rtt_target::{rtt_init, ChannelMode, DownChannel, UpChannel};

const RELOAD: u32 = 0x00FF_FFFF;
const PAINT: u32 = 0xA5A5_A5A5;

/// SysTick wraps, used only when the core has no DWT cycle counter.
static WRAPS: AtomicU32 = AtomicU32::new(0);
/// The DWT cycle counter runs.
static DWT_CLOCK: AtomicBool = AtomicBool::new(false);

#[exception]
fn SysTick() {
    WRAPS.fetch_add(1, Ordering::Relaxed);
}

/// RTT up channel 0, as a chart-bench sink.
struct Out(UpChannel);

impl Sink for Out {
    fn write(&mut self, bytes: &[u8]) {
        self.0.write(bytes);
    }
}

/// Up channel 0 for the fault handlers, which never return to `main`.
fn fault_out() -> Option<Out> {
    // SAFETY: called only from the panic and HardFault handlers, after
    // `rtt_init!`; `main` does not run again afterwards.
    unsafe { UpChannel::conjure(0) }.map(Out)
}

fn dec<S: Sink + ?Sized>(s: &mut S, mut v: u64) {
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
    s.write(&buf[i..]);
}

fn hex8<S: Sink + ?Sized>(s: &mut S, v: u32) {
    let mut buf = [0u8; 8];
    for (i, b) in buf.iter_mut().enumerate() {
        *b = b"0123456789abcdef"[((v >> (28 - 4 * i)) & 0xF) as usize];
    }
    s.write(&buf);
}

#[exception]
unsafe fn HardFault(ef: &cortex_m_rt::ExceptionFrame) -> ! {
    let cfsr = (0xE000_ED28 as *const u32).read_volatile();
    let bfar = (0xE000_ED38 as *const u32).read_volatile();
    if let Some(mut o) = fault_out() {
        o.write(b"HARDFAULT pc=");
        hex8(&mut o, ef.pc());
        o.write(b" lr=");
        hex8(&mut o, ef.lr());
        o.write(b" cfsr=");
        hex8(&mut o, cfsr);
        o.write(b" bfar=");
        hex8(&mut o, bfar);
        o.write(b" frame=");
        hex8(&mut o, ef as *const _ as u32);
        o.write(b"\n");
    }
    loop {
        cortex_m::asm::nop();
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    cortex_m::interrupt::disable();
    if let Some(mut o) = fault_out() {
        o.write(b"PANIC\n");
    }
    loop {
        cortex_m::asm::nop();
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

/// A time stamp in core clock cycles.
fn now() -> u64 {
    if DWT_CLOCK.load(Ordering::Relaxed) {
        return u64::from(DWT::cycle_count());
    }
    loop {
        let w0 = WRAPS.load(Ordering::Relaxed);
        let v = cortex_m::peripheral::SYST::get_current();
        let w1 = WRAPS.load(Ordering::Relaxed);
        if w0 == w1 {
            return u64::from(w0) * u64::from(RELOAD + 1) + u64::from(RELOAD - v);
        }
    }
}

/// Cycles since the stamp `t0`. The DWT counter is 32 bits wide and wraps
/// (after about 44 s at 96 MHz); one draw is far shorter.
fn since(t0: u64) -> u64 {
    let t1 = now();
    if DWT_CLOCK.load(Ordering::Relaxed) {
        u64::from((t1 as u32).wrapping_sub(t0 as u32))
    } else {
        t1 - t0
    }
}

/// Cycles and stack for chart-bench.
struct Board {
    t0: u64,
    top: u32,
}

impl Probe for Board {
    const TIME: TimeUnit = TimeUnit::Cycles;

    #[inline(always)]
    fn start(&mut self) {
        self.t0 = now();
    }

    #[inline(always)]
    fn stop(&mut self) -> u64 {
        since(self.t0)
    }

    #[inline(always)]
    fn stack_begin(&mut self) {
        paint_stack();
        self.top = cortex_m::register::msp::read();
    }

    #[inline(always)]
    fn stack_end(&mut self) -> Option<u32> {
        Some(stack_used(self.top))
    }
}

// ---------------------------------------------------------------------------
// The MEASURING.md protocol: help, list, scn, opt, run <n>.

const SCNS: [&str; 8] = [
    "line", "bar", "pie", "k_sqrt", "k_sin", "k_cos", "k_line", "k_rect",
];
const OPTS: [&str; 5] = ["sqrt", "sin", "cos", "line", "rect"];

struct State {
    scn: usize,
    /// `true`: use `get_platform()`; `false`: the generic path.
    on: [bool; 5],
}

fn onoff(b: bool) -> &'static [u8] {
    if b {
        b"on"
    } else {
        b"off"
    }
}

const FNV0: u32 = 0x811C_9DC5;

fn fold(h: u32, v: u32) -> u32 {
    let mut h = h;
    for b in v.to_le_bytes() {
        h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
    }
    h
}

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

fn platform_sqrt<P: PlatformOptimized>(_p: &P, x: f32) -> f32 {
    P::fast_sqrt(x)
}
fn platform_sin<P: PlatformOptimized>(_p: &P, x: f32) -> f32 {
    P::fast_sin(x)
}
fn platform_cos<P: PlatformOptimized>(_p: &P, x: f32) -> f32 {
    P::fast_cos(x)
}

/// Runs scenario `st.scn` once. `Ok(Some(h))` replaces the frame checksum
/// with the fold of the kernel results. The chart scenarios are chart-bench's
/// standard FRDM set (line 32 points, bar 6 bars `Fixed(12)`, pie 5 slices
/// radius 28, full frame): the same data and charts as before the port.
fn measuring_draw(st: &State, fb: &mut FrameBuffer) -> Result<Option<u32>, ()> {
    let p = get_platform();
    let o = st.on;
    let ok = |b: bool| if b { Ok(None) } else { Err(()) };
    match st.scn {
        s @ 0..=2 => ok(draw_scenario(&FRDM_MCXA153, &FRDM_MCXA153.standard[s], fb)),
        3 if o[0] => Ok(Some(kernel(|x| platform_sqrt(&p, x), 0.5, 0.37))),
        3 => Ok(Some(kernel(Math::sqrt, 0.5, 0.37))),
        4 if o[1] => Ok(Some(kernel(|x| platform_sin(&p, x), -6.4, 0.05))),
        4 => Ok(Some(kernel(Math::sin, -6.4, 0.05))),
        5 if o[2] => Ok(Some(kernel(|x| platform_cos(&p, x), -6.4, 0.05))),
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

/// Draws once and prints one MEASURING.md `RUN` line; `false` if the draw
/// failed.
fn run_once(st: &State, fb: &mut FrameBuffer, i: u32, out: &mut Out) -> bool {
    fb.clear_all();
    paint_stack();
    let top = cortex_m::register::msp::read();
    let t0 = now();
    let r = measuring_draw(st, black_box(fb));
    let cycles = since(t0);
    let stack = stack_used(top);
    let Ok(h) = r else { return false };
    out.write(b"RUN scn=");
    out.write(SCNS[st.scn].as_bytes());
    for (name, on) in OPTS.iter().zip(st.on) {
        out.write(b" ");
        out.write(name.as_bytes());
        out.write(b"=");
        out.write(onoff(on));
    }
    out.write(b" i=");
    dec(out, u64::from(i));
    out.write(b" cycles=");
    dec(out, cycles);
    out.write(b" stack=");
    dec(out, u64::from(stack));
    out.write(b" fnv=");
    hex8(out, h.unwrap_or_else(|| fb.fnv()));
    out.write(b" lit=");
    dec(out, u64::from(fb.lit()));
    out.write(b"\n");
    true
}

/// `1..=1000`, digits only.
fn parse_n(s: &[u8]) -> Option<u32> {
    if s.is_empty() || s.len() > 4 || !s.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let n = s.iter().fold(0u32, |a, &d| a * 10 + u32::from(d - b'0'));
    (1..=1000).contains(&n).then_some(n)
}

fn measuring_list(out: &mut Out) {
    out.write(
        b"SCN line points=32\n\
          SCN bar bars=6 width=Fixed(12)\n\
          SCN pie slices=5 radius=28\n\
          SCN k_sqrt inputs=256 range=0.5..94\n\
          SCN k_sin inputs=256 range=-6.4..6.4\n\
          SCN k_cos inputs=256 range=-6.4..6.4\n\
          SCN k_line segments=16 frame=128x64\n\
          SCN k_rect rects=8 frame=128x64\n\
          OPT sqrt off|on default=off sqrt kernel: on=get_platform().fast_sqrt, off=Math::sqrt (micromath)\n\
          OPT sin off|on default=off sin kernel: on=get_platform().fast_sin, off=Math::sin (micromath)\n\
          OPT cos off|on default=off cos kernel: on=get_platform().fast_cos, off=Math::cos (micromath)\n\
          OPT line off|on default=off line kernel: on=draw_line_optimized, off=embedded-graphics Line\n\
          OPT rect off|on default=off rect kernel: on=fill_rect_optimized, off=embedded-graphics Rectangle fill\n",
    );
}

/// One MEASURING.md command, split on single spaces as before the port.
/// Returns `true` if it wrote its own end line (`END n=<n>`).
fn measuring_command(line: &[u8], st: &mut State, fb: &mut FrameBuffer, out: &mut Out) -> bool {
    let mut it = line.split(|&b| b == b' ');
    let (cmd, a, b) = (it.next(), it.next(), it.next());
    if it.next().is_some() {
        out.write(b"ERR too many arguments\n");
        return false;
    }
    match (cmd, a, b) {
        (Some(b"help"), None, None) => {
            out.write(
                b"help | list | scn <name> | opt <name> <off|on> | run <1..1000>\n\
                  opt acts on the k_* scenarios only\n",
            );
        }
        (Some(b"list"), None, None) => measuring_list(out),
        (Some(b"scn"), Some(n), None) => match SCNS.iter().position(|s| s.as_bytes() == n) {
            Some(i) => {
                st.scn = i;
                out.write(b"OK scn=");
                out.write(n);
                out.write(b"\n");
            }
            None => out.write(b"ERR unknown scenario\n"),
        },
        (Some(b"opt"), Some(n), Some(v)) => {
            let Some(i) = OPTS.iter().position(|s| s.as_bytes() == n) else {
                out.write(b"ERR unknown option\n");
                return false;
            };
            match v {
                b"on" | b"off" => {
                    st.on[i] = v == b"on";
                    out.write(b"OK opt ");
                    out.write(n);
                    out.write(b"=");
                    out.write(v);
                    out.write(b"\n");
                }
                _ => out.write(b"ERR bad value\n"),
            }
        }
        (Some(b"run"), Some(n), None) => match parse_n(n) {
            Some(n) => {
                for i in 0..n {
                    if !run_once(st, fb, i, out) {
                        out.write(b"ERR draw failed\n");
                        return false;
                    }
                }
                out.write(b"END n=");
                dec(out, u64::from(n));
                out.write(b"\n");
                return true;
            }
            None => out.write(b"ERR bad count\n"),
        },
        (Some(b"help" | b"list" | b"scn" | b"opt" | b"run"), ..) => {
            out.write(b"ERR bad arguments\n");
        }
        _ => out.write(b"ERR unknown command\n"),
    }
    false
}

// ---------------------------------------------------------------------------
// Dispatch between the two protocols (see the table at the top).

/// Runs one complete command line (without CR/LF).
fn dispatch(line: &[u8], st: &mut State, fb: &mut FrameBuffer, probe: &mut Board, out: &mut Out) {
    let mut tokens = line.split(|&b| b == b' ').filter(|t| !t.is_empty());
    let first = tokens.next().unwrap_or(b"");
    let second = tokens.next();
    match first {
        b"scn" | b"opt" => {
            measuring_command(line, st, fb, out);
            out.write(b"END\n");
        }
        b"run" if second.is_some_and(|t| !t.contains(&b'=')) => {
            if !measuring_command(line, st, fb, out) {
                out.write(b"END\n");
            }
        }
        b"help" | b"list" => {
            measuring_command(line, st, fb, out);
            run_command(line, &FRDM_MCXA153, fb, probe, out);
        }
        _ => run_command(line, &FRDM_MCXA153, fb, probe, out),
    }
}

#[entry]
fn main() -> ! {
    let ch = rtt_init! {
        up: { 0: { size: 1024, mode: ChannelMode::BlockIfFull, name: "Terminal" } }
        down: { 0: { size: 64, name: "Terminal" } }
    };
    let mut out = Out(ch.up.0);
    let mut down: DownChannel = ch.down.0;

    let mut cp = cortex_m::Peripherals::take().unwrap();
    cp.DCB.enable_trace();
    cp.DWT.enable_cycle_counter();
    if DWT::has_cycle_counter() && DWT::cycle_counter_enabled() {
        DWT_CLOCK.store(true, Ordering::Relaxed);
    } else {
        cp.SYST.set_clock_source(SystClkSource::Core);
        cp.SYST.set_reload(RELOAD);
        cp.SYST.clear_current();
        cp.SYST.enable_interrupt();
        cp.SYST.enable_counter();
    }

    static mut FB: FrameBuffer = FrameBuffer::new();
    // SAFETY: `main` runs once and is the only user of `FB`.
    let fb = unsafe { &mut *core::ptr::addr_of_mut!(FB) };

    out.write(b"embedded-charts on FRDM-MCXA153, 128x64 1bpp, clock=");
    out.write(if DWT_CLOCK.load(Ordering::Relaxed) {
        b"dwt\n"
    } else {
        b"systick\n"
    });
    out.write(b"sizes series256=");
    dec(
        &mut out,
        core::mem::size_of::<StaticDataSeries<Point2D, 256>>() as u64,
    );
    out.write(b" line=");
    dec(
        &mut out,
        core::mem::size_of::<LineChart<BinaryColor>>() as u64,
    );
    out.write(b" bar=");
    dec(
        &mut out,
        core::mem::size_of::<BarChart<BinaryColor>>() as u64,
    );
    out.write(b" pie=");
    dec(
        &mut out,
        core::mem::size_of::<PieChart<BinaryColor>>() as u64,
    );
    out.write(b" msp=");
    hex8(&mut out, cortex_m::register::msp::read());
    out.write(b"\n");

    let mut st = State {
        scn: 0,
        on: [false; 5],
    };
    // One-shot run of the three chart scenarios, as before the command port.
    for s in 0..3 {
        st.scn = s;
        run_once(&st, fb, 0, &mut out);
    }
    st.scn = 0;
    #[cfg(feature = "shield")]
    shield::draw_test_frame(&mut shield::init());
    write_banner(FRDM_MCXA153.board, &mut out);
    out.write(b"READY frdm-mcxa153\n");

    let mut probe = Board { t0: 0, top: 0 };
    let mut lines = LineBuffer::new();
    loop {
        let mut chunk = [0u8; 16];
        let n = down.read(&mut chunk);
        if n == 0 {
            // Busy polling: RTT input raises no interrupt, so `wfi` could
            // sleep for good when no SysTick runs.
            core::hint::spin_loop();
            continue;
        }
        for &c in &chunk[..n] {
            // chart_bench::handle_byte, with `dispatch` in place of
            // `run_command`.
            match lines.push(c) {
                Push::Pending => {}
                Push::Line(line) => dispatch(line, &mut st, fb, &mut probe, &mut out),
                Push::TooLong => write_line_too_long(&mut out),
            }
        }
    }
}
