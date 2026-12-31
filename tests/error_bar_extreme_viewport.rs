//! Error bars do not overflow a display that intersects rectangles where the
//! viewport lies at the limits of `i32`.
#![cfg(feature = "error-bars")]

use embedded_charts::chart::traits::Margins;
use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
use embedded_charts::data::{DataBounds, Point2D};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// A display of 60 x 60 pixels at any place that, like many drivers, fills the
/// part of a rectangle that lies on it.
struct Window {
    area: Rectangle,
    pixels: Vec<(Point, Rgb565)>,
}

impl Window {
    fn at(x: i32, y: i32) -> Self {
        let corner = |v: i32| v.min(i32::MAX - 60);
        Self {
            area: Rectangle::new(Point::new(corner(x), corner(y)), Size::new(60, 60)),
            pixels: Vec::new(),
        }
    }
}

impl Dimensions for Window {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl DrawTarget for Window {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        let area = self.area;
        let on_display = pixels.into_iter().filter(|p| area.contains(p.0));
        self.pixels.extend(on_display.map(|Pixel(p, c)| (p, c)));
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        let area = area.intersection(&self.area);
        self.pixels.extend(area.points().map(|p| (p, color)));
        Ok(())
    }
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

const LIMITS: [i32; 5] = [i32::MIN, i32::MIN + 20, 0, i32::MAX - 20, i32::MAX];
const SIZES: [u32; 5] = [0, 1, 40, i32::MAX as u32, u32::MAX];

/// Calls `draw` with viewports of every size at every limit of `i32`.
fn at_the_limits(mut draw: impl FnMut(Rectangle)) {
    for x in LIMITS {
        for y in LIMITS {
            for width in SIZES {
                for height in SIZES {
                    draw(rect(x, y, width, height));
                }
            }
        }
    }
}

fn draw(viewport: Rectangle, error: f32, margin: u32, window: &mut Window) {
    let mut data = ErrorBarData::<3>::new();
    for x in 0..3 {
        let x = x as f32;
        let error = ErrorValue::symmetric(error).with_x(error);
        data.push(ErrorPoint::new(Point2D::new(x, x), error))
            .unwrap();
    }
    let renderer = ErrorBarRenderer::builder()
        .color(Rgb565::RED)
        .line_width(3)
        .margins(Margins::all(margin))
        .build();
    renderer.draw(&data, viewport, window).unwrap();
}

#[test]
fn error_bars_at_the_limits_of_i32() {
    for error in [1.0, f32::INFINITY] {
        for margin in [0, 10] {
            at_the_limits(|viewport| {
                let corner = viewport.top_left;
                let mut window = Window::at(corner.x, corner.y);
                draw(viewport, error, margin, &mut window);
                draw(viewport, error, margin, &mut Window::at(0, 0));
            });
        }
    }
}

/// An infinite error runs from edge to edge, also over a viewport longer than
/// `i32::MAX`.
#[test]
fn a_whisker_across_a_huge_viewport_reaches_the_display() {
    for viewport in [
        rect(i32::MIN, 0, u32::MAX, 60),
        rect(0, i32::MIN, 60, u32::MAX),
    ] {
        let mut window = Window::at(0, 0);
        draw(viewport, f32::INFINITY, 0, &mut window);
        let long = viewport.size.width > viewport.size.height;
        for at in 0..60 {
            let on = |p: &Point| if long { p.x == at } else { p.y == at };
            assert!(
                window.pixels.iter().any(|(p, _)| on(p)),
                "{viewport:?}, {at}"
            );
        }
    }
}

/// The last pixel of the longest viewport is the last one that can be drawn.
#[test]
fn a_whisker_across_a_huge_viewport_reaches_its_last_pixel() {
    // One point, which is in the middle, so that only its long whisker gets
    // to the end.
    let mut data = ErrorBarData::<1>::new();
    let error = ErrorValue::symmetric(f32::INFINITY).with_x(f32::INFINITY);
    data.push(ErrorPoint::new(Point2D::new(0.0, 0.0), error))
        .unwrap();
    let renderer = ErrorBarRenderer::builder().color(Rgb565::RED).build();
    let bounds = DataBounds::new(-1.0, 1.0, -1.0, 1.0).unwrap();
    let last = i32::MAX - 1;
    for (viewport, x, y) in [
        (rect(i32::MIN, 0, u32::MAX, 60), i32::MAX, 0),
        (rect(0, i32::MIN, 60, u32::MAX), 0, i32::MAX),
    ] {
        let mut window = Window::at(x, y);
        renderer
            .draw_with_bounds(&data, viewport, &bounds, &mut window)
            .unwrap();
        let on_last = |p: &Point| p.x == last || p.y == last;
        assert!(
            window.pixels.iter().any(|(p, _)| on_last(p)),
            "{viewport:?}"
        );
    }
}
