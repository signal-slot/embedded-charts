//! Patterned grid lines are stepped in integers where that is possible. These
//! tests compare every call on the draw target with the `f32` calculation used
//! before, of which this file keeps a copy ([`old_grid_line`]).
//!
//! [`segment_length`], the clipping and [`draw_dash`] are the library's own: a
//! change of those changes both sides.

use super::*;
use crate::error::ChartError;
use crate::grid::types::{GridSpacing, LinearGrid};
use crate::style::{LinePattern, LineStyle};
use embedded_graphics::{
    pixelcolor::Rgb565,
    primitives::{Circle, Line, PrimitiveStyle},
};
use std::vec::Vec;

/// The calculation before the integer steps, unchanged except for the names.
struct OldLine {
    start: Point,
    unit_x: f32,
    unit_y: f32,
    length: f32,
    lo: i64,
    hi: i64,
}

impl OldLine {
    fn new(start: Point, end: Point, clipped_start: Point, clipped_end: Point) -> Self {
        let dx = end.x.saturating_sub(start.x);
        let dy = end.y.saturating_sub(start.y);
        let length = segment_length(dx, dy);
        let (unit_x, unit_y) = if length < 1.0 {
            (0.0, 0.0)
        } else {
            (dx as f32 / length, dy as f32 / length)
        };
        let along_x = start.x.abs_diff(end.x) >= start.y.abs_diff(end.y);
        let distance = |p: Point| -> f64 {
            let (part, whole) = if along_x {
                (start.x.abs_diff(p.x), start.x.abs_diff(end.x))
            } else {
                (start.y.abs_diff(p.y), start.y.abs_diff(end.y))
            };
            if whole == 0 {
                0.0
            } else {
                part as f64 / whole as f64 * length as f64
            }
        };
        Self {
            start,
            unit_x,
            unit_y,
            length,
            lo: (distance(clipped_start) as i64 - 2).max(0),
            hi: distance(clipped_end) as i64 + 3,
        }
    }

    fn point_at(&self, distance: f32) -> Point {
        Point::new(
            offset_coord(self.start.x, (distance * self.unit_x) as i64),
            offset_coord(self.start.y, (distance * self.unit_y) as i64),
        )
    }

    fn first_period(&self, period: i64) -> i64 {
        self.lo / period * period
    }
}

fn old_dot(center: Point, color: Rgb565, target: &mut Recorder) -> ChartResult<()> {
    const LIMIT: i32 = 1 << 29;
    if center.x.unsigned_abs() > LIMIT as u32 || center.y.unsigned_abs() > LIMIT as u32 {
        return Ok(());
    }
    Circle::new(Point::new(center.x - 1, center.y - 1), 2)
        .into_styled(PrimitiveStyle::with_fill(color))
        .draw(target)
        .map_err(|_| ChartError::RenderingError)
}

/// `DefaultGridRenderer::draw_grid_line` before the integer steps.
fn old_grid_line(
    start: Point,
    end: Point,
    style: &LineStyle<Rgb565>,
    target: &mut Recorder,
) -> ChartResult<()> {
    let Some((clipped_start, clipped_end)) =
        crate::axes::linear::clip_segment(start, end, target.bounding_box(), style.width / 2 + 1)
    else {
        return Ok(());
    };
    // Lengths of the parts: dash, gap, dot, gap; dots are spaced by themselves
    let parts: &[i64] = match style.pattern {
        LinePattern::Solid | LinePattern::Custom => {
            let (start, end) = (clipped_start, clipped_end);
            if style.width == 0 {
                return Ok(());
            }
            if let Some(rect) = crate::chart::axis_line::axis_line_rect(start, end, style.width) {
                return target
                    .fill_solid(&rect, style.color)
                    .map_err(|_| ChartError::RenderingError);
            }
            let width = drawable_stroke_width(start, end, style.width);
            return Line::new(start, end)
                .into_styled(PrimitiveStyle::with_stroke(style.color, width))
                .draw(target)
                .map_err(|_| ChartError::RenderingError);
        }
        LinePattern::Dashed => &[8, 4],
        LinePattern::Dotted => &[6],
        LinePattern::DashDot => &[8, 3, 2, 3],
    };
    let line = OldLine::new(start, end, clipped_start, clipped_end);
    let length = line.length;
    if length < 1.0 {
        return Ok(());
    }
    let mut current_pos = line.first_period(parts.iter().sum());
    if style.pattern == LinePattern::Dotted {
        while (current_pos as f32) <= length && current_pos <= line.hi {
            if current_pos >= line.lo {
                old_dot(line.point_at(current_pos as f32), style.color, target)?;
            }
            current_pos += parts[0];
        }
        return Ok(());
    }
    let mut index = 0;
    while (current_pos as f32) < length && current_pos <= line.hi {
        let next = current_pos + parts[index % parts.len()];
        if next >= line.lo {
            match index % parts.len() {
                0 => {
                    let next_pos = (next as f32).min(length);
                    let seg_start = line.point_at(current_pos as f32);
                    let seg_end = line.point_at(next_pos);
                    draw_dash(seg_start, seg_end, style, target)?;
                }
                2 => old_dot(line.point_at(current_pos as f32), style.color, target)?,
                _ => {}
            }
        }
        current_pos = next;
        index += 1;
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
enum Call {
    Pixels(Vec<Pixel<Rgb565>>),
    Contiguous(Rectangle, Vec<Rgb565>),
    Solid(Rectangle, Rgb565),
    Clear(Rgb565),
}

/// Records every call, and refuses all calls after the first `accepts`.
struct Recorder {
    area: Rectangle,
    accepts: usize,
    calls: Vec<Call>,
}

impl Recorder {
    fn new(area: Rectangle, accepts: usize) -> Self {
        Self {
            area,
            accepts,
            calls: Vec::new(),
        }
    }

    fn record(&mut self, call: Call) -> Result<(), &'static str> {
        self.calls.push(call);
        if self.calls.len() > self.accepts {
            return Err("refused");
        }
        Ok(())
    }
}

impl Dimensions for Recorder {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl DrawTarget for Recorder {
    type Color = Rgb565;
    type Error = &'static str;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        self.record(Call::Pixels(pixels.into_iter().collect()))
    }

    fn fill_contiguous<I: IntoIterator<Item = Rgb565>>(
        &mut self,
        area: &Rectangle,
        colors: I,
    ) -> Result<(), Self::Error> {
        self.record(Call::Contiguous(*area, colors.into_iter().collect()))
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.record(Call::Solid(*area, color))
    }

    fn clear(&mut self, color: Rgb565) -> Result<(), Self::Error> {
        self.record(Call::Clear(color))
    }
}

/// xorshift64*
struct Random(u64);

impl Random {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 32) as u32
    }

    /// From `low` to `high`, both included.
    fn range(&mut self, low: i32, high: i32) -> i32 {
        let span = (high as i64 - low as i64 + 1) as u64;
        (low as i64 + ((self.next() as u64 * span) >> 32) as i64) as i32
    }

    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.next() as usize % items.len()]
    }
}

const PATTERNS: [LinePattern; 4] = [
    LinePattern::Solid,
    LinePattern::Dashed,
    LinePattern::Dotted,
    LinePattern::DashDot,
];

fn random_style(random: &mut Random, max_width: i32) -> LineStyle<Rgb565> {
    let wide = random.range(4, max_width);
    let width = random.pick(&[1, 1, 1, 2, 3, 0, wide]) as u32;
    LineStyle::solid(random.pick(&[Rgb565::RED, Rgb565::WHITE]))
        .width(width)
        .pattern(random.pick(&PATTERNS))
}

/// How many calls the target accepts: mostly all.
fn random_limit(random: &mut Random) -> usize {
    if random.range(0, 7) == 0 {
        random.range(0, 20) as usize
    } else {
        usize::MAX
    }
}

/// A coordinate near `origin..origin + size`: inside, at an edge or beyond it.
fn near(random: &mut Random, origin: i32, size: i32) -> i32 {
    let offset = match random.range(0, 5) {
        0 => random.range(-3, 3),
        1 => size + random.range(-3, 3),
        2 => random.range(-size, 2 * size),
        _ => random.range(0, size - 1),
    };
    origin.saturating_add(offset)
}

/// The other end: near, zero length, some thousand pixels away or anywhere.
fn far(random: &mut Random, from: i32, origin: i32, size: i32) -> i32 {
    match random.range(0, 9) {
        0 => from,
        1 => from.saturating_add(random.range(-9, 9)),
        2 => from.saturating_add(random.range(-70_000, 70_000)),
        3 => from.saturating_add(random.range(-20_000_000, 20_000_000)),
        4 => random.next() as i32,
        5 => random.pick(&[i32::MIN, i32::MAX]),
        _ => near(random, origin, size),
    }
}

/// Number of calls, after checking that old and new code make the same ones.
fn compare_line(
    start: Point,
    end: Point,
    style: &LineStyle<Rgb565>,
    area: Rectangle,
    accepts: usize,
) -> usize {
    let mut old = Recorder::new(area, accepts);
    let mut new = Recorder::new(area, accepts);
    let old_result = old_grid_line(start, end, style, &mut old);
    let new_result = DefaultGridRenderer.draw_grid_line(start, end, style, &mut new);
    let case = || std::format!("{start:?} to {end:?}, {style:?}, target {area:?}");
    assert_eq!(old_result, new_result, "{}", case());
    for (index, (old, new)) in old.calls.iter().zip(&new.calls).enumerate() {
        assert_eq!(old, new, "call {index}, {}", case());
    }
    assert_eq!(old.calls.len(), new.calls.len(), "calls, {}", case());
    old.calls.len()
}

#[test]
fn random_lines_make_the_same_calls() {
    const CASES: usize = 40_000;
    let mut random = Random(1);
    // Cases that drew something, by direction and pattern
    let mut drawn = [[0; 4]; 3];
    let mut refused = 0;
    for case in 0..CASES {
        let direction = case % 3;
        let (width, height) = (random.range(1, 330), random.range(1, 250));
        // Along an axis, the target may lie anywhere: a dash is one rectangle.
        // embedded-graphics overflows if it draws a sloping line far out.
        let limit = if direction == 2 { 1 << 20 } else { 1 << 29 };
        let origin = match random.range(0, 4) {
            0 => Point::new(random.range(-limit, limit), random.range(-limit, limit)),
            1 if direction < 2 => Point::new(
                random.pick(&[i32::MIN, i32::MAX - width]),
                random.pick(&[i32::MIN, i32::MAX - height]),
            ),
            _ => Point::zero(),
        };
        let area = Rectangle::new(origin, Size::new(width as u32, height as u32));
        let mut start = Point::new(
            near(&mut random, origin.x, width),
            near(&mut random, origin.y, height),
        );
        let mut end = Point::new(
            far(&mut random, start.x, origin.x, width),
            far(&mut random, start.y, origin.y, height),
        );
        match direction {
            0 => end.y = start.y,
            1 => end.x = start.x,
            _ => {}
        }
        if random.range(0, 1) == 0 {
            core::mem::swap(&mut start, &mut end);
        }
        let mut style = random_style(&mut random, if direction == 2 { 6 } else { 40 });
        if origin.x.unsigned_abs().max(origin.y.unsigned_abs()) > 1 << 29 {
            // Without a width a dash is a `Line`, which overflows out there
            style.width = style.width.max(1);
        }
        let accepts = random_limit(&mut random);
        let calls = compare_line(start, end, &style, area, accepts);
        let pattern = PATTERNS.iter().position(|p| *p == style.pattern).unwrap();
        drawn[direction][pattern] += usize::from(calls > 0);
        refused += usize::from(calls > accepts);
    }
    std::println!("drawn {drawn:?}, refused {refused}");
    assert!(drawn.iter().flatten().all(|n| *n > CASES / 50), "{drawn:?}");
    assert!(refused > CASES / 100, "{refused}");
}

#[test]
fn every_length_up_to_a_large_display_makes_the_same_calls() {
    let area = Rectangle::new(Point::zero(), Size::new(1300, 1300));
    for length in 0..=1300 {
        for pattern in PATTERNS {
            let style = LineStyle::solid(Rgb565::WHITE).pattern(pattern);
            for (start, end) in [
                (Point::new(0, 5), Point::new(length, 5)),
                (Point::new(5, 0), Point::new(5, length)),
            ] {
                compare_line(start, end, &style, area, usize::MAX);
                compare_line(end, start, &style, area, usize::MAX);
            }
        }
    }
}

#[test]
fn random_grids_make_the_same_calls() {
    let mut random = Random(2);
    let mut calls = 0;
    for _ in 0..4_000 {
        let (width, height) = (random.range(1, 330), random.range(1, 250));
        let area = Rectangle::new(Point::zero(), Size::new(width as u32, height as u32));
        let viewport = Rectangle::new(
            Point::new(
                near(&mut random, 0, width) / 2,
                near(&mut random, 0, height) / 2,
            ),
            Size::new(random.range(0, 400) as u32, random.range(0, 400) as u32),
        );
        let style = random_style(&mut random, 9);
        let accepts = random_limit(&mut random);
        // At least 8 pixels: `calculate_positions` holds 64 lines
        let spacing = GridSpacing::Pixels(random.range(8, 90) as u32);
        let horizontal = random.range(0, 1) == 0;
        let mut grid = if horizontal {
            LinearGrid::horizontal(spacing)
        } else {
            LinearGrid::vertical(spacing)
        };
        let mut grid_style = grid.style().clone();
        grid_style.major.line.line_style = style;
        grid.set_style(grid_style);

        let mut old = Recorder::new(area, accepts);
        let far = viewport.top_left + viewport.size;
        let old_result = grid
            .calculate_positions(viewport)
            .into_iter()
            .try_for_each(|at| {
                let (start, end) = if horizontal {
                    (Point::new(viewport.top_left.x, at), Point::new(far.x, at))
                } else {
                    (Point::new(at, viewport.top_left.y), Point::new(at, far.y))
                };
                old_grid_line(start, end, &style, &mut old)
            });
        let mut new = Recorder::new(area, accepts);
        let new_result = grid.draw(viewport, &mut new);
        assert_eq!(old_result, new_result, "{viewport:?}, {style:?}");
        assert!(
            old.calls == new.calls,
            "calls differ: {viewport:?}, {style:?}, target {area:?}"
        );
        calls += old.calls.len();
    }
    assert!(calls > 100_000, "{calls}");
}

/// The steps do not rely on how well the backend at hand takes the root: any
/// length up to 40 % off gives the same points and the same end.
#[test]
fn any_root_gives_the_same_points() {
    let mut random = Random(3);
    let (mut lines, mut rounded_up) = (0, 0);
    for case in 0..60_000 {
        let whole = match case % 3 {
            0 => random.range(1, 400),
            1 => random.range(1, 5_000),
            _ => random.range(1, 9_000_000),
        };
        let length = match random.range(0, 3) {
            // A few units in the last place beside the exact length
            0 => f32::from_bits(
                (whole as f32)
                    .to_bits()
                    .wrapping_add_signed(random.range(-9, 9)),
            ),
            1 => whole as f32 * (1.0 + random.range(-9_999, 9_999) as f32 * 1e-7),
            _ => whole as f32 * (1.0 + random.range(-400, 400) as f32 * 1e-3),
        };
        if length < 1.0 {
            continue;
        }
        let unit = whole as f32 / length * random.pick(&[1.0, -1.0]);
        let along_x = random.range(0, 1) == 0;
        let (unit_x, unit_y) = if along_x { (unit, 0.0) } else { (0.0, unit) };
        let start = random.pick(&[
            Point::zero(),
            Point::new(-7, 1000),
            Point::new(i32::MAX - 20, i32::MIN + 20),
        ]);
        let new = PatternLine {
            start,
            unit_x,
            unit_y,
            length,
            steps: AxisSteps::new(unit_x, unit_y, length),
            lo: 0,
            hi: 0,
        };
        let old = OldLine {
            start,
            unit_x,
            unit_y,
            length,
            lo: 0,
            hi: 0,
        };
        lines += usize::from(new.steps.is_some());
        let last = length as i64;
        for i in 0..200 {
            let distance = match i {
                0..=99 => i,
                100..=109 => last + i - 104,
                _ => random.range(0, last as i32) as i64,
            }
            .max(0);
            let exact = distance as f32;
            assert_eq!(
                new.point_at(distance),
                old.point_at(exact.min(length)),
                "distance {distance}, unit {unit:e}, length {length}"
            );
            assert_eq!(
                Some(new.compare(distance)),
                exact.partial_cmp(&length),
                "distance {distance}, length {length}"
            );
            // Where the `f32` product is a pixel further than the exact one
            let product = exact.min(length) as f64 * unit.abs() as f64;
            rounded_up += usize::from((product as f32) as i64 != product as i64);
        }
    }
    std::println!("{lines} lines in integers, {rounded_up} products rounded up");
    assert!(lines > 20_000, "{lines}");
    assert!(rounded_up > 10_000, "{rounded_up}");
}
