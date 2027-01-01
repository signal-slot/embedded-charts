//! Gradient and pattern fills at any size and position: no overflow next to the
//! limits of `i32`, no work for pixels that are off the target, and colours laid
//! out over the whole shape.
//!
//! Tests are built with overflow checks, so an `i32` sum that does not fit
//! panics here. Both targets fail above a limit, so a fill that does not end
//! fails too. Nothing depends on the maths backend.

mod robustness_support;

use embedded_charts::{
    render::{ChartRenderer, PrimitiveRenderer},
    style::{
        FillStyle, GradientDirection, LinearGradient, PatternFill, PatternType, RadialGradient,
    },
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use robustness_support::assert_draws_clipped;

const WIDTH: u32 = 320;
const HEIGHT: u32 = 240;
const PIXELS: u64 = WIDTH as u64 * HEIGHT as u64;
const MAX: i32 = i32::MAX;

/// A display of 320x240 pixels that keeps its pixels and counts those it is
/// handed on and off its area. It has no fill of its own, like a simple driver,
/// so every pixel of a fill is counted. No test draws a pixel twice, so more
/// pixels than four displays have mean a fill that does not end soon.
struct Display {
    area: Rectangle,
    shown: Vec<Option<Rgb565>>,
    on: u64,
    off: u64,
}

impl Display {
    fn at(x: i32, y: i32) -> Self {
        Self {
            area: rect(x, y, WIDTH, HEIGHT),
            shown: vec![None; PIXELS as usize],
            on: 0,
            off: 0,
        }
    }

    fn pixel(&self, p: Point) -> Option<Rgb565> {
        let at = p - self.area.top_left;
        self.shown[at.y as usize * WIDTH as usize + at.x as usize]
    }
}

impl Dimensions for Display {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl DrawTarget for Display {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, color) in pixels {
            if self.area.contains(p) {
                let at = p - self.area.top_left;
                self.shown[at.y as usize * WIDTH as usize + at.x as usize] = Some(color);
                self.on += 1;
            } else {
                self.off += 1;
            }
            assert!(self.on + self.off <= 4 * PIXELS, "too many pixels");
        }
        Ok(())
    }
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

const DIRECTIONS: [GradientDirection; 4] = [
    GradientDirection::Horizontal,
    GradientDirection::Vertical,
    GradientDirection::Diagonal,
    GradientDirection::ReverseDiagonal,
];

fn linear(direction: GradientDirection) -> FillStyle<Rgb565> {
    FillStyle::linear_gradient(
        LinearGradient::simple(Rgb565::RED, Rgb565::BLUE, direction).unwrap(),
    )
}

fn radial(center: Point) -> FillStyle<Rgb565> {
    FillStyle::radial_gradient(RadialGradient::simple(Rgb565::RED, Rgb565::BLUE, center).unwrap())
}

/// Every kind of fill that is not solid
fn fills() -> Vec<FillStyle<Rgb565>> {
    let patterns = [
        PatternType::DiagonalLines {
            spacing: 7,
            width: 2,
        },
        PatternType::Dots {
            spacing: 6,
            radius: 2,
        },
        PatternType::Checkerboard { size: 5 },
    ];
    DIRECTIONS
        .map(linear)
        .into_iter()
        .chain([radial(Point::new(50, 50)), radial(Point::new(20, 90))])
        .chain(patterns.map(|p| FillStyle::pattern(PatternFill::new(Rgb565::RED, Rgb565::BLUE, p))))
        .collect()
}

/// Rectangles next to the limits of `i32`, or far larger than a display
const LIMITS: [(i32, i32, u32, u32); 12] = [
    (MAX - 5, MAX - 5, 10, 10),
    (MAX - 5, 0, 10, 10),
    (0, MAX - 5, 10, 10),
    (MAX, MAX, u32::MAX, u32::MAX),
    (i32::MIN, i32::MIN, 10, 10),
    (i32::MIN, i32::MIN, u32::MAX, u32::MAX),
    (0, 0, 100_000_000, 1),
    (0, 0, 1, 2_000_000_000),
    (0, 0, u32::MAX, 1),
    (0, 0, 1, u32::MAX),
    (0, 0, 10, 2_000_000_000),
    (0, 0, 2_000_000_000, 10),
];

#[test]
fn fills_of_rectangles_at_the_limits_end_and_do_not_overflow() {
    for fill in fills() {
        assert_draws_clipped(&LIMITS, |area, target| {
            ChartRenderer::draw_filled_rectangle(area, &fill, target).unwrap();
            ChartRenderer::draw_rectangle(area, None, Some(&fill), target).unwrap();
        });
    }
}

#[test]
fn radial_fills_with_a_far_centre_or_a_wide_shape_do_not_overflow() {
    for (area, center) in [
        (rect(0, 0, 50_000_000, 1), Point::new(50, 50)),
        (rect(0, 0, 40, 1), Point::new(60_000_000, 50)),
        (rect(0, 0, 1, 40), Point::new(50, -60_000_000)),
        (rect(0, 0, u32::MAX, 2), Point::new(MAX, i32::MIN)),
        (
            rect(i32::MIN, i32::MIN, u32::MAX, u32::MAX),
            Point::new(50, 50),
        ),
    ] {
        let mut display = Display::at(0, 0);
        ChartRenderer::draw_rectangle(area, None, Some(&radial(center)), &mut display).unwrap();
        assert!(display.on > 0, "{area:?}");
        assert_eq!(display.off, 0, "{area:?}");
    }
}

/// A rectangle that reaches over the last column and row is drawn up to the last
/// but one, which is as far as embedded-graphics can address.
#[test]
fn a_rectangle_at_the_end_of_i32_is_drawn_on_a_display_there() {
    for fill in fills() {
        // Its last column and row are the last but one of `i32`.
        let mut display = Display::at(MAX - WIDTH as i32, MAX - HEIGHT as i32);
        let area = rect(MAX - 15, MAX - 15, 20, 20);
        ChartRenderer::draw_rectangle(area, None, Some(&fill), &mut display).unwrap();
        assert_eq!((display.on, display.off), (15 * 15, 0));
    }
}

/// Fills hand over no pixel that is off the display, so a shape much larger than
/// the display costs no more than the display's pixels.
#[test]
fn fills_are_cut_to_the_display() {
    for fill in fills() {
        let mut display = Display::at(0, 0);
        PrimitiveRenderer::draw_triangle(
            Point::new(0, 0),
            Point::new(4000, 0),
            Point::new(0, 10_000),
            None,
            Some(&fill),
            &mut display,
        )
        .unwrap();
        // The triangle covers the whole display but its bottom right corner.
        assert!(display.on > PIXELS - 200 && display.on <= PIXELS);
        assert_eq!(display.off, 0, "triangle");

        let mut display = Display::at(0, 0);
        let area = rect(-3000, -2000, 9000, 7000);
        ChartRenderer::draw_rectangle(area, None, Some(&fill), &mut display).unwrap();
        assert_eq!((display.on, display.off), (PIXELS, 0), "rectangle");

        let center = Point::new(100, 100);
        let mut display = Display::at(0, 0);
        ChartRenderer::draw_circle(center, 3000, None, Some(&fill), &mut display).unwrap();
        assert_eq!((display.on, display.off), (PIXELS, 0), "circle");

        let mut display = Display::at(0, 0);
        PrimitiveRenderer::draw_diamond(center, 6000, None, Some(&fill), &mut display).unwrap();
        assert_eq!((display.on, display.off), (PIXELS, 0), "diamond");
    }
}

/// Draws the shape on a display that shows all of it and on displays that cut
/// it on each side. What both show must be the same.
fn assert_cut_is_part_of_whole(name: &str, draw: impl Fn(&mut Display)) {
    let mut whole = Display::at(-150, -100);
    draw(&mut whole);
    assert_eq!(whole.off, 0, "{name}");
    // Odd offsets, so that the cut is inside a 2x2 or 3x3 block.
    for (x, y) in [(-1, 0), (1, -41), (-41, 1), (-250, -41), (-41, -191)] {
        let mut cut = Display::at(x, y);
        draw(&mut cut);
        assert!(cut.on > 0, "{name} at {x}, {y} shows nothing");
        assert_eq!(cut.off, 0, "{name} at {x}, {y}");
        for p in cut.area.intersection(&whole.area).points() {
            assert_eq!(cut.pixel(p), whole.pixel(p), "{name} at {x}, {y}: {p:?}");
        }
    }
}

const SHAPE: Rectangle = Rectangle::new(Point::new(-100, -70), Size::new(201, 161));

#[test]
fn a_cut_fill_shows_the_same_pixels_as_the_whole_one() {
    for fill in &fills() {
        let fill = Some(fill);
        assert_cut_is_part_of_whole("rectangle", |target| {
            ChartRenderer::draw_rectangle(SHAPE, None, fill, target).unwrap();
        });
        assert_cut_is_part_of_whole("circle", |target| {
            ChartRenderer::draw_circle(Point::new(3, 5), 71, None, fill, target).unwrap();
        });
        assert_cut_is_part_of_whole("diamond", |target| {
            PrimitiveRenderer::draw_diamond(Point::new(3, 5), 180, None, fill, target).unwrap();
        });
        assert_cut_is_part_of_whole("triangle", |target| {
            let (a, b, c) = (Point::new(-95, -60), Point::new(99, 10), Point::new(-9, 90));
            PrimitiveRenderer::draw_triangle(a, b, c, None, fill, target).unwrap();
        });
    }
}

/// The display shows one end of a rectangle of 2,000,000,000 pixels, so it has
/// the colour of that end only.
fn assert_ends_have_their_colour(draw: impl Fn(GradientDirection, Rectangle, &mut Display)) {
    const LONG: i32 = 2_000_000_000;
    for (direction, size, step) in [
        (
            GradientDirection::Vertical,
            Size::new(10, LONG as u32),
            Point::new(0, 1),
        ),
        (
            GradientDirection::Horizontal,
            Size::new(LONG as u32, 10),
            Point::new(1, 0),
        ),
    ] {
        for (start, color) in [(0, Rgb565::RED), (100 - LONG, Rgb565::BLUE)] {
            let mut display = Display::at(0, 0);
            draw(direction, Rectangle::new(step * start, size), &mut display);
            assert!(display.on >= 1000);
            assert_eq!(display.off, 0);
            for shown in display.shown.iter().flatten() {
                // Next to the end, an interpolated colour may be rounded down.
                let near = |a: u8, b: u8| a.abs_diff(b) <= 1;
                assert!(
                    near(shown.r(), color.r())
                        && near(shown.g(), color.g())
                        && near(shown.b(), color.b()),
                    "{shown:?} instead of {color:?}"
                );
            }
        }
    }
}

#[test]
fn a_huge_gradient_is_laid_out_over_the_whole_rectangle() {
    assert_ends_have_their_colour(|direction, area, target| {
        ChartRenderer::draw_filled_rectangle(area, &linear(direction), target).unwrap();
    });
}

#[cfg(feature = "color-support")]
mod rgb565 {
    use super::*;

    fn draw_linear<D: DrawTarget<Color = Rgb565>>(
        direction: GradientDirection,
        area: Rectangle,
        target: &mut D,
    ) {
        let gradient: LinearGradient<Rgb565, 4> =
            LinearGradient::simple(Rgb565::RED, Rgb565::BLUE, direction).unwrap();
        assert!(ChartRenderer::draw_linear_gradient_rect_rgb565(area, &gradient, target).is_ok());
    }

    fn draw_radial<D: DrawTarget<Color = Rgb565>>(center: Point, area: Rectangle, target: &mut D) {
        let gradient: RadialGradient<Rgb565, 4> =
            RadialGradient::simple(Rgb565::RED, Rgb565::BLUE, center).unwrap();
        assert!(ChartRenderer::draw_radial_gradient_rect_rgb565(area, &gradient, target).is_ok());
    }

    #[test]
    fn linear_rectangles_at_the_limits_end_and_do_not_overflow() {
        for direction in DIRECTIONS {
            assert_draws_clipped(&LIMITS, |area, target| draw_linear(direction, area, target));
        }
    }

    #[test]
    fn radial_rectangles_at_the_limits_end_and_do_not_overflow() {
        for center in [Point::new(50, 50), Point::new(MAX, i32::MIN)] {
            assert_draws_clipped(&LIMITS, |area, target| draw_radial(center, area, target));
        }
    }

    #[test]
    fn a_cut_gradient_shows_the_same_pixels_as_the_whole_one() {
        for direction in DIRECTIONS {
            assert_cut_is_part_of_whole("linear", |target| draw_linear(direction, SHAPE, target));
        }
        for center in [Point::new(50, 50), Point::new(20, 90)] {
            assert_cut_is_part_of_whole("radial", |target| draw_radial(center, SHAPE, target));
        }
    }

    #[test]
    fn a_huge_gradient_is_laid_out_over_the_whole_rectangle() {
        assert_ends_have_their_colour(|direction, area, target| {
            draw_linear(direction, area, target)
        });
    }
}
