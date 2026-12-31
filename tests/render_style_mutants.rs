//! Behaviour of the drawing primitives, gradients, palettes and themes that no
//! other test notices a change of, found by mutation testing of
//! `src/render/base.rs` and `src/style`.
//!
//! Expected values come from the documentation, from exact integer arithmetic
//! or from the public definition of a named colour, not from the output of the
//! code. Pixels too close to the border between two gradient colours are not
//! checked, so the tests hold with every maths backend.
//!
//! Left open on purpose: grid pixels one past the area (a fix is pending) and
//! the base row of a triangle with a flat bottom (a known fault: not filled).

use core::convert::Infallible;
use embedded_charts::{
    render::{text::TextRenderer, ChartRenderer, PrimitiveRenderer},
    style::{FillStyle, GradientDirection, LineStyle, LinearGradient, RadialGradient, Theme},
};
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::Rgb565,
    prelude::*,
    primitives::Rectangle,
    text::{Baseline, Text},
};

const SIDE: i32 = 128;
const R: Rgb565 = Rgb565::RED;
const G: Rgb565 = Rgb565::GREEN;
const B: Rgb565 = Rgb565::BLUE;

/// A display that keeps every pixel and ignores those outside of it.
struct Canvas(Vec<Option<Rgb565>>);

impl Canvas {
    fn drawn(draw: impl FnOnce(&mut Canvas)) -> Self {
        let mut canvas = Canvas(vec![None; (SIDE * SIDE) as usize]);
        draw(&mut canvas);
        canvas
    }

    fn at(&self, x: i32, y: i32) -> Option<Rgb565> {
        self.0[(y * SIDE + x) as usize]
    }

    /// Compares every pixel with `expected(x, y)`.
    #[track_caller]
    fn assert_is(&self, what: &str, expected: impl Fn(i32, i32) -> Option<Rgb565>) {
        for y in 0..SIDE {
            for x in 0..SIDE {
                assert_eq!(self.at(x, y), expected(x, y), "{what}: pixel {x},{y}");
            }
        }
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
        for Pixel(p, color) in pixels {
            if self.bounding_box().contains(p) {
                self.0[(p.y * SIDE + p.x) as usize] = Some(color);
            }
        }
        Ok(())
    }
}

fn p(x: i32, y: i32) -> Point {
    Point::new(x, y)
}

fn rect(x: i32, y: i32, w: u32, h: u32) -> Rectangle {
    Rectangle::new(p(x, y), Size::new(w, h))
}

// -------------------------------------------------------- lines and shapes

#[test]
fn a_polyline_draws_every_segment() {
    let draw = |points: &[Point]| {
        Canvas::drawn(|t| {
            ChartRenderer::draw_polyline(points, &LineStyle::solid(G), t).unwrap();
        })
    };
    let first = |x: i32, y: i32| (2..=12).contains(&x) && y == 4;
    let second = |x: i32, y: i32| x == 12 && (4..=20).contains(&y);

    draw(&[p(2, 4)]).assert_is("one point", |_, _| None);
    draw(&[p(2, 4), p(12, 4)]).assert_is("two points", |x, y| first(x, y).then_some(G));
    draw(&[p(2, 4), p(12, 4), p(12, 20)]).assert_is("three points", |x, y| {
        (first(x, y) || second(x, y)).then_some(G)
    });
}

/// Only the pixels inside the area are checked.
#[test]
fn a_grid_has_a_line_at_every_multiple_of_the_spacing() {
    let (left, top, width, height) = (5, 7, 45, 33);
    let c = Canvas::drawn(|t| {
        let area = rect(left, top, width, height);
        ChartRenderer::draw_grid(area, Size::new(10, 6), &LineStyle::solid(G), t).unwrap();
    });
    for y in 0..height as i32 {
        for x in 0..width as i32 {
            assert_eq!(
                c.at(left + x, top + y).is_some(),
                x % 10 == 0 || y % 6 == 0,
                "{x},{y} from the corner of the grid"
            );
        }
    }
}

/// A circle of radius `r` around `center` has the bounding box from
/// `center - r` to `center + r - 1`. Rounding may move its edge by one pixel.
#[test]
fn a_circle_is_round_and_lies_around_its_centre() {
    let (center, r) = (p(40, 60), 15);
    let fill = FillStyle::solid(B);
    let c = Canvas::drawn(|t| {
        ChartRenderer::draw_circle(center, r as u32, None, Some(&fill), t).unwrap();
    });
    for y in 0..SIDE {
        for x in 0..SIDE {
            // Twice the distance from the centre, which is a corner of 4 pixels
            let (dx, dy) = (2 * (x - center.x) + 1, 2 * (y - center.y) + 1);
            let squared = dx * dx + dy * dy;
            if squared > 4 * (r + 1) * (r + 1) {
                assert_eq!(c.at(x, y), None, "outside at {x},{y}");
            } else if squared < 4 * (r - 1) * (r - 1) {
                assert_eq!(c.at(x, y), Some(B), "inside at {x},{y}");
            }
        }
    }
    for q in [p(40, 45), p(40, 74), p(25, 60), p(54, 60)] {
        assert_eq!(c.at(q.x, q.y), Some(B), "extreme pixel {q:?}");
    }
}

/// The edges of each triangle meet every row at a whole pixel. The last row of a
/// triangle with a flat bottom is not checked: it is not filled today, which is
/// a known fault.
#[test]
fn a_filled_triangle_covers_the_pixels_between_its_edges() {
    type Row = fn(i32) -> (i32, i32);
    let cases: [([Point; 3], i32, Row); 6] = [
        // Middle corner on the right and on the left of the long edge
        ([p(40, 10), p(56, 18), p(24, 26)], 16, |k| {
            (40 - k, if k <= 8 { 40 + 2 * k } else { 56 - 4 * (k - 8) })
        }),
        ([p(40, 10), p(24, 18), p(56, 26)], 16, |k| {
            (if k <= 8 { 40 - 2 * k } else { 24 + 4 * (k - 8) }, 40 + k)
        }),
        // Upright and flat edges
        ([p(20, 10), p(20, 26), p(52, 26)], 16, |k| (20, 20 + 2 * k)),
        ([p(20, 10), p(52, 10), p(20, 26)], 16, |k| (20, 52 - 2 * k)),
        ([p(20, 10), p(52, 10), p(52, 26)], 16, |k| (20 + 2 * k, 52)),
        // All on one row
        ([p(20, 10), p(35, 10), p(52, 10)], 0, |_| (20, 52)),
    ];
    let fill = FillStyle::solid(G);
    for (corners, height, row) in cases {
        let last = 10 + height;
        let flat_bottom = height > 0 && corners.iter().filter(|q| q.y == last).count() == 2;
        for order in [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ] {
            let [a, b, c] = order.map(|i: usize| corners[i]);
            let canvas = Canvas::drawn(|t| {
                PrimitiveRenderer::draw_triangle(a, b, c, None, Some(&fill), t).unwrap();
            });
            for y in (0..SIDE).filter(|&y| !(flat_bottom && y == last)) {
                let inside = (10..=last).contains(&y);
                let (left, right) = if inside { row(y - 10) } else { (0, -1) };
                for x in 0..SIDE {
                    let expected = (left..=right).contains(&x).then_some(G);
                    assert_eq!(canvas.at(x, y), expected, "{a} {b} {c}: pixel {x},{y}");
                }
            }
        }
    }
}

#[test]
fn text_is_measured_and_centred() {
    assert_eq!(
        TextRenderer::text_size::<Rgb565>("abc", &FONT_6X10),
        Size::new(18, 10)
    );
    // 12x10 pixels of text in 40x24: 14 pixels left and right, 7 above and below
    let style = MonoTextStyle::new(&FONT_6X10, G);
    let expected = Canvas::drawn(|t| {
        Text::with_baseline("Hg", p(3 + 14, 50 + 7), style, Baseline::Top)
            .draw(t)
            .unwrap();
    });
    Canvas::drawn(|t| {
        let area = rect(3, 50, 40, 24);
        TextRenderer::draw_centered_text("Hg", area, &style, &FONT_6X10, t).unwrap();
    })
    .assert_is("centred", |x, y| expected.at(x, y));
}

// --------------------------------------------------------------- gradients

/// The nearest of the stops red (0), green (1/2) and blue (1) to the position
/// `n / d`. Exactly half way it is the stop with the higher position.
fn nearest_stop(n: i32, d: i32) -> Rgb565 {
    if 4 * n < d {
        R
    } else if 4 * n < 3 * d {
        G
    } else {
        B
    }
}

fn linear(direction: GradientDirection) -> LinearGradient<Rgb565> {
    let mut gradient = LinearGradient::new(direction);
    for (position, color) in [(0.0, R), (0.5, G), (1.0, B)] {
        gradient.add_stop(position, color).unwrap();
    }
    gradient
}

const DIRECTIONS: [GradientDirection; 4] = [
    GradientDirection::Horizontal,
    GradientDirection::Vertical,
    GradientDirection::Diagonal,
    GradientDirection::ReverseDiagonal,
];

/// The position `n / d` of pixel `x`, `y` of a `w` x `h` rectangle: 0 at the
/// first and 1 at the last pixel along the direction.
fn linear_position(direction: GradientDirection, x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
    match direction {
        GradientDirection::Horizontal => (x, w - 1),
        GradientDirection::Vertical => (y, h - 1),
        GradientDirection::Diagonal => (x + y, w + h - 2),
        GradientDirection::ReverseDiagonal => (w - 1 - x + y, w + h - 2),
        other => panic!("no position for {other:?}"),
    }
}

/// Up to 100 pixels of diagonal, each pixel has a colour of its own. This limit
/// is the present choice; larger diagonal gradients are drawn in small blocks.
#[test]
fn a_linear_gradient_gives_each_pixel_the_nearest_stop() {
    for (w, h) in [(9, 17), (20, 14), (61, 41)] {
        for direction in DIRECTIONS {
            let area = rect(3, 5, w as u32, h as u32);
            let fill = FillStyle::linear_gradient(linear(direction));
            Canvas::drawn(|t| {
                ChartRenderer::draw_filled_rectangle(area, &fill, t).unwrap();
            })
            .assert_is(&format!("{direction:?} {w}x{h}"), |x, y| {
                let (n, d) = linear_position(direction, x - 3, y - 5, w, h);
                area.contains(p(x, y)).then(|| nearest_stop(n, d))
            });
        }
    }
}

/// Every segment between two stops changes colour in its own middle. Exactly
/// half way depends on `color-support` for radial gradients and is not checked.
#[test]
fn the_colour_at_a_distance_is_that_of_the_nearest_stop() {
    let mut gradient: RadialGradient<Rgb565> = RadialGradient::new(p(50, 50));
    for (position, color) in [(0.0, R), (0.5, G), (1.0, B)] {
        gradient.add_stop(position, color).unwrap();
    }
    for n in (0..=40).filter(|n| ![10, 30].contains(n)) {
        let color = gradient.color_at_distance(n as f32 / 40.0);
        assert_eq!(color, Some(nearest_stop(n, 40)), "at {n}/40");
    }
}

/// Centres of radial gradients, in percent of the rectangle.
const CENTERS: [Point; 7] = [
    Point::new(50, 50),
    Point::new(25, 75),
    Point::new(80, 10),
    Point::new(0, 0),
    Point::new(100, 0),
    Point::new(0, 100),
    Point::new(100, 100),
];

/// The distance of a pixel from the centre, and that of the farthest corner.
fn radial_distances(x: i32, y: i32, w: i32, h: i32, center: Point) -> (f64, f64) {
    let (cx, cy) = (w * center.x / 100, h * center.y / 100);
    let length = |x: i32, y: i32| f64::from(x).hypot(f64::from(y));
    (
        length(x - cx, y - cy),
        length(cx.max(w - cx), cy.max(h - cy)),
    )
}

/// The outer colour is nearer from half the distance to the farthest corner on.
/// The square root of some maths backends is an approximation, so distances
/// within 6 % of that border are not checked.
#[test]
fn a_radial_gradient_changes_colour_half_way_to_the_farthest_corner() {
    let (w, h) = (60, 40);
    for center in CENTERS {
        let fill = FillStyle::radial_gradient(RadialGradient::simple(R, B, center).unwrap());
        let c = Canvas::drawn(|t| {
            let area = rect(3, 5, w as u32, h as u32);
            ChartRenderer::draw_filled_rectangle(area, &fill, t).unwrap();
        });
        for y in 0..h {
            for x in 0..w {
                let (distance, far) = radial_distances(x, y, w, h, center);
                let share = distance / far;
                if (share - 0.5).abs() > 0.03 {
                    let expected = if share < 0.5 { R } else { B };
                    let color = c.at(3 + x, 5 + y);
                    assert_eq!(color, Some(expected), "centre {center:?}: {x},{y}");
                }
            }
        }
    }
}

/// The blended colours of the two `Rgb565` functions, with a tolerance that
/// leaves room for drawing blocks of up to 3x3 pixels in one colour.
#[cfg(feature = "color-support")]
mod blended {
    use super::*;

    /// Red to blue at `share` of the way, to within `slack` of 31 levels.
    #[track_caller]
    fn assert_near(color: Option<Rgb565>, share: f64, slack: f64, what: &str) {
        let color = color.unwrap_or_else(|| panic!("{what}: hole"));
        let blue = 31.0 * share;
        for (have, want) in [(color.b(), blue), (color.r(), 31.0 - blue)] {
            assert!(
                (f64::from(have) - want).abs() <= slack,
                "{what}: {color:?}, expected about {want:.1}"
            );
        }
    }

    fn drawn(direction: GradientDirection, w: i32, h: i32) -> Canvas {
        let gradient: LinearGradient<Rgb565, 4> = LinearGradient::simple(R, B, direction).unwrap();
        let area = rect(3, 5, w as u32, h as u32);
        Canvas::drawn(|t| {
            ChartRenderer::draw_linear_gradient_rect_rgb565(area, &gradient, t).unwrap();
        })
    }

    #[test]
    fn a_linear_gradient_blends_along_its_direction() {
        let (w, h) = (60, 40);
        for direction in DIRECTIONS {
            let c = drawn(direction, w, h);
            // The last pixel of a block is 4 pixels further along a diagonal.
            let slack = match direction {
                GradientDirection::Horizontal | GradientDirection::Vertical => 1.0,
                _ => 1.0 + 31.0 * 4.0 / 98.0,
            };
            for y in 0..h {
                for x in 0..w {
                    let (n, d) = linear_position(direction, x, y, w, h);
                    let share = f64::from(n) / f64::from(d);
                    let what = format!("{direction:?} {x},{y}");
                    assert_near(c.at(3 + x, 5 + y), share, slack, &what);
                }
            }
        }
    }

    /// The two corners a diagonal runs between have the unmixed colours. The
    /// size is one more than a multiple of 3, so that a block can start on the
    /// last pixel.
    #[test]
    fn a_diagonal_gradient_starts_and_ends_in_its_corners() {
        let c = drawn(GradientDirection::Diagonal, 61, 40);
        assert_eq!((c.at(3, 5), c.at(63, 44)), (Some(R), Some(B)));
        let c = drawn(GradientDirection::ReverseDiagonal, 61, 40);
        assert_eq!((c.at(63, 5), c.at(3, 44)), (Some(R), Some(B)));
    }

    #[test]
    fn a_radial_gradient_blends_with_the_distance() {
        let (w, h) = (60, 40);
        for center in CENTERS {
            let gradient: RadialGradient<Rgb565, 4> = RadialGradient::simple(R, B, center).unwrap();
            let c = Canvas::drawn(|t| {
                let area = rect(3, 5, w as u32, h as u32);
                ChartRenderer::draw_radial_gradient_rect_rgb565(area, &gradient, t).unwrap();
            });
            for y in 0..h {
                for x in 0..w {
                    let (distance, far) = radial_distances(x, y, w, h, center);
                    // Up to 2.9 pixels off in a block, and an approximate root
                    let slack = 2.5 + 31.0 * 2.9 / far;
                    let what = format!("centre {center:?}: {x},{y}");
                    assert_near(c.at(3 + x, 5 + y), distance / far, slack, &what);
                }
            }
        }
    }
}

// --------------------------------------------------------------- animation

#[cfg(feature = "animations")]
#[test]
fn charts_need_an_update_if_one_of_them_does() {
    use embedded_charts::{chart::traits::AnimationRenderer, render::AnimationFrameRenderer};

    struct Chart(bool);
    impl AnimationRenderer<Rgb565> for Chart {
        fn needs_frame_update(&self) -> bool {
            self.0
        }
        fn frame_rate(&self) -> u32 {
            60
        }
        fn set_frame_rate(&mut self, _: u32) {}
    }

    let frames = AnimationFrameRenderer::new(60);
    let (idle, busy) = (Chart(false), Chart(true));
    assert!(!frames.charts_need_update::<Rgb565>(&[]));
    assert!(!frames.charts_need_update::<Rgb565>(&[&idle, &idle]));
    assert!(frames.charts_need_update::<Rgb565>(&[&idle, &busy]));
}

// ----------------------------------------------------- themes and palettes

/// 24-bit colours, each channel cut to the 5, 6 and 5 bits of RGB565.
fn colors(list: &str) -> Vec<Rgb565> {
    list.split(' ')
        .map(|hex| {
            let [_, r, g, b] = u32::from_str_radix(hex, 16).unwrap().to_be_bytes();
            Rgb565::new(r / 8, g / 4, b / 8)
        })
        .collect()
}

/// Most colours are CSS colours, which the source names, or from the Tailwind
/// CSS palette (`3b82f6` is its blue-500, `48bb78` and `f56565` are from its
/// version 1). `fff8f0`, `0d0d0d`, `404040`, `dc267f` and the colours chosen for
/// contrast (`e74194`, `009ade`, `312e46`, `009ace`, `ef5531`, `c57100`,
/// `8c7594`, `ad7d00`, `00aa42`, `ce8200`, `00a673`, `ef5d5a`, `31a66b`,
/// `bd8a00`, `19a29c`, `08a29c`, `ad8e00`, `de7500` and `d67500`) are in neither
/// list and are taken from the source.
#[test]
fn the_built_in_themes_have_their_named_colours() {
    // background, primary, secondary, text, grid, accent, success, warning, error
    let themes: [(Theme<Rgb565>, &str); 10] = [
        (
            Theme::light(),
            "ffffff 3b82f6 ef4444 111827 e5e7eb 9333ea 00aa42 ce8200 ef4444",
        ),
        (
            Theme::dark(),
            "111827 60a5fa fb7185 f8fafc 374151 a855f7 34d399 fbbf24 f87171",
        ),
        (
            Theme::vibrant(),
            "fffbeb e74194 009ade 1e293b fed7aa a855f7 00a673 ef5d5a dc267f",
        ),
        (
            Theme::pastel(),
            "312e46 93c5fd fca5a5 f3f4f6 4b5563 c4b5fd a7f3d0 fed7aa fecaca",
        ),
        (
            Theme::nature(),
            "f9fafb 228b22 8b4513 292524 e5e5e5 6b8e23 31a66b bd8a00 b22222",
        ),
        (
            Theme::ocean(),
            "f0f8ff 1e90ff 009ace 191970 e6e6fa 19a29c 08a29c ad8e00 dc143c",
        ),
        (
            Theme::sunset(),
            "fff8f0 ef5531 c57100 8b4513 ffe4c4 ff1493 ad8e00 de7500 b22222",
        ),
        (
            Theme::cyberpunk(),
            "0d0d0d 00ff7f ff00ff 00ffff 404040 ffff00 32cd32 ffa500 ff4500",
        ),
        (
            Theme::minimal(),
            "fafafa 374151 8c7594 1f2937 f1f5f9 6366f1 00a673 ce8200 ef4444",
        ),
        (
            Theme::retro(),
            "f5f5dc cd5c5c ad7d00 8b4513 deb887 a0522d 6b8e23 d67500 b22222",
        ),
    ];
    for (t, expected) in themes {
        let fields = [
            t.background,
            t.primary,
            t.secondary,
            t.text,
            t.grid,
            t.accent,
            t.success,
            t.warning,
            t.error,
        ];
        assert_eq!(fields.as_slice(), colors(expected), "{expected}");
    }
}

/// The colours come from the same lists as those of the themes.
#[cfg(feature = "color-support")]
#[test]
fn the_built_in_palettes_have_their_named_colours() {
    use embedded_charts::style::{rgb565_palettes::*, ColorPalette};

    #[track_caller]
    fn check<const N: usize>(palette: ColorPalette<Rgb565, N>, expected: &str) {
        assert_eq!(palette.as_slice(), colors(expected), "{expected}");
    }

    check(
        default_palette(),
        "3b82f6 ef4444 22c55e f59e0b 9333ea 06b6d4 fb7185 a855f7",
    );
    check(
        professional_palette(),
        "1e3a8a b91c1c 15803d d97706 581c87 0e7490 78350f 4b5563",
    );
    check(
        pastel_palette(),
        "93c5fd fca5a5 a7f3d0 fed7aa c4b5fd a5f3fc fecaca fde68a",
    );
    check(
        vibrant_palette(),
        "ec4899 0ea5e9 10b981 f56565 a855f7 fbbf24 dc267f 06b6d4",
    );
    check(
        nature_palette(),
        "228b22 8b4513 6b8e23 daa520 48bb78 a0522d 556b2f cd853f",
    );
    check(
        ocean_palette(),
        "1e90ff 00bfff 48d1cc 20b2aa 5f9ea0 4682b4 7b68ee 191970",
    );
    check(
        sunset_palette(),
        "ff6347 ffa500 ffd700 ff1493 ff8c00 dc143c ff4500 b22222",
    );
    check(
        cyberpunk_palette(),
        "00ffff ff00ff 00ff7f ffff00 32cd32 ffa500 ff4500 8a2be2",
    );
    check(
        high_contrast_palette(),
        "000000 ffffff ff0000 0000ff 00ff00 ffff00",
    );
    check(
        monochrome_palette(),
        "000000 202020 404040 606060 808080 a0a0a0 c0c0c0 ffffff",
    );
    check(
        minimal_palette(),
        "374151 6b7280 94a3b8 6366f1 10b981 ef4444",
    );
    check(
        retro_palette(),
        "cd5c5c daa520 6b8e23 a0522d bc8f8f deb887 8b4513 cd853f",
    );
}
