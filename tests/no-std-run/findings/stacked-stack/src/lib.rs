//! The cases of this finding, shared by the host program and the images.
//! `example` is the code to copy; `measured` shows what does not fit.
#![no_std]

pub mod example;
pub mod measured;

use core::convert::Infallible;
use core::hint::black_box;
use core::mem::MaybeUninit;

use embedded_charts::animation::{ChartAnimator, EasingFunction};
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Point, Size},
    pixelcolor::BinaryColor,
    primitives::Rectangle,
    Pixel,
};

use example::Series;
use measured::Stack;

const WIDTH: usize = 128;
const HEIGHT: usize = 64;
/// The whole display.
pub const VIEWPORT: Rectangle =
    Rectangle::new(Point::zero(), Size::new(WIDTH as u32, HEIGHT as u32));

/// Fixed input: the value of `layer` at point `i`, a triangle wave from 2 to 14
/// with a period that differs per layer.
pub fn value(layer: usize, i: usize) -> f32 {
    let half = 12 + 5 * layer;
    let phase = i % (2 * half);
    2.0 + 12.0 * phase.min(2 * half - phase) as f32 / half as f32
}

/// 128x64 pixels, one bit each: 1 KiB.
pub struct Frame {
    bits: [u8; WIDTH * HEIGHT / 8],
    /// Checksum of the results of cases that do not draw.
    noted: u32,
}

const FNV_START: u32 = 0x811c_9dc5;

fn fnv(start: u32, bytes: &[u8]) -> u32 {
    bytes
        .iter()
        .fold(start, |h, &b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

impl Frame {
    /// An empty frame.
    #[allow(clippy::new_without_default)]
    pub const fn new() -> Self {
        Self {
            bits: [0; WIDTH * HEIGHT / 8],
            noted: FNV_START,
        }
    }

    fn clear(&mut self) {
        self.bits.fill(0);
        self.noted = FNV_START;
    }

    /// Adds values, with every bit, to the checksum.
    fn note(&mut self, values: impl Iterator<Item = f32>) {
        for v in values {
            self.noted = fnv(self.noted, &v.to_bits().to_le_bytes());
        }
    }

    fn checksum(&self) -> u32 {
        fnv(self.noted, &self.bits)
    }

    fn lit(&self) -> u32 {
        self.bits.iter().map(|b| b.count_ones()).sum()
    }
}

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        VIEWPORT.size
    }
}

impl DrawTarget for Frame {
    type Color = BinaryColor;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, color) in pixels {
            if VIEWPORT.contains(p) {
                let i = p.y as usize * WIDTH + p.x as usize;
                let mask = 1 << (i % 8);
                if color.is_on() {
                    self.bits[i / 8] |= mask;
                } else {
                    self.bits[i / 8] &= !mask;
                }
            }
        }
        Ok(())
    }
}

/// What the host and the image do differently.
pub trait Platform {
    /// Marks the free stack before a case.
    fn paint(&mut self);
    /// Stack used since [`paint`](Self::paint), if it can be told.
    fn peak(&mut self) -> Option<u32>;
    /// Prints a line.
    fn print(&mut self, line: core::fmt::Arguments);
}

/// Runs one case and prints its `RUN` line.
fn run(
    p: &mut impl Platform,
    frame: &mut Frame,
    name: &str,
    case: impl FnOnce(&mut Frame) -> bool,
) {
    frame.clear();
    p.paint();
    let ok = case(frame);
    let peak = p.peak();
    let (fnv, lit) = (frame.checksum(), frame.lit());
    p.print(format_args!(
        "RUN name={name} ok={} fnv={fnv:08x} lit={lit} stack={}",
        u8::from(ok),
        peak.unwrap_or(0)
    ));
}

/// Prints the maths backend that the library uses.
pub fn print_backend(p: &mut impl Platform) {
    fn name<T>(_: T) -> &'static str {
        core::any::type_name::<T>()
    }
    let full = name(embedded_charts::math::Math::backend());
    let short = full.rsplit("::").next().unwrap_or(full);
    p.print(format_args!("BACKEND {short}"));
}

/// The 16 KiB example: three steps of an animated line, then stacked areas.
#[inline(never)]
pub fn run_example(p: &mut impl Platform, frame: &mut Frame, slots: &mut [MaybeUninit<Series>; 3]) {
    let [a, b, c] = slots;
    let (from, to, step) = (example::init(a), example::init(b), example::init(c));
    run(p, frame, "fill_states", |_| example::fill_states(from, to));
    for (name, t) in [
        ("animated_line_0", 0.0),
        ("animated_line_40", 0.4),
        ("animated_line_100", 1.0),
    ] {
        run(p, frame, name, |f| {
            example::animated_line(from, to, black_box(t), step, f)
        });
    }
    run(p, frame, "stacked_areas", |f| {
        example::stacked_areas(step, f)
    });
}

/// The library's stacked charts with their data in a static: fits 24 KiB.
#[inline(never)]
pub fn run_stacked(p: &mut impl Platform, frame: &mut Frame, stack: &mut Stack) {
    run(p, frame, "fill_stack", |_| measured::fill_stack(stack, 16));
    run(p, frame, "stacked_bars", |f| {
        measured::stacked_bars(stack, f)
    });
    run(p, frame, "stacked_lines", |f| {
        measured::stacked_lines(stack, f)
    });
}

/// The initialisation trap on its own.
#[inline(never)]
pub fn run_trap(p: &mut impl Platform, frame: &mut Frame, slot: &mut Option<Stack>) {
    run(p, frame, "insert_filled", |_| measured::insert_filled(slot));
}

/// Memory of [`run_all`] that is in statics.
pub struct Slots {
    pub series: [MaybeUninit<Series>; 3],
    pub stack: MaybeUninit<Stack>,
    pub option: Option<Stack>,
    pub animator: MaybeUninit<ChartAnimator<Stack>>,
}

impl Slots {
    /// Nothing initialised yet.
    #[allow(clippy::new_without_default)]
    pub const fn new() -> Self {
        Self {
            series: [const { MaybeUninit::uninit() }; 3],
            stack: MaybeUninit::uninit(),
            option: None,
            animator: MaybeUninit::uninit(),
        }
    }
}

/// Every case.
#[inline(never)]
pub fn run_all(p: &mut impl Platform, frame: &mut Frame, slots: &mut Slots) {
    p.print(format_args!(
        "SIZEOF series={} stacked={}",
        size_of::<Series>(),
        size_of::<Stack>()
    ));
    run_example(p, frame, &mut slots.series);
    run(p, frame, "init_write", |_| {
        measured::init_write(&mut slots.stack).layer_count() == 0
    });
    let option = &mut slots.option;
    run(p, frame, "init_insert", |_| {
        measured::init_insert(option).layer_count() == 0
    });
    run(p, frame, "insert_filled", |_| {
        measured::insert_filled(option)
    });
    run_stacked(p, frame, measured::init_write(&mut slots.stack));
    run(p, frame, "series_value_at", measured::series_value_at);
    run(p, frame, "line_value_at", measured::line_value_at);
    run(
        p,
        frame,
        "stacked_bars_on_stack",
        measured::stacked_bars_on_stack,
    );

    let stack = measured::init_write(&mut slots.stack);
    let mut ok = measured::fill_stack(stack, 256);
    run(p, frame, "cumulative", |f| {
        ok && measured::cumulative(stack, f)
    });
    run(p, frame, "stacked_clone", |f| {
        ok && measured::stacked_clone(stack, f)
    });
    let mut to = Stack::new();
    ok &= measured::fill_stack(&mut to, 200);
    let animator = slots.animator.write(ChartAnimator::new(
        stack.clone(),
        to,
        EasingFunction::Linear,
    ));
    run(p, frame, "stacked_value_at", |f| {
        ok && measured::stacked_value_at(animator, f)
    });
}
