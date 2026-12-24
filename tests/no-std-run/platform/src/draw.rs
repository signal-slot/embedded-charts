//! `draw_line_optimized` and `fill_rect_optimized` against embedded-graphics:
//! the set of pixels must be the same.
//!
//! The frame is 32×32 pixels at (0, 0). Nothing clips to it: the canvas around
//! it is larger, so shapes partly outside the frame are compared as a whole.

use core::convert::Infallible;
use core::fmt;

use embedded_charts::data::Point2D;
use embedded_charts::platform::PlatformOptimized;
use embedded_graphics::{
    pixelcolor::BinaryColor,
    prelude::*,
    primitives::{Line, PrimitiveStyle, Rectangle},
};

use crate::Report;

/// Side of the canvas; it reaches from `-OFFSET` to `SIDE - OFFSET - 1`.
const SIDE: i32 = 192;
const OFFSET: i32 = 64;
const WORDS: usize = (SIDE as usize).div_ceil(32);

struct Canvas {
    rows: [[u32; WORDS]; SIDE as usize],
    /// Pixels that did not fit on the canvas.
    lost: u32,
}

impl Canvas {
    fn new() -> Self {
        Canvas {
            rows: [[0; WORDS]; SIDE as usize],
            lost: 0,
        }
    }

    fn clear(&mut self) {
        *self = Canvas::new();
    }

    fn set(&mut self, x: i32, y: i32) {
        let (x, y) = (x.wrapping_add(OFFSET), y.wrapping_add(OFFSET));
        if (0..SIDE).contains(&x) && (0..SIDE).contains(&y) {
            self.rows[y as usize][x as usize / 32] |= 1 << (x % 32);
        } else {
            self.lost += 1;
        }
    }

    /// Number of pixels set on one canvas only, plus those lost by either.
    fn difference(&self, other: &Canvas) -> u32 {
        let pairs = self.rows.iter().flatten().zip(other.rows.iter().flatten());
        pairs.map(|(a, b)| (a ^ b).count_ones()).sum::<u32>() + self.lost + other.lost
    }
}

impl OriginDimensions for Canvas {
    fn size(&self) -> Size {
        Size::new(SIDE as u32, SIDE as u32)
    }
}

impl DrawTarget for Canvas {
    type Color = BinaryColor;
    type Error = Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<BinaryColor>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Infallible> {
        for Pixel(p, _) in pixels {
            self.set(p.x, p.y);
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
enum Shape {
    Line((i32, i32), (i32, i32)),
    Rect((i32, i32), u32, u32),
}

impl Shape {
    /// Sorts failing shapes, the smallest first.
    fn size_key(self) -> (i32, i32) {
        match self {
            Shape::Line(a, b) => (
                (b.0 - a.0).abs() + (b.1 - a.1).abs(),
                a.0.abs() + a.1.abs() + b.0.abs() + b.1.abs(),
            ),
            Shape::Rect(a, w, h) => ((w + h) as i32, a.0.abs() + a.1.abs()),
        }
    }
}

/// Printed as the call that reproduces it.
impl fmt::Display for Shape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Shape::Line(a, b) => write!(f, "draw_line_optimized({a:?}->{b:?})"),
            Shape::Rect(a, w, h) => write!(f, "fill_rect_optimized({a:?},{w}x{h})"),
        }
    }
}

struct Group {
    name: &'static str,
    cases: u32,
    failed: u32,
    worst: u32,
    at: Option<Shape>,
    smallest: Option<Shape>,
    ours: Canvas,
    theirs: Canvas,
}

impl Group {
    fn new(name: &'static str) -> Self {
        Group {
            name,
            cases: 0,
            failed: 0,
            worst: 0,
            at: None,
            smallest: None,
            ours: Canvas::new(),
            theirs: Canvas::new(),
        }
    }

    fn case<P: PlatformOptimized>(&mut self, shape: Shape) {
        self.ours.clear();
        self.theirs.clear();
        let float = |p: (i32, i32)| Point2D::new(p.0 as f32, p.1 as f32);
        let point = |p: (i32, i32)| Point::new(p.0, p.1);
        let ours = &mut self.ours;
        match shape {
            Shape::Line(a, b) => {
                P::draw_line_optimized(float(a), float(b), |x, y| ours.set(x, y));
                let Ok(()) = Line::new(point(a), point(b))
                    .into_styled(PrimitiveStyle::with_stroke(BinaryColor::On, 1))
                    .draw(&mut self.theirs);
            }
            Shape::Rect(a, width, height) => {
                P::fill_rect_optimized(float(a), width, height, |x, y| {
                    // Loses the top left pixel of one rectangle.
                    if cfg!(feature = "fault-pixel") && (x, y, width, height) == (3, 5, 5, 4) {
                        return;
                    }
                    ours.set(x, y)
                });
                let Ok(()) = Rectangle::new(point(a), Size::new(width, height))
                    .into_styled(PrimitiveStyle::with_fill(BinaryColor::On))
                    .draw(&mut self.theirs);
            }
        }
        self.cases += 1;
        let difference = self.ours.difference(&self.theirs);
        if difference == 0 {
            return;
        }
        self.failed += 1;
        if difference > self.worst {
            self.worst = difference;
            self.at = Some(shape);
        }
        if self
            .smallest
            .is_none_or(|s| shape.size_key() < s.size_key())
        {
            self.smallest = Some(shape);
        }
    }

    fn end(&self, platform: &str, report: &mut Report) {
        let name = self.name;
        match (self.at, self.smallest) {
            (Some(at), Some(smallest)) => line!(
                "group {name} platform={platform} cases={} worst={}px at={at} wrong={} smallest={smallest} FAIL",
                self.cases,
                self.worst,
                self.failed
            ),
            _ => line!(
                "group {name} platform={platform} cases={} worst=0px wrong=0 {}",
                self.cases,
                if self.cases > 0 { "ok" } else { "FAIL" }
            ),
        }
        report.groups += 1;
    }
}

/// Coordinates inside, on the edges of and outside the frame.
const AROUND: [i32; 9] = [-30, -7, -1, 0, 13, 31, 32, 40, 75];

fn lines<P: PlatformOptimized>(platform: &str, report: &mut Report) {
    // Every end point around two starts: every direction and slope.
    let mut group = Group::new("line.direction");
    for start in [(0, 0), (16, 16), (-3, 5)] {
        for dy in -24..=24 {
            for dx in -24..=24 {
                let end = (start.0 + dx, start.1 + dy);
                group.case::<P>(Shape::Line(start, end));
            }
        }
    }
    group.end(platform, report);

    let mut group = Group::new("line.point");
    for y in AROUND {
        for x in AROUND {
            group.case::<P>(Shape::Line((x, y), (x, y)));
        }
    }
    group.end(platform, report);

    // Long lines with at least one end outside the frame.
    let mut group = Group::new("line.outside");
    let inside = |p: (i32, i32)| (0..32).contains(&p.0) && (0..32).contains(&p.1);
    for y0 in AROUND {
        for x0 in AROUND {
            for y1 in AROUND {
                for x1 in AROUND {
                    let (a, b) = ((x0, y0), (x1, y1));
                    if !(inside(a) && inside(b)) {
                        group.case::<P>(Shape::Line(a, b));
                    }
                }
            }
        }
    }
    group.end(platform, report);
}

fn rects<P: PlatformOptimized>(platform: &str, report: &mut Report) {
    // All sizes across the unrolling steps of 4, 8, 16 and 32.
    let mut group = Group::new("rect.size");
    for height in 0..=40 {
        for width in 0..=40 {
            group.case::<P>(Shape::Rect((3, 5), width, height));
        }
    }
    group.end(platform, report);

    if !cfg!(feature = "fault-skip-group") {
        let mut group = Group::new("rect.zero");
        for y in AROUND {
            for x in AROUND {
                for other in [0, 1, 7, 8, 33] {
                    group.case::<P>(Shape::Rect((x, y), 0, other));
                    group.case::<P>(Shape::Rect((x, y), other, 0));
                }
            }
        }
        group.end(platform, report);
    }

    let mut group = Group::new("rect.outside");
    let sizes = [1, 3, 4, 7, 8, 9, 15, 16, 17, 31, 32, 33, 40];
    for y in AROUND {
        for x in AROUND {
            for width in sizes {
                for height in sizes {
                    let inside = x >= 0 && y >= 0 && x + width <= 32 && y + height <= 32;
                    if !inside {
                        group.case::<P>(Shape::Rect((x, y), width as u32, height as u32));
                    }
                }
            }
        }
    }
    group.end(platform, report);
}

pub fn run<P: PlatformOptimized>(platform: &str, report: &mut Report) {
    lines::<P>(platform, report);
    rects::<P>(platform, report);
}
