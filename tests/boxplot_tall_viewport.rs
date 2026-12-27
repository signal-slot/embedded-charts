//! Boxes keep their rows in a box plot more than `i32::MAX` rows high.
#![cfg(feature = "box-plot")]

use embedded_charts::chart::{
    BoxPlotChart, BoxPlotChartBuilder, BoxPlotData, BoxPlotStats, Margins,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const BOX: Rgb565 = Rgb565::BLUE;
const MEDIAN: Rgb565 = Rgb565::RED;
const WHISKER: Rgb565 = Rgb565::GREEN;

/// One column of 9 rows of a display; like many drivers it fills the part of a
/// rectangle that lies on it.
struct Window {
    top: i32,
    rows: [Option<Rgb565>; 9],
}

impl Dimensions for Window {
    fn bounding_box(&self) -> Rectangle {
        Rectangle::new(Point::new(0, self.top), Size::new(1, 9))
    }
}

impl DrawTarget for Window {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, _: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        unreachable!("a box plot only fills rectangles")
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        for p in area.intersection(&self.bounding_box()).points() {
            self.rows[(p.y - self.top) as usize] = Some(color);
        }
        Ok(())
    }
}

/// The rows from `top` of the statistics 0, 1, 2, 3, 4 drawn in one column of
/// `height` rows from `y`, without margins.
fn rows(y: i32, height: u32, top: i32) -> [Option<Rgb565>; 9] {
    rows_of(BoxPlotChart::builder(), y, height, top)
}

/// [`rows`] of a chart with the given further settings.
fn rows_of(
    builder: BoxPlotChartBuilder<Rgb565>,
    y: i32,
    height: u32,
    top: i32,
) -> [Option<Rgb565>; 9] {
    let chart = builder
        .box_color(BOX)
        .median_color(MEDIAN)
        .whisker_color(WHISKER)
        .margins(Margins::all(0))
        .build()
        .unwrap();
    let mut data = BoxPlotData::<1>::new();
    data.push(BoxPlotStats::new(0.0, 1.0, 2.0, 3.0, 4.0).unwrap())
        .unwrap();
    let mut window = Window {
        top,
        rows: [None; 9],
    };
    let viewport = Rectangle::new(Point::new(0, y), Size::new(1, height));
    chart.draw(&data, viewport, &mut window).unwrap();
    window.rows
}

/// The last row was taken to be `i32::MAX - 1` rows below the first one, so the
/// lowest row of this viewport stayed empty.
#[test]
fn the_lowest_row_of_a_plot_of_2_to_the_31_rows_is_drawn() {
    let top = i32::MAX - 9;
    assert_eq!(rows(-1, 1 << 31, top), [Some(WHISKER); 9]);
}

/// The tallest viewport there is. Its last row is `i32::MAX - 1`, and the
/// values lie a quarter of 2^32 rows apart.
#[test]
fn every_value_has_its_row_in_the_tallest_viewport() {
    let draw = |top| rows(i32::MIN, u32::MAX, top);
    let (b, m, w) = (Some(BOX), Some(MEDIAN), Some(WHISKER));
    // `max`: the first row.
    assert_eq!(draw(i32::MIN), [w; 9]);
    // `q3`, a quarter of the way down.
    let q3 = -(1 << 30) - 2;
    assert_eq!(draw(q3 - 4), [w, w, w, w, b, b, b, b, b]);
    // `median`
    assert_eq!(draw(-2 - 4), [b, b, b, b, m, b, b, b, b]);
    // `q1`
    let q1 = i32::MAX - 1 - (1 << 30);
    assert_eq!(draw(q1 - 4), [b, b, b, b, b, w, w, w, w]);
    // `min`: the last row.
    assert_eq!(draw(i32::MAX - 9), [w; 9]);
}

#[test]
fn the_last_row_may_be_i32_max() {
    let top = i32::MAX - 9;
    for (y, height) in [(0, 1 << 31), (i32::MIN + 1, u32::MAX)] {
        assert_eq!(rows(y, height, top), [Some(WHISKER); 9], "{y} {height}");
    }
}

/// With `q3` below a fixed range, or `q1` above it, one whisker is as long as
/// the plot is high.
#[test]
fn a_whisker_as_long_as_the_tallest_viewport() {
    for (min, max) in [(3.5, 4.0), (0.0, 0.5)] {
        for top in [i32::MIN, -4, i32::MAX - 9] {
            let builder = BoxPlotChart::builder().value_range(min, max);
            let drawn = rows_of(builder, i32::MIN, u32::MAX, top);
            assert_eq!(drawn, [Some(WHISKER); 9], "{min} {max} {top}");
        }
    }
}

/// The last row lies past `i32::MAX`, so no box is drawn, as `draw` documents.
#[test]
fn no_box_where_the_last_row_is_past_i32_max() {
    for (y, height) in [(0, (1 << 31) + 1), (1, u32::MAX), (i32::MIN + 2, u32::MAX)] {
        for top in [y, 0, i32::MAX - 9] {
            assert_eq!(rows(y, height, top), [None; 9], "{y} {height} {top}");
        }
    }
}
