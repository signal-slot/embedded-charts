//! Whisker caps stay inside the plot area, whatever `cap_width` is.
#![cfg(feature = "box-plot")]

use embedded_charts::chart::traits::Margins;
use embedded_charts::chart::{BoxPlotChart, BoxPlotData, BoxPlotStats};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const CAP: Rgb565 = Rgb565::RED;

/// Records the rectangles drawn in the whisker colour; no pixel iteration, so
/// huge rectangles cost nothing.
#[derive(Default)]
struct Fills {
    rects: Vec<Rectangle>,
}

impl OriginDimensions for Fills {
    fn size(&self) -> Size {
        Size::new(1, 1)
    }
}

impl DrawTarget for Fills {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, _: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        panic!("box plots draw solid fills only");
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        if color == CAP {
            self.rects.push(*area);
        }
        Ok(())
    }
}

/// `(x, y, width)` of every cap (the one-row rectangles; whiskers are taller)
/// of `boxes` equal categories with `min = 0` and `max = 10`.
fn caps(
    boxes: usize,
    cap_width: u32,
    margins: Margins,
    viewport: Rectangle,
) -> Vec<(i32, i32, u32)> {
    let mut data = BoxPlotData::<8>::new();
    for _ in 0..boxes {
        data.push(BoxPlotStats::new(0.0, 3.0, 5.0, 7.0, 10.0).unwrap())
            .unwrap();
    }
    let chart = BoxPlotChart::<Rgb565>::builder()
        .whisker_color(CAP)
        .cap_width(cap_width)
        .margins(margins)
        .build()
        .unwrap();
    let mut target = Fills::default();
    chart.draw(&data, viewport, &mut target).unwrap();
    target
        .rects
        .iter()
        .filter(|r| r.size.height == 1)
        .map(|r| (r.top_left.x, r.top_left.y, r.size.width))
        .collect()
}

fn rect(x: i32, y: i32, w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(w, h))
}

#[test]
fn a_fitting_cap_is_centred_on_its_whisker() {
    // Two slots of 20 px: whiskers at x = 110 and 130.
    let got = caps(2, 5, Margins::all(0), rect(100, 50, 40, 21));
    assert_eq!(
        got,
        [(108, 50, 5), (108, 70, 5), (128, 50, 5), (128, 70, 5)]
    );
}

#[test]
fn wide_caps_are_cut_at_both_viewport_edges() {
    // Whiskers at x = 102, 106 and 110; the viewport covers 100..112.
    let got = caps(3, 9, Margins::all(0), rect(100, 50, 12, 21));
    let columns: Vec<(i32, u32)> = got.iter().step_by(2).map(|c| (c.0, c.2)).collect();
    // Centred on the whisker and cut at the plot edge; neighbours may overlap.
    assert_eq!(columns, [(100, 7), (102, 9), (106, 6)]);
}

#[test]
fn caps_are_cut_at_the_plot_area_not_the_viewport() {
    // Plot area x = 104..136, one whisker at x = 120.
    let got = caps(1, 100, Margins::new(0, 4, 0, 4), rect(100, 50, 40, 21));
    assert_eq!(got, [(104, 50, 32), (104, 70, 32)]);
}

#[test]
fn the_largest_cap_width_fills_the_plot_area() {
    for cap in [u32::MAX, u32::MAX - 1, 1 << 31] {
        let got = caps(1, cap, Margins::all(0), rect(100, 50, 40, 21));
        assert_eq!(got, [(100, 50, 40), (100, 70, 40)], "cap {cap}");
    }
}

#[test]
fn viewports_at_the_i32_limits() {
    let min = i32::MIN;
    for cap in [9, u32::MAX] {
        let got = caps(1, cap, Margins::all(0), rect(min, min, 5, 21));
        assert_eq!(got, [(min, min, 5), (min, min + 20, 5)], "cap {cap}");
        // The last column and row that embedded-graphics can address are
        // `i32::MAX - 1`.
        let (x, y) = (i32::MAX - 5, i32::MAX - 21);
        let got = caps(1, cap, Margins::all(0), rect(x, y, 5, 21));
        assert_eq!(got, [(x, y, 5), (x, y + 20, 5)], "cap {cap}");
    }
}
