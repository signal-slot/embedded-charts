//! The generated cases, and inputs that several of them use.

pub mod axis;
pub mod dashboard;
pub mod grid;
pub mod interact;
pub mod legend;

use crate::frame::{HEIGHT, WIDTH};
use crate::Rng;
use embedded_charts::style::{LinePattern, LineStyle};
use embedded_graphics::{
    geometry::{Point, Size},
    pixelcolor::{Rgb565, RgbColor},
    primitives::Rectangle,
};

const COLORS: [Rgb565; 8] = [
    Rgb565::BLACK,
    Rgb565::RED,
    Rgb565::GREEN,
    Rgb565::BLUE,
    Rgb565::YELLOW,
    Rgb565::MAGENTA,
    Rgb565::CYAN,
    Rgb565::WHITE,
];

const PATTERNS: [LinePattern; 5] = [
    LinePattern::Solid,
    LinePattern::Dashed,
    LinePattern::Dotted,
    LinePattern::DashDot,
    LinePattern::Custom,
];

/// A rectangle inside the frame, at least `min_width` x `min_height`.
fn area(rng: &mut Rng, min_width: u32, min_height: u32) -> Rectangle {
    let width = rng.uint(min_width, WIDTH as u32);
    let height = rng.uint(min_height, HEIGHT as u32);
    let x = rng.uint(0, WIDTH as u32 - width);
    let y = rng.uint(0, HEIGHT as u32 - height);
    Rectangle::new(Point::new(x as i32, y as i32), Size::new(width, height))
}

/// A line of width 0 to 3 in any pattern.
fn line_style(rng: &mut Rng) -> LineStyle<Rgb565> {
    let mut style = LineStyle::solid(rng.pick(&COLORS)).width(rng.uint(0, 3));
    style.pattern = rng.pick(&PATTERNS);
    style
}

/// Limits of an axis or window: whole numbers, fractions, small, large and
/// beyond the 16.16 fixed-point range. `min < max`, and the difference is at
/// least 1/1000 of the larger magnitude.
fn limits(rng: &mut Rng) -> (f32, f32) {
    let (bound, divisor) = rng.pick(&[
        (20, 1),
        (1_000, 1),
        (100, 10),
        (1_000, 7),
        (999, 1_000),
        (30_000, 1),
        (2_000_000, 1),
    ]);
    let low = rng.int(-bound, bound - 1);
    // Every third range starts at zero, as most charts do.
    let low = if rng.one_in(3) { 0 } else { low };
    let least = (bound / 500).max(1);
    let high = low + rng.int(least, bound);
    (low as f32 / divisor as f32, high as f32 / divisor as f32)
}
