//! `SizeScaling::SquareRoot` must give each marker its exact size, to within
//! the pixel that cutting to whole pixels costs, with every maths backend.
//! micromath's square root (`floating-point`) is up to 6 % too long.

#![cfg(feature = "scatter")]

use embedded_charts::chart::{PointShape, ScatterChart, SizeMapping, SizeScaling};
use embedded_charts::prelude::*;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Keeps the size of every square marker, which is one `fill_solid`.
#[derive(Default)]
struct Markers(Vec<Size>);

impl OriginDimensions for Markers {
    fn size(&self) -> Size {
        Size::new(400, 400)
    }
}

impl DrawTarget for Markers {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        _: I,
    ) -> Result<(), Self::Error> {
        panic!("a square marker is one rectangle");
    }

    fn fill_solid(&mut self, area: &Rectangle, _: Rgb565) -> Result<(), Self::Error> {
        self.0.push(area.size);
        Ok(())
    }
}

/// Marker widths for `values`, whose smallest is 0 and largest 1.
fn widths(values: &[f32], min_size: u32, max_size: u32) -> Vec<u32> {
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    for (i, &y) in values.iter().enumerate() {
        data.push(Point2D::new(i as f32, y)).unwrap();
    }
    let chart = ScatterChart::builder()
        .point_shape(PointShape::Square)
        .with_size_mapping(SizeMapping {
            min_size,
            max_size,
            scaling: SizeScaling::SquareRoot,
        })
        .build()
        .unwrap();
    let mut target = Markers::default();
    let viewport = Rectangle::new(Point::zero(), Size::new(400, 400));
    chart
        .draw(&data, &ChartConfig::default(), viewport, &mut target)
        .unwrap();
    assert_eq!(target.0.len(), values.len());
    target.0.iter().map(|size| size.width).collect()
}

#[test]
fn every_size_is_within_a_pixel_of_the_exact_one() {
    let values: Vec<f32> = (0..=200).map(|i| i as f32 / 200.0).collect();
    for (&y, width) in values.iter().zip(widths(&values, 1, 41)) {
        let exact = 1.0 + 40.0 * f64::from(y).sqrt();
        // The library cuts to whole pixels; 0.001 is for `f32`.
        assert!(
            (-0.001..1.001).contains(&(exact - f64::from(width))),
            "value {y}: {width} pixels wide, exact {exact:.2}"
        );
    }
}

#[test]
fn whole_roots_and_small_values_keep_their_size() {
    // 1/4096 is a 64th of the size range.
    let values = [
        0.0,
        1.0,
        0.25,
        0.0625,
        1.0 / 4096.0,
        1.0e-20,
        f32::MIN_POSITIVE,
    ];
    assert_eq!(widths(&values, 0, 64)[1..], [64, 32, 16, 1, 0, 0]);
}

#[test]
fn minus_zero_has_the_smallest_size() {
    assert_eq!(widths(&[0.0, -0.0, 1.0], 4, 20), [4, 4, 20]);
}
