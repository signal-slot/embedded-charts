//! Diamonds and triangles of `PrimitiveRenderer` at the limits of `i32`.
//!
//! Every target here counts what it is handed and panics when it is too much,
//! so a drawing that does not end fails by itself. Nothing depends on the maths
//! backend.

use embedded_charts::{
    error::RenderError,
    render::PrimitiveRenderer,
    style::{
        FillStyle, GradientDirection, LinearGradient, PatternFill, PatternType, RadialGradient,
        StrokeStyle,
    },
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

mod robustness_support;
use robustness_support::ClippingTarget;

const MIN: i32 = i32::MIN;
const MAX: i32 = i32::MAX;
const SIDE: u32 = 60;
const WHITE: Rgb565 = Rgb565::WHITE;

/// A display of 60x60 pixels at any position that keeps its picture.
///
/// Unlike [`ClippingTarget`] it can show the last `i32` column and row. It
/// panics for a fill that embedded-graphics cannot describe in `i32`.
struct Screen {
    corner: Point,
    picture: Vec<Option<Rgb565>>,
    visited: u32,
    calls: u32,
}

impl Screen {
    fn at(x: i32, y: i32) -> Self {
        Self {
            corner: Point::new(x, y),
            picture: vec![None; (SIDE * SIDE) as usize],
            visited: 0,
            calls: 0,
        }
    }

    fn call(&mut self) {
        self.calls += 1;
        assert!(self.calls <= 1000, "too many draw calls");
    }

    fn set(&mut self, x: i64, y: i64, color: Rgb565) {
        self.visited += 1;
        assert!(self.visited <= 100_000, "visits too many pixels");
        let (x, y) = (x - i64::from(self.corner.x), y - i64::from(self.corner.y));
        let side = i64::from(SIDE);
        if (0..side).contains(&x) && (0..side).contains(&y) {
            self.picture[(y * side + x) as usize] = Some(color);
        }
    }

    /// The colour `x`, `y` pixels from the corner of the display
    fn pixel(&self, x: u32, y: u32) -> Option<Rgb565> {
        self.picture[(y * SIDE + x) as usize]
    }

    fn drawn(&self) -> usize {
        self.picture.iter().flatten().count()
    }
}

impl Dimensions for Screen {
    fn bounding_box(&self) -> Rectangle {
        Rectangle::new(self.corner, Size::new_equal(SIDE))
    }
}

impl DrawTarget for Screen {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.call();
        for Pixel(p, color) in pixels {
            self.set(p.x.into(), p.y.into(), color);
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        self.call();
        let fits = |start: i32, len: u32| i64::from(start) + i64::from(len) <= i64::from(MAX);
        assert!(
            fits(area.top_left.x, area.size.width) && fits(area.top_left.y, area.size.height),
            "{area:?} does not fit i32"
        );
        let mut colors = colors.into_iter();
        for y in 0..i64::from(area.size.height) {
            for x in 0..i64::from(area.size.width) {
                let Some(color) = colors.next() else {
                    return Ok(());
                };
                let (left, top) = (i64::from(area.top_left.x), i64::from(area.top_left.y));
                self.set(left + x, top + y, color);
            }
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.fill_contiguous(area, core::iter::repeat(color))
    }
}

fn solid() -> FillStyle<Rgb565> {
    FillStyle::solid(Rgb565::GREEN)
}

/// Fills that are not solid
fn layouts() -> [FillStyle<Rgb565>; 4] {
    let linear = |direction| {
        FillStyle::linear_gradient(
            LinearGradient::simple(Rgb565::RED, Rgb565::BLUE, direction).unwrap(),
        )
    };
    let center = Point::new(50, 50);
    let checkerboard = PatternType::Checkerboard { size: 3 };
    [
        linear(GradientDirection::Vertical),
        linear(GradientDirection::Diagonal),
        FillStyle::radial_gradient(
            RadialGradient::simple(Rgb565::RED, Rgb565::BLUE, center).unwrap(),
        ),
        FillStyle::pattern(PatternFill::new(Rgb565::RED, Rgb565::BLUE, checkerboard)),
    ]
}

type Stroke = Option<StrokeStyle<Rgb565>>;
type Fill = Option<FillStyle<Rgb565>>;

fn outlines() -> [Stroke; 3] {
    [1, 2, 5].map(|width| Some(StrokeStyle::new(WHITE, width)))
}

#[derive(Clone, Copy, Debug)]
enum Shape {
    /// Centre and size
    Diamond((i32, i32), u32),
    Triangle([(i32, i32); 3]),
}

use Shape::{Diamond, Triangle};

impl Shape {
    fn draw<D: DrawTarget<Color = Rgb565>>(
        self,
        stroke: &Stroke,
        fill: &Fill,
        target: &mut D,
    ) -> Result<(), RenderError> {
        let (stroke, fill) = (stroke.as_ref(), fill.as_ref());
        match self {
            Diamond(center, size) => {
                PrimitiveRenderer::draw_diamond(center.into(), size, stroke, fill, target)
            }
            Triangle([a, b, c]) => {
                let (a, b, c) = (a.into(), b.into(), c.into());
                PrimitiveRenderer::draw_triangle(a, b, c, stroke, fill, target)
            }
        }
    }

    /// The shape with `corner` as its origin
    fn from(self, corner: (i32, i32)) -> Self {
        let add = |p: (i32, i32)| (corner.0 + p.0, corner.1 + p.1);
        match self {
            Diamond(center, size) => Diamond(add(center), size),
            Triangle(points) => Triangle(points.map(add)),
        }
    }
}

/// Small shapes next to the limits
const SMALL: [Shape; 14] = [
    Diamond((MAX - 5, MAX - 5), 10),
    Diamond((MAX - 6, MAX - 6), 10),
    Diamond((MIN + 5, MIN + 5), 10),
    Diamond((MAX - 5, 20), 10),
    Diamond((20, MIN + 5), 10),
    Triangle([(MAX - 5, MAX - 5), (MAX, MAX - 5), (MAX, MAX)]),
    Triangle([(MAX - 9, MAX), (MAX - 5, MAX - 9), (MAX, MAX)]),
    Triangle([(MAX - 9, 20), (MAX, 11), (MAX, 29)]),
    Triangle([(MAX, MAX); 3]),
    Triangle([(MIN, MIN); 3]),
    Triangle([(MIN, MIN), (MIN + 9, MIN), (MIN, MIN + 9)]),
    Triangle([(MIN, 20), (MIN + 9, 11), (MIN + 9, 29)]),
    Triangle([(MAX - 9, MIN), (MAX, MIN), (MAX, MIN + 9)]),
    Triangle([(20, MAX), (30, MAX), (25, MAX - 9)]),
];

/// Shapes with a corner outside of `i32`, or too large for a gradient or pattern
const LARGE: [Shape; 10] = [
    Diamond((MAX, MAX), 10),
    Diamond((MIN, MIN), 10),
    Diamond((MIN, MAX), 10),
    Diamond((MAX, 20), 10),
    Diamond((MAX, MAX), u32::MAX),
    Diamond((MIN, MIN), u32::MAX),
    Triangle([(MIN, MIN), (MAX, MIN), (0, MAX)]),
    Triangle([(MIN, MIN), (MAX, MAX), (MIN, MAX)]),
    Triangle([(MAX, MIN), (MAX, MAX), (0, 0)]),
    Triangle([(MAX, MAX), (MIN, MAX), (MAX - 20, MIN)]),
];

/// Draws on displays at the origin and at the limits: on ones that clip fills in
/// `i32`, and on ones that also show the last column and row.
fn check(shape: Shape, stroke: &Stroke, fill: &Fill, expected: Result<(), RenderError>) {
    let end = MAX - 240;
    for (x, y) in [(0, 0), (end, end), (end, 0), (0, end), (MIN, MIN), (MIN, 0)] {
        let area = Rectangle::new(Point::new(x, y), Size::new_equal(240));
        let drawn = shape.draw(stroke, fill, &mut ClippingTarget::new(area));
        assert_eq!(drawn, expected, "{shape:?} {stroke:?} {fill:?}");
    }
    let last = MAX - SIDE as i32 + 1;
    for (x, y) in [(last, last), (last, 0), (0, last), (MIN, last), (MAX, MAX)] {
        let drawn = shape.draw(stroke, fill, &mut Screen::at(x, y));
        assert_eq!(drawn, expected, "{shape:?} {stroke:?} {fill:?}");
    }
}

#[test]
fn solid_fills_at_the_limits_do_not_overflow() {
    for shape in SMALL.into_iter().chain(LARGE) {
        check(shape, &None, &Some(solid()), Ok(()));
    }
}

#[test]
fn outlines_at_the_limits_do_not_overflow() {
    for shape in SMALL.into_iter().chain(LARGE) {
        for stroke in outlines() {
            check(shape, &stroke, &None, Ok(()));
        }
    }
}

#[test]
fn solid_fills_with_an_outline_at_the_limits_do_not_overflow() {
    for shape in SMALL.into_iter().chain(LARGE) {
        for stroke in outlines() {
            check(shape, &stroke, &Some(solid()), Ok(()));
        }
    }
}

#[test]
fn gradients_and_patterns_at_the_limits_do_not_overflow() {
    for fill in layouts().map(Some) {
        for shape in SMALL {
            check(shape, &None, &fill, Ok(()));
        }
    }
}

#[test]
fn gradients_and_patterns_with_an_outline_at_the_limits_do_not_overflow() {
    for fill in layouts().map(Some) {
        for shape in SMALL {
            for stroke in outlines() {
                check(shape, &stroke, &fill, Ok(()));
            }
        }
    }
}

/// The documented answer for a gradient or pattern on a shape that is too large
/// or has a corner outside of `i32`. Nothing is drawn, no outline either.
#[test]
fn gradients_and_patterns_on_large_shapes_are_still_refused() {
    for fill in layouts().map(Some) {
        for shape in LARGE {
            for stroke in outlines().into_iter().chain([None]) {
                check(shape, &stroke, &fill, Err(RenderError::DrawingFailed));
                let mut screen = Screen::at(MIN, MIN);
                let _ = shape.draw(&stroke, &fill, &mut screen);
                assert_eq!(screen.drawn(), 0, "{shape:?}");
            }
        }
    }
}

/// A shape a little inside the limits is the same shape near the origin, moved.
#[test]
fn shapes_inside_the_limits_have_the_pixels_of_ordinary_ones() {
    let side = SIDE as i32;
    let mut fills: Vec<Fill> = layouts().into_iter().map(Some).collect();
    fills.extend([None, Some(solid())]);
    for shape in [
        Diamond((30, 30), 10),
        Diamond((30, 30), 1),
        Diamond((30, 28), 45),
        // Ends on the first and last columns
        Diamond((15, 40), 30),
        Diamond((44, 44), 31),
        Triangle([(10, 12), (48, 20), (23, 50)]),
        Triangle([(50, 40), (8, 40), (31, 9)]),
        Triangle([(20, 50), (20, 9), (21, 30)]),
        Triangle([(4, 30), (57, 50), (50, 57)]),
    ] {
        for fill in &fills {
            for stroke in outlines().into_iter().chain([None]) {
                if stroke.is_none() && fill.is_none() {
                    continue;
                }
                let draw = |corner: (i32, i32)| {
                    let mut screen = Screen::at(corner.0, corner.1);
                    let shape = shape.from(corner);
                    shape.draw(&stroke, fill, &mut screen).unwrap();
                    screen
                };
                let expected = draw((0, 0));
                assert!(expected.drawn() > 0);
                // The last pixel of the display is the last but one of `i32`.
                let end = MAX - side;
                for corner in [(end, end), (MIN, MIN), (end, 0), (0, MIN), (end, MIN)] {
                    assert!(
                        draw(corner).picture == expected.picture,
                        "{shape:?} from {corner:?}, {stroke:?}, {fill:?}"
                    );
                }
            }
        }
    }
}

/// A shape that passes a limit has the pixels of the same shape at the origin of
/// a display there, so nothing else appears where it is cut. The last `i32`
/// column and row stay empty.
#[test]
fn shapes_that_pass_a_limit_show_the_part_inside() {
    let last = SIDE - 1;
    // One pixel further than above: the display shows the last column and row.
    let end = MAX - last as i32;
    for stroke in outlines().into_iter().chain([None]) {
        for fill in [None, Some(solid())] {
            if stroke.is_none() && fill.is_none() {
                continue;
            }
            for (shape, corner) in [
                (Diamond((last as i32, last as i32), 10), (end, end)),
                (Diamond((last as i32, 30), 21), (end, 0)),
                (Diamond((0, 0), 10), (MIN, MIN)),
                (Diamond((30, 0), 21), (0, MIN)),
                (Triangle([(54, 54), (59, 54), (59, 59)]), (end, end)),
                (Triangle([(40, 59), (59, 59), (50, 42)]), (end, end)),
                (Triangle([(0, 0), (12, 0), (5, 17)]), (MIN, MIN)),
            ] {
                let mut expected = Screen::at(0, 0);
                shape.draw(&stroke, &fill, &mut expected).unwrap();
                let mut screen = Screen::at(corner.0, corner.1);
                shape
                    .from(corner)
                    .draw(&stroke, &fill, &mut screen)
                    .unwrap();
                assert!(screen.drawn() > 0, "{shape:?}");
                for y in 0..SIDE {
                    for x in 0..SIDE {
                        let cut = (corner.0 == end && x == last) || (corner.1 == end && y == last);
                        let pixel = expected.pixel(x, y).filter(|_| !cut);
                        assert_eq!(
                            screen.pixel(x, y),
                            pixel,
                            "{x},{y} of {shape:?} from {corner:?}, {stroke:?}, {fill:?}"
                        );
                    }
                }
            }
        }
    }
}

/// The outline of a triangle over all of `i32` is drawn where its edges are.
#[test]
fn a_triangle_over_all_of_i32_has_its_edges() {
    let shape = Triangle([(MIN, MIN), (MAX, MIN), (MIN, MAX)]);
    let mut screen = Screen::at(MIN, MIN);
    shape
        .draw(
            &Some(StrokeStyle::new(WHITE, 1)),
            &Some(solid()),
            &mut screen,
        )
        .unwrap();
    for y in 0..SIDE {
        for x in 0..SIDE {
            let edge = x == 0 || y == 0;
            let color = if edge { WHITE } else { Rgb565::GREEN };
            assert_eq!(screen.pixel(x, y), Some(color), "{x},{y}");
        }
    }
}
