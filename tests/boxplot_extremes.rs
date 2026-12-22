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

// Drawing a span wider than f32::MAX -----------------------------------------

const VIEW: Size = Size::new(60, 41);

fn chart(range: Option<(f32, f32)>) -> BoxPlotChart<Rgb565> {
    let mut b = BoxPlotChart::<Rgb565>::builder()
        .margins(Margins::all(0))
        .background_color(Rgb565::WHITE);
    if let Some((lo, hi)) = range {
        b = b.value_range(lo, hi);
    }
    b.build().unwrap()
}

fn render(stats: &[BoxPlotStats], range: Option<(f32, f32)>) -> Vec<(Rectangle, Rgb565)> {
    let mut data = BoxPlotData::<8>::new();
    for &s in stats {
        data.push(s).unwrap();
    }
    let mut t = Fills::default();
    chart(range)
        .draw(&data, Rectangle::new(Point::zero(), VIEW), &mut t)
        .unwrap();
    t.rects
}

fn stats(v: [f32; 5]) -> BoxPlotStats {
    BoxPlotStats::new(v[0], v[1], v[2], v[3], v[4]).unwrap()
}

const HUGE: [[f32; 5]; 3] = [
    [-3e38, -1.5e38, 0.0, 1.5e38, 3e38],
    [-2e38, -1e38, 5e37, 2e38, 2.5e38],
    [0.0, 1e37, 2e37, 1e38, 3e38],
];

/// 2^-120: an exact scaling that brings 3e38 down to about 226.
fn small(v: f32) -> f32 {
    v * f32::from_bits((127 - 120) << 23)
}

fn assert_same_shape_as_scaled(range: Option<(f32, f32)>) {
    let huge = HUGE.map(stats);
    let scaled = HUGE.map(|c| stats(c.map(small)));
    let scaled_range = range.map(|(lo, hi)| (small(lo), small(hi)));
    let expected = render(&scaled, scaled_range);
    // Guard against comparing two flat pictures.
    assert!(expected[1..].iter().any(|(r, _)| r.top_left.y == 0));
    assert_eq!(render(&huge, range), expected);
}

#[test]
fn huge_automatic_range_has_the_shape_of_scaled_data() {
    assert_same_shape_as_scaled(None);
}

#[test]
fn huge_fixed_range_has_the_shape_of_scaled_data() {
    assert_same_shape_as_scaled(Some((-3e38, 3e38)));
    // Narrower than the data: values outside are clipped.
    assert_same_shape_as_scaled(Some((-2.5e38, 1e38)));
}
