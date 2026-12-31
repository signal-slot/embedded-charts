//! The background of a heatmap does not overflow where the viewport lies at the
//! limits of `i32`.
#![cfg(feature = "heatmap")]

use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapData};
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
    let ramp = ColorRamp::<_, 4>::from_colors(&[Rgb565::BLUE, Rgb565::RED]).unwrap();
    let builder = HeatmapChart::builder().ramp(ramp).background(BACKGROUND);
    let chart = builder.cell_border(Rgb565::BLACK, 1).build().unwrap();
    let data = HeatmapData::from_rows([[1.0, 2.0], [3.0, 4.0]]);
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

/// Panicked with "width is too large", or had no background if it ends past
/// `i32::MAX`.
#[test]
fn the_background_of_a_huge_viewport_reaches_the_display() {
    for viewport in [
        rect(i32::MIN, 0, u32::MAX, 60),
        rect(0, i32::MIN, 60, u32::MAX),
        rect(i32::MIN, i32::MIN, u32::MAX, u32::MAX),
        rect(0, 0, u32::MAX, 60),
    ] {
        let mut window = Window::at(0, 0);
        draw(viewport, &mut window);
        assert_eq!(window.count(BACKGROUND), 60 * 60, "{viewport:?}");
    }
}

/// Had no background at all.
#[test]
fn the_background_of_a_viewport_that_ends_past_i32_max_is_cut_off_there() {
    let start = i32::MAX - 30;
    for viewport in [rect(start, 0, 60, 60), rect(0, start, 60, 60)] {
        let mut window = Window::at(
            viewport.top_left.x.saturating_sub(30),
            viewport.top_left.y.saturating_sub(30),
        );
        draw(viewport, &mut window);
        // Each side of the window starts 30 pixels before the viewport.
        assert_eq!(window.count(BACKGROUND), 30 * 30, "{viewport:?}");
    }
}

/// On a side longer than `i32::MAX` the background starts at the corner of the
/// display, on each axis its own, also where that is negative.
#[test]
fn the_background_of_a_huge_viewport_reaches_a_display_left_of_or_above_zero() {
    let viewport = rect(i32::MIN, i32::MIN, u32::MAX, u32::MAX);
    for (x, y) in [(-100, -300), (-300, -100)] {
        let mut window = Window::at(x, y);
        draw(viewport, &mut window);
        assert_eq!(window.count(BACKGROUND), 60 * 60, "display at {x}, {y}");
    }
}

/// A side longer than `i32::MAX` is only cut before the display: it still
/// starts where the viewport does, and one that ends before the display
/// paints nothing there.
#[test]
fn a_huge_background_starts_and_ends_with_its_viewport() {
    let painted = |viewport, x, y| {
        let mut window = Window::at(x, y);
        draw(viewport, &mut window);
        window.count(BACKGROUND)
    };
    assert_eq!(painted(rect(20, 0, u32::MAX, 60), 0, 0), 40 * 60);
    assert_eq!(painted(rect(0, 20, 60, u32::MAX), 0, 0), 40 * 60);
    // These end before column or row 0.
    assert_eq!(painted(rect(i32::MIN, 0, 1 << 31, 60), 5, 0), 0);
    assert_eq!(painted(rect(0, i32::MIN, 60, 1 << 31), 0, 5), 0);
}

/// A background that needs no cut is passed on as it is, so that a target which
/// moves its drawing does not lose a part.
#[test]
fn an_ordinary_background_is_not_cut_at_the_display() {
    struct Fills(Vec<Rectangle>);
    impl Dimensions for Fills {
        fn bounding_box(&self) -> Rectangle {
            rect(10, 10, 60, 60)
        }
    }
    impl DrawTarget for Fills {
        type Color = Rgb565;
        type Error = core::convert::Infallible;
        fn draw_iter<I>(&mut self, _: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = Pixel<Rgb565>>,
        {
            Ok(())
        }
        fn fill_solid(&mut self, area: &Rectangle, _: Rgb565) -> Result<(), Self::Error> {
            self.0.push(*area);
            Ok(())
        }
    }
    let ramp = ColorRamp::<_, 4>::from_colors(&[Rgb565::BLUE, Rgb565::RED]).unwrap();
    let builder = HeatmapChart::builder().ramp(ramp).background(BACKGROUND);
    let chart = builder.build().unwrap();
    let mut target = Fills(Vec::new());
    let viewport = rect(0, 0, 100, 100);
    chart
        .draw(&HeatmapData::from_rows([[1.0]]), viewport, &mut target)
        .unwrap();
    assert_eq!(target.0[0], viewport);
}
