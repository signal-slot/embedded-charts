//! `interaction::DataViewport`.

use crate::{drive, rng::Rng, sum::Sum, Fault, Subject};
use embedded_charts::data::{bounds::FloatBounds, Point2D};
use embedded_charts::interaction::DataViewport;
use embedded_graphics::{
    geometry::{Point, Size},
    primitives::Rectangle,
};

#[derive(Clone, Copy, Debug)]
enum Op {
    Zoom(f32, Point2D),
    ZoomAt(f32, Point),
    Pan(f32, f32),
    PanScreen(i32, i32),
    SetLimits(f32, f32),
    Reset,
    /// Another plot area, as after a change of the layout
    Resize(Rectangle),
    /// The data point and the pixel that are converted after every operation
    Look(Point2D, Point),
}

struct View {
    view: DataViewport,
    /// The bounds before the viewport made them usable
    full: FloatBounds,
    screen: Rectangle,
    point: Point2D,
    pixel: Point,
}

/// Two ends of an axis: ordinary, large with a small range, or any values,
/// which can be NaN, infinite or in the wrong order.
fn axis(rng: &mut Rng) -> (f32, f32) {
    match rng.below(4) {
        0 => {
            let min = rng.int(-1000, 1000) as f32 / 8.0;
            (min, min + rng.int(1, 4000) as f32 / 8.0)
        }
        // Like Unix timestamps, where `f32` has steps of 128.
        1 => (1.7e9, 1.7e9 + rng.int(1, 100_000) as f32),
        _ => (rng.value(), rng.value()),
    }
}

fn factor(rng: &mut Rng) -> f32 {
    match rng.below(12) {
        0 => rng.pick(&[0.0, -2.0, f32::NAN, f32::INFINITY, 1e-30, 1e30]),
        1 => rng.pick(&[1.0, 1.000_000_1, 0.999_999_9, 100.0, 0.01]),
        _ => rng.int(40, 220) as f32 / 100.0,
    }
}

fn screen(rng: &mut Rng) -> Rectangle {
    match rng.below(10) {
        0 => Rectangle::new(Point::new(3, 4), Size::new(rng.below(3), rng.below(3))),
        1 => {
            let edge = rng.pick(&[i32::MIN, i32::MAX - 100, i32::MAX]);
            let size = rng.pick(&[100, i32::MAX as u32, u32::MAX]);
            Rectangle::new(Point::new(edge, edge), Size::new(size, size))
        }
        _ => Rectangle::new(
            Point::new(rng.int(-20, 40), rng.int(-20, 40)),
            Size::new(16 + rng.below(400), 16 + rng.below(300)),
        ),
    }
}

impl View {
    /// Up to 5 pixels outside the plot area, or anywhere.
    fn pixel(&self, rng: &mut Rng) -> Point {
        if rng.one_in(20) {
            return Point::new(rng.bits() as i32, rng.bits() as i32);
        }
        let Size { width, height } = self.screen.size;
        let (x, y) = (rng.below(1100), rng.below(1100));
        let along = |size: u32, share: u32| (u64::from(size) * u64::from(share) / 1000) as i32 - 5;
        Point::new(
            self.screen.top_left.x.saturating_add(along(width, x)),
            self.screen.top_left.y.saturating_add(along(height, y)),
        )
    }

    /// Inside the full bounds as a rule, or any value.
    fn point(&self, rng: &mut Rng) -> Point2D {
        if rng.one_in(8) {
            return rng.point();
        }
        let b = self.view.full_bounds();
        let mut at = |min: f32, max: f32| min + rng.int(0, 64) as f32 / 64.0 * (max - min);
        Point2D::new(at(b.min_x, b.max_x), at(b.min_y, b.max_y))
    }

    /// A part of the full range, or any value.
    fn shift(&self, rng: &mut Rng, size: f32) -> f32 {
        if rng.one_in(8) {
            rng.value()
        } else {
            rng.int(-40, 40) as f32 / 64.0 * size
        }
    }
}

pub fn run(rng: &mut Rng, sum: &mut Sum, fault: Fault) -> u32 {
    let (x, y) = (axis(rng), axis(rng));
    let full = FloatBounds {
        min_x: x.0,
        max_x: x.1,
        min_y: y.0,
        max_y: y.1,
    };
    let subject = View {
        view: DataViewport::new(full),
        full,
        screen: screen(rng),
        point: Point2D::new(x.0, y.0),
        pixel: Point::new(10, 10),
    };
    drive(subject, rng, sum, fault)
}

impl Subject for View {
    type Op = Op;

    fn next_op(&self, rng: &mut Rng) -> Op {
        match rng.below(40) {
            0..=8 => Op::Zoom(factor(rng), self.point(rng)),
            9..=17 => Op::ZoomAt(factor(rng), self.pixel(rng)),
            18..=22 => {
                let b = self.view.full_bounds();
                let dx = self.shift(rng, b.max_x - b.min_x);
                Op::Pan(dx, self.shift(rng, b.max_y - b.min_y))
            }
            23..=29 if rng.one_in(20) => Op::PanScreen(rng.bits() as i32, rng.bits() as i32),
            23..=29 => Op::PanScreen(rng.int(-90, 90), rng.int(-50, 50)),
            30..=31 => {
                let limit = |rng: &mut Rng, high| {
                    if rng.one_in(6) {
                        rng.pick(&[f32::NAN, f32::INFINITY, 0.0, -3.0, f32::MAX])
                    } else {
                        rng.int(2, high) as f32 / 4.0
                    }
                };
                Op::SetLimits(limit(rng, 20), limit(rng, 800))
            }
            32 => Op::Reset,
            33 => Op::Resize(screen(rng)),
            _ => Op::Look(self.point(rng), self.pixel(rng)),
        }
    }

    fn apply(&mut self, op: Op, _sum: &mut Sum) {
        match op {
            Op::Zoom(factor, anchor) => self.view.zoom(factor, anchor),
            Op::ZoomAt(factor, at) => self.view.zoom_at_screen(factor, at, self.screen),
            Op::Pan(dx, dy) => self.view.pan(dx, dy),
            Op::PanScreen(dx, dy) => self.view.pan_screen(dx, dy, self.screen),
            Op::SetLimits(min, max) => self.view.set_zoom_limits(min, max),
            Op::Reset => self.view.reset(),
            Op::Resize(screen) => self.screen = screen,
            Op::Look(point, pixel) => (self.point, self.pixel) = (point, pixel),
        }
    }

    fn state(&mut self, sum: &mut Sum) {
        let view = &self.view;
        sum.bounds("given", Some(self.full));
        sum.bounds("full", Some(view.full_bounds()));
        sum.bounds("visible", Some(view.visible()));
        sum.f32("zoom", view.zoom_level());
        let (min, max) = view.zoom_limits();
        sum.f32("min zoom", min);
        sum.f32("max zoom", max);
        sum.int("contains", view.contains(self.point));
        let at = view.data_to_screen(self.point, self.screen);
        sum.i32("to screen", at.x);
        sum.i32("to screen", at.y);
        sum.point("to data", view.screen_to_data(self.pixel, self.screen));
    }
}
