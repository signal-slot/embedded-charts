//! `ChartRenderer` draws the `LineStyle::pattern`, and `draw_grid` always returns.

use core::convert::Infallible;
use embedded_charts::{
    render::{ChartRenderer, ClippingRenderer},
    style::{LinePattern, LineStyle},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const SIDE: i32 = 64;
const INK: Rgb565 = Rgb565::RED;

/// A 64 x 64 display that drops pixels outside of it and counts the calls
struct Canvas {
    pixels: Vec<bool>,
    pixel_streams: usize,
    fills: usize,
    /// Pixels it accepts before it gives up, so that an endless loop fails
    budget: usize,
}

impl Canvas {
    fn new() -> Self {
        Self {
            pixels: vec![false; (SIDE * SIDE) as usize],
            pixel_streams: 0,
            fills: 0,
            budget: 1_000_000,
        }
    }

    fn set(&mut self, p: Point) {
        self.budget = self.budget.checked_sub(1).expect("drawing does not end");
        if (0..SIDE).contains(&p.x) && (0..SIDE).contains(&p.y) {
            self.pixels[(p.y * SIDE + p.x) as usize] = true;
        }
    }

    fn at(&self, x: i32, y: i32) -> bool {
        self.pixels[(y * SIDE + x) as usize]
    }

    fn points(&self) -> Vec<(i32, i32)> {
        (0..SIDE)
            .flat_map(|y| (0..SIDE).map(move |x| (x, y)))
            .filter(|&(x, y)| self.at(x, y))
            .collect()
    }

    /// `#` for a drawn and `.` for an empty pixel of row `y`, columns `0..width`
    fn row(&self, y: i32, width: i32) -> String {
        (0..width)
            .map(|x| if self.at(x, y) { '#' } else { '.' })
            .collect()
    }

    /// Like [`row`](Self::row), for column `x`
    fn column(&self, x: i32, height: i32) -> String {
        (0..height)
            .map(|y| if self.at(x, y) { '#' } else { '.' })
            .collect()
    }
}

impl OriginDimensions for Canvas {
    fn size(&self) -> Size {
        Size::new_equal(SIDE as u32)
    }
}

impl DrawTarget for Canvas {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Infallible> {
        self.pixel_streams += 1;
        for Pixel(p, _) in pixels {
            self.set(p);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _: Rgb565) -> Result<(), Infallible> {
        self.fills += 1;
        for p in area.points() {
            self.set(p);
        }
        Ok(())
    }
}

fn style(pattern: LinePattern, width: u32) -> LineStyle<Rgb565> {
    LineStyle::solid(INK).width(width).pattern(pattern)
}

fn line(start: (i32, i32), end: (i32, i32), pattern: LinePattern, width: u32) -> Canvas {
    let mut canvas = Canvas::new();
    ChartRenderer::draw_line(
        start.into(),
        end.into(),
        &style(pattern, width),
        &mut canvas,
    )
    .unwrap();
    canvas
}

fn polyline(points: &[(i32, i32)], pattern: LinePattern, width: u32) -> Canvas {
    let points: Vec<Point> = points.iter().map(|&p| p.into()).collect();
    let mut canvas = Canvas::new();
    ChartRenderer::draw_polyline(&points, &style(pattern, width), &mut canvas).unwrap();
    canvas
}

fn grid(area: Rectangle, spacing: Size, pattern: LinePattern, width: u32) -> Canvas {
    let mut canvas = Canvas::new();
    ChartRenderer::draw_grid(area, spacing, &style(pattern, width), &mut canvas).unwrap();
    canvas
}

const PATTERNS: [LinePattern; 3] = [
    LinePattern::Dashed,
    LinePattern::Dotted,
    LinePattern::DashDot,
];

/// The documented rows of 24 steps for widths 1 and 2
const STEPS: [(LinePattern, u32, &str); 6] = [
    (LinePattern::Dashed, 1, "####..####..####..####.."),
    (LinePattern::Dotted, 1, "#.#.#.#.#.#.#.#.#.#.#.#."),
    (LinePattern::DashDot, 1, "####..#..####..#..####.."),
    (LinePattern::Dashed, 2, "########....########...."),
    (LinePattern::Dotted, 2, "##..##..##..##..##..##.."),
    (LinePattern::DashDot, 2, "########....##....######"),
];

#[test]
fn horizontal_and_vertical_lines_show_the_pattern() {
    for (pattern, width, steps) in STEPS {
        let what = format!("{pattern:?} {width}");
        let reversed: String = steps.chars().rev().collect();
        // The pattern starts at `start`, in every direction
        assert_eq!(
            line((0, 30), (23, 30), pattern, width).row(30, 24),
            steps,
            "{what}"
        );
        assert_eq!(
            line((23, 30), (0, 30), pattern, width).row(30, 24),
            reversed,
            "{what}"
        );
        assert_eq!(
            line((30, 0), (30, 23), pattern, width).column(30, 24),
            steps,
            "{what}"
        );
        assert_eq!(
            line((30, 23), (30, 0), pattern, width).column(30, 24),
            reversed,
            "{what}"
        );
    }
}

#[test]
fn diagonal_lines_show_the_pattern_along_the_major_axis() {
    for (pattern, width, steps) in STEPS {
        if width != 1 {
            continue;
        }
        // 45 degrees, mostly horizontal and mostly vertical
        for end in [(23, 23), (23, 9), (9, 23)] {
            let solid = line((0, 0), end, LinePattern::Solid, 1).points();
            let expected: Vec<_> = solid
                .into_iter()
                .filter(|&(x, y)| {
                    let step = if end.0 > end.1 { x } else { y };
                    steps.as_bytes()[step as usize] == b'#'
                })
                .collect();
            assert_eq!(
                line((0, 0), end, pattern, 1).points(),
                expected,
                "{pattern:?} {end:?}"
            );
        }
    }
}

#[test]
fn a_thick_pattern_is_the_solid_line_without_its_gaps() {
    let ends = [(50, 30), (10, 30), (30, 50), (30, 10), (50, 41), (17, 9)];
    for width in 1..=8 {
        for end in ends {
            let start = (30, 30);
            let solid = line(start, end, LinePattern::Solid, width);
            let along_x = (end.0 - start.0).abs() > (end.1 - start.1).abs();
            let length = (end.0 - start.0).abs().max((end.1 - start.1).abs());
            for pattern in PATTERNS {
                let dashed = line(start, end, pattern, width);
                let states = line((0, 0), (length, 0), pattern, width);
                let expected: Vec<_> = solid
                    .points()
                    .into_iter()
                    .filter(|&(x, y)| {
                        let step = if along_x {
                            (x - start.0) * (end.0 - start.0).signum()
                        } else {
                            (y - start.1) * (end.1 - start.1).signum()
                        };
                        states.at(step.clamp(0, length), 0)
                    })
                    .collect();
                assert_eq!(dashed.points(), expected, "{pattern:?} {width} {end:?}");
                // A line not longer than the first dash has no gap.
                if length >= 4 * width as i32 {
                    assert!(dashed.points().len() < solid.points().len());
                }
            }
        }
    }
}

#[test]
fn straight_patterned_lines_are_drawn_in_runs() {
    for (end, pattern) in [(23, 0), (0, 23)]
        .into_iter()
        .flat_map(|end| PATTERNS.map(|p| (end, p)))
    {
        let canvas = line((0, 0), end, pattern, 3);
        assert_eq!(canvas.pixel_streams, 0, "{pattern:?} {end:?}");
        assert!((1..=4).contains(&canvas.fills), "{}", canvas.fills);
    }
}

#[test]
fn a_polyline_carries_the_pattern_across_its_points() {
    for pattern in PATTERNS {
        for width in [1, 3] {
            // Split into pieces shorter than a period, one of them empty
            let points = [(0, 30), (3, 30), (3, 30), (5, 30), (12, 30), (40, 30)];
            assert_eq!(
                polyline(&points, pattern, width).points(),
                line((0, 30), (40, 30), pattern, width).points(),
                "{pattern:?} {width}"
            );
            assert_ne!(
                polyline(&points, pattern, width).points(),
                polyline(&points, LinePattern::Solid, width).points(),
                "{pattern:?} {width}"
            );
        }
        // Round a corner: the second side goes on where the first one ended
        let canvas = polyline(&[(0, 0), (9, 0), (9, 30)], pattern, 1);
        let straight = line((0, 63), (39, 63), pattern, 1);
        for step in 0..=39 {
            let (x, y) = if step <= 9 { (step, 0) } else { (9, step - 9) };
            assert_eq!(canvas.at(x, y), straight.at(step, 63), "{pattern:?} {step}");
        }
    }
}

#[test]
fn custom_is_solid() {
    for end in [(40, 5), (5, 40), (40, 40)] {
        assert_eq!(
            line((5, 5), end, LinePattern::Custom, 2).points(),
            line((5, 5), end, LinePattern::Solid, 2).points()
        );
    }
}

#[test]
fn a_pattern_of_width_zero_draws_nothing() {
    for pattern in PATTERNS {
        assert!(line((0, 0), (20, 0), pattern, 0).points().is_empty());
        assert!(line((0, 0), (20, 9), pattern, 0).points().is_empty());
    }
}

#[test]
fn far_away_straight_lines_keep_their_phase_and_end() {
    for pattern in PATTERNS {
        // 360 steps are a whole number of each pattern's periods at width 2
        let near = line((0, 30), (63, 30), pattern, 2).points();
        assert_eq!(line((-360, 30), (63, 30), pattern, 2).points(), near);
        for (start, end) in [
            ((i32::MIN, 30), (i32::MAX, 30)),
            ((i32::MAX, 30), (i32::MIN, 30)),
            ((30, i32::MIN), (30, i32::MAX)),
            ((i32::MIN, i32::MAX), (i32::MAX, i32::MAX)),
        ] {
            let canvas = line(start, end, pattern, 2);
            assert!(canvas.fills <= 64, "{}", canvas.fills);
        }
    }
}

/// The lines `draw_grid` consists of, drawn one by one
fn grid_lines(area: Rectangle, spacing: Size, pattern: LinePattern, width: u32) -> Canvas {
    let mut canvas = Canvas::new();
    let style = style(pattern, width);
    let origin = area.top_left;
    let far = origin + Point::new(area.size.width as i32 - 1, area.size.height as i32 - 1);
    let mut draw = |start, end| {
        ChartRenderer::draw_line(start, end, &style, &mut canvas).unwrap();
    };
    // An area without pixels has no grid
    if area.is_zero_sized() {
        return canvas;
    }
    if spacing.width > 0 {
        for x in (origin.x..=far.x).step_by(spacing.width as usize) {
            draw(Point::new(x, origin.y), Point::new(x, far.y));
        }
    }
    if spacing.height > 0 {
        for y in (origin.y..=far.y).step_by(spacing.height as usize) {
            draw(Point::new(origin.x, y), Point::new(far.x, y));
        }
    }
    canvas
}

#[test]
fn a_grid_with_zero_spacing_has_no_lines_in_that_direction() {
    let area = Rectangle::new(Point::new(2, 3), Size::new(40, 30));
    for pattern in [LinePattern::Solid, LinePattern::Dashed] {
        for spacing in [Size::new(0, 0), Size::new(0, 10), Size::new(10, 0)] {
            assert_eq!(
                grid(area, spacing, pattern, 1).points(),
                grid_lines(area, spacing, pattern, 1).points(),
                "{pattern:?} {spacing}"
            );
        }
    }
    assert!(grid(area, Size::zero(), LinePattern::Solid, 1)
        .points()
        .is_empty());
}

#[test]
fn a_grid_looks_like_its_lines_also_beyond_the_display() {
    let areas = [
        Rectangle::new(Point::new(2, 3), Size::new(40, 30)),
        // Sticks out on every side, so that lines are only partly visible
        Rectangle::new(Point::new(-37, -23), Size::new(150, 130)),
        Rectangle::new(Point::new(10, 10), Size::new(0, 30)),
        Rectangle::new(Point::new(200, 10), Size::new(30, 30)),
    ];
    for pattern in [LinePattern::Solid].into_iter().chain(PATTERNS) {
        for width in [1, 4] {
            for area in areas {
                let spacing = Size::new(9, 11);
                assert_eq!(
                    grid(area, spacing, pattern, width).points(),
                    grid_lines(area, spacing, pattern, width).points(),
                    "{pattern:?} {width} {area:?}"
                );
            }
        }
    }
}

#[test]
fn a_grid_ends_for_extreme_areas_and_spacings() {
    let points = [i32::MIN, -5, 0, 5, i32::MAX - 5, i32::MAX];
    let sizes = [0, 10, i32::MAX as u32, u32::MAX];
    let spacings = [0, 1, 7, i32::MAX as u32 + 1, u32::MAX];
    for pattern in [LinePattern::Solid, LinePattern::Dashed] {
        for x in points {
            for size in sizes {
                for spacing in spacings {
                    let area = Rectangle::new(Point::new(x, x), Size::new_equal(size));
                    grid(area, Size::new_equal(spacing), pattern, 1);
                }
            }
        }
    }
    // Every line of a grid over the whole coordinate range that is on the display
    let all = Rectangle::new(Point::new_equal(i32::MIN), Size::new_equal(u32::MAX));
    let canvas = grid(all, Size::new_equal(16), LinePattern::Solid, 1);
    // `i32::MIN` is a multiple of 16
    assert_eq!(canvas.row(1, 17), "#...............#");
    assert_eq!(canvas.row(16, 17), "#################");
}

#[test]
fn clip_line_accepts_every_coordinate() {
    const VALUES: [i32; 8] = [i32::MIN, i32::MIN + 1, -1, 0, 1, 63, i32::MAX - 1, i32::MAX];
    let bounds = [
        Rectangle::new(Point::zero(), Size::new_equal(64)),
        Rectangle::new(Point::new_equal(i32::MIN), Size::new_equal(u32::MAX)),
        Rectangle::new(Point::new_equal(i32::MAX - 9), Size::new_equal(10)),
    ];
    for bounds in bounds {
        let inside = |p: Point| {
            let offset = |v: i32, start: i32| i64::from(v) - i64::from(start);
            (0..i64::from(bounds.size.width)).contains(&offset(p.x, bounds.top_left.x))
                && (0..i64::from(bounds.size.height)).contains(&offset(p.y, bounds.top_left.y))
        };
        // Every combination of four values
        for n in 0..VALUES.len().pow(4) {
            let [a, b, c, d] = [0, 1, 2, 3].map(|i| VALUES[n / VALUES.len().pow(i) % VALUES.len()]);
            let (start, end) = (Point::new(a, b), Point::new(c, d));
            if let Some((p, q)) = ClippingRenderer::clip_line(start, end, bounds) {
                assert!(inside(p) && inside(q), "{start} {end} {bounds:?}");
            }
        }
    }
}
