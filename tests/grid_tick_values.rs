//! A grid drawn with an axis asks the tick generator for the values of the
//! ticks only. The lines must be those of `generate_ticks`, for the built-in
//! generator, which makes no labels then, and for one that implements nothing
//! but the required methods.

use embedded_charts::axes::{
    linear::LinearAxis,
    ticks::LinearTickGenerator,
    traits::{Axis, AxisValue, Tick, TickGenerator},
    AxisOrientation, AxisPosition,
};
use embedded_charts::error::ChartResult;
use embedded_charts::grid::{
    traits::{Grid, TickAlignedGrid},
    CustomGrid, GridOrientation, GridSpacing, GridStyle, GridSystem, LinearGrid, TickBasedGrid,
};
use embedded_charts::style::LinePattern;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle, Pixel};

/// One call on the draw target.
#[derive(Debug, Clone, PartialEq)]
enum Call {
    Fill(Rectangle, Rgb565),
    Pixels(Vec<Pixel<Rgb565>>),
}

/// Records every call, in order.
struct Recorder {
    area: Rectangle,
    calls: Vec<Call>,
}

impl Recorder {
    fn new(area: Rectangle) -> Self {
        Self {
            area,
            calls: Vec::new(),
        }
    }
}

impl Dimensions for Recorder {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl DrawTarget for Recorder {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        self.calls.push(Call::Pixels(pixels.into_iter().collect()));
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.calls.push(Call::Fill(*area, color));
        Ok(())
    }
}

/// A generator as written outside the crate: the required methods only.
struct OnlyGenerate(LinearTickGenerator);

impl<T: AxisValue> TickGenerator<T> for OnlyGenerate {
    fn generate_ticks(&self, min: T, max: T, max_ticks: usize) -> heapless::Vec<Tick<T>, 32> {
        self.0.generate_ticks(min, max, max_ticks)
    }

    fn preferred_tick_count(&self) -> usize {
        TickGenerator::<T>::preferred_tick_count(&self.0)
    }

    fn set_preferred_tick_count(&mut self, count: usize) {
        TickGenerator::<T>::set_preferred_tick_count(&mut self.0, count);
    }
}

/// `inner` with another tick generator.
struct OtherTicks<T> {
    inner: LinearAxis<T, Rgb565>,
    generator: OnlyGenerate,
}

impl<T: AxisValue> Axis<T, Rgb565> for OtherTicks<T> {
    type TickGenerator = OnlyGenerate;
    type Style = ();

    fn min(&self) -> T {
        self.inner.min()
    }
    fn max(&self) -> T {
        self.inner.max()
    }
    fn orientation(&self) -> AxisOrientation {
        self.inner.orientation()
    }
    fn position(&self) -> AxisPosition {
        self.inner.position()
    }
    fn transform_value(&self, value: T, viewport: Rectangle) -> i32 {
        self.inner.transform_value(value, viewport)
    }
    fn inverse_transform(&self, coordinate: i32, viewport: Rectangle) -> T {
        self.inner.inverse_transform(coordinate, viewport)
    }
    fn tick_generator(&self) -> &OnlyGenerate {
        &self.generator
    }
    fn style(&self) -> &() {
        &()
    }
    fn draw<D: DrawTarget<Color = Rgb565>>(&self, _: Rectangle, _: &mut D) -> ChartResult<()> {
        unreachable!("a grid does not draw the axis")
    }
    fn required_space(&self) -> u32 {
        0
    }
}

const SCREEN: Rectangle = Rectangle::new(Point::new(0, 0), Size::new(320, 240));
const VIEWPORT: Rectangle = Rectangle::new(Point::new(30, 20), Size::new(270, 200));

fn styles() -> impl Iterator<Item = GridStyle<Rgb565>> {
    [
        (LinePattern::Solid, 1),
        (LinePattern::Solid, 4),
        (LinePattern::Dashed, 1),
        (LinePattern::Dotted, 1),
        (LinePattern::DashDot, 3),
    ]
    .into_iter()
    .map(|(pattern, width)| {
        let mut style = GridStyle::new();
        style.major.line.line_style.pattern = pattern;
        style.major.line.line_style.width = width;
        style
    })
}

fn generators() -> Vec<LinearTickGenerator> {
    let mut all = Vec::new();
    for count in [2, 5, 20] {
        all.push(LinearTickGenerator::new(count));
        for ratio in [1, 4, 10] {
            all.push(LinearTickGenerator::new(count).with_minor_ticks(ratio));
        }
    }
    all
}

/// The calls of both ways to draw a grid with the ticks of `axis`.
fn calls<T, A>(axis: &A, style: &GridStyle<Rgb565>, major_only: bool) -> [Vec<Call>; 2]
where
    T: AxisValue + 'static,
    A: Axis<T, Rgb565>,
{
    let (x, y, orientation) = match axis.orientation() {
        AxisOrientation::Horizontal => (Some(axis), None, GridOrientation::Vertical),
        AxisOrientation::Vertical => (None, Some(axis), GridOrientation::Horizontal),
    };
    let mut system = GridSystem::<Rgb565>::new();
    system.set_style(style.clone());
    let mut by_system = Recorder::new(SCREEN);
    system
        .draw_with_axes::<T, _, A, A>(VIEWPORT, x, y, &mut by_system)
        .unwrap();

    let mut by_grid = Recorder::new(SCREEN);
    TickBasedGrid::<T, Rgb565>::new(orientation)
        .with_style(style.clone())
        .with_major_ticks_only(major_only)
        .draw_with_axis(VIEWPORT, axis, &mut by_grid)
        .unwrap();
    [by_system.calls, by_grid.calls]
}

/// Compares the two generators; returns the largest number of ticks seen.
fn compare<T: AxisValue + core::fmt::Debug + 'static>(ranges: &[(T, T)]) -> usize {
    let mut most = 0;
    for &(min, max) in ranges {
        for generator in generators() {
            let ticks: heapless::Vec<Tick<T>, 32> = generator.generate_ticks(min, max, 32);
            most = most.max(ticks.len());
            for (orientation, position) in [
                (AxisOrientation::Horizontal, AxisPosition::Bottom),
                (AxisOrientation::Vertical, AxisPosition::Left),
            ] {
                let axis = LinearAxis::<T, Rgb565>::new(min, max, orientation, position)
                    .with_tick_generator(generator.clone());
                let other = OtherTicks {
                    inner: axis.clone(),
                    generator: OnlyGenerate(generator.clone()),
                };
                for style in styles() {
                    for major_only in [false, true] {
                        let built_in = calls(&axis, &style, major_only);
                        let case = format!("{min:?}..{max:?}, {generator:?}, {style:?}");
                        assert!(
                            built_in == calls(&other, &style, major_only),
                            "different lines: {case}"
                        );
                        // One fill for each tick of a solid grid
                        if style.major.line.line_style.pattern == LinePattern::Solid {
                            let majors = ticks.iter().filter(|tick| tick.is_major).count();
                            let lines = if major_only { majors } else { ticks.len() };
                            assert_eq!(built_in[0].len(), ticks.len(), "{case}");
                            assert_eq!(built_in[1].len(), lines, "{case}");
                        }
                    }
                }
            }
        }
    }
    most
}

#[test]
fn f32_lines_are_those_of_a_generator_with_generate_ticks_only() {
    let most = compare(&[
        (0.0f32, 10.0),
        (0.0, 9.5),
        (-45.0, 45.0),
        (0.1, 0.9),
        (-1.0e-7, 3.0e-7),
        (0.0, 1.0e10),
        (5.0, 5.0),
    ]);
    // The capacity of the `Vec` is reached
    assert_eq!(most, 32);
}

#[test]
fn i32_lines_are_those_of_a_generator_with_generate_ticks_only() {
    let most = compare(&[(0, 100), (0, 3), (-1_000_000, 1_000_000), (7, 7)]);
    assert_eq!(most, 32);
}

/// An axis value that must not be formatted.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
struct Unlabeled(f32);

impl core::fmt::Display for Unlabeled {
    fn fmt(&self, _: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        panic!("a grid line needs no label")
    }
}

impl AxisValue for Unlabeled {
    fn to_f32(self) -> f32 {
        self.0
    }
    fn from_f32(value: f32) -> Self {
        Self(value)
    }
    fn nice_step(range: Self) -> Self {
        Self(f32::nice_step(range.0))
    }
    fn format(&self) -> heapless::String<16> {
        panic!("a grid line needs no label")
    }
}

#[test]
fn the_built_in_generator_makes_no_label_for_a_grid() {
    for generator in generators() {
        let axis = |min, max| {
            LinearAxis::<_, Rgb565>::new(min, max, AxisOrientation::Vertical, AxisPosition::Left)
                .with_tick_generator(generator.clone())
        };
        for style in styles() {
            let unlabeled = calls(&axis(Unlabeled(0.0), Unlabeled(9.5)), &style, false);
            let expected = OtherTicks {
                inner: LinearAxis::new(0.0, 9.5, AxisOrientation::Vertical, AxisPosition::Left),
                generator: OnlyGenerate(generator.clone()),
            };
            assert!(unlabeled == calls::<f32, _>(&expected, &style, false));
        }
    }
}

#[test]
fn a_tick_generator_can_still_be_a_trait_object() {
    let generator: &dyn TickGenerator<f32> = &OnlyGenerate(LinearTickGenerator::new(5));
    assert!(!generator.generate_ticks(0.0, 1.0, 32).is_empty());
}

/// `LinearGrid::draw` stops at the far edge of the target. `CustomGrid` tries
/// every position it is given, so it shows what must be drawn.
#[test]
fn a_linear_grid_draws_every_line_that_reaches_the_target() {
    const MAX: i32 = i32::MAX;
    const MIN: i32 = i32::MIN;
    // (target, viewport) as start and size on the axis across the lines
    let mut cases = vec![
        ((0, 240), (0, 240)),
        ((0, 240), (0, 960)),
        ((0, 240), (-500, 960)),
        ((0, 240), (300, 960)),
        ((0, 240), (-960, 960)),
        ((0, 0), (0, 240)),
        ((-100, 50), (-300, 960)),
        ((100, 50), (0, 960)),
        // At the ends of `i32`, and positions that wrap around to the target
        ((0, 240), (100, u32::MAX)),
        ((0, 240), (MIN, u32::MAX)),
        ((0, 240), (MAX - 100, 960)),
        ((MAX - 240, 240), (MAX - 960, 960)),
        ((MAX - 240, 240), (MAX - 959, 960)),
        ((MAX - 240, 240), (MAX - 300, 960)),
        ((MIN, 240), (MIN, 960)),
        ((MIN, 240), (MAX - 100, 960)),
        ((MIN, u32::MAX), (-200, 960)),
    ];
    // The bands of a display, and each distance of a line from the last row
    cases.extend((0..15).map(|band| ((band * 16, 16), (0, 240))));
    cases.extend((0..30).map(|start| ((0, 40), (start, 300))));

    let spacings = [0, 1, 7, 16, 100, 1 << 31, u32::MAX - 99, u32::MAX - 49];
    let widths = [0, 1, 2, 3, 8, 41, 5000, u32::MAX];
    let mut lines = 0;
    let mut wrapped = 0;
    for &((at, size), (start, extent)) in &cases {
        for orientation in [GridOrientation::Horizontal, GridOrientation::Vertical] {
            let rect = |start, size, other| match orientation {
                GridOrientation::Horizontal => {
                    Rectangle::new(Point::new(0, start), Size::new(other, size))
                }
                GridOrientation::Vertical => {
                    Rectangle::new(Point::new(start, 0), Size::new(size, other))
                }
            };
            let (area, viewport) = (rect(at, size, 60), rect(start, extent, 50));
            for spacing in spacings {
                for width in widths {
                    for pattern in [
                        LinePattern::Solid,
                        LinePattern::Dashed,
                        LinePattern::Dotted,
                        LinePattern::DashDot,
                    ] {
                        let mut style = GridStyle::new();
                        style.major.line.line_style.pattern = pattern;
                        style.major.line.line_style.width = width;
                        let grid = LinearGrid::new(orientation, GridSpacing::Pixels(spacing))
                            .with_style(style.clone());
                        let positions = grid.calculate_positions(viewport);
                        let every = CustomGrid::new(orientation)
                            .with_lines(&positions)
                            .with_style(style);

                        let mut drawn = Recorder::new(area);
                        grid.draw(viewport, &mut drawn).unwrap();
                        let mut expected = Recorder::new(area);
                        every.draw(viewport, &mut expected).unwrap();
                        assert!(
                            drawn.calls == expected.calls,
                            "{area:?}, {viewport:?}, {spacing} px apart, {width} px {pattern:?}"
                        );
                        lines += drawn.calls.len();
                        if start == 100 && extent == u32::MAX && spacing > 1 << 31 {
                            wrapped += drawn.calls.len();
                        }
                    }
                }
            }
        }
    }
    assert!(lines > 0 && wrapped > 0);
}
