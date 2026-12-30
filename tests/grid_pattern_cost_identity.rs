//! Horizontal and vertical patterned grid lines are stepped in integers. These
//! tests compare every call on the draw target, and the returned result, with
//! a copy of the `f32` calculation used before ([`old_grid_line`]). The calls
//! of sloping lines, which keep that calculation and depend on the square root
//! of the math backend, are pinned as one hash per backend.
//!
//! Run per backend with
//! `cargo test --no-default-features --features <backend> --test grid_pattern_cost_identity`.

use embedded_charts::error::{ChartError, ChartResult};
use embedded_charts::grid::{DefaultGridRenderer, GridRenderer};
use embedded_charts::style::{LinePattern, LineStyle};
use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{Circle, PrimitiveStyle, Rectangle},
};

const PATTERNS: [LinePattern; 3] = [
    LinePattern::Dashed,
    LinePattern::Dotted,
    LinePattern::DashDot,
];

// ---------------------------------------------------------------------------
// The draw target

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
        let calls = Vec::new();
        Self {
            area,
            accepts,
            calls,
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

// ---------------------------------------------------------------------------
// The old calculation for horizontal and vertical lines, with copies of the
// private helpers it used

fn clip_span(
    (a, b): (i32, i32),
    (origin, size): (i32, u32),
    across: i32,
    (across_origin, across_size): (i32, u32),
    pad: i32,
) -> Option<(i32, i32)> {
    let limits = |origin: i32, size: u32| {
        (
            origin.saturating_sub(pad),
            origin.saturating_add(pad - 1).saturating_add_unsigned(size),
        )
    };
    let (lo, hi) = limits(across_origin, across_size);
    if across < lo || across > hi {
        return None;
    }
    let (lo, hi) = limits(origin, size);
    if a.max(b) < lo || a.min(b) > hi {
        return None;
    }
    Some((a.clamp(lo, hi), b.clamp(lo, hi)))
}

fn clip_straight(start: Point, end: Point, area: Rectangle, width: u32) -> Option<(Point, Point)> {
    let pad = (width / 2 + 1).min(1024) as i32;
    let x_span = (area.top_left.x, area.size.width);
    let y_span = (area.top_left.y, area.size.height);
    if start.y == end.y {
        let (sx, ex) = clip_span((start.x, end.x), x_span, start.y, y_span, pad)?;
        Some((Point::new(sx, start.y), Point::new(ex, end.y)))
    } else {
        let (sy, ey) = clip_span((start.y, end.y), y_span, start.x, x_span, pad)?;
        Some((Point::new(start.x, sy), Point::new(end.x, ey)))
    }
}

fn offset_coord(origin: i32, offset: f32) -> i32 {
    if offset < 0.0 {
        origin.saturating_sub_unsigned(-offset as u32)
    } else {
        origin.saturating_add_unsigned(offset as u32)
    }
}

fn axis_line_rect(a: Point, b: Point, width: u32) -> Option<Rectangle> {
    fn across(at: i32, before: i32, w: i32) -> (i32, u32) {
        let start = at.saturating_sub(before);
        let lost = before - at.abs_diff(start) as i32;
        (start, (w - lost) as u32)
    }
    if width == 0 {
        return None;
    }
    let w = width as i32;
    if a.y == b.y {
        let before = if a.x <= b.x { w / 2 } else { (w - 1) / 2 };
        let (y, height) = across(a.y, before, w);
        let length = a.x.abs_diff(b.x).saturating_add(1);
        Some(Rectangle::new(
            Point::new(a.x.min(b.x), y),
            Size::new(length, height),
        ))
    } else {
        let before = if a.y < b.y { (w - 1) / 2 } else { w / 2 };
        let (x, width) = across(a.x, before, w);
        let length = a.y.abs_diff(b.y).saturating_add(1);
        Some(Rectangle::new(
            Point::new(x, a.y.min(b.y)),
            Size::new(width, length),
        ))
    }
}

fn drawable_rect(rect: Rectangle, bounds: Rectangle) -> Option<Rectangle> {
    const MAX: i64 = i32::MAX as i64;
    let fits = |start: i32, len: u32| len as i64 <= MAX && start as i64 + len as i64 <= MAX;
    let (at, size) = (rect.top_left, rect.size);
    if fits(at.x, size.width) && fits(at.y, size.height) {
        return Some(rect);
    }
    let clip = |start: i32, len: u32, low: i32, extent: u32| {
        let end = (start as i64 + len as i64)
            .min(low as i64 + extent as i64)
            .min(MAX);
        let start = start.max(low);
        ((start as i64) < end).then(|| (start, (end - start as i64).min(MAX) as u32))
    };
    let (x, width) = clip(at.x, size.width, bounds.top_left.x, bounds.size.width)?;
    let (y, height) = clip(at.y, size.height, bounds.top_left.y, bounds.size.height)?;
    Some(Rectangle::new(Point::new(x, y), Size::new(width, height)))
}

fn old_dot(center: Point, color: Rgb565, target: &mut Recorder) -> ChartResult<()> {
    const LIMIT: u32 = 1 << 29;
    if center.x.unsigned_abs() > LIMIT || center.y.unsigned_abs() > LIMIT {
        return Ok(());
    }
    Circle::new(Point::new(center.x - 1, center.y - 1), 2)
        .into_styled(PrimitiveStyle::with_fill(color))
        .draw(target)
        .map_err(|_| ChartError::RenderingError)
}

/// `DefaultGridRenderer::draw_grid_line` for a patterned horizontal or vertical
/// line before the integer steps.
fn old_grid_line(
    start: Point,
    end: Point,
    style: &LineStyle<Rgb565>,
    target: &mut Recorder,
) -> ChartResult<()> {
    let Some(visible) = clip_straight(start, end, target.area, style.width) else {
        return Ok(());
    };
    let dx = end.x.saturating_sub(start.x);
    let dy = end.y.saturating_sub(start.y);
    let length = dx.unsigned_abs().max(dy.unsigned_abs()) as f32;
    if length < 1.0 {
        return Ok(());
    }
    let (unit_x, unit_y) = (dx as f32 / length, dy as f32 / length);
    let point_at = |distance: f32| {
        Point::new(
            offset_coord(start.x, distance * unit_x),
            offset_coord(start.y, distance * unit_y),
        )
    };
    let (width, height) = (start.x.abs_diff(end.x), start.y.abs_diff(end.y));
    let distance = |p: Point| {
        let (part, whole) = if width >= height {
            (start.x.abs_diff(p.x), width)
        } else {
            (start.y.abs_diff(p.y), height)
        };
        (part as u64 * length as u64 / whole as u64) as u32
    };
    let lo = distance(visible.0).saturating_sub(2);
    let hi = distance(visible.1).saturating_add(3);

    // Dash, gap, dot, gap
    let pattern: [u32; 4] = match style.pattern {
        LinePattern::Dashed => [8, 4, 0, 0],
        LinePattern::Dotted => [0, 0, 6, 0],
        _ => [8, 3, 2, 3],
    };
    let period: u32 = pattern.iter().sum();
    let dotted = pattern[0] == 0;
    let mut position = lo / period * period;
    for part in (0..4usize).cycle() {
        let step = pattern[part];
        if step == 0 {
            continue;
        }
        let from = position as f32;
        if position > hi || from > length || (from == length && !dotted) {
            break;
        }
        let next = position + step;
        if part == 0 && next >= lo {
            let to = (next as f32).min(length);
            let rect = axis_line_rect(point_at(from), point_at(to), style.width)
                .and_then(|rect| drawable_rect(rect, target.area));
            if let Some(rect) = rect {
                target
                    .fill_solid(&rect, style.color)
                    .map_err(|_| ChartError::RenderingError)?;
            }
        } else if part == 2 && (if dotted { position } else { next }) >= lo {
            old_dot(point_at(from), style.color, target)?;
        }
        position = next;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// The comparison

fn screen() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(320, 240))
}

fn style(pattern: LinePattern, width: u32) -> LineStyle<Rgb565> {
    LineStyle::solid(Rgb565::RED).width(width).pattern(pattern)
}

/// Number of calls, after checking that old and new code make the same ones
/// and return the same.
fn compare(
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
    let case = || format!("{start:?} to {end:?}, {style:?}, target {area:?}");
    assert_eq!(old_result, new_result, "{}", case());
    assert_eq!(old_result.is_err(), old.calls.len() > accepts, "{}", case());
    for (index, (old, new)) in old.calls.iter().zip(&new.calls).enumerate() {
        assert_eq!(old, new, "call {index}, {}", case());
    }
    assert_eq!(old.calls.len(), new.calls.len(), "calls, {}", case());
    old.calls.len()
}

/// [`compare`] for a line and its reverse, horizontal and vertical, with every
/// pattern and the widths 0 to 3. `from..to` runs along the line, `across` is
/// its other coordinate. Returns the calls per pattern.
fn compare_all(from: i32, to: i32, across: i32, area: Rectangle) -> [usize; 3] {
    let swapped = Rectangle::new(
        Point::new(area.top_left.y, area.top_left.x),
        Size::new(area.size.height, area.size.width),
    );
    PATTERNS.map(|pattern| {
        let mut calls = 0;
        for width in 0..=3 {
            let style = style(pattern, width);
            for (a, b) in [(from, to), (to, from)] {
                let (start, end) = (Point::new(a, across), Point::new(b, across));
                calls += compare(start, end, &style, area, usize::MAX);
                let (start, end) = (Point::new(across, a), Point::new(across, b));
                calls += compare(start, end, &style, swapped, usize::MAX);
            }
        }
        calls
    })
}

#[test]
fn every_length_makes_the_same_calls() {
    for length in 0..=400 {
        let calls = compare_all(10, 10 + length, 20, screen());
        assert_eq!(calls.iter().all(|n| *n > 0), length > 0, "{length}");
    }
    for length in [799, 1024, 1279, 4096, 65_537] {
        compare_all(
            3,
            3 + length,
            7,
            Rectangle::new(Point::zero(), Size::new(1280, 800)),
        );
    }
}

#[test]
fn lines_partly_outside_the_target_make_the_same_calls() {
    // Every phase of the longest pattern at both edges.
    for shift in 0..=16 {
        for (from, to) in [
            (-50 - shift, 100),
            (200, 330 + shift),
            (-1000 - shift, 1000 + shift),
            (-20 - shift, -1),
            (-shift, 0),
            (319, 325 + shift),
        ] {
            let calls = compare_all(from, to, 20, screen());
            if to >= 100 && from < 300 {
                assert!(calls.iter().all(|n| *n > 0), "{from}..{to}: {calls:?}");
            }
        }
    }
    // Along and beside the edges of the target.
    for across in [-4, -3, -2, -1, 0, 1, 238, 239, 240, 241, 242, 243] {
        compare_all(-5, 330, across, screen());
    }
    // A target that does not start at the origin.
    let area = Rectangle::new(Point::new(-700, 90), Size::new(60, 40));
    assert!(compare_all(-900, 5, 100, area).iter().all(|n| *n > 0));
    compare_all(5, 5, 5, Rectangle::zero());
}

#[test]
fn lines_near_the_i32_limits_make_the_same_calls() {
    const MIN: i32 = i32::MIN;
    const MAX: i32 = i32::MAX;
    let area = |x, y| Rectangle::new(Point::new(x, y), Size::new(300, 200));
    let mut drawn = [0; 3];
    for target in [
        area(0, 0),
        area(MIN, MIN),
        area(MAX - 300, MAX - 200),
        area(MAX - 299, MIN + 1),
        // Around 2^24, from where an `f32` does not hold every distance, and
        // around the limit of the dots.
        area((1 << 24) - 150, 0),
        area(-(1 << 24) - 150, 0),
        area((1 << 25) - 150, 0),
        area((1 << 29) - 150, (1 << 29) - 100),
        area(-(1 << 29) - 150, -(1 << 29) - 100),
    ] {
        let (left, top) = (target.top_left.x, target.top_left.y);
        for across in [top, top + 1, top + 100, top + 199] {
            for (from, to) in [
                (MIN, MAX),
                (MIN, 0),
                (MIN + 1, 1),
                (MIN, -1),
                (0, MAX),
                (-1, MAX),
                (-2, MAX - 1),
                (0, left.saturating_add(170)),
                (-7, left.saturating_add(171)),
                (left, left + 299),
                (left + 5, left + 250),
                (left.saturating_sub(33), left.saturating_add(333)),
            ] {
                let calls = compare_all(from, to, across, target);
                (0..3).for_each(|i| drawn[i] += calls[i]);
            }
        }
    }
    assert!(drawn.iter().all(|n| *n > 10_000), "{drawn:?}");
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
}

#[test]
fn random_long_lines_make_the_same_calls() {
    let mut random = Random(1);
    let mut drawn = [0; 3];
    for _ in 0..3_000 {
        // Both ends anywhere, up to 2^bits away, and a target between them.
        let limit = i32::MAX >> random.range(0, 16);
        let (from, to) = (random.range(-limit, limit), random.range(-limit, limit));
        let at = random.range(from.min(to), from.max(to));
        let area = Rectangle::new(
            Point::new(at.saturating_sub(random.range(0, 99)), 0),
            Size::new(100, 50),
        );
        let calls = compare_all(from, to, random.range(-2, 51), area);
        (0..3).for_each(|i| drawn[i] += calls[i]);
    }
    assert!(drawn.iter().all(|n| *n > 100_000), "{drawn:?}");
}

#[test]
fn a_target_that_refuses_a_call_gives_the_same_error() {
    for pattern in PATTERNS {
        for width in 1..=3 {
            let style = style(pattern, width);
            for (start, end) in [
                (Point::new(-9, 20), Point::new(80, 20)),
                (Point::new(20, 80), Point::new(20, -9)),
            ] {
                let all = compare(start, end, &style, screen(), usize::MAX);
                assert!(all > 7, "{pattern:?}: {all}");
                // The refused call is the last one.
                for accepts in 0..all {
                    let calls = compare(start, end, &style, screen(), accepts);
                    assert_eq!(calls, accepts + 1);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Sloping lines

/// FNV-1a over the calls that sloping patterned lines make.
#[cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]
#[test]
fn sloping_lines_make_the_pinned_calls() {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |values: &[i32]| {
        for byte in values.iter().flat_map(|value| value.to_le_bytes()) {
            hash = (hash ^ byte as u64).wrapping_mul(0x0100_0000_01b3);
        }
    };
    let mut calls = 0;
    for pattern in PATTERNS {
        for width in 0..=3 {
            for (start, end) in [
                ((10, 10), (11, 11)),
                ((10, 10), (290, 30)),
                ((300, 200), (20, 15)),
                ((15, 220), (40, 5)),
                ((-200, -90), (500, 333)),
                ((-3000, 100), (3000, 140)),
                ((160, 5000), (150, -5000)),
            ] {
                let mut target = Recorder::new(screen(), usize::MAX);
                DefaultGridRenderer
                    .draw_grid_line(
                        Point::new(start.0, start.1),
                        Point::new(end.0, end.1),
                        &style(pattern, width),
                        &mut target,
                    )
                    .unwrap();
                calls += target.calls.len();
                for call in &target.calls {
                    match call {
                        Call::Pixels(pixels) => {
                            eat(&[pixels.len() as i32]);
                            pixels.iter().for_each(|Pixel(p, _)| eat(&[p.x, p.y]));
                        }
                        Call::Solid(Rectangle { top_left, size }, _) => {
                            let (width, height) = (size.width as i32, size.height as i32);
                            eat(&[-1, top_left.x, top_left.y, width, height]);
                        }
                        other => panic!("{other:?}"),
                    }
                }
            }
        }
    }
    // Precedence as in `Cargo.toml`. Three backends agree on these lengths.
    let float = cfg!(any(feature = "floating-point", feature = "libm-math"));
    let pinned: (usize, u64) = if !float && cfg!(feature = "fixed-point") {
        (4111, 0xa28fe738775c6ca6)
    } else if float || cfg!(feature = "cordic-math") {
        (4111, 0xf40463c1d8d23f5e)
    } else {
        (4106, 0x599b031a6d49098a)
    };
    assert_eq!((calls, hash), pinned, "({calls}, {hash:#018x})");
}
