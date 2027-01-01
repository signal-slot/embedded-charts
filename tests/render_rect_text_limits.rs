//! Solid and stroked rectangles, grids and text of `ChartRenderer` and
//! `TextRenderer` at the limits of `i32`.
//!
//! Every target here counts what it is handed and panics when it is too much,
//! so a drawing that does not end fails by itself. Nothing depends on the maths
//! backend.

use embedded_charts::{
    render::{text::TextRenderer, ChartRenderer},
    style::{
        FillStyle, GradientDirection, LineStyle, LinearGradient, PatternFill, PatternType,
        RadialGradient, StrokeStyle,
    },
};
use embedded_graphics::{
    mono_font::{
        ascii::{FONT_10X20, FONT_6X10},
        MonoTextStyle, MonoTextStyleBuilder,
    },
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{PrimitiveStyleBuilder, Rectangle},
    text::{Baseline, Text},
};

mod robustness_support;
use robustness_support::ClippingTarget;

const MIN: i32 = i32::MIN;
const MAX: i32 = i32::MAX;
const W: u32 = 60;
const H: u32 = 50;

/// A display of 60x50 pixels at any position that keeps its picture.
///
/// It intersects fills with its own area in `i32`, like [`ClippingTarget`].
#[derive(Clone)]
struct Screen {
    area: Rectangle,
    picture: Vec<Option<Rgb565>>,
    visited: u32,
    calls: Vec<(Rectangle, Rgb565)>,
}

impl Screen {
    fn at(x: i32, y: i32) -> Self {
        Self {
            area: rect(x, y, W, H),
            picture: vec![None; (W * H) as usize],
            visited: 0,
            calls: Vec::new(),
        }
    }

    fn drawn(&self) -> usize {
        self.picture.iter().flatten().count()
    }

    /// The colour `x`, `y` pixels from the corner of the display
    fn pixel(&self, x: u32, y: u32) -> Option<Rgb565> {
        self.picture[(y * W + x) as usize]
    }

    fn set(&mut self, p: Point, color: Rgb565) {
        self.visited += 1;
        assert!(self.visited < 100_000, "visits too many pixels");
        let x = i64::from(p.x) - i64::from(self.area.top_left.x);
        let y = i64::from(p.y) - i64::from(self.area.top_left.y);
        if (0..i64::from(W)).contains(&x) && (0..i64::from(H)).contains(&y) {
            self.picture[y as usize * W as usize + x as usize] = Some(color);
        }
    }
}

impl Dimensions for Screen {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl DrawTarget for Screen {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, color) in pixels {
            self.set(p, color);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.calls.push((*area, color));
        for p in area.intersection(&self.area).points() {
            self.set(p, color);
        }
        Ok(())
    }
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

fn solid() -> FillStyle<Rgb565> {
    FillStyle::solid(Rgb565::GREEN)
}

/// Fills that are not solid
fn layouts() -> Vec<FillStyle<Rgb565>> {
    let linear = |direction| {
        FillStyle::linear_gradient(
            LinearGradient::simple(Rgb565::RED, Rgb565::BLUE, direction).unwrap(),
        )
    };
    let center = Point::new(50, 50);
    let checkerboard = PatternType::Checkerboard { size: 3 };
    vec![
        linear(GradientDirection::Horizontal),
        linear(GradientDirection::Vertical),
        linear(GradientDirection::Diagonal),
        FillStyle::radial_gradient(
            RadialGradient::simple(Rgb565::RED, Rgb565::BLUE, center).unwrap(),
        ),
        FillStyle::pattern(PatternFill::new(Rgb565::RED, Rgb565::BLUE, checkerboard)),
    ]
}

/// Rectangles at the limits, far too wide, or both
const EXTREME: [Rectangle; 12] = [
    Rectangle::new(Point::new(MAX - 5, 0), Size::new(10, 10)),
    Rectangle::new(Point::new(0, MAX - 5), Size::new(10, 10)),
    Rectangle::new(Point::new(MAX - 5, MAX - 5), Size::new(10, 10)),
    Rectangle::new(Point::new(MAX, MAX), Size::new(u32::MAX, u32::MAX)),
    Rectangle::new(Point::new(MAX, MAX), Size::zero()),
    Rectangle::new(Point::new(MIN, MIN), Size::new(10, 10)),
    Rectangle::new(Point::new(MIN, MIN), Size::zero()),
    Rectangle::new(Point::new(MIN, MIN), Size::new(u32::MAX, u32::MAX)),
    Rectangle::new(Point::new(0, 0), Size::new(u32::MAX, 10)),
    Rectangle::new(Point::new(0, 0), Size::new(10, 2_000_000_000)),
    Rectangle::new(Point::new(0, 500_000_000), Size::new(10, 2_000_000_000)),
    Rectangle::new(Point::new(-5, MIN), Size::new(2_000_000_000, 2_000_000_000)),
];

/// Draws on displays at the origin and at both limits that clip fills in `i32`.
fn on_clipping_targets(mut draw: impl FnMut(&mut ClippingTarget<Rgb565>)) {
    for at in [(0, 0), (MAX - 240, MAX - 240), (MAX - 240, 0), (MIN, MIN)] {
        draw(&mut ClippingTarget::new(rect(at.0, at.1, 240, 240)));
    }
}

#[test]
fn filled_rectangles_at_the_limits_do_not_overflow() {
    for area in EXTREME {
        on_clipping_targets(|target| {
            ChartRenderer::draw_filled_rectangle(area, &solid(), target).unwrap();
        });
    }
}

#[test]
fn cleared_areas_at_the_limits_do_not_overflow() {
    for area in EXTREME {
        on_clipping_targets(|target| {
            ChartRenderer::clear_area(area, Rgb565::RED, target).unwrap();
        });
    }
    let mut screen = Screen::at(MAX - W as i32, 0);
    ChartRenderer::clear_area(rect(MAX - 5, 0, 10, 10), Rgb565::RED, &mut screen).unwrap();
    assert_eq!(screen.drawn(), 5 * 10);
    let mut screen = Screen::at(0, 0);
    ChartRenderer::clear_area(rect(0, 0, u32::MAX, 10), Rgb565::RED, &mut screen).unwrap();
    assert_eq!(screen.drawn(), (W * 10) as usize);
}

#[test]
fn solid_rectangles_with_a_stroke_at_the_limits_do_not_overflow() {
    for area in EXTREME {
        for width in [0, 1, 2, 3, 300, MAX as u32, u32::MAX] {
            let stroke = StrokeStyle::new(Rgb565::RED, width);
            for (stroke, fill) in [
                (None, Some(&solid())),
                (Some(&stroke), None),
                (Some(&stroke), Some(&solid())),
            ] {
                on_clipping_targets(|target| {
                    ChartRenderer::draw_rectangle(area, stroke, fill, target).unwrap();
                });
            }
        }
    }
}

#[test]
fn gradient_rectangles_with_a_stroke_at_the_limits_do_not_overflow() {
    for fill in &layouts() {
        for area in EXTREME {
            for width in [0, 1, 3, u32::MAX] {
                let stroke = StrokeStyle::new(Rgb565::RED, width);
                on_clipping_targets(|target| {
                    ChartRenderer::draw_rectangle(area, Some(&stroke), Some(fill), target).unwrap();
                });
            }
        }
    }
}

/// A rectangle that passes a limit has the pixels of the same rectangle far
/// from the limits, so no edge appears where it is cut.
#[test]
fn rectangles_at_the_limits_have_the_pixels_of_ordinary_ones() {
    let (right, bottom) = (W as i32, H as i32);
    let mut fills: Vec<_> = layouts().into_iter().map(Some).collect();
    fills.extend([None, Some(solid())]);
    for fill in &fills {
        for width in [0, 1, 2, 5, 6] {
            let stroke = StrokeStyle::new(Rgb565::WHITE, width);
            for stroke in [None, Some(&stroke)] {
                for (width, height) in [(0, 12), (12, 0), (0, 0), (1, 20), (4, 14), (20, 18)] {
                    for (corner, x, y) in [
                        ((MAX - right, MAX - bottom), right - 10, bottom - 9),
                        ((MAX - right, MAX - bottom), right - 1, 20),
                        ((MAX - right, MAX - bottom), 20, bottom),
                        ((MIN, MIN), 0, 0),
                        ((MIN, MIN), 1, 20),
                        ((MIN, 0), 2, -3),
                    ] {
                        let draw = |mut screen: Screen| {
                            let at = Point::new(screen.area.top_left.x + x, {
                                // Above the display only where that is possible
                                screen.area.top_left.y.saturating_add(y)
                            });
                            let area = Rectangle::new(at, Size::new(width, height));
                            ChartRenderer::draw_rectangle(area, stroke, fill.as_ref(), &mut screen)
                                .unwrap();
                            screen.picture
                        };
                        assert!(
                            draw(Screen::at(corner.0, corner.1)) == draw(Screen::at(0, 0)),
                            "{width}x{height} at {x},{y} from {corner:?}, {stroke:?}, {fill:?}"
                        );
                    }
                }
            }
        }
    }
}

/// Only the edges that are on the display are drawn.
#[test]
fn a_huge_outline_has_only_its_real_edges() {
    let stroke = StrokeStyle::new(Rgb565::WHITE, 3);
    for fill in layouts().into_iter().chain([solid()]) {
        // Left and top edge on the display: columns and rows 9, 10 and 11.
        let mut screen = Screen::at(0, 0);
        let area = rect(10, 10, u32::MAX, u32::MAX);
        ChartRenderer::draw_rectangle(area, Some(&stroke), Some(&fill), &mut screen).unwrap();
        for y in 0..H {
            for x in 0..W {
                let color = screen.pixel(x, y);
                match x.min(y) {
                    0..=8 => assert_eq!(color, None, "{x},{y}"),
                    9..=11 => assert_eq!(color, Some(Rgb565::WHITE), "{x},{y}"),
                    _ => assert!(color.is_some_and(|c| c != Rgb565::WHITE), "{x},{y}"),
                }
            }
        }

        // All edges off the display
        let mut screen = Screen::at(0, 0);
        let area = rect(MIN, MIN, u32::MAX, u32::MAX);
        ChartRenderer::draw_rectangle(area, Some(&stroke), Some(&fill), &mut screen).unwrap();
        assert_eq!(screen.drawn(), (W * H) as usize);
        assert!(!screen.picture.contains(&Some(Rgb565::WHITE)));
    }
}

/// Rectangles away from the limits are handed over as embedded-graphics does
/// it, also those partly off the display.
#[test]
fn ordinary_rectangles_keep_their_pixels_and_calls() {
    for area in [
        rect(5, 7, 30, 21),
        rect(-9, -4, 30, 21),
        rect(40, 35, 100, 90),
        rect(-500, -500, 2000, 2000),
        rect(4, 4, 0, 9),
        rect(0, 0, 12, 2_000_000_000),
    ] {
        for width in [0, 1, 4, 7, 30] {
            let stroke = StrokeStyle::new(Rgb565::WHITE, width);
            for (stroke, fill) in [
                (None, Some(&solid())),
                (Some(&stroke), None),
                (Some(&stroke), Some(&solid())),
            ] {
                let mut style = PrimitiveStyleBuilder::new();
                if let Some(stroke) = stroke {
                    style = style.stroke_color(stroke.color).stroke_width(stroke.width);
                }
                if fill.is_some() {
                    style = style.fill_color(Rgb565::GREEN);
                }
                let mut expected = Screen::at(0, 0);
                area.into_styled(style.build()).draw(&mut expected).unwrap();

                let mut screen = Screen::at(0, 0);
                ChartRenderer::draw_rectangle(area, stroke, fill, &mut screen).unwrap();
                assert_eq!(screen.calls, expected.calls, "{area:?} {stroke:?}");
                assert!(screen.picture == expected.picture, "{area:?} {stroke:?}");

                if stroke.is_none() {
                    let mut screen = Screen::at(0, 0);
                    ChartRenderer::draw_filled_rectangle(area, &solid(), &mut screen).unwrap();
                    assert_eq!(screen.calls, expected.calls, "{area:?}");
                    assert!(screen.picture == expected.picture, "{area:?}");
                }
            }
        }
    }
}

/// A grid on a display at a limit is the one on a display at the origin.
#[test]
fn a_grid_on_a_display_at_the_limits_is_drawn() {
    let spacing = Size::new(10, 10);
    for (x, y) in [
        (MAX - W as i32, 0),
        (0, MAX - H as i32),
        (MAX - W as i32, MAX - H as i32),
        (MIN, MIN),
    ] {
        for style in [
            LineStyle::solid(Rgb565::RED),
            LineStyle::solid(Rgb565::RED).width(2),
            LineStyle::solid(Rgb565::RED).width(3),
            LineStyle::dashed(Rgb565::RED),
        ] {
            for size in [(200, 100), (1, 100), (200, 1), (W, H)] {
                let draw = |mut screen: Screen| {
                    let at = screen.area.top_left;
                    let area = Rectangle::new(at, size.into());
                    ChartRenderer::draw_grid(area, spacing, &style, &mut screen).unwrap();
                    screen.picture
                };
                let picture = draw(Screen::at(x, y));
                assert!(picture.iter().any(Option::is_some));
                assert!(
                    picture == draw(Screen::at(0, 0)),
                    "{size:?} at {x},{y}, {style:?}"
                );
            }
        }
    }
    // An area that reaches over both limits
    on_clipping_targets(|target| {
        for style in [
            LineStyle::solid(Rgb565::RED),
            LineStyle::dashed(Rgb565::RED),
        ] {
            let area = rect(MIN, MIN, u32::MAX, u32::MAX);
            ChartRenderer::draw_grid(area, spacing, &style, target).unwrap();
        }
    });
}

fn text_styles() -> [MonoTextStyle<'static, Rgb565>; 4] {
    let style = MonoTextStyleBuilder::new().font(&FONT_6X10);
    [
        MonoTextStyle::new(&FONT_6X10, Rgb565::RED),
        style.build(),
        style
            .text_color(Rgb565::RED)
            .background_color(Rgb565::BLUE)
            .build(),
        MonoTextStyleBuilder::new()
            .font(&FONT_10X20)
            .text_color(Rgb565::RED)
            .underline()
            .strikethrough()
            .build(),
    ]
}

const TEXTS: [&str; 5] = ["two\nlines", "", "x", "a\r\nbc\n", "\u{e9}\u{e9}"];

#[test]
fn text_at_the_limits_does_not_overflow() {
    for style in &text_styles() {
        for text in TEXTS {
            for v in (0..80).step_by(3).chain([1, 5]) {
                for position in [
                    Point::new(MAX - v, 0),
                    Point::new(0, MAX - v),
                    Point::new(MAX - v, MAX - v),
                    Point::new(MIN + v, MIN + v),
                ] {
                    on_clipping_targets(|target| {
                        TextRenderer::draw_text(text, position, style, target).unwrap();
                    });
                }
            }
        }
    }
}

/// Text that ends on the last possible pixel is drawn, one pixel further not.
#[test]
fn text_is_drawn_up_to_the_limit() {
    let style = MonoTextStyle::new(&FONT_6X10, Rgb565::RED);
    let draw = |mut screen: Screen, x: i32, y: i32| {
        let at = screen.area.top_left + Point::new(x, y);
        // Six bytes, but only three characters
        TextRenderer::draw_text("\u{e9}\u{e9}\u{e9}", at, &style, &mut screen).unwrap();
        screen.picture
    };
    let (x, y) = (W as i32 - 18, H as i32 - 10);
    let end = || Screen::at(MAX - W as i32, MAX - H as i32);
    assert!(draw(end(), x, y).iter().any(Option::is_some));
    assert!(draw(end(), x, y) == draw(Screen::at(0, 0), x, y));
    assert!(draw(end(), x + 1, y).iter().all(Option::is_none));
    assert!(draw(end(), x, y + 1).iter().all(Option::is_none));
    assert!(draw(Screen::at(MIN, MIN), 0, 0) == draw(Screen::at(0, 0), 0, 0));
}

#[test]
fn centred_text_at_the_limits_does_not_overflow() {
    for style in &text_styles() {
        for (x, y) in [
            (0, MIN),
            (MIN, 0),
            (0, MAX - 5),
            (MAX - 5, 0),
            (MIN, MIN),
            (MAX, MAX),
        ] {
            for size in [(100, 10), (0, 0), (u32::MAX, u32::MAX), (1, u32::MAX)] {
                let container = rect(x, y, size.0, size.1);
                for text in TEXTS {
                    on_clipping_targets(|target| {
                        TextRenderer::draw_centered_text(
                            text, container, style, style.font, target,
                        )
                        .unwrap();
                    });
                }
            }
        }
    }
}

/// Centred text that begins before the smallest coordinate is left out and not
/// moved.
#[test]
fn centred_text_that_passes_a_limit_is_not_drawn() {
    let style = MonoTextStyle::new(&FONT_6X10, Rgb565::RED);
    for (corner, container) in [
        ((MIN, MIN), rect(MIN, MIN, 4, 40)),
        ((MIN, MIN), rect(MIN, MIN, 40, 4)),
        (
            (MAX - W as i32, MAX - H as i32),
            rect(MAX - 4, MAX - 40, 4, 30),
        ),
    ] {
        let mut screen = Screen::at(corner.0, corner.1);
        TextRenderer::draw_centered_text("ab", container, &style, &FONT_6X10, &mut screen).unwrap();
        assert_eq!(screen.drawn(), 0, "{container:?}");
    }
}

/// Text in the middle of a container that is wider than `i32` is where the same
/// sum in `i64` puts it.
#[test]
fn centred_text_in_a_container_wider_than_i32_is_in_its_middle() {
    let style = MonoTextStyle::new(&FONT_6X10, Rgb565::RED);
    let container = rect(-2_000_000_000, -2_000_000_000, 4_000_000_056, 4_000_000_048);
    let mut screen = Screen::at(0, 0);
    TextRenderer::draw_centered_text("ab", container, &style, &FONT_6X10, &mut screen).unwrap();
    let mut expected = Screen::at(0, 0);
    Text::with_baseline("ab", Point::new(22, 19), style, Baseline::Top)
        .draw(&mut expected)
        .unwrap();
    assert!(screen.drawn() > 0 && screen.picture == expected.picture);
}

/// Ordinary containers: the offset is half the free space, rounded towards zero
/// also where the text is larger than the container.
#[test]
fn ordinary_centred_text_keeps_its_position() {
    let style = MonoTextStyle::new(&FONT_6X10, Rgb565::RED);
    for width in 0..30 {
        for height in 0..20 {
            let mut screen = Screen::at(0, 0);
            let container = rect(15, 14, width, height);
            TextRenderer::draw_centered_text("ab", container, &style, &FONT_6X10, &mut screen)
                .unwrap();
            let position = Point::new(15 + (width as i32 - 12) / 2, 14 + (height as i32 - 10) / 2);
            let mut expected = Screen::at(0, 0);
            Text::with_baseline("ab", position, style, Baseline::Top)
                .draw(&mut expected)
                .unwrap();
            assert!(screen.picture == expected.picture, "{container:?}");
        }
    }
}
