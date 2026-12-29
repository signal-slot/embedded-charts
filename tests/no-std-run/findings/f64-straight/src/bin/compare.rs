//! Draws seeded axes, grids, line charts and lines given directly to the public
//! renderers, and prints one line per case. Built and run without and with the
//! patch; the two outputs must be equal.
//!
//!     compare <cases per family>
//!
//! A line holds the case, the result, a hash over every call on the draw target
//! in order, and a hash of the picture. A case depends only on its family and
//! number, so it is the same in a longer run.

use embedded_charts::axes::{
    Axis, AxisOrientation, AxisPosition, AxisRenderer, AxisStyle, DefaultAxisRenderer, LabelStyle,
    LinearAxis, TickStyle,
};
use embedded_charts::grid::{
    CustomGrid, DefaultGridRenderer, Grid, GridRenderer, GridSpacing, GridStyle, GridSystem,
    LinearGrid, TickBasedGrid,
};
use embedded_charts::prelude::*;
use embedded_charts::style::{LinePattern, LineStyle};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use std::io::Write;

const INK: Rgb565 = Rgb565::new(31, 20, 3);
const PAPER: Rgb565 = Rgb565::new(1, 2, 3);
const PATTERNS: [LinePattern; 5] = [
    LinePattern::Solid,
    LinePattern::Dashed,
    LinePattern::Dotted,
    LinePattern::DashDot,
    LinePattern::Custom,
];

struct Random(u64);

impl Random {
    fn new(family: usize, case: u64) -> Self {
        // SplitMix64 of the two numbers
        let mut z = (case << 8 | family as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x5DEE_CE66;
        z = (z ^ z >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ z >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
        Self((z ^ z >> 31) | 1)
    }

    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) as u32
    }

    fn below(&mut self, n: u32) -> u32 {
        self.next() % n
    }

    /// True once in `n` times
    fn chance(&mut self, n: u32) -> bool {
        self.below(n) == 0
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len() as u32) as usize]
    }

    /// A coordinate: on or near the target, far off, or next to an `i32` limit.
    fn coordinate(&mut self) -> i32 {
        match self.below(8) {
            0..=3 => self.below(120) as i32 - 30,
            4 => self.below(6000) as i32 - 3000,
            5 => self.next() as i32 >> self.below(16),
            6 => i32::MIN + self.below(200) as i32,
            _ => i32::MAX - self.below(200) as i32,
        }
    }

    fn point(&mut self) -> Point {
        Point::new(self.coordinate(), self.coordinate())
    }

    /// Mostly around the target; sometimes far off or reaching past a limit.
    fn viewport(&mut self) -> Rectangle {
        if self.chance(4) {
            let size = Size::new(self.next() >> self.below(28), self.next() >> self.below(28));
            Rectangle::new(self.point(), size)
        } else {
            let corner = Point::new(self.below(60) as i32 - 30, self.below(60) as i32 - 30);
            Rectangle::new(corner, Size::new(self.below(140), self.below(110)))
        }
    }

    fn style(&mut self) -> LineStyle<Rgb565> {
        let width = if self.chance(8) {
            self.below(40)
        } else {
            self.below(4)
        };
        LineStyle::solid(INK)
            .pattern(self.pick(&PATTERNS))
            .width(width)
    }
}

/// Records every call and keeps the picture. Can refuse a call.
struct Target {
    area: Rectangle,
    pixels: Vec<Rgb565>,
    calls: u32,
    calls_left: u32,
    hash: u64,
}

const FNV: u64 = 0xcbf2_9ce4_8422_2325;

fn mix(hash: &mut u64, value: u32) {
    *hash = (*hash ^ u64::from(value)).wrapping_mul(0x0000_0100_0000_01B3);
    *hash ^= *hash >> 29;
}

impl Target {
    fn new(area: Rectangle, calls_left: u32) -> Self {
        Self {
            area,
            pixels: vec![PAPER; (area.size.width * area.size.height) as usize],
            calls: 0,
            calls_left,
            hash: FNV,
        }
    }

    fn call(&mut self, kind: u32, area: &Rectangle) -> Result<(), ()> {
        self.calls_left = self.calls_left.checked_sub(1).ok_or(())?;
        self.calls += 1;
        mix(&mut self.hash, kind);
        mix(&mut self.hash, area.top_left.x as u32);
        mix(&mut self.hash, area.top_left.y as u32);
        mix(&mut self.hash, area.size.width);
        mix(&mut self.hash, area.size.height);
        Ok(())
    }

    fn set(&mut self, p: Point, color: Rgb565) {
        // In i64: the target may lie next to an i32 limit.
        let x = i64::from(p.x) - i64::from(self.area.top_left.x);
        let y = i64::from(p.y) - i64::from(self.area.top_left.y);
        let (w, h) = (self.area.size.width.into(), self.area.size.height.into());
        if (0..w).contains(&x) && (0..h).contains(&y) {
            self.pixels[(y * w + x) as usize] = color;
        }
    }

    fn picture(&self) -> (u64, usize) {
        let mut hash = FNV;
        for pixel in &self.pixels {
            mix(&mut hash, pixel.into_storage().into());
        }
        (hash, self.pixels.iter().filter(|&&p| p != PAPER).count())
    }
}

impl Dimensions for Target {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl DrawTarget for Target {
    type Color = Rgb565;
    type Error = ();

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(&mut self, pixels: I) -> Result<(), ()> {
        self.call(1, &Rectangle::zero())?;
        for Pixel(p, color) in pixels {
            mix(&mut self.hash, p.x as u32);
            mix(&mut self.hash, p.y as u32);
            mix(&mut self.hash, color.into_storage().into());
            self.set(p, color);
        }
        Ok(())
    }

    fn fill_contiguous<I: IntoIterator<Item = Rgb565>>(
        &mut self,
        area: &Rectangle,
        colors: I,
    ) -> Result<(), ()> {
        self.call(2, area)?;
        for (p, color) in area.points().zip(colors) {
            mix(&mut self.hash, color.into_storage().into());
            self.set(p, color);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), ()> {
        self.call(3, area)?;
        mix(&mut self.hash, color.into_storage().into());
        for p in area.intersection(&self.area).points() {
            self.set(p, color);
        }
        Ok(())
    }
}

fn axis_ends(random: &mut Random) -> (f32, f32) {
    let from = random.below(4000) as f32 / 8.0 - 250.0;
    let span = (1 + random.below(2000)) as f32 / 4.0;
    match random.below(8) {
        0 => (from + span, from),
        1 => (from, from),
        _ => (from, from + span),
    }
}

fn axis(random: &mut Random, across: bool) -> LinearAxis<f32, Rgb565> {
    let (min, max) = axis_ends(random);
    let (orientation, positions) = if across {
        (
            AxisOrientation::Horizontal,
            [AxisPosition::Bottom, AxisPosition::Top],
        )
    } else {
        (
            AxisOrientation::Vertical,
            [AxisPosition::Left, AxisPosition::Right],
        )
    };
    let tick = TickStyle::new(INK, random.below(12)).with_line(random.style());
    let style = AxisStyle::new()
        .with_axis_line(random.style())
        .with_major_ticks(tick)
        .with_minor_ticks(TickStyle::new(INK, random.below(6)))
        .with_grid_lines(random.style())
        .with_labels(LabelStyle::new(INK));
    LinearAxis::new(min, max, orientation, random.pick(&positions))
        .with_style(style)
        .show_line(!random.chance(8))
        .show_ticks(!random.chance(8))
        .show_labels(random.chance(4))
        .show_grid(random.chance(2))
}

fn draw_axis(random: &mut Random, target: &mut Target) -> (String, bool) {
    let across = random.chance(2);
    let (axis, viewport) = (axis(random, across), random.viewport());
    let case = format!("{:?} {viewport:?}", axis.orientation());
    let result = match random.below(3) {
        0 => axis.draw_axis_only(viewport, target),
        1 => axis.draw_grid_lines(viewport, random.viewport(), target),
        _ => axis.draw(viewport, target),
    };
    (case, result.is_ok())
}

fn grid_style(random: &mut Random) -> GridStyle<Rgb565> {
    let mut style = GridStyle::default();
    style.major.line.line_style = random.style();
    style
}

/// A spacing that gives at most a hundred lines
fn spacing(random: &mut Random, viewport: Rectangle) -> GridSpacing {
    let longest = viewport.size.width.max(viewport.size.height);
    match random.below(6) {
        0 => GridSpacing::Auto,
        1 => GridSpacing::DataUnits(1.0),
        _ => GridSpacing::Pixels((3 + random.below(40)).max(longest / 64)),
    }
}

fn draw_grid(random: &mut Random, target: &mut Target) -> (String, bool) {
    let (viewport, style) = (random.viewport(), grid_style(random));
    let line = style.major.line.line_style;
    let kind = random.below(4);
    let across = random.chance(2);
    let case = format!(
        "kind {kind} {:?} w{} {viewport:?}",
        line.pattern, line.width
    );
    let result = match kind {
        0 => {
            let spacing = spacing(random, viewport);
            let grid = if across {
                LinearGrid::horizontal(spacing)
            } else {
                LinearGrid::vertical(spacing)
            };
            grid.with_style(style).draw(viewport, target)
        }
        1 => {
            let lines: Vec<i32> = (0..random.below(6)).map(|_| random.coordinate()).collect();
            let grid = if across {
                CustomGrid::horizontal()
            } else {
                CustomGrid::vertical()
            };
            let grid = grid.with_lines(&lines).with_style(style);
            grid.draw(viewport, target)
        }
        2 => {
            let grid = if across {
                TickBasedGrid::<f32, _>::horizontal()
            } else {
                TickBasedGrid::<f32, _>::vertical()
            };
            grid.with_style(style).draw(viewport, target)
        }
        _ => {
            let (x, y) = (axis(random, true), axis(random, false));
            let mut grid = GridSystem::new();
            grid.set_style(style);
            grid.draw_with_axes(viewport, Some(&x), Some(&y), target)
        }
    };
    (case, result.is_ok())
}

fn draw_chart(random: &mut Random, target: &mut Target) -> (String, bool) {
    let viewport = random.viewport();
    let mut builder = LineChart::builder()
        .line_color(INK)
        .line_width(1 + random.below(3));
    if !random.chance(4) {
        builder = builder
            .with_x_axis(axis(random, true))
            .with_y_axis(axis(random, false));
    }
    if !random.chance(4) {
        let grid = GridSystem::builder()
            .horizontal_linear(spacing(random, viewport))
            .vertical_linear(spacing(random, viewport))
            .style(grid_style(random));
        builder = builder.with_grid(grid.build());
    }
    let chart = builder.build().expect("the chart has a colour");
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    for x in 0..2 + random.below(20) {
        let y = random.below(1000) as f32 / 8.0 - 60.0;
        data.push(Point2D::new(x as f32, y)).expect("room for 256");
    }
    let result = chart.draw(&data, chart.config(), viewport, target);
    (format!("{viewport:?}"), result.is_ok())
}

/// The ends of a horizontal line over the target that starts far to the left of
/// it. If possible, `part * length / whole` in whole numbers is not what `f64`
/// with its two roundings gives for one of its clipped ends.
fn far_line(random: &mut Random, area: Rectangle, width: u32) -> (Point, Point) {
    let pad = i64::from(width / 2 + 1);
    let left = i64::from(area.top_left.x) - pad;
    let right = i64::from(area.top_left.x) + i64::from(area.size.width) - 1 + pad;
    let y = area.top_left.y + random.below(area.size.height) as i32;
    let mut line = (Point::new(0, y), Point::new(0, y));
    for _ in 0..300 {
        let shift = random.below(12);
        line.0.x = (left - i64::from(random.next() >> 1 >> shift)).max(i32::MIN.into()) as i32;
        line.1.x = (right + i64::from(random.next() >> 1 >> shift)).min(i32::MAX.into()) as i32;
        // The library saturates the length.
        let length = line.1.x.saturating_sub(line.0.x) as f32;
        let whole = line.0.x.abs_diff(line.1.x);
        let differs = |end: i64| {
            let part = (end - i64::from(line.0.x)) as u64;
            let exact = (part as f64 / f64::from(whole) * f64::from(length)) as u64;
            exact != part * length as u64 / u64::from(whole)
        };
        if differs(left) || differs(right) {
            break;
        }
    }
    line
}

fn draw_straight(random: &mut Random, target: &mut Target) -> (String, bool) {
    let style = random.style();
    let (mut a, mut b) = if random.chance(3) {
        far_line(random, target.area, style.width)
    } else {
        let (a, b) = (random.point(), random.point());
        (a, Point::new(b.x, a.y))
    };
    if random.chance(2) {
        (a, b) = (Point::new(a.y, a.x), Point::new(b.y, b.x));
    }
    if random.chance(2) {
        (a, b) = (b, a);
    }
    draw_line(random, a, b, style, target)
}

fn draw_diagonal(random: &mut Random, target: &mut Target) -> (String, bool) {
    let (a, b, style) = (random.point(), random.point(), random.style());
    draw_line(random, a, b, style, target)
}

/// A line from the caller, through one of the public methods
fn draw_line(
    random: &mut Random,
    a: Point,
    b: Point,
    style: LineStyle<Rgb565>,
    target: &mut Target,
) -> (String, bool) {
    let method = random.below(6);
    let case = format!(
        "method {method} {:?} w{} {a:?}-{b:?} on {:?}",
        style.pattern, style.width, target.area
    );
    let axis = DefaultAxisRenderer::new();
    let result = match method {
        0 => axis.draw_axis_line(a, b, &style, target),
        1 => AxisRenderer::draw_grid_line(&axis, a, b, &style, target),
        2 => DefaultGridRenderer.draw_major_line(a, b, &style, target),
        _ => GridRenderer::draw_grid_line(&DefaultGridRenderer, a, b, &style, target),
    };
    (case, result.is_ok())
}

type Draw = fn(&mut Random, &mut Target) -> (String, bool);

const FAMILIES: [(&str, Draw); 5] = [
    ("axis", draw_axis),
    ("grid", draw_grid),
    ("chart", draw_chart),
    ("straight", draw_straight),
    ("diagonal", draw_diagonal),
];

fn main() -> std::io::Result<()> {
    let cases = std::env::args().nth(1).and_then(|n| n.parse().ok());
    let cases: u64 = cases.expect("usage: compare <cases per family>");
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for (family, (name, draw)) in FAMILIES.into_iter().enumerate() {
        for case in 0..cases {
            let mut random = Random::new(family, case);
            let corner = match random.below(8) {
                0 => Point::new(random.below(80) as i32 - 40, random.below(80) as i32 - 40),
                1 => Point::new(i32::MAX - 200, i32::MIN + 100),
                _ => Point::zero(),
            };
            let calls = if random.chance(10) {
                random.below(12)
            } else {
                u32::MAX
            };
            let mut target = Target::new(Rectangle::new(corner, Size::new(64, 48)), calls);
            let (what, ok) = draw(&mut random, &mut target);
            let (picture, lit) = target.picture();
            writeln!(
                out,
                "{name} {case}: {what}: {} calls={} {:016x} lit={lit} {picture:016x}",
                if ok { "ok" } else { "error" },
                target.calls,
                target.hash,
            )?;
        }
    }
    writeln!(out, "DONE")?;
    out.flush()
}
