//! Draw-call counts for one fixed scatter chart, pinned under every math
//! backend. Run with `--nocapture` to print the measured counts.
//!
//! Build with one backend, e.g.
//! `cargo test --no-default-features --features "cordic-math,scatter" --test scatter_backends_draw_calls`.

#![cfg(feature = "scatter")]

use embedded_charts::{
    chart::{
        scatter::{PointShape, ScatterChart},
        traits::{Chart, ChartConfig},
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const W: u32 = 128;
const H: u32 = 96;

struct CountingTarget {
    draw_iter_calls: usize,
    draw_iter_pixels: usize,
    fill_solid_calls: usize,
    fill_contiguous_calls: usize,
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
        self.draw_iter_calls += 1;
        self.draw_iter_pixels += pixels.into_iter().count();
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, _area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        self.fill_contiguous_calls += 1;
        let _ = colors.into_iter().count();
        Ok(())
    }

    fn fill_solid(&mut self, _area: &Rectangle, _color: Rgb565) -> Result<(), Self::Error> {
        self.fill_solid_calls += 1;
        Ok(())
    }
}

/// [draw_iter calls, draw_iter pixels, fill_solid calls, fill_contiguous calls]
fn measure(shape: PointShape) -> [usize; 4] {
    let chart = ScatterChart::<Rgb565>::builder()
        .point_shape(shape)
        .point_size(5)
        .point_color(Rgb565::CYAN)
        .build()
        .unwrap();
    // Integer-valued points: the layout does not depend on a math function.
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    for i in 0..16u32 {
        let x = i as f32;
        let y = ((i * 7) % 11) as f32 * 3.0;
        data.push(Point2D::new(x, y)).unwrap();
    }
    let mut t = CountingTarget {
        draw_iter_calls: 0,
        draw_iter_pixels: 0,
        fill_solid_calls: 0,
        fill_contiguous_calls: 0,
    };
    chart
        .draw(
            &data,
            &ChartConfig::default(),
            Rectangle::new(Point::zero(), Size::new(W, H)),
            &mut t,
        )
        .unwrap();
    [
        t.draw_iter_calls,
        t.draw_iter_pixels,
        t.fill_solid_calls,
        t.fill_contiguous_calls,
    ]
}

#[test]
fn scatter_circles_draw_calls() {
    let got = measure(PointShape::Circle);
    println!("circle {got:?}");
    assert_eq!(got, [0, 0, 80, 0]);
}

#[test]
fn scatter_squares_draw_calls() {
    let got = measure(PointShape::Square);
    println!("square {got:?}");
    assert_eq!(got, [0, 0, 16, 0]);
}
