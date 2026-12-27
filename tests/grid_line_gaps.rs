//! Patterned grid lines on a display that shows only a part of them, and the
//! ends, limits and counts of grid lines (found by a mutation survey).

use embedded_charts::axes::{
    style::AxisStyle,
    traits::{Axis, Tick, TickGenerator},
    AxisOrientation, AxisPosition,
};
use embedded_charts::error::ChartResult;
use embedded_charts::grid::{
    CustomGrid, DefaultGridRenderer, Grid, GridOrientation, GridRenderer, GridSpacing, GridStyle,
    GridSystem, GridVisibility, LinearGrid, MajorGridStyle, TickAlignedGrid, TickBasedGrid,
};
use embedded_charts::style::{LinePattern, LineStyle};
use embedded_graphics::{pixelcolor::BinaryColor, prelude::*, primitives::Rectangle};
use std::collections::BTreeSet;

/// A display with any corner. Keeps the lit pixels and every filled area.
struct Window {
    area: Rectangle,
    lit: BTreeSet<(i32, i32)>,
    fills: Vec<Rectangle>,
}

impl Window {
    fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            area: Rectangle::new(Point::new(x, y), Size::new(width, height)),
            lit: BTreeSet::new(),
            fills: Vec::new(),
        }
    }
}

impl Dimensions for Window {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl DrawTarget for Window {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<BinaryColor>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        for Pixel(p, _) in pixels {
            if self.area.contains(p) {
                self.lit.insert((p.x, p.y));
            }
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _: BinaryColor) -> Result<(), Self::Error> {
        self.fills.push(*area);
        for p in area.intersection(&self.area).points() {
            self.lit.insert((p.x, p.y));
        }
        Ok(())
    }
}

/// The three patterns with their parts (dash, gap, dot, gap) in pixels.
const PATTERNS: [(LinePattern, [i64; 4]); 3] = [
    (LinePattern::Dashed, [8, 4, 0, 0]),
    (LinePattern::Dotted, [0, 0, 6, 0]),
    (LinePattern::DashDot, [8, 3, 2, 3]),
];

/// Whether a line of `length` pixels lights the pixel `at` pixels after its
/// start (against its direction if negative). `sign` is the direction in
/// screen coordinates: a dot covers its centre and the pixel left of or above.
fn is_lit([dash, gap, dot, last]: [i64; 4], length: i64, sign: i64, at: i64) -> bool {
    let period = dash + gap + dot + last;
    let first = at.div_euclid(period) - 1;
    (first..first + 3).any(|n| {
        let start = n * period;
        let on_dash = dash > 0 && start >= 0 && start < length;
        let centre = start + dash + gap;
        // A dotted line may end with a dot exactly at its end.
        let has_dot = dot > 0 && centre >= 0 && centre < length + i64::from(dash == 0);
        on_dash && at >= start && at <= (start + 8).min(length)
            || has_dot && (at == centre || at == centre - sign)
    })
}

/// The pattern starts at the start of the line, also where the display shows
/// only a part of it, and nothing is filled that is far from the display.
#[test]
fn a_pattern_keeps_its_phase_on_a_display_that_shows_a_part_of_the_line() {
    // (start, end) of the line and the first pixel of a display of 60 pixels.
    let mut cases = vec![
        (0, 1000, 500),
        (-5000, 5000, 0),
        (-4321, 70, 0),
        (-4321, 27, 0),
        (30, 5000, 0),
        (-8_000_000, 100_000, 0),
        (0, i32::MAX, 1 << 25),
    ];
    // The display at each place of the longest period.
    cases.extend((0..16).map(|i| (-100 - i, 300, 0)));
    for (start, end, window) in cases {
        for (a, b) in [(start, end), (end, start)] {
            // From the far end, `f32` holds only every 128th distance.
            if end == i32::MAX && a == end {
                continue;
            }
            for (pattern, parts) in PATTERNS {
                // Dots here do not fall on numbers `f32` holds either.
                if end == i32::MAX && pattern != LinePattern::Dashed {
                    continue;
                }
                for vertical in [false, true] {
                    let style = LineStyle::solid(BinaryColor::On).pattern(pattern);
                    let (mut target, from, to) = if vertical {
                        let target = Window::new(0, window, 20, 60);
                        (target, Point::new(9, a), Point::new(9, b))
                    } else {
                        let target = Window::new(window, 0, 60, 20);
                        (target, Point::new(a, 9), Point::new(b, 9))
                    };
                    DefaultGridRenderer
                        .draw_grid_line(from, to, &style, &mut target)
                        .unwrap();

                    let name = format!("{pattern:?} {from:?} to {to:?}");
                    let sign = if b > a { 1 } else { -1 };
                    let length = i64::from(a.abs_diff(b));
                    for pixel in window..window + 60 {
                        let at = (i64::from(pixel) - i64::from(a)) * sign;
                        let lit =
                            target
                                .lit
                                .contains(&if vertical { (9, pixel) } else { (pixel, 9) });
                        assert_eq!(lit, is_lit(parts, length, sign, at), "{name}: {pixel}");
                    }
                    assert!(!target.fills.is_empty(), "{name}");
                    let near = target.area.offset(16);
                    for fill in &target.fills {
                        assert!(near.contains(fill.top_left), "{name}: {fill:?} is far away");
                    }
                }
            }
        }
    }
}

/// Draws one patterned or solid line on `target`.
fn line(target: &mut Window, from: (i32, i32), to: (i32, i32), pattern: LinePattern, width: u32) {
    let style = LineStyle::solid(BinaryColor::On)
        .pattern(pattern)
        .width(width);
    DefaultGridRenderer
        .draw_grid_line(from.into(), to.into(), &style, target)
        .unwrap();
}

/// The stroke of a line beside the display still reaches into it.
#[test]
fn a_thick_patterned_line_beside_the_display_is_seen() {
    let lit = |from, to| {
        let mut target = Window::new(0, 0, 40, 40);
        line(&mut target, from, to, LinePattern::Dashed, 7);
        target.lit
    };
    // Rows (or columns) -3..=3 of a stroke of 7 pixels around -2 and 41.
    assert!(lit((0, -2), (39, -2)).contains(&(0, 1)));
    assert!(lit((0, 41), (39, 41)).contains(&(0, 38)));
    assert!(lit((-2, 0), (-2, 39)).contains(&(1, 0)));
    assert!(lit((41, 0), (41, 39)).contains(&(38, 0)));
    // Almost horizontal and almost vertical.
    assert!(!lit((0, -3), (39, -2)).is_empty());
    assert!(!lit((41, 0), (42, 39)).is_empty());
}

/// `LinePattern::Custom` is drawn as a solid line.
#[test]
fn a_custom_pattern_is_a_solid_line() {
    for to in [(30, 5), (5, 30), (30, 20)] {
        let lit = |pattern| {
            let mut target = Window::new(0, 0, 40, 40);
            line(&mut target, (5, 5), to, pattern, 1);
            target.lit
        };
        assert_eq!(lit(LinePattern::Custom), lit(LinePattern::Solid), "{to:?}");
    }
}

/// A line to the next pixel covers both pixels.
#[test]
fn a_dashed_line_to_the_next_pixel_has_two_pixels() {
    for to in [(6, 5), (4, 5), (5, 6), (5, 4)] {
        let mut target = Window::new(0, 0, 40, 40);
        line(&mut target, (5, 5), to, LinePattern::Dashed, 1);
        assert_eq!(target.lit, BTreeSet::from([(5, 5), to]));
    }
}

/// Dots are drawn up to a distance of 2^29 pixels from the origin.
#[test]
fn dots_are_drawn_up_to_2_to_the_29() {
    const FAR: i32 = 1 << 29;
    for at in [FAR, -FAR] {
        let mut target = Window::new(at - 20, 0, 40, 40);
        line(&mut target, (at, 0), (at, 39), LinePattern::Dotted, 1);
        assert!(target.lit.contains(&(at, 6)), "column {at}");
        let mut target = Window::new(0, at - 20, 40, 40);
        line(&mut target, (0, at), (39, at), LinePattern::Dotted, 1);
        assert!(target.lit.contains(&(6, at)), "row {at}");
    }
}

/// A dash of a diagonal line that happens to be straight is one fill.
#[test]
fn straight_dashes_of_a_diagonal_line_are_fills() {
    let mut target = Window::new(0, 0, 200, 40);
    // The row changes only at the end of the line.
    line(&mut target, (0, 5), (199, 6), LinePattern::Dashed, 1);
    // 17 dashes, of which the last may be diagonal.
    assert!(target.fills.len() >= 16, "{} fills", target.fills.len());
}

/// The end of the part of a flat line that a display shows is rounded, and a dot
/// reaches one row up, so the dot on the row below the display is still seen.
#[test]
fn a_dot_whose_centre_is_just_below_the_display_is_seen() {
    let mut target = Window::new(300, 0, 60, 24);
    line(&mut target, (397, 20), (229, 35), LinePattern::Dotted, 1);
    let last_row = |&(x, y): &(i32, i32)| y == 23 && (345..=353).contains(&x);
    assert!(target.lit.iter().any(last_row), "{:?}", target.lit);
}

/// The length of a line is right in every direction, also where one side is
/// far longer than the other, so the marks do not drift from their places.
#[test]
fn marks_of_a_steep_or_flat_line_keep_their_period_in_every_direction() {
    // (long side, short side)
    for (long, short) in [(1100, 20), (2400, 700), (3600, 20), (4800, 20)] {
        for (dx, dy) in [
            (long, short),
            (-long, short),
            (long, -short),
            (-long, -short),
            (short, long),
            (short, -long),
            (-short, long),
            (-short, -long),
        ] {
            let length = f64::from(dx).hypot(f64::from(dy));
            let mut target = Window::new(-5000, -5000, 10_000, 10_000);
            line(&mut target, (0, 0), (dx, dy), LinePattern::Dotted, 1);
            // A dot is filled in two rows, the upper one first.
            assert_eq!(target.fills.len(), 2 * ((length / 6.0) as usize + 1));
            for (i, dot) in target.fills.iter().step_by(2).enumerate() {
                let part = 6.0 * i as f64 / length;
                let (x, y) = (part * f64::from(dx), part * f64::from(dy));
                let centre = dot.top_left + Point::new(1, 1);
                assert!(
                    (f64::from(centre.x) - x).abs() <= 1.3
                        && (f64::from(centre.y) - y).abs() <= 1.3,
                    "({dx}, {dy}): dot {i} is at {centre:?}, exact ({x:.1}, {y:.1})"
                );
            }
        }
    }
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

/// An axis whose ticks are at the given screen positions.
#[derive(Clone)]
struct TicksAt(Vec<i32>, AxisStyle<BinaryColor>);

fn ticks_at(positions: impl IntoIterator<Item = i32>) -> TicksAt {
    TicksAt(positions.into_iter().collect(), AxisStyle::new())
}

impl TickGenerator<i32> for TicksAt {
    fn generate_ticks(&self, _: i32, _: i32, max_ticks: usize) -> heapless::Vec<Tick<i32>, 32> {
        let ticks = self.0.iter().take(max_ticks.min(32));
        ticks.map(|&at| Tick::major(at, "")).collect()
    }
    fn preferred_tick_count(&self) -> usize {
        self.0.len()
    }
    fn set_preferred_tick_count(&mut self, _: usize) {}
}

impl Axis<i32, BinaryColor> for TicksAt {
    type TickGenerator = Self;
    type Style = AxisStyle<BinaryColor>;
    fn min(&self) -> i32 {
        0
    }
    fn max(&self) -> i32 {
        1000
    }
    fn orientation(&self) -> AxisOrientation {
        AxisOrientation::Horizontal
    }
    fn position(&self) -> AxisPosition {
        AxisPosition::Bottom
    }
    fn transform_value(&self, value: i32, _: Rectangle) -> i32 {
        value
    }
    fn inverse_transform(&self, coordinate: i32, _: Rectangle) -> i32 {
        coordinate
    }
    fn tick_generator(&self) -> &Self {
        self
    }
    fn style(&self) -> &Self::Style {
        &self.1
    }
    fn draw<D: DrawTarget<Color = BinaryColor>>(&self, _: Rectangle, _: &mut D) -> ChartResult<()> {
        Ok(())
    }
    fn required_space(&self) -> u32 {
        0
    }
}

/// Without minor lines, which no switch here is about.
fn major_only(visibility: GridVisibility) -> GridStyle<BinaryColor> {
    GridStyle::new()
        .with_major(MajorGridStyle::new(LineStyle::solid(BinaryColor::On)))
        .with_minor_enabled(false)
        .with_visibility(visibility)
}

const ORIENTATIONS: [GridOrientation; 2] = [GridOrientation::Horizontal, GridOrientation::Vertical];

/// The visibility flags of the style hide the lines of every kind of grid.
#[test]
fn hidden_major_lines_are_not_drawn() {
    let area = rect(0, 0, 100, 100);
    let axis = ticks_at([20, 50]);
    for (visibility, seen) in [
        (GridVisibility::new(true, true, true, true), true),
        (GridVisibility::new(true, true, false, true), false),
        (GridVisibility::new(false, false, true, true), false),
    ] {
        for o in ORIENTATIONS {
            let style = major_only(visibility);
            let mut targets = [(); 4].map(|()| Window::new(0, 0, 100, 100));
            LinearGrid::new(o, GridSpacing::Pixels(20))
                .with_style(style.clone())
                .draw(area, &mut targets[0])
                .unwrap();
            CustomGrid::new(o)
                .with_lines(&[30])
                .with_style(style.clone())
                .draw(area, &mut targets[1])
                .unwrap();
            let ticks = TickBasedGrid::<i32, BinaryColor>::new(o).with_style(style);
            ticks.draw(area, &mut targets[2]).unwrap();
            ticks.draw_with_axis(area, &axis, &mut targets[3]).unwrap();
            for (i, target) in targets.iter().enumerate() {
                assert_eq!(
                    !target.lit.is_empty(),
                    seen,
                    "grid {i}, {o:?}, {visibility:?}"
                );
            }
        }
    }
}

/// The far end of a line is limited to the `i32` range, not wrapped around.
#[test]
fn lines_of_a_huge_viewport_cross_the_display() {
    for (o, area, shown) in [
        (
            GridOrientation::Horizontal,
            rect(5, 0, u32::MAX, 50),
            (39, 20),
        ),
        (
            GridOrientation::Vertical,
            rect(0, 5, 50, u32::MAX),
            (20, 39),
        ),
    ] {
        let mut target = Window::new(0, 0, 40, 40);
        CustomGrid::new(o)
            .with_lines(&[20])
            .with_style(major_only(GridVisibility::all()))
            .draw(area, &mut target)
            .unwrap();
        assert!(target.lit.contains(&shown), "{o:?}");
    }
}

/// The 64 lines that `calculate_positions` can return are drawn, no fewer.
#[test]
fn a_grid_of_many_lines_has_64() {
    for o in ORIENTATIONS {
        let grid = LinearGrid::new(o, GridSpacing::Pixels(1))
            .with_style(major_only(GridVisibility::all()));
        let area = rect(0, 0, 100, 100);
        let positions = grid.calculate_positions(area);
        assert_eq!(positions[..], (1..=64).collect::<Vec<_>>()[..]);
        let mut target = Window::new(0, 0, 100, 100);
        grid.draw(area, &mut target).unwrap();
        assert_eq!(target.fills.len(), 64);
    }
}

/// Two steps of 2^31 pixels do not start again at 0.
#[test]
fn a_huge_spacing_gives_one_line() {
    for o in ORIENTATIONS {
        let grid = LinearGrid::<BinaryColor>::new(o, GridSpacing::Pixels(1 << 31));
        let positions = grid.calculate_positions(rect(i32::MIN, i32::MIN, u32::MAX, u32::MAX));
        assert_eq!(positions[..], [0]);
    }
}

/// As many lines are drawn as positions are reported.
#[test]
fn a_tick_grid_draws_every_position_it_reports() {
    let axis = ticks_at((0..32).map(|i| 3 * i));
    let area = rect(0, 0, 200, 200);
    for o in ORIENTATIONS {
        let grid = TickBasedGrid::<i32, BinaryColor>::new(o);
        let positions = grid.calculate_tick_positions(area, &axis);
        assert!(positions.len() > 10);
        let mut target = Window::new(0, 0, 200, 200);
        grid.draw_with_axis(area, &axis, &mut target).unwrap();
        assert_eq!(target.fills.len(), positions.len(), "{o:?}");
    }
}

/// The lines that a grid system draws for the ticks of an x and of a y axis.
fn system_lines(area: Rectangle, ticks: &TicksAt) -> [Vec<Rectangle>; 2] {
    let system = GridSystem::<BinaryColor>::new();
    [(Some(ticks), None), (None, Some(ticks))].map(|(x_axis, y_axis)| {
        let mut target = Window::new(0, 0, 200, 200);
        system
            .draw_with_axes(area, x_axis, y_axis, &mut target)
            .unwrap();
        target.fills
    })
}

/// Asserts that there is one line per position, each from the start of the
/// viewport to its last pixel or one past it. `side` is the length of the
/// viewport along the lines.
fn assert_lines_span(
    lines: &[Rectangle],
    positions: &[i32],
    line: fn(i32, u32) -> Rectangle,
    side: u32,
) {
    assert_eq!(lines.len(), positions.len(), "{lines:?}");
    for (drawn, &at) in lines.iter().zip(positions) {
        let allowed = [line(at, side), line(at, side + 1)];
        assert!(allowed.contains(drawn), "{drawn:?} is none of {allowed:?}");
    }
}

/// The lines at the ticks of the axes span the viewport, which starts away from
/// the origin and is not a square. As `tests/grid_value_gaps.rs` does for other
/// grids, this tolerates a line that ends one pixel past the viewport.
#[test]
fn system_lines_span_a_viewport_away_from_the_origin() {
    let positions: Vec<_> = (0..10).map(|i| 50 + 6 * i).collect();
    let ticks = ticks_at(positions.clone());
    let [columns, rows] = system_lines(rect(30, 50, 100, 60), &ticks);
    assert_lines_span(&columns, &positions, |x, h| rect(x, 50, 1, h), 60);
    assert_lines_span(&rows, &positions, |y, w| rect(30, y, w, 1), 100);
}

/// The tick at the last pixel of the viewport has a line, the one a pixel past
/// the end may have one, and ticks further out have none.
#[test]
fn a_tick_one_pixel_past_the_viewport_has_a_line() {
    let ticks = ticks_at([49, 50, 109, 110, 111]);
    let [columns, rows] = system_lines(rect(50, 50, 60, 60), &ticks);
    let column: fn(i32, u32) -> Rectangle = |x, h| rect(x, 50, 1, h);
    let row: fn(i32, u32) -> Rectangle = |y, w| rect(50, y, w, 1);
    for (lines, line) in [(columns, column), (rows, row)] {
        let positions: &[i32] = if lines.len() == 3 {
            &[50, 109, 110]
        } else {
            &[50, 109]
        };
        assert_lines_span(&lines, positions, line, 60);
    }
}

/// `draw_with_axes` documents that it draws at most the first 32 ticks.
#[test]
fn a_grid_system_draws_the_first_32_ticks() {
    let ticks = ticks_at((0..32).map(|i| 3 * i));
    let lines = system_lines(rect(0, 0, 200, 200), &ticks);
    assert_eq!(lines.map(|l| l.len()), [32, 32]);
}
