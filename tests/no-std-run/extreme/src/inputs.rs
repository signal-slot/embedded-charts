//! The extreme inputs.

use core::{fmt, hint::black_box};
use embedded_charts::{data::Point2D, heapless::Vec};
use embedded_graphics::{prelude::*, primitives::Rectangle};

use crate::frame::{HEIGHT, WIDTH};

/// Every extreme `f32`, and one ordinary number to pair them with.
pub const NUMBERS: [(&str, f32); 12] = [
    ("nan", f32::NAN),
    ("inf", f32::INFINITY),
    ("-inf", f32::NEG_INFINITY),
    ("max", f32::MAX),
    ("min", f32::MIN),
    // The smallest and the largest subnormal number.
    ("sub", f32::from_bits(1)),
    ("-sub", -f32::from_bits(1)),
    ("bigsub", f32::from_bits(0x007F_FFFF)),
    ("-bigsub", -f32::from_bits(0x007F_FFFF)),
    ("0", 0.0),
    ("-0", -0.0),
    ("5", 5.0),
];

/// `i32` at its ends and around zero.
pub const INTEGERS: [i32; 7] = [i32::MIN, i32::MIN + 1, -1, 0, 1, i32::MAX - 1, i32::MAX];

/// Points per series.
pub const POINTS: usize = 12;

/// The points of one series.
pub type Points = Vec<Point2D, POINTS>;

/// Six ordinary points.
const ORDINARY: [(f32, f32); 6] = [
    (0.0, 3.0),
    (1.0, 7.0),
    (2.0, 1.0),
    (3.0, 9.0),
    (4.0, 4.0),
    (5.0, 6.0),
];

/// Where one number goes; the other points stay ordinary.
const PLACES: [&str; 6] = ["one", "all_y", "all_x", "y0", "y2", "x2"];

/// Series that are not one number in one place.
const SETS: [&str; 11] = [
    "ordinary", "empty", "equal", "y_infs", "x_infs", "y_ends", "x_ends", "y_subs", "x_subs",
    "y_zeros", "mixed",
];

/// Alternates two numbers.
fn alternate(i: usize, a: f32, b: f32) -> f32 {
    if i.is_multiple_of(2) {
        a
    } else {
        b
    }
}

fn set(name: &str) -> Points {
    let sub = f32::from_bits(1);
    let change = |(i, (x, y)): (usize, (f32, f32))| match name {
        "equal" => (3.0, 7.0),
        "y_infs" => (x, alternate(i, f32::INFINITY, f32::NEG_INFINITY)),
        "x_infs" => (alternate(i, f32::NEG_INFINITY, f32::INFINITY), y),
        "y_ends" => (x, alternate(i, f32::MAX, f32::MIN)),
        "x_ends" => (alternate(i, f32::MIN, f32::MAX), y),
        "y_subs" => (x, y * sub),
        "x_subs" => (x * sub, y),
        "y_zeros" => (x, alternate(i, 0.0, -0.0)),
        _ => (x, y),
    };
    match name {
        "empty" => Points::new(),
        "mixed" => NUMBERS
            .iter()
            .zip(NUMBERS.iter().cycle().skip(5))
            .map(|(x, y)| Point2D::new(x.1, y.1))
            .collect(),
        _ => ORDINARY
            .into_iter()
            .enumerate()
            .map(change)
            .map(Point2D::from)
            .collect(),
    }
}

fn place(name: &str, v: f32) -> Points {
    if name == "one" {
        return [Point2D::new(1.0, v)].into_iter().collect();
    }
    let mut points = set("ordinary");
    for (i, p) in points.iter_mut().enumerate() {
        match name {
            "all_y" => p.y = v,
            "all_x" => p.x = v,
            "y0" if i == 0 => p.y = v,
            "y2" if i == 2 => p.y = v,
            "x2" if i == 2 => p.x = v,
            _ => {}
        }
    }
    points
}

/// The name of a series: a set, or a place and the number in it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Name {
    Set(&'static str),
    Place(&'static str, &'static str),
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Set(set) => f.write_str(set),
            Self::Place(place, number) => write!(f, "{place}={number}"),
        }
    }
}

/// Every series. `black_box` keeps the
/// compiler of the host from computing a result that the target should compute.
pub fn series() -> impl Iterator<Item = (Name, Points)> {
    let sets = SETS
        .into_iter()
        .map(|name| (Name::Set(name), black_box(set(name))));
    let places = PLACES.into_iter().flat_map(|name| {
        NUMBERS
            .into_iter()
            .map(move |(value, v)| (Name::Place(name, value), black_box(place(name, v))))
    });
    sets.chain(places)
}

/// Every pair of numbers, as the two ends of a range.
pub fn ranges() -> impl Iterator<Item = ((&'static str, f32), (&'static str, f32))> {
    NUMBERS
        .into_iter()
        .flat_map(|a| NUMBERS.into_iter().map(move |b| black_box((a, b))))
}

/// The whole frame.
pub const FULL: Rectangle = Rectangle::new(Point::zero(), Size::new(WIDTH, HEIGHT));

/// Extreme viewports. The last ones put `i32` at its ends into the coordinates.
pub const VIEWPORTS: [(&str, Rectangle); 18] = {
    const fn at(x: i32, y: i32, w: u32, h: u32) -> Rectangle {
        Rectangle::new(Point::new(x, y), Size::new(w, h))
    }
    const W: u32 = WIDTH;
    const H: u32 = HEIGHT;
    [
        ("empty", at(0, 0, 0, 0)),
        ("no_width", at(10, 0, 0, H)),
        ("no_height", at(0, 10, W, 0)),
        ("pixel", at(20, 20, 1, 1)),
        ("column", at(20, 0, 1, H)),
        ("row", at(0, 20, W, 1)),
        ("left", at(-50, 0, W, H)),
        ("right", at(50, 0, W, H)),
        ("top", at(0, -30, W, H)),
        ("bottom", at(0, 30, W, H)),
        ("larger", at(-20, -20, W + 40, H + 40)),
        ("outside", at(300, 200, W, H)),
        ("outside_pixel", at(-1, -1, 1, 1)),
        ("i32_min", at(i32::MIN, i32::MIN, W, H)),
        ("i32_max", at(i32::MAX, i32::MAX, W, H)),
        ("i32_max_inside", at(i32::MAX - 200, i32::MAX - 200, W, H)),
        ("i32_min_max", at(i32::MIN, i32::MAX, W, H)),
        ("i32_max_empty", at(i32::MAX, i32::MAX, 0, 0)),
    ]
};
