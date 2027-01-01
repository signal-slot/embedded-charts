//! Measures embedded-charts on a real Cortex-M33 without an allocator.
//!
//! Charts are drawn into chart-bench's 128x64 one-bit frame buffer (the size
//! of an SSD1306 panel). Results go out over RTT up channel 0; commands come
//! in on RTT down channel 0 ("Terminal", 128 bytes), so one flash serves many
//! measurements. Flash and static RAM come from the ELF (`size`); the
//! release image must stay within 28 KiB of text+data (see
//! `.cargo/config.toml` and `[profile.release]`), so reply strings are short.
//!
//! Boot output, in this order and nothing else: the clock line
//! (`embedded-charts FRDM-MCXA153 128x64 1bpp clock=<dwt|systick> msp=<hex>`),
//! chart-bench's `READY board=frdm-mcxa153 backend=<backend>`, then `READY
//! frdm-mcxa153`. No scenario runs before `READY`, so every `RUN` line comes
//! from a command. The 128-byte down channel holds 80 bytes plus newline.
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
    draw_scenario, run_command, write_banner, write_dec, write_hex8 as hex8, write_line_too_long,
    FrameBuffer, HashTarget, LineBuffer, Probe, Push, Sink, TimeUnit, FRDM_MCXA153,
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

extern "C" {
    fn DefaultHandler();
}

/// The device interrupt part of the vector table: one entry instead of the
/// generic 480 (cortex-m-rt "device" feature), which saves 1.9 KiB of flash.
/// The first thing `main` does is mask every NVIC line, so from then on no
/// device interrupt can index past this table. Between reset and that point
/// only an interrupt the boot ROM left enabled could be taken.
#[link_section = ".vector_table.interrupts"]
#[no_mangle]
static __INTERRUPTS: [unsafe extern "C" fn(); 1] = [DefaultHandler];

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

fn dec<S: Sink + ?Sized>(s: &mut S, v: u32) {
    write_dec(s, u64::from(v));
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

/// A time stamp in core clock cycles, modulo 2^32.
fn now() -> u32 {
    if DWT_CLOCK.load(Ordering::Relaxed) {
        return DWT::cycle_count();
    }
    // With interrupts off the handler cannot run between the reads; a wrap it
    // has not counted yet shows as pending. The count is 0 when the wrap is
    // signalled, so a period runs 0, RELOAD, .., 1.
    cortex_m::interrupt::free(|_| {
        let mut w = WRAPS.load(Ordering::Relaxed);
        let mut v = cortex_m::peripheral::SYST::get_current();
        if cortex_m::peripheral::SCB::is_pendst_pending() {
            v = cortex_m::peripheral::SYST::get_current();
            w += 1;
        }
        (w << 24).wrapping_add(v.wrapping_neg() & RELOAD)
    })
}

/// Cycles since the stamp `t0`. Both clocks count 32 bits and wrap (after
/// about 44 s at 96 MHz); one draw is far shorter. 32-bit arithmetic keeps
/// the 64-bit division routines out of the image.
fn since(t0: u32) -> u32 {
    now().wrapping_sub(t0)
}

/// Cycles and stack for chart-bench.
struct Board {
    t0: u32,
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
        u64::from(since(self.t0))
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
// The MEASURING.md protocol: help, list, scn <name>, opt <name> <off|on>,
// run <n>. The strings are kept short: the image must stay within 28 KiB.

const SCNS: [&str; 8] = [
    "line", "bar", "pie", "k_sqrt", "k_sin", "k_cos", "k_line", "k_rect",
];
const OPTS: [&str; 5] = ["sqrt", "sin", "cos", "line", "rect"];

struct State {
    scn: usize,
    /// `true`: use `get_platform()`; `false`: the generic path.
    on: [bool; 5],
}

/// A float kernel: `Math::sqrt`, `Math::sin`, `Math::cos` or a platform one.
type Kernel = fn(f32) -> f32;

const FNV0: u32 = 0x811C_9DC5;

/// 256 fixed inputs per float kernel, each result folded into an FNV-1a hash
/// (little-endian bytes of its bits). One body for all six float kernels:
/// `f` is a function pointer, not a generic.
#[inline(never)]
fn kernel(f: Kernel, base: f32, step: f32) -> u32 {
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
    let _ = fb.draw_iter(core::iter::once(Pixel(Point::new(x, y), BinaryColor::On)));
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
            let _ = Line::new(Point::new(x0, y0), Point::new(x1, y1))
                .into_styled(PrimitiveStyle::with_stroke(BinaryColor::On, 1))
                .draw(fb);
        }
    }
}

fn kernel_rect<P: PlatformOptimized>(_p: &P, fb: &mut FrameBuffer, on: bool) {
    for i in 0..8i32 {
        let (x, y) = ((i * 17 + 2) % 100, (i * 11 + 1) % 48);
        let (w, h) = ((6 + i * 2) as u32, (4 + i) as u32);
        if on {
            P::fill_rect_optimized(Point2D::new(x as f32, y as f32), w, h, |x, y| {
                plot(fb, x, y)
            });
        } else {
            let _ = Rectangle::new(Point::new(x, y), Size::new(w, h))
                .into_styled(PrimitiveStyle::with_fill(BinaryColor::On))
                .draw(fb);
        }
    }
}

/// `get_platform()`'s fast_sqrt, fast_sin and fast_cos as function pointers
/// (its type is opaque).
fn platform_kernels<P: PlatformOptimized>(_p: &P) -> [Kernel; 3] {
    [P::fast_sqrt, P::fast_sin, P::fast_cos]
}

/// Runs scenario `st.scn` once. `Ok(Some(h))` replaces the frame checksum
/// with the fold of the kernel results. The chart scenarios are chart-bench's
/// standard FRDM set (line 32 points, bar 6 bars `Fixed(12)`, pie 5 slices
/// radius 28, full frame).
fn measuring_draw(st: &State, fb: &mut FrameBuffer) -> Result<Option<u32>, ()> {
    let p = get_platform();
    let o = st.on;
    // (on, off, base, step) of the float kernels k_sqrt, k_sin, k_cos.
    let on = platform_kernels(&p);
    let k: [(Kernel, f32, f32); 3] = [
        (Math::sqrt, 0.5, 0.37),
        (Math::sin, -6.4, 0.05),
        (Math::cos, -6.4, 0.05),
    ];
    match st.scn {
        s @ 0..=2 => {
            // Through a non-hashing `HashTarget`, the target type chart-bench's
            // `run_command` draws into, so the chart code is linked once.
            if draw_scenario(
                &FRDM_MCXA153,
                &FRDM_MCXA153.standard[s],
                &mut HashTarget::passthrough(fb),
            ) {
                Ok(None)
            } else {
                Err(())
            }
        }
        s @ 3..=5 => {
            let (off, base, step) = k[s - 3];
            let f = if o[s - 3] { on[s - 3] } else { off };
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

fn onoff(on: bool) -> &'static [u8] {
    if on {
        b"on"
    } else {
        b"off"
    }
}

/// Draws once and prints the one MEASURING.md line format:
/// `RUN scn=.. sqrt=.. sin=.. cos=.. line=.. rect=.. i=.. cycles=.. stack=.. fnv=%08x lit=..`.
/// `false` if the draw failed.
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
    let fnv = h.unwrap_or_else(|| fb.fnv());
    for (key, v) in [(&b" i="[..], i), (b" cycles=", cycles), (b" stack=", stack)] {
        out.write(key);
        dec(out, v);
    }
    out.write(b" fnv=");
    hex8(out, fnv);
    out.write(b" lit=");
    dec(out, fb.lit());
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

/// Writes `head`, then the names separated by spaces, then `tail` and LF.
fn names(out: &mut Out, head: &[u8], names: &[&str], tail: &[u8]) {
    out.write(head);
    for n in names {
        out.write(b" ");
        out.write(n.as_bytes());
    }
    out.write(tail);
    out.write(b"\n");
}

/// One MEASURING.md command, split on single spaces. Returns `true` if it
/// wrote its own end line (`END n=<n>`); otherwise the caller writes `END`.
fn measuring_command(line: &[u8], st: &mut State, fb: &mut FrameBuffer, out: &mut Out) -> bool {
    let mut it = line.split(|&b| b == b' ');
    let (cmd, a, b, c) = (it.next(), it.next(), it.next(), it.next());
    let find = |list: &[&str], n: &[u8]| list.iter().position(|s| s.as_bytes() == n);
    let err: &[u8] = match (cmd, a, b, c) {
        (Some(b"help"), None, ..) => {
            out.write(b"help|list|scn <name>|opt <name> <off|on>|run <1..1000>\n");
            return false;
        }
        (Some(b"list"), None, ..) => {
            // line: 32 points; bar: 6 bars Fixed(12); pie: 5 slices radius
            // 28; all 128x64. on = get_platform(), off = the generic path.
            names(out, b"SCN", &SCNS, b"");
            names(out, b"OPT", &OPTS, b" off|on (k_* only)");
            return false;
        }
        (Some(b"scn"), Some(n), None, _) => match find(&SCNS, n) {
            Some(i) => {
                st.scn = i;
                out.write(b"OK scn=");
                out.write(n);
                out.write(b"\n");
                return false;
            }
            None => b"unknown scenario",
        },
        (Some(b"opt"), Some(n), Some(v), None) => match (find(&OPTS, n), v) {
            (Some(i), b"on" | b"off") => {
                st.on[i] = v == b"on";
                out.write(b"OK opt ");
                out.write(n);
                out.write(b"=");
                out.write(v);
                out.write(b"\n");
                return false;
            }
            (Some(_), _) => b"bad value",
            (None, _) => b"unknown option",
        },
        (Some(b"run"), Some(n), None, _) => match parse_n(n) {
            Some(n) => {
                for i in 0..n {
                    if !run_once(st, fb, i, out) {
                        out.write(b"ERR draw failed\n");
                        return false;
                    }
                }
                out.write(b"END n=");
                dec(out, n);
                out.write(b"\n");
                return true;
            }
            None => b"bad count",
        },
        (Some(b"help" | b"list" | b"scn" | b"opt" | b"run"), ..) => b"bad arguments",
        _ => b"unknown command",
    };
    out.write(b"ERR ");
    out.write(err);
    out.write(b"\n");
    false
}

// ---------------------------------------------------------------------------
// Dispatch (see the table at the top).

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
    // Mask every device interrupt line before anything else: the vector table
    // has no entries for them (see `__INTERRUPTS`).
    // SAFETY: the NVIC is a fixed core peripheral; writing ones to ICER only
    // disables interrupt lines, and nothing else uses the NVIC.
    unsafe {
        for icer in (*cortex_m::peripheral::NVIC::PTR).icer.iter() {
            icer.write(u32::MAX);
        }
    }
    let ch = rtt_init! {
        up: { 0: { size: 1024, mode: ChannelMode::BlockIfFull, name: "Terminal" } }
        down: { 0: { size: 128, name: "Terminal" } }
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
        // The boot ROM may enter the image with PRIMASK set; SysTick would
        // then never be taken and every wrap (2^24 cycles) would be lost.
        // SAFETY: no critical section is open, and every device interrupt
        // line was masked above.
        unsafe { cortex_m::interrupt::enable() };
    }

    static mut FB: FrameBuffer = FrameBuffer::new();
    // SAFETY: `main` runs once and is the only user of `FB`.
    let fb = unsafe { &mut *core::ptr::addr_of_mut!(FB) };

    out.write(b"embedded-charts FRDM-MCXA153 128x64 1bpp clock=");
    out.write(if DWT_CLOCK.load(Ordering::Relaxed) {
        b"dwt msp="
    } else {
        b"systick msp="
    });
    hex8(&mut out, cortex_m::register::msp::read());
    out.write(b"\n");

    let mut st = State {
        scn: 0,
        on: [false; 5],
    };
    #[cfg(feature = "shield")]
    let mut panel = {
        let mut d = shield::init();
        let _ = frdm_shield::draw_boot(&mut d);
        d
    };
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
                Push::Line(line) => {
                    dispatch(line, &mut st, fb, &mut probe, &mut out);
                    #[cfg(feature = "shield")]
                    shield::after_command(&mut panel, fb, line, &SCNS, st.scn);
                }
                Push::TooLong => write_line_too_long(&mut out),
            }
        }
    }
}
