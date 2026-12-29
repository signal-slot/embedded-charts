//! A threshold zone shorter than a pixel still lies across the ring.
#![cfg(all(
    feature = "gauge",
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math",
        feature = "integer-math"
    )
))]

use embedded_charts::{
    chart::{traits::Chart, GaugeChart, GaugeType, NeedleShape},
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const SIDE: i32 = 200;

/// Frame buffer; `None` marks a pixel nothing was drawn on.
struct Frame(Vec<Option<Rgb565>>);

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        Size::new(SIDE as u32, SIDE as u32)
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            if self.bounding_box().contains(p) {
                self.0[(p.y * SIDE + p.x) as usize] = Some(c);
            }
        }
        Ok(())
    }
}

/// How many pixels across the ring (default radius 80, width 8) a red zone of
/// `width` degrees around `middle` covers.
fn extent_across(middle: f32, width: f32) -> f64 {
    let chart = GaugeChart::<Rgb565>::builder()
        .gauge_type(GaugeType::FullCircle)
        .value_range(0.0, 360.0)
        .clear_threshold_zones()
        .add_threshold_zone(middle - width / 2.0, middle + width / 2.0, Rgb565::RED)
        .needle_style(NeedleShape::Line, Rgb565::BLUE, 0.0, 0)
        .build()
        .unwrap();
    let mut data = StaticDataSeries::<Point2D, 1>::new();
    data.push(Point2D::new(0.0, 0.0)).unwrap();
    let mut frame = Frame(vec![None; (SIDE * SIDE) as usize]);
    let viewport = Rectangle::new(Point::zero(), frame.size());
    chart
        .draw(&data, chart.config(), viewport, &mut frame)
        .unwrap();

    let (sin, cos) = f64::from(middle).to_radians().sin_cos();
    let (mut near, mut far) = (f64::MAX, f64::MIN);
    for (i, _) in (0i32..)
        .zip(&frame.0)
        .filter(|(_, &c)| c == Some(Rgb565::RED))
    {
        let (dx, dy) = (i % SIDE - SIDE / 2, i / SIDE - SIDE / 2);
        let along = f64::from(dx) * cos + f64::from(dy) * sin;
        near = near.min(along);
        far = far.max(along);
    }
    assert!(far >= near, "no zone at {middle} degrees");
    far - near + 1.0
}

#[test]
fn a_zone_shorter_than_a_pixel_lies_across_the_ring() {
    for width in [0.02, 0.1, 0.4, 0.7, 1.0] {
        for middle in (3..357).step_by(7) {
            let middle = middle as f32 + 0.4;
            let across = extent_across(middle, width);
            assert!(
                across > 5.0,
                "zone of {width} degrees at {middle}: {across:.1} px across the ring"
            );
        }
    }
}
