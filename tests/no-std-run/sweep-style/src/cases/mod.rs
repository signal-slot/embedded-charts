//! The generated cases, and inputs that several of them use.

pub mod color;
pub mod fluent;
pub mod frames;
pub mod series;
pub mod text;
pub mod theme;
pub mod time;

use crate::frame::{HEIGHT, WIDTH};
use crate::{Rng, Sum};
use embedded_charts::data::{Point2D, StaticDataSeries};
use embedded_graphics::{
    geometry::{Point, Size},
    pixelcolor::{raw::RawU16, IntoStorage, Rgb565},
    primitives::Rectangle,
};

/// A rectangle inside the frame, at least `min_width` x `min_height`.
fn area(rng: &mut Rng, min_width: u32, min_height: u32) -> Rectangle {
    let width = rng.uint(min_width, WIDTH as u32);
    let height = rng.uint(min_height, HEIGHT as u32);
    let x = rng.uint(0, WIDTH as u32 - width);
    let y = rng.uint(0, HEIGHT as u32 - height);
    Rectangle::new(Point::new(x as i32, y as i32), Size::new(width, height))
}

/// Any of the 65536 colours.
fn color(rng: &mut Rng) -> Rgb565 {
    Rgb565::from(RawU16::new(rng.uint(0, 0xFFFF) as u16))
}

fn add_color(sum: &mut Sum, c: Rgb565) {
    sum.u32(u32::from(c.into_storage()));
}

/// A point with small whole or fractional coordinates.
fn point(rng: &mut Rng) -> Point2D {
    Point2D::new(rng.ratio(-500, 500, 7), rng.ratio(-1_000, 1_000, 10))
}

fn add_point(sum: &mut Sum, p: Point2D) {
    sum.f32(p.x);
    sum.f32(p.y);
}

/// 2 to 12 points with rising `x`, as a chart gets them.
fn chart_data(rng: &mut Rng) -> StaticDataSeries<Point2D, 256> {
    let mut data = StaticDataSeries::new();
    let step = rng.ratio(1, 40, 4);
    let low = rng.pick(&[0, -100]);
    for i in 0..rng.uint(2, 12) {
        let y = rng.ratio(low, 100, 3);
        // At most 12 of 256 points.
        let _ = data.push(Point2D::new(i as f32 * step, y));
    }
    data
}
