//! The width of scatter connection lines: as configured, unless
//! embedded-graphics cannot draw a line that wide over that length.
//!
//! The expected widths are integers and the points lie on the corners of the
//! plot area, so the tests hold for every maths backend. The chart is clipped
//! to its viewport, so margins leave room there for the whole stroke.
#![cfg(feature = "scatter")]

use embedded_charts::chart::traits::{Chart, Margins};
use embedded_charts::chart::{ConnectionStyle, LinePattern, ScatterChart};
use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const LINE: Rgb565 = Rgb565::GREEN;

/// Room around the plot area, more than the widest line reaches.
const ROOM: u32 = 300;

/// Records which pixels of `area`, its bounding box, get the line's colour.
struct Canvas {
    area: Rectangle,
    line: Vec<bool>,
}

impl Canvas {
    fn new(area: Rectangle) -> Self {
        let pixels = (area.size.width * area.size.height) as usize;
        Self {
            area,
            line: vec![false; pixels],
        }
    }

    fn index(&self, p: Point) -> Option<usize> {
        let at = p - self.area.top_left;
        self.area
            .contains(p)
            .then(|| at.y as usize * self.area.size.width as usize + at.x as usize)
    }

    fn is_line(&self, p: Point) -> bool {
        self.index(p).is_some_and(|i| self.line[i])
    }
}

impl Dimensions for Canvas {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl DrawTarget for Canvas {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, color) in pixels {
            if let Some(i) = self.index(p) {
                self.line[i] = color == LINE;
            }
        }
        Ok(())
    }
}

/// The viewport around a plot area of size `plot` at the origin.
fn viewport(plot: Size) -> Rectangle {
    Rectangle::new(
        Point::new_equal(-(ROOM as i32)),
        plot + Size::new_equal(2 * ROOM),
    )
}

/// Draws one connection line without markers between two corners of the plot
/// area, which has the size `plot`.
fn draw(ends: [(f32, f32); 2], width: u32, pattern: LinePattern, plot: Size, canvas: &mut Canvas) {
    let chart = ScatterChart::<Rgb565>::builder()
        .point_size(0)
        .margins(Margins::all(ROOM))
        .with_connections(ConnectionStyle {
            color: LINE,
            width,
            pattern,
        })
        .build()
        .unwrap();
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    for (x, y) in ends {
        data.push(Point2D::new(x, y)).unwrap();
    }
    chart
        .draw(&data, chart.config(), viewport(plot), canvas)
        .unwrap();
}

/// Width in pixels of a horizontal and of a vertical line of `length` pixels,
/// which must be equal, measured across the line 10 pixels from its left or
/// top end. There every pattern has a dash or a dot if the line is wide.
fn drawn_width(length: u32, width: u32, pattern: LinePattern) -> usize {
    let plot = Size::new(length + 1, 1);
    let mut canvas = Canvas::new(viewport(plot));
    draw([(0.0, 1.0), (1.0, 1.0)], width, pattern, plot, &mut canvas);
    let column = (-(ROOM as i32)..=ROOM as i32).map(|y| Point::new(10, y));
    let horizontal = column.filter(|p| canvas.is_line(*p)).count();

    let plot = Size::new(1, length + 1);
    let mut canvas = Canvas::new(viewport(plot));
    draw([(1.0, 1.0), (1.0, 0.0)], width, pattern, plot, &mut canvas);
    let row = (-(ROOM as i32)..=ROOM as i32).map(|x| Point::new(x, 10));
    let vertical = row.filter(|p| canvas.is_line(*p)).count();

    assert_eq!(horizontal, vertical, "{length} px, width {width}");
    horizontal
}

#[test]
fn a_connection_has_its_configured_width() {
    for (length, width) in [
        (100, 81),
        (100, 82),
        (100, 200),
        (128, 65),
        (200, 41),
        (240, 35),
        (300, 28),
        (320, 26),
        (320, 71),
        (800, 11),
    ] {
        for pattern in [LinePattern::Solid, LinePattern::Dashed, LinePattern::Dotted] {
            let drawn = drawn_width(length, width, pattern);
            assert_eq!(drawn, width as usize, "{length} px, {pattern:?}");
        }
    }
}

#[test]
fn a_connection_too_wide_for_its_length_is_as_wide_as_possible() {
    // (width + 1) * length must not be above 23170.
    for (length, width, widest) in [(100, 230, 230), (100, 231, 230), (320, 512, 71)] {
        let drawn = drawn_width(length, width, LinePattern::Solid);
        assert_eq!(drawn, widest, "{length} px, width {width}");
    }
}

#[test]
fn wide_connections_do_not_overflow_in_any_direction() {
    // Overflow checks are on in tests, also inside embedded-graphics. The
    // target is one pixel, in the box of every line: only the arithmetic
    // matters.
    let mut pixel = Canvas::new(Rectangle::new(Point::zero(), Size::new(1, 1)));
    for length in [1u32, 7, 45, 46, 100, 333, 1000, 5000, 8191] {
        for eighths in 0..=8 {
            let short = length * eighths / 8;
            for width in [2, 3, 22, 70, 512] {
                if length > 1000 && width > 3 {
                    continue; // The same strokes as at width 3, but slow.
                }
                for plot in [
                    Size::new(length + 1, short + 1),
                    Size::new(short + 1, length + 1),
                ] {
                    // Both diagonals of the plot area, from either end.
                    for ends in [
                        [(0.0, 1.0), (1.0, 0.0)],
                        [(1.0, 0.0), (0.0, 1.0)],
                        [(0.0, 0.0), (1.0, 1.0)],
                        [(1.0, 1.0), (0.0, 0.0)],
                    ] {
                        draw(ends, width, LinePattern::Solid, plot, &mut pixel);
                    }
                }
            }
        }
    }
}
