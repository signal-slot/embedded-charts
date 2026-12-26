//! The smallest call for each fault, and what a chart or axis makes of it,
//! through the public API only.

use crate::number::{exact, nearest, show as shown};
use embedded_charts::axes::AxisValue;
use embedded_charts::chart::{
    traits::{Chart, ChartConfig},
    PointShape, ScatterChart, SizeMapping, SizeScaling,
};
use embedded_charts::data::{Point2D, StaticDataSeries};
use embedded_charts::math::{Math, Number};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

const SIZE: usize = 100;

/// A 100 x 100 picture that counts drawn pixels.
struct Picture([[Rgb565; SIZE]; SIZE]);

impl Picture {
    fn new() -> Self {
        Self([[Rgb565::BLACK; SIZE]; SIZE])
    }

    fn lit(&self, columns: core::ops::Range<usize>) -> usize {
        let rows = self.0.iter();
        rows.flat_map(|row| &row[columns.clone()])
            .filter(|&&c| c != Rgb565::BLACK)
            .count()
    }
}

impl OriginDimensions for Picture {
    fn size(&self) -> Size {
        Size::new_equal(SIZE as u32)
    }
}

impl DrawTarget for Picture {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        for Pixel(p, colour) in pixels {
            if self.bounding_box().contains(p) {
                self.0[p.y as usize][p.x as usize] = colour;
            }
        }
        Ok(())
    }
}

/// Pixels of the middle one of three bubbles, whose value is `middle`; the
/// others are 0 and 10. Sizes run from 4 to 20.
fn middle_bubble(middle: f32) -> usize {
    let chart = ScatterChart::<Rgb565>::builder()
        .point_shape(PointShape::Square)
        .point_color(Rgb565::WHITE)
        .with_size_mapping(SizeMapping {
            min_size: 4,
            max_size: 20,
            scaling: SizeScaling::SquareRoot,
        })
        .build()
        .expect("a chart");
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    for (x, y) in [(0.0, 0.0), (1.0, middle), (2.0, 10.0)] {
        data.push(Point2D::new(x, y)).expect("room");
    }
    let mut picture = Picture::new();
    let area = picture.bounding_box();
    let config = ChartConfig {
        background_color: Some(Rgb565::BLACK),
        ..ChartConfig::default()
    };
    chart
        .draw(&data, &config, area, &mut picture)
        .expect("infallible");
    picture.lit(35..65)
}

/// Pixels in which a quarter slice of radius 40 that starts at `angle` differs
/// from the one at the same angle reduced to one turn in `f64`.
#[cfg(feature = "floating-point")]
fn sector_difference(angle: f32) -> usize {
    use embedded_charts::render::aa::{fill_aa_sector, AntiAlias};
    let draw = |start: f32| {
        let mut picture = Picture::new();
        let aa = AntiAlias::<Rgb565>::over(Rgb565::BLACK);
        let (centre, end) = ((50.0, 50.0), start + 1.5);
        fill_aa_sector(
            centre,
            40.0,
            0.0,
            start,
            end,
            Rgb565::WHITE,
            &aa,
            &mut picture,
        )
        .expect("infallible");
        picture
    };
    let reduced = (f64::from(angle) % core::f64::consts::TAU) as f32;
    let (a, b) = (draw(angle), draw(reduced));
    let pixels = a.0.iter().flatten().zip(b.0.iter().flatten());
    pixels.filter(|(a, b)| a != b).count()
}

/// One call of `Math` next to the exact result.
fn one(name: &str, call: fn(Number) -> Number, reference: fn(f64) -> f64, x: f64) {
    let x = nearest(x);
    let (got, want) = (exact(call(x)), reference(exact(x)));
    println!("Math::{name}({}) = {got:?}, exact {want:?}", shown(x));
}

fn two(
    name: &str,
    call: fn(Number, Number) -> Number,
    reference: fn(f64, f64) -> f64,
    (a, b): (f64, f64),
) {
    let (a, b) = (nearest(a), nearest(b));
    let (got, want) = (exact(call(a, b)), reference(exact(a), exact(b)));
    println!(
        "Math::{name}({}, {}) = {got:?}, exact {want:?}",
        shown(a),
        shown(b)
    );
}

pub fn show() {
    one("sqrt", Math::sqrt, f64::sqrt, -0.0);
    one("ceil", Math::ceil, f64::ceil, -2_147_483.648);
    two("pow", Math::pow, f64::powf, (-4.0, 0.5));
    two("pow", Math::pow, f64::powf, (-1.0, 5.0e9));
    one("log10", Math::log10, f64::log10, 0.0);
    one("sin", Math::sin, f64::sin, 32_000.5);
    one("cos", Math::cos, f64::cos, 1.0e6);
    one("tan", Math::tan, f64::tan, 1.57);
    one("tan", Math::tan, f64::tan, 1.571);
    one("to_radians", Math::to_radians, f64::to_radians, 360.0);
    one("to_radians", Math::to_radians, f64::to_radians, 720.0);
    one("to_degrees", Math::to_degrees, f64::to_degrees, 1.0);
    for pair in [
        (0.0, 0.0),
        (0.0, 1.0e-23),
        (1.0, 1.0e20),
        (1.0e-23, -1.0e-22),
        (1.0, 1.0),
        (0.0, -1.0),
        (-0.0, -1.0),
        (-1.0e-10, -1.0),
        (0.0, -1.0e-45),
        (12.0, -23.4),
    ] {
        two("atan2", Math::atan2, f64::atan2, pair);
    }

    let (zero, negative_zero) = (middle_bubble(0.0), middle_bubble(-0.0));
    println!("bubble chart 0, y, 10: y = 0.0 lights {zero} pixels, y = -0.0 {negative_zero}");
    println!(
        "nice_step(0) = {}, nice_step(1e-6) = {}",
        f32::nice_step(0.0),
        f32::nice_step(1e-6)
    );
    #[cfg(feature = "floating-point")]
    for angle in [1.0e3, 32_000.5, 1.0e5, 1.0e6, 1.0e7] {
        let pixels = sector_difference(angle);
        println!("fill_aa_sector from {angle}: {pixels} pixels differ from the reduced angle");
    }
}
