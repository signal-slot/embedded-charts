//! Box plot with huge and invalid statistics.
#![cfg(feature = "box-plot")]

use embedded_charts::chart::traits::Margins;
use embedded_charts::chart::{BoxPlotChart, BoxPlotData, BoxPlotStats};
use embedded_charts::error::ChartError;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Records every filled rectangle; no pixel iteration.
#[derive(Default)]
struct Fills {
    rects: Vec<(Rectangle, Rgb565)>,
    calls: usize,
}

impl OriginDimensions for Fills {
    fn size(&self) -> Size {
        Size::new(100, 100)
    }
}

impl DrawTarget for Fills {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, _: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.calls += 1;
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.calls += 1;
        self.rects.push((*area, color));
        Ok(())
    }
}

// Quartiles of huge samples -------------------------------------------------

fn assert_close(got: f32, want: f32) {
    assert!(
        (got - want).abs() <= want.abs() * 1e-6,
        "got {got:e}, want {want:e}"
    );
}

#[test]
fn quartiles_of_samples_wider_than_f32_max_are_finite() {
    let s = BoxPlotStats::from_samples(&mut [3e38, -3e38]).unwrap();
    assert_eq!((s.min, s.median, s.max), (-3e38, 0.0, 3e38));
    assert_close(s.q1, -1.5e38);
    assert_close(s.q3, 1.5e38);
}

#[test]
fn quartiles_of_the_widest_samples_are_finite_and_ordered() {
    const M: f32 = f32::MAX;
    for sorted in [
        &[-M, M][..],
        &[-M, -M, M, M],
        &[-M, M, M],
        &[-M, -M, M],
        &[-M, -1.0, 0.0, 1.0, M],
        &[-M, 3e38],
    ] {
        // `from_sorted` rejects non-finite or unordered quartiles.
        let s = BoxPlotStats::from_sorted(sorted).unwrap();
        assert_eq!((s.min, s.max), (sorted[0], sorted[sorted.len() - 1]));
    }
}
