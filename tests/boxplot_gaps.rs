//! Box plot behaviour that no other test noticed when it was changed.
#![cfg(feature = "box-plot")]

use embedded_charts::chart::{BoxPlotChart, BoxPlotData, BoxPlotStats};
use embedded_charts::error::ChartError;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Counts draw calls of any kind.
#[derive(Default)]
struct Calls(usize);

impl OriginDimensions for Calls {
    fn size(&self) -> Size {
        Size::new(10, 10)
    }
}

impl DrawTarget for Calls {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, _: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.0 += 1;
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, _: &Rectangle, _: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        self.0 += 1;
        Ok(())
    }

    fn fill_solid(&mut self, _: &Rectangle, _: Rgb565) -> Result<(), Self::Error> {
        self.0 += 1;
        Ok(())
    }
}

fn some_stats() -> BoxPlotStats {
    BoxPlotStats::new(1.0, 2.0, 3.0, 4.0, 5.0).unwrap()
}

#[test]
fn from_sorted_rejects_unsorted_input_with_ordered_quartiles() {
    // Only the sample order is wrong: the quartiles of it come out ordered.
    assert_eq!(
        BoxPlotStats::from_sorted(&[0.0, 4.0, 3.0, 10.0]),
        Err(ChartError::InvalidData)
    );
}

#[test]
fn get_returns_the_pushed_category() {
    let s = some_stats();
    let mut d = BoxPlotData::<4>::new();
    d.push(s).unwrap();
    assert_eq!(d.get(0), Some(&s));
    assert_eq!(d.get(1), None);
}

#[test]
fn clear_empties_the_data() {
    let mut d = BoxPlotData::<4>::new();
    d.push(some_stats()).unwrap();
    d.clear();
    assert!(d.is_empty());
}

#[test]
fn style_reports_the_built_cap_width() {
    let chart = BoxPlotChart::<Rgb565>::builder()
        .cap_width(9)
        .build()
        .unwrap();
    assert_eq!(chart.style().cap_width, 9);
}

#[test]
fn value_range_reports_the_fixed_range() {
    let chart = BoxPlotChart::<Rgb565>::builder()
        .value_range(2.0, 8.0)
        .build()
        .unwrap();
    assert_eq!(chart.value_range(), Some((2.0, 8.0)));
    assert_eq!(BoxPlotChart::<Rgb565>::new().value_range(), None);
}

#[test]
fn zero_width_viewport_gets_no_draw_call() {
    let chart = BoxPlotChart::<Rgb565>::builder()
        .background_color(Rgb565::WHITE)
        .build()
        .unwrap();
    let mut data = BoxPlotData::<4>::new();
    data.push(some_stats()).unwrap();
    let mut t = Calls::default();
    let viewport = Rectangle::new(Point::zero(), Size::new(0, 10));
    chart.draw(&data, viewport, &mut t).unwrap();
    assert_eq!(t.0, 0);
}
