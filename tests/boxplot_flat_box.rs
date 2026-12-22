//! A box that is one row high stays visible: the median line does not cover it.
//!
//! All charts here use the default colours. In the character frames `B` is the
//! box colour, `M` the median colour, `W` the whisker colour and `.` untouched.

#![cfg(feature = "box-plot")]

use embedded_charts::chart::traits::Margins;
use embedded_charts::chart::{BoxPlotChart, BoxPlotData, BoxPlotStats, BoxPlotStyle};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

struct Frame {
    size: Size,
    px: Vec<Option<Rgb565>>,
}

impl Frame {
    fn new(w: u32, h: u32) -> Self {
        Self {
            size: Size::new(w, h),
            px: vec![None; (w * h) as usize],
        }
    }

    fn count(&self, pred: impl Fn(Rgb565) -> bool) -> usize {
        self.px.iter().flatten().filter(|c| pred(**c)).count()
    }

    fn rows(&self) -> Vec<String> {
        let style = BoxPlotStyle::<Rgb565>::default();
        self.px
            .chunks(self.size.width as usize)
            .map(|r| {
                r.iter()
                    .map(|c| match c {
                        None => '.',
                        Some(c) if *c == style.box_color => 'B',
                        Some(c) if *c == style.median_color => 'M',
                        Some(c) if *c == style.whisker_color => 'W',
                        Some(_) => '?',
                    })
                    .collect()
            })
            .collect()
    }
}

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        self.size
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        for Pixel(p, c) in pixels {
            if Rectangle::new(Point::zero(), self.size).contains(p) {
                self.px[(p.y as u32 * self.size.width + p.x as u32) as usize] = Some(c);
            }
        }
        Ok(())
    }
}

fn data(categories: &[[f32; 5]]) -> BoxPlotData<4> {
    let mut d = BoxPlotData::new();
    for &[min, q1, median, q3, max] in categories {
        d.push(BoxPlotStats::new(min, q1, median, q3, max).unwrap())
            .unwrap();
    }
    d
}

fn draw(chart: &BoxPlotChart<Rgb565>, d: &BoxPlotData<4>, w: u32, h: u32) -> Frame {
    let mut f = Frame::new(w, h);
    let vp = Rectangle::new(Point::zero(), f.size);
    chart.draw(d, vp, &mut f).unwrap();
    f
}

/// The setup of the two reproductions: white background, 10 px margins.
fn on_white(stats: [f32; 5]) -> Frame {
    let chart = BoxPlotChart::<Rgb565>::builder()
        .background_color(Rgb565::WHITE)
        .margins(Margins::all(10))
        .build()
        .unwrap();
    draw(&chart, &data(&[stats]), 128, 64)
}

/// Default colours and style, no margins, range `0..10`: in 11 rows value `v`
/// lands on row `10 - v`. Box width 5, cap width 3.
fn ranged() -> BoxPlotChart<Rgb565> {
    BoxPlotChart::builder()
        .box_width_px(5)
        .cap_width(3)
        .spacing(0)
        .value_range(0.0, 10.0)
        .margins(Margins::all(0))
        .build()
        .unwrap()
}

const E: &str = "...........";
const CAP: &str = "....WWW....";
const STEM: &str = ".....W.....";
const BX: &str = "...BBBBB...";
const MED: &str = "...MMMMM...";

#[test]
fn equal_quartiles_between_whiskers_show_the_box_colour() {
    let box_color = BoxPlotStyle::<Rgb565>::default().box_color;
    let f = on_white([5.0, 20.0, 20.0, 20.0, 70.0]);
    // The box is 60 % of the 108 px slot, one row high.
    assert_eq!(f.count(|c| c == box_color), 65);
}

#[test]
fn a_category_of_one_value_shows_the_box_colour() {
    let box_color = BoxPlotStyle::<Rgb565>::default().box_color;
    let f = on_white([5.0; 5]);
    assert_eq!(f.count(|c| c == box_color), 65);
    assert_eq!(f.count(|c| c != Rgb565::WHITE), 65);
}

#[test]
fn flat_box_next_to_a_normal_one() {
    let d = data(&[[1.0, 5.0, 5.0, 5.0, 9.0], [1.0, 3.0, 5.0, 7.0, 9.0]]);
    let rows = draw(&ranged(), &d, 22, 11).rows();
    let flat = [E, CAP, STEM, STEM, STEM, BX, STEM, STEM, STEM, CAP, E];
    let normal = [E, CAP, STEM, BX, BX, MED, BX, BX, STEM, CAP, E];
    for (y, row) in rows.iter().enumerate() {
        assert_eq!(*row, [flat[y], normal[y]].concat(), "row {y}");
    }
}

#[test]
fn a_two_row_box_keeps_its_median_line() {
    let rows = draw(&ranged(), &data(&[[5.0, 5.0, 5.0, 6.0, 6.0]]), 11, 11).rows();
    assert_eq!(rows[4], BX);
    assert_eq!(rows[5], MED);
}

#[test]
fn very_small_viewports_show_the_box_colour() {
    let chart = BoxPlotChart::<Rgb565>::builder()
        .margins(Margins::all(0))
        .build()
        .unwrap();
    // One row: every box is one row high, whatever its statistics.
    let d = data(&[[1.0, 3.0, 5.0, 7.0, 9.0]]);
    assert_eq!(draw(&chart, &d, 5, 1).rows(), ["WBBBW"]);
    // One pixel.
    assert_eq!(draw(&chart, &d, 1, 1).rows(), ["B"]);
    // Two categories of two columns each. Without caps, which would reach into
    // the neighbouring slot.
    let chart = BoxPlotChart::<Rgb565>::builder()
        .margins(Margins::all(0))
        .cap_width(0)
        .build()
        .unwrap();
    let d = data(&[[5.0; 5], [5.0; 5]]);
    assert_eq!(draw(&chart, &d, 4, 1).rows(), [".B.B"]);
}

#[test]
fn a_box_cut_to_the_top_row_by_the_range_shows_the_box_colour() {
    // q1 and the median round to the top row, q3 is beyond the range.
    let rows = draw(&ranged(), &data(&[[2.0, 9.9, 10.0, 15.0, 20.0]]), 11, 11).rows();
    let expected = [BX, STEM, STEM, STEM, STEM, STEM, STEM, STEM, CAP, E, E];
    assert_eq!(rows, expected);
}

#[test]
fn a_box_cut_to_the_bottom_row_by_the_range_shows_the_box_colour() {
    let rows = draw(&ranged(), &data(&[[-20.0, -15.0, 0.0, 0.0, 8.0]]), 11, 11).rows();
    let expected = [E, E, CAP, STEM, STEM, STEM, STEM, STEM, STEM, STEM, BX];
    assert_eq!(rows, expected);
}

#[test]
fn a_median_off_a_flat_box_is_still_drawn() {
    // Only the public fields allow a median outside the quartiles.
    let mut d = BoxPlotData::<4>::new();
    d.push(BoxPlotStats {
        min: 5.0,
        q1: 5.0,
        median: 8.0,
        q3: 5.0,
        max: 5.0,
    })
    .unwrap();
    let rows = draw(&ranged(), &d, 11, 11).rows();
    assert_eq!(rows[2], MED);
    assert_eq!(rows[5], BX);
}
