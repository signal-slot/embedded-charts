//! Draw-call counts for one fixed curve chart (8 points, Catmull-Rom with
//! 4 subdivisions, 2 px line) on a 128x96 viewport, pinned under every math
//! backend. Run with `--nocapture` to print the measured counts.

#![cfg(all(
    feature = "line",
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "integer-math",
        feature = "cordic-math"
    )
))]

use embedded_charts::{
    chart::{
        curve::CurveChart,
        traits::{Chart, ChartConfig},
    },
    data::{point::Point2D, series::StaticDataSeries},
    math::interpolation::InterpolationType,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const W: u32 = 128;
const H: u32 = 96;

/// Counts calls and pixels; draws nothing.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Counts {
    draw_iter_calls: usize,
    draw_iter_pixels: usize,
    fill_contiguous_calls: usize,
    fill_contiguous_pixels: usize,
    fill_solid_calls: usize,
    fill_solid_pixels: usize,
}

impl Counts {
    fn tuple(&self) -> [usize; 6] {
        [
            self.draw_iter_calls,
            self.draw_iter_pixels,
            self.fill_contiguous_calls,
            self.fill_contiguous_pixels,
            self.fill_solid_calls,
            self.fill_solid_pixels,
        ]
    }
}

struct CountingTarget {
    counts: Counts,
}

impl OriginDimensions for CountingTarget {
    fn size(&self) -> Size {
        Size::new(W, H)
    }
}

impl DrawTarget for CountingTarget {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.counts.draw_iter_calls += 1;
        self.counts.draw_iter_pixels += pixels.into_iter().count();
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        let area = area.intersection(&self.bounding_box());
        self.counts.fill_contiguous_calls += 1;
        self.counts.fill_contiguous_pixels += colors
            .into_iter()
            .count()
            .min((area.size.width * area.size.height) as usize);
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _color: Rgb565) -> Result<(), Self::Error> {
        let area = area.intersection(&self.bounding_box());
        self.counts.fill_solid_calls += 1;
        self.counts.fill_solid_pixels += (area.size.width * area.size.height) as usize;
        Ok(())
    }
}

fn count() -> Counts {
    let ys = [10.0f32, 40.0, 25.0, 60.0, 35.0, 80.0, 55.0, 70.0];
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    for (i, y) in ys.iter().enumerate() {
        data.push(Point2D::new(i as f32, *y)).unwrap();
    }
    let chart = CurveChart::<Rgb565>::builder()
        .interpolation_type(InterpolationType::CatmullRom)
        .subdivisions(4)
        .line_color(Rgb565::RED)
        .line_width(2)
        .build()
        .unwrap();
    let mut t = CountingTarget {
        counts: Counts::default(),
    };
    chart
        .draw(
            &data,
            &ChartConfig::default(),
            Rectangle::new(Point::zero(), Size::new(W, H)),
            &mut t,
        )
        .unwrap();
    t.counts
}

/// [draw_iter calls, px, fill_contiguous calls, px, fill_solid calls, px]
///
/// Backend precedence is `floating-point > libm-math > fixed-point >
/// cordic-math > integer-math`, so the general pin applies whenever any
/// floating-point-capable backend is enabled alongside `integer-math`.
#[cfg(not(all(
    feature = "integer-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math"
    ))
)))]
const PINNED: [usize; 6] = [28, 473, 0, 0, 0, 0];

/// integer-math alone rounds one interpolated point differently: one pixel less.
#[cfg(all(
    feature = "integer-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math"
    ))
))]
const PINNED: [usize; 6] = [28, 472, 0, 0, 0, 0];

#[test]
fn curve_draw_call_counts_are_pinned() {
    let c = count();
    println!("curve counts: {:?}", c.tuple());
    assert_eq!(c.tuple(), PINNED);
}
