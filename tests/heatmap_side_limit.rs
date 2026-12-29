//! A heatmap cell with a side longer than `i32::MAX` is left out, because
//! embedded-graphics cannot add such a side to a corner in `i32`.
//!
//! The heatmap uses only `f32` and integer arithmetic of its own, so the
//! results are the same for every math backend.
#![cfg(feature = "heatmap")]

use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapData};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const CELL: Rgb565 = Rgb565::BLUE;
const BORDER: Rgb565 = Rgb565::GREEN;
const BACKGROUND: Rgb565 = Rgb565::YELLOW;
const MAX: u32 = i32::MAX as u32;

/// A display of 10 x 10 pixels at the origin that, like many drivers, fills the
/// part of a rectangle that lies on it, using `Rectangle::intersection`.
struct Display {
    pixels: [[Option<Rgb565>; 10]; 10],
}

impl Display {
    /// Number of pixels that show `color`.
    fn count(&self, color: Rgb565) -> usize {
        let pixels = self.pixels.iter().flatten();
        pixels.filter(|p| **p == Some(color)).count()
    }

    fn put(&mut self, p: Point, color: Rgb565) {
        if self.bounding_box().contains(p) {
            self.pixels[p.y as usize][p.x as usize] = Some(color);
        }
    }
}

impl OriginDimensions for Display {
    fn size(&self) -> Size {
        Size::new(10, 10)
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
            self.put(p, color);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        for p in area.intersection(&self.bounding_box()).points() {
            self.put(p, color);
        }
        Ok(())
    }
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

fn draw<const COLS: usize, const ROWS: usize>(
    border: bool,
    background: bool,
    viewport: Rectangle,
) -> Display {
    let ramp = ColorRamp::<_, 2>::from_colors(&[CELL]).unwrap();
    let mut builder = HeatmapChart::builder().ramp(ramp);
    if border {
        builder = builder.cell_border(BORDER, 1);
    }
    if background {
        builder = builder.background(BACKGROUND);
    }
    let mut display = Display {
        pixels: [[None; 10]; 10],
    };
    builder
        .build()
        .unwrap()
        .draw(&HeatmapData::<COLS, ROWS>::new(), viewport, &mut display)
        .unwrap();
    display
}

/// Panicked with "width is too large" (or "height") without a border.
#[test]
fn a_cell_with_a_side_over_i32_max_is_left_out() {
    for viewport in [
        rect(-1, 0, MAX + 1, 3),
        rect(0, -1, 3, MAX + 1),
        rect(i32::MIN, 0, u32::MAX - 1, 3),
        rect(0, i32::MIN, 3, u32::MAX - 1),
        rect(-1, -1, MAX + 1, MAX + 1),
    ] {
        for border in [false, true] {
            let display = draw::<1, 1>(border, false, viewport);
            let drawn = display.pixels.iter().flatten().flatten().count();
            assert_eq!(drawn, 0, "border {border}, {viewport:?}");

            let display = draw::<1, 1>(border, true, viewport);
            assert_eq!(display.count(CELL), 0, "border {border}, {viewport:?}");
            assert_eq!(display.count(BORDER), 0, "border {border}, {viewport:?}");
            assert!(display.count(BACKGROUND) > 0, "{viewport:?}");
        }
    }
}

/// A side of exactly `i32::MAX` that ends at or before `i32::MAX` is drawn.
#[test]
fn a_cell_with_a_side_of_i32_max_is_drawn() {
    // The viewport and the number of its pixels that lie on the display, with
    // and without the border along its edges.
    for (viewport, filled, bordered) in [
        (rect(0, 0, MAX, 3), 30, 20 + 1),
        (rect(0, 0, 3, MAX), 30, 20 + 1),
        (rect(-1, 0, MAX, 3), 30, 20),
        (rect(0, -1, 3, MAX), 30, 20),
    ] {
        let display = draw::<1, 1>(false, false, viewport);
        assert_eq!(display.count(CELL), filled, "{viewport:?}");

        let display = draw::<1, 1>(true, false, viewport);
        assert_eq!(display.count(BORDER), bordered, "{viewport:?}");
        assert_eq!(display.count(CELL), filled - bordered, "{viewport:?}");
    }

    // Two cells of `i32::MAX` pixels each, the second one across the display.
    for border in [false, true] {
        let display = draw::<2, 1>(border, false, rect(i32::MIN, 0, u32::MAX, 3));
        assert_eq!(display.count(CELL) + display.count(BORDER), 30);
        let display = draw::<1, 2>(border, false, rect(0, i32::MIN, 3, u32::MAX));
        assert_eq!(display.count(CELL) + display.count(BORDER), 30);
    }
}
