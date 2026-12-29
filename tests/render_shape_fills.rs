//! Gradient and pattern fills cover exactly the pixels of a solid fill of the
//! same shape, stay inside gradient rectangles, and cost one call per row.

use core::convert::Infallible;
use embedded_charts::{
    render::{ChartRenderer, PrimitiveRenderer},
    style::{
        FillStyle, GradientDirection, LinearGradient, PatternFill, PatternType, RadialGradient,
        StrokeStyle,
    },
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const SIDE: i32 = 96;
const FIRST: Rgb565 = Rgb565::RED;
const LAST: Rgb565 = Rgb565::BLUE;
const STROKE: Rgb565 = Rgb565::GREEN;
const SOLID: Rgb565 = Rgb565::WHITE;

const DIRECTIONS: [GradientDirection; 4] = [
    GradientDirection::Horizontal,
    GradientDirection::Vertical,
    GradientDirection::Diagonal,
    GradientDirection::ReverseDiagonal,
];

#[derive(Clone, PartialEq)]
struct Canvas {
    px: Vec<Option<Rgb565>>,
    calls: usize,
}

impl Canvas {
    fn new() -> Self {
        Self {
            px: vec![None; (SIDE * SIDE) as usize],
            calls: 0,
        }
    }
    fn drawn(f: impl FnOnce(&mut Canvas)) -> Self {
        let mut canvas = Self::new();
        f(&mut canvas);
        canvas
    }
    fn at(&self, p: Point) -> Option<Rgb565> {
        self.px[(p.y * SIDE + p.x) as usize]
    }
    /// Everything drawn must be on the canvas, so an overspill cannot hide.
    fn set(&mut self, p: Point, c: Rgb565) {
        assert!(self.bounding_box().contains(p), "{p} is off the canvas");
        self.px[(p.y * SIDE + p.x) as usize] = Some(c);
    }
    fn covered(&self) -> usize {
        self.px.iter().flatten().count()
    }
}

impl OriginDimensions for Canvas {
    fn size(&self) -> Size {
        Size::new(SIDE as u32, SIDE as u32)
    }
}

impl DrawTarget for Canvas {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Infallible> {
        self.calls += 1;
        for Pixel(p, c) in pixels {
            self.set(p, c);
        }
        Ok(())
    }

    fn fill_contiguous<I: IntoIterator<Item = Rgb565>>(
        &mut self,
        area: &Rectangle,
        colors: I,
    ) -> Result<(), Infallible> {
        self.calls += 1;
        let mut colors = colors.into_iter();
        for p in area.points() {
            let c = colors.next().expect("one colour per pixel of the area");
            self.set(p, c);
        }
        assert!(colors.next().is_none(), "more colours than pixels");
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Infallible> {
        self.calls += 1;
        for p in area.points() {
            self.set(p, color);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
enum Shape {
    Rect(Rectangle),
    Circle(Point, u32),
    Triangle(Point, Point, Point),
    Diamond(Point, u32),
}

impl Shape {
    fn draw(&self, stroke: Option<&StrokeStyle<Rgb565>>, fill: &FillStyle<Rgb565>) -> Canvas {
        let fill = Some(fill);
        Canvas::drawn(|t| {
            match *self {
                Shape::Rect(r) => ChartRenderer::draw_rectangle(r, stroke, fill, t),
                Shape::Circle(c, r) => ChartRenderer::draw_circle(c, r, stroke, fill, t),
                Shape::Triangle(a, b, c) => {
                    PrimitiveRenderer::draw_triangle(a, b, c, stroke, fill, t)
                }
                Shape::Diamond(c, s) => PrimitiveRenderer::draw_diamond(c, s, stroke, fill, t),
            }
            .unwrap()
        })
    }

    fn bounds(&self) -> Rectangle {
        match *self {
            Shape::Rect(r) => r,
            Shape::Circle(c, r) => {
                Rectangle::new(c - Point::new_equal(r as i32), Size::new_equal(2 * r))
            }
            Shape::Triangle(a, b, c) => Rectangle::with_corners(
                a.component_min(b).component_min(c),
                a.component_max(b).component_max(c),
            ),
            Shape::Diamond(c, s) => {
                let half = Point::new_equal(s as i32 / 2);
                Rectangle::with_corners(c - half, c + half)
            }
        }
    }
}

fn shapes() -> Vec<Shape> {
    let p = Point::new;
    let mut shapes = vec![
        Shape::Rect(Rectangle::new(p(5, 7), Size::new(30, 20))),
        Shape::Rect(Rectangle::new(p(5, 7), Size::new(61, 61))),
        Shape::Triangle(p(10, 60), p(40, 9), p(75, 33)),
        Shape::Triangle(p(70, 10), p(12, 25), p(33, 80)),
        // Flat top, flat bottom, a line and a point.
        Shape::Triangle(p(10, 10), p(50, 10), p(20, 40)),
        Shape::Triangle(p(10, 40), p(50, 40), p(20, 10)),
        Shape::Triangle(p(10, 10), p(50, 10), p(20, 10)),
        Shape::Triangle(p(10, 10), p(10, 10), p(10, 10)),
    ];
    for r in [0, 1, 2, 3, 4, 7, 20, 31] {
        shapes.push(Shape::Circle(p(45, 44), r));
    }
    for s in [0, 1, 2, 3, 5, 8, 20, 61] {
        shapes.push(Shape::Diamond(p(45, 44), s));
    }
    for s in 1..=8 {
        shapes.push(Shape::Rect(Rectangle::new(p(9, 9), Size::new(s, 9 - s))));
    }
    shapes
}

fn linear(direction: GradientDirection) -> FillStyle<Rgb565> {
    FillStyle::linear_gradient(LinearGradient::simple(FIRST, LAST, direction).unwrap())
}

fn fills() -> Vec<FillStyle<Rgb565>> {
    let mut fills: Vec<_> = DIRECTIONS.into_iter().map(linear).collect();
    for center in [Point::new(50, 50), Point::new(0, 100)] {
        fills.push(FillStyle::radial_gradient(
            RadialGradient::simple(FIRST, LAST, center).unwrap(),
        ));
    }
    for pattern in [
        PatternType::Checkerboard { size: 3 },
        PatternType::DiagonalLines {
            spacing: 6,
            width: 2,
        },
        PatternType::Dots {
            spacing: 6,
            radius: 2,
        },
    ] {
        fills.push(FillStyle::pattern(PatternFill::new(FIRST, LAST, pattern)));
    }
    fills
}

/// Same coverage as the solid fill, and each pixel has the colour that the
/// filled bounding box has there: one gradient per shape, clipped to it.
#[test]
fn fills_are_the_filled_bounding_box_clipped_to_the_solid_shape() {
    for shape in shapes() {
        let solid = shape.draw(None, &FillStyle::solid(SOLID));
        for fill in fills() {
            let filled = shape.draw(None, &fill);
            let boxed = Canvas::drawn(|t| {
                ChartRenderer::draw_filled_rectangle(shape.bounds(), &fill, t).unwrap()
            });
            assert_eq!(filled.covered(), solid.covered(), "{shape:?} {fill:?}");
            for p in solid.bounding_box().points() {
                let expected = solid.at(p).and(boxed.at(p));
                assert_eq!(filled.at(p), expected, "{shape:?} {fill:?} at {p}");
            }
        }
    }
}

#[test]
fn fills_take_at_most_one_call_per_row_or_column() {
    for shape in shapes() {
        let bounds = shape.bounds().size;
        for fill in fills() {
            let calls = shape.draw(None, &fill).calls;
            let columns = matches!(shape, Shape::Rect(_)) && calls == bounds.width as usize;
            assert!(
                calls <= bounds.height as usize || columns,
                "{calls} calls for {shape:?} {fill:?}"
            );
        }
    }
}

#[test]
fn stroke_is_on_top_of_the_fill() {
    for width in [1, 2, 3, 6] {
        let stroke = StrokeStyle::new(STROKE, width);
        for shape in shapes() {
            for fill in fills() {
                let both = shape.draw(Some(&stroke), &fill);
                match shape {
                    // The solid versions already have the stroke on top.
                    Shape::Rect(_) | Shape::Circle(..) => {
                        let solid = shape.draw(Some(&stroke), &FillStyle::solid(SOLID));
                        let plain = shape.draw(None, &fill);
                        for p in solid.bounding_box().points() {
                            let expected = match solid.at(p) {
                                Some(SOLID) => plain.at(p),
                                other => other,
                            };
                            assert_eq!(both.at(p), expected, "{shape:?} at {p}");
                        }
                    }
                    Shape::Triangle(a, b, c) => {
                        for p in [a, b, c] {
                            assert_eq!(both.at(p), Some(STROKE), "{shape:?} at {p}");
                        }
                    }
                    Shape::Diamond(c, size) => {
                        let half = size as i32 / 2;
                        for d in [(half, 0), (-half, 0), (0, half), (0, -half)] {
                            let p = c + Point::new(d.0, d.1);
                            assert_eq!(both.at(p), Some(STROKE), "{shape:?} at {p}");
                        }
                        // No seam between the halves.
                        if half > 8 {
                            assert_eq!(both.at(c), shape.draw(None, &fill).at(c));
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn a_gradient_without_enough_stops_still_draws_the_stroke() {
    let fill = FillStyle::linear_gradient(LinearGradient::new(GradientDirection::Vertical));
    let stroke = StrokeStyle::new(STROKE, 1);
    for shape in shapes() {
        assert_eq!(shape.draw(None, &fill).covered(), 0, "{shape:?}");
        let stroked = shape.draw(Some(&stroke), &fill);
        assert!(stroked.px.iter().flatten().all(|c| *c == STROKE));
        if shape.bounds().size.height > 0 {
            assert!(stroked.covered() > 0, "{shape:?}");
        }
    }
}

fn sizes() -> impl Iterator<Item = u32> {
    (1..=8).chain([61])
}

/// Draws every size of rectangle and checks coverage and calls.
fn check_rectangles(max_calls: impl Fn(Size) -> u32, draw: impl Fn(Rectangle, &mut Canvas)) {
    for w in sizes() {
        for h in sizes() {
            let rect = Rectangle::new(Point::new(11, 13), Size::new(w, h));
            let canvas = Canvas::drawn(|t| draw(rect, t));
            for p in canvas.bounding_box().points() {
                assert_eq!(canvas.at(p).is_some(), rect.contains(p), "{w}x{h} at {p}");
            }
            assert!(canvas.calls <= max_calls(rect.size) as usize, "{w}x{h}");
        }
    }
}

fn linear_calls(direction: GradientDirection) -> impl Fn(Size) -> u32 {
    move |size| match direction {
        GradientDirection::Horizontal => size.width,
        _ => size.height,
    }
}

#[test]
fn gradients_stay_inside_their_rectangle() {
    for direction in DIRECTIONS {
        let fill = linear(direction);
        check_rectangles(linear_calls(direction), |rect, t| {
            ChartRenderer::draw_filled_rectangle(rect, &fill, t).unwrap()
        });
    }
    for center in [0, 50, 100] {
        let gradient = RadialGradient::simple(FIRST, LAST, Point::new_equal(center)).unwrap();
        let fill = FillStyle::radial_gradient(gradient);
        check_rectangles(
            |size| size.height,
            |rect, t| ChartRenderer::draw_filled_rectangle(rect, &fill, t).unwrap(),
        );
    }
}

#[cfg(feature = "color-support")]
#[test]
fn rgb565_gradients_stay_inside_their_rectangle() {
    for direction in DIRECTIONS {
        let gradient: LinearGradient<Rgb565, 4> =
            LinearGradient::simple(FIRST, LAST, direction).unwrap();
        check_rectangles(linear_calls(direction), |rect, t| {
            ChartRenderer::draw_linear_gradient_rect_rgb565(rect, &gradient, t).unwrap()
        });
    }
    for center in [0, 50, 100] {
        let gradient: RadialGradient<Rgb565, 4> =
            RadialGradient::simple(FIRST, LAST, Point::new_equal(center)).unwrap();
        check_rectangles(
            |size| size.height,
            |rect, t| ChartRenderer::draw_radial_gradient_rect_rgb565(rect, &gradient, t).unwrap(),
        );
    }
}

fn assert_all_first(size: Size, draw: impl Fn(Rectangle, &mut Canvas)) {
    let canvas = Canvas::drawn(|t| draw(Rectangle::new(Point::new(3, 3), size), t));
    assert_eq!(canvas.covered(), (size.width * size.height) as usize);
    assert!(canvas.px.iter().flatten().all(|c| *c == FIRST), "{size}");
}

#[test]
fn one_pixel_long_gradients_use_the_first_colour() {
    for (direction, size) in [
        (GradientDirection::Horizontal, Size::new(1, 9)),
        (GradientDirection::Vertical, Size::new(9, 1)),
        (GradientDirection::Diagonal, Size::new(1, 1)),
        (GradientDirection::ReverseDiagonal, Size::new(1, 1)),
    ] {
        let fill = linear(direction);
        assert_all_first(size, |rect, t| {
            ChartRenderer::draw_filled_rectangle(rect, &fill, t).unwrap()
        });
        #[cfg(feature = "color-support")]
        {
            let gradient: LinearGradient<Rgb565, 4> =
                LinearGradient::simple(FIRST, LAST, direction).unwrap();
            assert_all_first(size, |rect, t| {
                ChartRenderer::draw_linear_gradient_rect_rgb565(rect, &gradient, t).unwrap()
            });
        }
    }
    for center in [0, 50, 100] {
        let center = Point::new_equal(center);
        let fill = FillStyle::radial_gradient(RadialGradient::simple(FIRST, LAST, center).unwrap());
        assert_all_first(Size::new(1, 1), |rect, t| {
            ChartRenderer::draw_filled_rectangle(rect, &fill, t).unwrap()
        });
    }
}

#[test]
fn empty_gradient_rectangles_draw_nothing() {
    for size in [Size::new(0, 0), Size::new(0, 1), Size::new(1, 0)] {
        for fill in fills() {
            let rect = Rectangle::new(Point::new(3, 3), size);
            let canvas =
                Canvas::drawn(|t| ChartRenderer::draw_filled_rectangle(rect, &fill, t).unwrap());
            assert_eq!(canvas.covered(), 0);
        }
    }
}

/// Diagonal gradients keep their pixels: single pixels up to `w + h - 2 == 100`,
/// 2x2 blocks coloured by their top-left pixel above that.
#[test]
fn diagonal_gradient_blocks_are_unchanged() {
    for (size, step) in [(Size::new(30, 20), 1), (Size::new(60, 60), 2)] {
        for direction in [
            GradientDirection::Diagonal,
            GradientDirection::ReverseDiagonal,
        ] {
            let gradient: LinearGradient<Rgb565, 8> =
                LinearGradient::simple(FIRST, LAST, direction).unwrap();
            let fill = FillStyle::linear_gradient(gradient.clone());
            let rect = Rectangle::new(Point::new(4, 5), size);
            let canvas =
                Canvas::drawn(|t| ChartRenderer::draw_filled_rectangle(rect, &fill, t).unwrap());
            for p in rect.points() {
                let rel = p - rect.top_left;
                let (x, y) = (rel.x as u32 / step * step, rel.y as u32 / step * step);
                let along = if direction == GradientDirection::Diagonal {
                    x + y
                } else {
                    size.width - 1 - x + y
                };
                let t = along as f32 / (size.width + size.height - 2) as f32;
                assert_eq!(canvas.at(p), gradient.color_at(t), "{direction:?} at {p}");
            }
        }
    }
}

/// Draw calls of solid fills, which gradient support must not change.
#[test]
fn solid_fill_calls_are_unchanged() {
    let p = Point::new;
    let solid = FillStyle::solid(SOLID);
    for (shape, calls) in [
        (Shape::Rect(Rectangle::new(p(5, 7), Size::new(61, 61))), 1),
        (Shape::Circle(p(45, 44), 20), 40),
        (Shape::Triangle(p(10, 60), p(40, 9), p(75, 33)), 52),
        (Shape::Triangle(p(10, 40), p(50, 40), p(20, 10)), 30),
        (Shape::Diamond(p(45, 44), 40), 82),
    ] {
        assert_eq!(shape.draw(None, &solid).calls, calls, "{shape:?}");
    }
}
