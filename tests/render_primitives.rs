//! Render helpers: outlines of triangles and diamonds, line clipping and text
//! measurement.

use core::convert::Infallible;
use embedded_charts::{
    render::{text::TextRenderer, ChartRenderer, ClippingRenderer, PrimitiveRenderer},
    style::{FillStyle, LineStyle, StrokeStyle},
};
use embedded_graphics::{
    mono_font::{iso_8859_1::FONT_6X10, MonoFont, MonoTextStyle, MonoTextStyleBuilder},
    pixelcolor::Rgb565,
    prelude::*,
    primitives::Rectangle,
    text::{Baseline, Text},
};

const SIDE: i32 = 96;
const STROKE: Rgb565 = Rgb565::GREEN;
const FILL: Rgb565 = Rgb565::BLUE;

/// Records the pixels; drawing off the canvas is an error of the test.
#[derive(Clone, PartialEq)]
struct Canvas(Vec<Option<Rgb565>>);

impl Canvas {
    fn drawn(f: impl FnOnce(&mut Canvas)) -> Self {
        let mut canvas = Self(vec![None; (SIDE * SIDE) as usize]);
        f(&mut canvas);
        canvas
    }

    fn at(&self, p: Point) -> Option<Rgb565> {
        self.0[(p.y * SIDE + p.x) as usize]
    }

    /// Bounding box of the drawn pixels
    fn drawn_area(&self) -> Rectangle {
        let drawn = || {
            self.bounding_box()
                .points()
                .filter(|p| self.at(*p).is_some())
        };
        Rectangle::with_corners(
            drawn().reduce(|a, b| a.component_min(b)).unwrap(),
            drawn().reduce(|a, b| a.component_max(b)).unwrap(),
        )
    }

    /// Rows of `area`, `#` for a drawn pixel
    fn rows(&self, area: Rectangle) -> Vec<String> {
        area.rows()
            .map(|y| {
                area.columns()
                    .map(|x| match self.at(Point::new(x, y)) {
                        Some(_) => '#',
                        None => '.',
                    })
                    .collect()
            })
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
        for Pixel(p, c) in pixels {
            assert!(self.bounding_box().contains(p), "{p} is off the canvas");
            self.0[(p.y * SIDE + p.x) as usize] = Some(c);
        }
        Ok(())
    }
}

fn triangle(corners: [Point; 3], stroke: Option<u32>, fill: bool) -> Canvas {
    let stroke = stroke.map(|width| StrokeStyle::new(STROKE, width));
    let fill = fill.then(|| FillStyle::solid(FILL));
    let [a, b, c] = corners;
    Canvas::drawn(|t| {
        PrimitiveRenderer::draw_triangle(a, b, c, stroke.as_ref(), fill.as_ref(), t).unwrap()
    })
}

fn diamond(center: Point, size: u32, stroke: Option<u32>, fill: bool) -> Canvas {
    let stroke = stroke.map(|width| StrokeStyle::new(STROKE, width));
    let fill = fill.then(|| FillStyle::solid(FILL));
    Canvas::drawn(|t| {
        PrimitiveRenderer::draw_diamond(center, size, stroke.as_ref(), fill.as_ref(), t).unwrap()
    })
}

/// The closed outline through `corners`, one line per edge
fn outline(corners: &[Point], width: u32) -> Canvas {
    let style = LineStyle::solid(STROKE).width(width);
    Canvas::drawn(|t| {
        for (i, start) in corners.iter().enumerate() {
            let end = corners[(i + 1) % corners.len()];
            ChartRenderer::draw_line(*start, end, &style, t).unwrap();
        }
    })
}

/// `top` where it has a pixel, `below` elsewhere
fn over(top: &Canvas, below: &Canvas) -> Canvas {
    Canvas(top.0.iter().zip(&below.0).map(|(t, b)| t.or(*b)).collect())
}

fn triangles() -> [[Point; 3]; 6] {
    let p = Point::new;
    [
        [p(10, 60), p(40, 9), p(75, 33)],
        [p(70, 10), p(12, 25), p(33, 80)],
        // Flat top, flat bottom, a line and a point
        [p(10, 10), p(50, 10), p(20, 40)],
        [p(10, 40), p(50, 40), p(20, 10)],
        [p(10, 10), p(50, 10), p(20, 10)],
        [p(10, 10), p(10, 10), p(10, 10)],
    ]
}

#[test]
fn triangle_outline_is_on_top_of_the_fill() {
    for corners in triangles() {
        let fill = triangle(corners, None, true);
        for width in [1, 2, 3, 6] {
            let edges = outline(&corners, width);
            let both = triangle(corners, Some(width), true);
            assert!(
                both == over(&edges, &fill),
                "{corners:?} with a {width} px outline"
            );
            assert!(triangle(corners, Some(width), false) == edges);
        }
    }
}

const DIAMOND_CENTER: Point = Point::new(45, 44);
const DIAMOND_SIZES: [u32; 8] = [0, 1, 2, 3, 5, 8, 20, 61];

fn diamond_corners(size: u32) -> [Point; 4] {
    let half = size as i32 / 2;
    [(0, -half), (half, 0), (0, half), (-half, 0)].map(|(x, y)| DIAMOND_CENTER + Point::new(x, y))
}

#[test]
fn diamond_outline_has_no_line_through_the_middle() {
    let canvas = diamond(DIAMOND_CENTER, 20, Some(1), false);
    assert_eq!(canvas.at(DIAMOND_CENTER), None);
    for size in DIAMOND_SIZES {
        for width in [1, 2, 3, 6] {
            assert!(
                diamond(DIAMOND_CENTER, size, Some(width), false)
                    == outline(&diamond_corners(size), width),
                "size {size} with a {width} px outline"
            );
        }
    }
}

#[test]
fn diamond_outline_is_on_top_of_the_fill() {
    for size in DIAMOND_SIZES {
        let fill = diamond(DIAMOND_CENTER, size, None, true);
        for width in [1, 2, 3, 6] {
            assert!(
                diamond(DIAMOND_CENTER, size, Some(width), true)
                    == over(&outline(&diamond_corners(size), width), &fill),
                "size {size} with a {width} px outline"
            );
        }
    }
}

/// Line and scatter markers are fill-only triangles and diamonds. The missing
/// base row of the triangle is known and kept.
#[test]
fn fill_only_pixels_are_unchanged() {
    let p = Point::new;
    let area = Rectangle::new(p(5, 5), Size::new_equal(9));
    assert_eq!(
        triangle([p(9, 5), p(5, 13), p(13, 13)], None, true).rows(area),
        [
            "....#....",
            "....#....",
            "...###...",
            "...###...",
            "..#####..",
            "..#####..",
            ".#######.",
            ".#######.",
            ".........",
        ]
    );
    assert_eq!(
        diamond(p(9, 9), 8, None, true).rows(area),
        [
            "....#....",
            "...###...",
            "..#####..",
            ".#######.",
            "#########",
            ".#######.",
            "..#####..",
            "...###...",
            "....#....",
        ]
    );

    // FNV-1a over the coverage of larger and degenerate shapes, recorded before
    // the outline fixes.
    let hash = |canvas: Canvas| {
        canvas.0.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, c| {
            (h ^ c.is_some() as u64).wrapping_mul(0x0100_0000_01b3)
        })
    };
    assert_eq!(
        triangles().map(|corners| hash(triangle(corners, None, true))),
        [
            0x2d2e_cab2_93f1_df53,
            0x5ee3_708c_ec2c_69a5,
            0x5b81_874e_045c_a768,
            0xe598_ecd6_6a91_b319,
            0xf81e_db9d_d97f_c334,
            0x1cf7_d9da_72de_4a2c
        ]
    );
    assert_eq!(
        DIAMOND_SIZES.map(|size| hash(diamond(DIAMOND_CENTER, size, None, true))),
        [
            0x1ec2_93d9_e83d_d2ba,
            0x1ec2_93d9_e83d_d2ba,
            0x6167_373b_17df_c21e,
            0x6167_373b_17df_c21e,
            0x0343_98fd_a137_c226,
            0xbad1_aece_10bd_7b62,
            0x1928_b5fd_476f_1bf6,
            0xb638_41ad_65c8_fd5e
        ]
    );
}

const BOUNDS: Rectangle = Rectangle::new(Point::new(10, 20), Size::new(80, 60));

fn clip(start: (i32, i32), end: (i32, i32), bounds: Rectangle) -> Option<(Point, Point)> {
    ClippingRenderer::clip_line(start.into(), end.into(), bounds)
}

#[test]
fn clipped_lines_end_on_the_last_visible_pixel() {
    let line = |a: (i32, i32), b: (i32, i32)| Some((Point::from(a), Point::from(b)));
    assert_eq!(clip((0, 40), (200, 40), BOUNDS), line((10, 40), (89, 40)));
    assert_eq!(clip((200, 40), (0, 40), BOUNDS), line((89, 40), (10, 40)));
    assert_eq!(clip((50, 0), (50, 200), BOUNDS), line((50, 20), (50, 79)));
    assert_eq!(clip((50, 200), (50, 0), BOUNDS), line((50, 79), (50, 20)));
    // Just outside, and the last pixels inside
    assert_eq!(clip((90, 0), (90, 200), BOUNDS), None);
    assert_eq!(clip((0, 80), (200, 80), BOUNDS), None);
    assert_eq!(clip((89, 79), (89, 79), BOUNDS), line((89, 79), (89, 79)));
}

#[test]
fn clipped_end_points_are_visible_and_near_the_line() {
    let coordinates = [-150, -1, 9, 10, 37, 79, 80, 89, 90, 91, 300];
    let points = || {
        coordinates
            .iter()
            .flat_map(|x| coordinates.iter().map(move |y| Point::new(*x, *y)))
    };
    for start in points() {
        for end in points() {
            let Some((a, b)) = ClippingRenderer::clip_line(start, end, BOUNDS) else {
                continue;
            };
            for p in [a, b] {
                assert!(
                    ClippingRenderer::is_point_visible(p, BOUNDS),
                    "{start} {end} gave {p}"
                );
                // Distance to the line along its minor axis, below 2 pixels
                let (d, e) = (end - start, p - start);
                let cross = (d.x * e.y - d.y * e.x).abs();
                assert!(cross <= 2 * d.x.abs().max(d.y.abs()), "{start} {end} {p}");
            }
        }
    }
}

#[test]
fn nothing_is_visible_in_empty_bounds() {
    for size in [Size::new(0, 0), Size::new(0, 60), Size::new(80, 0)] {
        let bounds = Rectangle::new(BOUNDS.top_left, size);
        assert_eq!(clip((10, 20), (10, 20), bounds), None, "{size}");
        assert_eq!(clip((0, 0), (200, 200), bounds), None, "{size}");
    }
}

#[test]
fn far_away_line_ends_do_not_overflow() {
    let square = Rectangle::new(Point::zero(), Size::new_equal(100));
    let corner_to_corner = Some((Point::new(0, 0), Point::new(99, 99)));
    for far in [100_000, i32::MAX] {
        assert_eq!(clip((-far, -far), (far, far), square), corner_to_corner);
        let steep = clip((-far, far), (far, -far), square).map(|(a, b)| [a, b]);
        assert!(steep
            .into_iter()
            .flatten()
            .all(|p| ClippingRenderer::is_point_visible(p, square)));
        assert_eq!(
            clip((-far, 50), (far, 50), square),
            Some((Point::new(0, 50), Point::new(99, 50)))
        );
    }
    let all = (i32::MIN, i32::MIN);
    assert_eq!(clip(all, (i32::MAX, i32::MAX), square), corner_to_corner);

    // Bounds that reach past the coordinate range
    let huge = Rectangle::new(Point::new(5, 5), Size::new_equal(u32::MAX));
    assert_eq!(
        clip((0, 7), (i32::MAX, 7), huge),
        Some((Point::new(5, 7), Point::new(i32::MAX, 7)))
    );
}

fn spaced_font() -> MonoFont<'static> {
    MonoFont {
        character_spacing: 3,
        ..FONT_6X10
    }
}

fn text_size(text: &str, font: &MonoFont) -> Size {
    TextRenderer::text_size::<Rgb565>(text, font)
}

#[test]
fn text_size_counts_characters_lines_and_spacing() {
    assert_eq!(text_size("Temp", &FONT_6X10), Size::new(24, 10));
    assert_eq!(text_size("", &FONT_6X10), Size::new(0, 10));
    assert_eq!(text_size("°C", &FONT_6X10), Size::new(12, 10));
    // Spacing is between characters only
    assert_eq!(text_size("ABC", &spaced_font()), Size::new(24, 10));
    assert_eq!(text_size("A", &spaced_font()), Size::new(6, 10));
    // The widest line counts, wherever it is
    assert_eq!(text_size("A\nBCD", &FONT_6X10), Size::new(18, 20));
    assert_eq!(text_size("BCD\nA", &FONT_6X10), Size::new(18, 20));
    assert_eq!(text_size("°C\r\n°F", &FONT_6X10), Size::new(12, 20));
    assert_eq!(text_size("A\n", &FONT_6X10), Size::new(6, 20));
}

#[test]
fn text_size_matches_what_is_drawn() {
    for font in [FONT_6X10, spaced_font()] {
        // A background colour paints the whole character cells
        let style = MonoTextStyleBuilder::new()
            .font(&font)
            .text_color(STROKE)
            .background_color(FILL)
            .build();
        for text in ["A", "°C", "Temp °C", "A\nBCD", "BCD\nA\n°", "AB\r\nC"] {
            let canvas = Canvas::drawn(|t| {
                TextRenderer::draw_text(text, Point::new(4, 5), &style, t).unwrap()
            });
            let area = Rectangle::new(Point::new(4, 5), text_size(text, &font));
            assert_eq!(canvas.drawn_area(), area, "{text:?}");
        }
    }
}

#[test]
fn centered_text_is_centered_as_a_block() {
    let container = Rectangle::new(Point::new(8, 6), Size::new(80, 70));
    for font in [FONT_6X10, spaced_font()] {
        let style = MonoTextStyle::new(&font, STROKE);
        for (text, columns, lines) in [
            ("AB", 2, 1),
            ("°C", 2, 1),
            ("20 °C", 5, 1),
            ("A\nBCD", 3, 2),
            ("BCD\r\n°\nA", 3, 3),
        ] {
            let width = columns * 6 + (columns - 1) * font.character_spacing as i32;
            let position = Point::new(8 + (80 - width) / 2, 6 + (70 - lines * 10) / 2);
            // Lines keep their common left edge
            let expected = Canvas::drawn(|t| {
                Text::with_baseline(text, position, style, Baseline::Top)
                    .draw(t)
                    .unwrap();
            });
            let centered = Canvas::drawn(|t| {
                TextRenderer::draw_centered_text(text, container, &style, &font, t).unwrap()
            });
            assert!(
                centered == expected,
                "{text:?} is at {:?}, not {:?}",
                centered.drawn_area(),
                expected.drawn_area()
            );
        }
    }
}
