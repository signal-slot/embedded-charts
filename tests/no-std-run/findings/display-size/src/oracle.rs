//! The reference: fixed input data and the places it belongs, in `f64`.

use core::f64::consts::{PI, TAU};

use embedded_charts::data::{Point2D, StaticDataSeries};

/// Margin of every chart, on all four sides.
pub const MARGIN: i32 = 10;

/// The smallest and largest data value.
pub const LOW: f32 = -100.0;
pub const HIGH: f32 = 1000.0;

/// The plot area of a display, inside the margins.
#[derive(Clone, Copy)]
pub struct Plot {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

impl Plot {
    pub fn of(w: i32, h: i32) -> Self {
        Plot {
            left: MARGIN,
            top: MARGIN,
            width: w - 2 * MARGIN,
            height: h - 2 * MARGIN,
        }
    }

    /// The column of the fraction `n` of the x range.
    pub fn x(&self, n: f64) -> f64 {
        f64::from(self.left) + n * f64::from(self.width - 1)
    }

    /// The row of the fraction `n` of the y range; up is larger.
    pub fn y(&self, n: f64) -> f64 {
        f64::from(self.top + self.height - 1) - n * f64::from(self.height - 1)
    }
}

/// A linear congruential generator, so that every run has the same data.
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Rng(seed)
    }

    /// A value from `LOW` to `HIGH` in steps of 1/8.
    pub fn value(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let steps = ((HIGH - LOW) * 8.0) as u32 + 1;
        LOW + (self.0 >> 8).wrapping_rem(steps) as f32 / 8.0
    }
}

/// `n` points with x from `LOW` to `HIGH` evenly and random y that takes both
/// ends of the value range. The points pass `black_box`, so that the compiler
/// cannot compute the drawing.
pub fn series(n: usize, seed: u32) -> StaticDataSeries<Point2D, 256> {
    let mut rng = Rng::new(seed);
    let mut data = StaticDataSeries::new();
    for i in 0..n {
        let x = LOW + (HIGH - LOW) * i as f32 / (n - 1) as f32;
        let y = match i {
            1 => LOW,
            2 => HIGH,
            _ => rng.value(),
        };
        let _ = data.push(core::hint::black_box(Point2D::new(x, y)));
    }
    data
}

/// Minimum and maximum x and y.
#[derive(Clone, Copy)]
pub struct Bounds {
    pub x0: f64,
    pub x1: f64,
    pub y0: f64,
    pub y1: f64,
}

impl Bounds {
    pub const NONE: Bounds = Bounds {
        x0: f64::INFINITY,
        x1: f64::NEG_INFINITY,
        y0: f64::INFINITY,
        y1: f64::NEG_INFINITY,
    };

    pub fn add(&mut self, x: f64, y: f64) {
        self.x0 = self.x0.min(x);
        self.x1 = self.x1.max(x);
        self.y0 = self.y0.min(y);
        self.y1 = self.y1.max(y);
    }

    /// Where the point belongs on the plot.
    pub fn place(&self, plot: Plot, x: f64, y: f64) -> (f64, f64) {
        (
            plot.x((x - self.x0) / (self.x1 - self.x0)),
            plot.y((y - self.y0) / (self.y1 - self.y0)),
        )
    }
}

pub fn abs(v: f64) -> f64 {
    if v < 0.0 {
        -v
    } else {
        v
    }
}

/// An angle in `[0, 2π)`.
pub fn wrap(a: f64) -> f64 {
    let a = libm::fmod(a, TAU);
    if a < 0.0 {
        a + TAU
    } else {
        a
    }
}

/// An annular sector: radii `r0..r1`, angles from `from` over `sweep`.
#[derive(Clone, Copy)]
pub struct Sector {
    pub color: u16,
    pub r0: f64,
    pub r1: f64,
    pub from: f64,
    pub sweep: f64,
}

/// A pixel as radius and angle around a centre.
#[derive(Clone, Copy)]
pub struct Polar {
    pub r: f64,
    pub a: f64,
}

/// Distance from `p` to the radial edge at angle `a` between `r0` and `r1`.
pub fn to_ray(p: Polar, a: f64, r0: f64, r1: f64) -> f64 {
    let turn = wrap(p.a - a);
    let along = p.r * libm::cos(turn);
    let across = p.r * libm::sin(turn);
    let beyond = if along < r0 {
        r0 - along
    } else if along > r1 {
        along - r1
    } else {
        0.0
    };
    libm::sqrt(across * across + beyond * beyond)
}

impl Sector {
    pub fn covers_angle(&self, a: f64) -> bool {
        self.sweep >= TAU - 1e-9 || wrap(a - self.from) <= self.sweep
    }

    pub fn contains(&self, p: Polar) -> bool {
        p.r >= self.r0 && p.r <= self.r1 && self.covers_angle(p.a)
    }
}

pub fn radians(degrees: f64) -> f64 {
    degrees * PI / 180.0
}
