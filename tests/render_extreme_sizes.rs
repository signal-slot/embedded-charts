//! Extreme sizes and coordinates in the render helpers.
//!
//! The first seven tests are the calls that panicked or gave a wrong answer. The
//! others check that a shape larger than the target has the same pixels as on a
//! target that it fits in.

use core::convert::Infallible;
use embedded_charts::{
    error::RenderError,
    render::{ChartRenderer, ClippingRenderer, PrimitiveRenderer},
    style::{FillStyle, GradientDirection, LinearGradient, RadialGradient, StrokeStyle},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// A square display that records its pixels and clips like a real one.
struct Canvas {
    side: i32,
    px: Vec<Option<Rgb565>>,
}

impl Canvas {
    fn new(side: i32) -> Self {
        Self {
            side,
            px: vec![None; (side * side) as usize],
        }
    }

    fn at(&self, x: i32, y: i32) -> Option<Rgb565> {
        self.px[(y * self.side + x) as usize]
    }

    fn set(&self) -> Vec<(i32, i32)> {
        (0..self.side)
            .flat_map(|y| (0..self.side).map(move |x| (x, y)))
            .filter(|&(x, y)| self.at(x, y).is_some())
            .collect()
    }
}

impl OriginDimensions for Canvas {
    fn size(&self) -> Size {
        Size::new_equal(self.side as u32)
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
            if (0..self.side).contains(&p.x) && (0..self.side).contains(&p.y) {
                self.px[(p.y * self.side + p.x) as usize] = Some(c);
            }
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Infallible> {
        let area = area.intersection(&self.bounding_box());
        self.draw_iter(area.points().map(|p| Pixel(p, color)))
    }
}

const RED: Rgb565 = Rgb565::RED;

fn p(x: i32, y: i32) -> Point {
    Point::new(x, y)
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(p(x, y), Size::new(width, height))
}

fn solid() -> FillStyle<Rgb565> {
    FillStyle::solid(RED)
}

fn gradient() -> FillStyle<Rgb565> {
    FillStyle::linear_gradient(
        LinearGradient::simple(Rgb565::RED, Rgb565::BLUE, GradientDirection::Diagonal).unwrap(),
    )
}

#[test]
fn point_in_bounds_of_full_u32_size() {
    let bounds = rect(0, 0, u32::MAX, u32::MAX);
    assert!(ClippingRenderer::is_point_visible(p(5, 5), bounds));
}

#[test]
fn point_in_bounds_at_the_end_of_i32() {
    let bounds = rect(i32::MAX - 1, 0, 10, 10);
    assert!(ClippingRenderer::is_point_visible(
        p(i32::MAX - 1, 0),
        bounds
    ));
    assert!(!ClippingRenderer::is_point_visible(
        p(i32::MAX - 2, 0),
        bounds
    ));
}

#[test]
fn rectangle_at_the_end_of_i32_sees_itself() {
    let r = rect(i32::MAX - 1, 0, 10, 10);
    assert!(ClippingRenderer::is_rectangle_visible(r, r));
}

#[test]
fn rectangle_in_bounds_of_full_u32_size() {
    let bounds = rect(0, 0, u32::MAX, u32::MAX);
    assert!(ClippingRenderer::is_rectangle_visible(
        rect(5, 5, 2, 2),
        bounds
    ));
}

#[test]
fn huge_circle_fills_the_display() {
    let mut canvas = Canvas::new(64);
    ChartRenderer::draw_circle(p(0, 0), 1 << 31, None, Some(&solid()), &mut canvas).unwrap();
    assert_eq!(canvas.set().len(), 64 * 64);
}

#[test]
fn huge_triangle_draws_its_visible_part() {
    let mut canvas = Canvas::new(64);
    PrimitiveRenderer::draw_triangle(
        p(i32::MIN, 0),
        p(i32::MAX, 1),
        p(0, 2),
        None,
        Some(&solid()),
        &mut canvas,
    )
    .unwrap();
    // Row 1 runs from far left to far right, row 2 is the corner (0, 2).
    let mut expected: Vec<(i32, i32)> = (0..64).map(|x| (x, 1)).collect();
    expected.push((0, 2));
    assert_eq!(canvas.set(), expected);
}

#[test]
fn huge_diamond_fills_the_display() {
    let mut canvas = Canvas::new(64);
    PrimitiveRenderer::draw_diamond(p(10, 10), u32::MAX, None, Some(&solid()), &mut canvas)
        .unwrap();
    assert_eq!(canvas.set().len(), 64 * 64);
}

/// `draw` on a 64 px target must give the pixels of the top-left part of a
/// 512 px target, on which every shape used here fits.
fn assert_same_as_on_a_large_target(name: &str, draw: impl Fn(&mut Canvas)) {
    let (mut small, mut large) = (Canvas::new(64), Canvas::new(512));
    draw(&mut small);
    draw(&mut large);
    for y in 0..64 {
        for x in 0..64 {
            assert_eq!(small.at(x, y), large.at(x, y), "{name} at {x},{y}");
        }
    }
}

#[test]
fn a_circle_larger_than_the_target_keeps_its_pixels() {
    let blue = |width| StrokeStyle::new(Rgb565::BLUE, width);
    for radius in [31, 32, 33, 40, 77, 150] {
        for center in [p(150, 150), p(170, 190), p(200, 160)] {
            // Move the circle so that its edge crosses the small target.
            let center = center - p(radius as i32, radius as i32) / 2 - p(60, 60);
            for stroke in [None, Some(blue(1)), Some(blue(6)), Some(blue(7))] {
                for fill in [None, Some(solid()), Some(gradient())] {
                    assert_same_as_on_a_large_target(&format!("r{radius} {center}"), |t| {
                        ChartRenderer::draw_circle(
                            center,
                            radius,
                            stroke.as_ref(),
                            fill.as_ref(),
                            t,
                        )
                        .unwrap()
                    });
                }
            }
        }
    }
}

#[test]
fn a_wide_stroke_on_a_small_circle_keeps_its_pixels() {
    let stroke = StrokeStyle::new(Rgb565::BLUE, 90);
    assert_same_as_on_a_large_target("wide stroke", |t| {
        ChartRenderer::draw_circle(p(80, 80), 3, Some(&stroke), Some(&solid()), t).unwrap()
    });
}

#[test]
fn a_triangle_and_a_diamond_larger_than_the_target_keep_their_pixels() {
    let stroke = StrokeStyle::new(Rgb565::BLUE, 3);
    for fill in [solid(), gradient()] {
        assert_same_as_on_a_large_target("triangle", |t| {
            PrimitiveRenderer::draw_triangle(
                p(3, 7),
                p(180, 40),
                p(20, 111),
                Some(&stroke),
                Some(&fill),
                t,
            )
            .unwrap()
        });
        assert_same_as_on_a_large_target("diamond", |t| {
            PrimitiveRenderer::draw_diamond(p(70, 80), 150, Some(&stroke), Some(&fill), t).unwrap()
        });
    }
}

#[test]
fn outlines_of_huge_shapes_show_where_they_cross_the_target() {
    let stroke = StrokeStyle::new(RED, 1);
    let mut canvas = Canvas::new(64);
    // The diamond has its left corner at (40, 20).
    let half = 1 << 30;
    PrimitiveRenderer::draw_diamond(p(40 + half, 20), 1 << 31, Some(&stroke), None, &mut canvas)
        .unwrap();
    let edges: Vec<(i32, i32)> = (0..64)
        .flat_map(|y| (0..64).map(move |x| (x, y)))
        .filter(|&(x, y): &(i32, i32)| x - 40 == (y - 20).abs())
        .collect();
    assert_eq!(canvas.set(), edges);

    let mut canvas = Canvas::new(64);
    PrimitiveRenderer::draw_triangle(
        p(i32::MIN, 5),
        p(i32::MAX, 5),
        p(0, i32::MAX),
        Some(&stroke),
        None,
        &mut canvas,
    )
    .unwrap();
    let row: Vec<(i32, i32)> = (0..64).map(|x| (x, 5)).collect();
    assert_eq!(canvas.set(), row);

    let mut canvas = Canvas::new(64);
    ChartRenderer::draw_circle(
        p(32, 1_000_000_005),
        1_000_000_000,
        Some(&stroke),
        None,
        &mut canvas,
    )
    .unwrap();
    let row: Vec<(i32, i32)> = (0..64).map(|x| (x, 5)).collect();
    assert_eq!(canvas.set(), row);
}

#[test]
fn a_gradient_over_a_huge_shape_is_an_error_and_draws_nothing() {
    let fill = gradient();
    let mut canvas = Canvas::new(64);
    let results = [
        ChartRenderer::draw_circle(p(0, 0), 1 << 31, None, Some(&fill), &mut canvas),
        PrimitiveRenderer::draw_triangle(
            p(i32::MIN, 0),
            p(i32::MAX, 1),
            p(0, 2),
            None,
            Some(&fill),
            &mut canvas,
        ),
        PrimitiveRenderer::draw_diamond(p(10, 10), u32::MAX, None, Some(&fill), &mut canvas),
    ];
    let radial = FillStyle::radial_gradient(
        RadialGradient::simple(Rgb565::RED, Rgb565::BLUE, p(50, 50)).unwrap(),
    );
    let larger = ChartRenderer::draw_circle(p(0, 0), 1 << 30, None, Some(&radial), &mut canvas);
    for result in results.into_iter().chain([larger]) {
        assert_eq!(result, Err(RenderError::DrawingFailed));
    }
    assert!(canvas.set().is_empty());
}
