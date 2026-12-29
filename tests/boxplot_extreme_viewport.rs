//! A box plot neither overflows nor paints outside its viewport where that lies
//! at the limits of `i32`.
#![cfg(feature = "box-plot")]

use embedded_charts::chart::{BoxPlotChart, BoxPlotData, BoxPlotStats};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const BACKGROUND: Rgb565 = Rgb565::YELLOW;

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

    /// Number of pixels drawn in `color`.
    fn count(&self, color: Rgb565) -> usize {
        self.pixels.iter().filter(|p| p.1 == color).count()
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

fn draw(viewport: Rectangle, window: &mut Window) {
    let builder = BoxPlotChart::builder().background_color(BACKGROUND);
    let chart = builder.build().unwrap();
    let mut data = BoxPlotData::<1>::new();
    data.push(BoxPlotStats::new(0.0, 1.0, 2.0, 3.0, 4.0).unwrap())
        .unwrap();
    chart.draw(&data, viewport, window).unwrap();
}

#[test]
fn background_at_the_limits_of_i32() {
    at_the_limits(|viewport| {
        let corner = viewport.top_left;
        draw(viewport, &mut Window::at(corner.x, corner.y));
        draw(viewport, &mut Window::at(0, 0));
    });
}

/// Longer than `i32::MAX` on a side: panicked with "width is too large".
#[test]
fn the_background_of_a_huge_viewport_reaches_the_display() {
    for viewport in [
        rect(i32::MIN, 0, u32::MAX, 60),
        rect(0, i32::MIN, 60, u32::MAX),
        rect(i32::MIN, i32::MIN, u32::MAX, u32::MAX),
    ] {
        let mut window = Window::at(0, 0);
        draw(viewport, &mut window);
        assert_eq!(window.count(BACKGROUND), 60 * 60, "{viewport:?}");
    }
}

/// Boxes that belong past `i32::MAX` were moved up or to the left, out of the
/// viewport.
#[test]
fn a_box_past_i32_max_is_not_moved_out_of_the_viewport() {
    let start = i32::MAX - 20;
    // The display ends where the viewport starts.
    let mut window = Window::at(0, start - 60);
    draw(rect(0, start, 60, 240), &mut window);
    assert_eq!(window.pixels, []);
    let mut window = Window::at(start - 60, 0);
    draw(rect(start, 0, 240, 60), &mut window);
    assert_eq!(window.pixels, []);
}

/// `f32` rounds `i32::MAX` rows up: the whisker began above the viewport.
#[test]
fn a_whisker_starts_inside_a_huge_viewport() {
    let start = i32::MIN + 60;
    // The display ends where the viewport starts.
    let mut window = Window::at(0, start - 60);
    draw(rect(0, start, 60, i32::MAX as u32), &mut window);
    assert_eq!(window.pixels, []);
}
