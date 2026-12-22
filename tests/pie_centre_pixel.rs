//! The exact centre pixel of a solid pie has the colour of a slice, so there is
//! no background-coloured dot in the middle.
//!
//! Every check looks at renderings made by the same build, so it holds for
//! each math backend; with `anti-aliasing` it covers that path too.

#![cfg(feature = "pie")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig},
        PieChart, PieChartBuilder,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const SIDE: i32 = 128;
/// The centre pixel of every pie drawn here.
const C: i32 = SIDE / 2;
/// A colour no chart here draws, so untouched pixels can be told apart.
const UNTOUCHED: Rgb565 = Rgb565::new(1, 2, 3);
const RADII: [u32; 6] = [1, 2, 3, 5, 28, 60];
/// Including whole turns, where rounding can leave a sliver on an axis.
const START_ANGLES: [f32; 12] = [
    0.0, 0.00001, 45.0, 90.0, 180.0, 270.0, 359.99999, 360.0, -90.0, -360.0, 720.0, -720.0,
];

/// Framebuffer that also records the `fill_solid` calls.
struct Fb {
    pixels: Vec<Rgb565>,
    fills: Vec<Rectangle>,
}

impl Fb {
    fn get(&self, x: i32, y: i32) -> Rgb565 {
        self.pixels[(y * SIDE + x) as usize]
    }

    fn set(&mut self, p: Point, color: Rgb565) {
        if (0..SIDE).contains(&p.x) && (0..SIDE).contains(&p.y) {
            self.pixels[(p.y * SIDE + p.x) as usize] = color;
        }
    }
}

impl OriginDimensions for Fb {
    fn size(&self) -> Size {
        Size::new(SIDE as u32, SIDE as u32)
    }
}

impl DrawTarget for Fb {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            self.set(p, c);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.fills.push(*area);
        for p in area.points() {
            self.set(p, color);
        }
        Ok(())
    }
}

/// Both rendering paths this build has (`true`: anti-aliased).
fn modes() -> &'static [bool] {
    if cfg!(feature = "anti-aliasing") {
        &[true, false]
    } else {
        &[false]
    }
}

/// Sixteen different colours, none of them black, white or [`UNTOUCHED`].
fn colors() -> [Rgb565; 16] {
    core::array::from_fn(|i| Rgb565::new(31 - i as u8, 8 + 3 * i as u8, 5 + i as u8))
}

fn builder(anti_aliased: bool, radius: u32, start: f32) -> PieChartBuilder<Rgb565> {
    let builder = PieChart::builder()
        .radius(radius)
        .start_angle(start)
        .colors(&colors());
    #[cfg(feature = "anti-aliasing")]
    let builder = if anti_aliased {
        builder.anti_alias(Rgb565::BLACK)
    } else {
        builder
    };
    let _ = anti_aliased;
    builder
}

fn render(chart: PieChartBuilder<Rgb565>, values: &[f32]) -> Fb {
    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for (i, v) in values.iter().enumerate() {
        data.push(Point2D::new(i as f32, *v)).unwrap();
    }
    let mut fb = Fb {
        pixels: vec![UNTOUCHED; (SIDE * SIDE) as usize],
        fills: Vec::new(),
    };
    let viewport = Rectangle::new(Point::zero(), Size::new(SIDE as u32, SIDE as u32));
    let config: ChartConfig<Rgb565> = ChartConfig {
        background_color: None,
        ..ChartConfig::default()
    };
    chart
        .build()
        .unwrap()
        .draw(&data, &config, viewport, &mut fb)
        .unwrap();
    fb
}

/// The colours a slice with a share of the pie can have. The `i`-th value that
/// is not skipped takes the `i`-th colour.
fn drawn_colors(values: &[f32]) -> Vec<Rgb565> {
    values
        .iter()
        .filter(|v| v.is_finite() && **v >= 0.0)
        .zip(colors())
        .filter(|(v, _)| **v > 0.0)
        .map(|(_, c)| c)
        .collect()
}

fn check(values: &[f32], radius: u32, start: f32) {
    for &aa in modes() {
        let what = format!("aa={aa} radius={radius} start={start} values={values:?}");
        let fb = render(builder(aa, radius, start), values);
        let centre = fb.get(C, C);
        assert!(
            drawn_colors(values).contains(&centre),
            "{what}: centre is {centre:?}"
        );
        if !aa {
            // It is the colour of the pixel next to it in the same row, and
            // one call draws both.
            let beside = [C + 1, C - 1].into_iter().find(|&x| {
                fb.fills
                    .iter()
                    .any(|f| f.contains(Point::new(C, C)) && f.contains(Point::new(x, C)))
            });
            assert!(beside.is_some(), "{what}: the centre is a call of its own");
            assert_eq!(centre, fb.get(beside.unwrap(), C), "{what}");
        }
    }
}

fn check_all(values: &[f32]) {
    for radius in RADII {
        for start in START_ANGLES {
            check(values, radius, start);
        }
    }
}

#[test]
fn one_slice() {
    check_all(&[5.0]);
}

#[test]
fn two_slices() {
    check_all(&[1.0, 1.0]);
    check_all(&[3.0, 1.0]);
}

#[test]
fn three_slices() {
    check_all(&[50.0, 30.0, 20.0]);
}

#[test]
fn sixteen_slices() {
    check_all(&[1.0; 16]);
}

#[test]
fn zero_and_skipped_slices() {
    check_all(&[0.0, 5.0]);
    check_all(&[5.0, 0.0]);
    check_all(&[0.0, 1.0, 0.0, 1.0, 0.0]);
    check_all(&[-1.0, f32::NAN, 2.0, f32::INFINITY, 3.0]);
    check_all(&[1.0, 1e-9]);
    check_all(&[1e-9, 1.0, 1e-9]);
}

#[test]
fn every_whole_degree() {
    for degrees in -720..=720 {
        for values in [&[1.0, 1.0][..], &[50.0, 30.0, 20.0], &[1.0; 7]] {
            check(values, 5, degrees as f32);
        }
    }
}

/// Radius 0 is the centre pixel alone. (Anti-aliased, it is half covered.)
#[test]
fn radius_zero() {
    let fb = render(builder(false, 0, 0.0), &[1.0, 1.0]);
    assert!(drawn_colors(&[1.0, 1.0]).contains(&fb.get(C, C)));
}

#[test]
fn donut_with_a_hole_radius_of_zero_is_a_solid_pie() {
    for &aa in modes() {
        for radius in RADII {
            let values = [50.0, 30.0, 20.0];
            let solid = render(builder(aa, radius, 0.0), &values);
            let donut = render(builder(aa, radius, 0.0).donut(0), &values);
            assert!(donut.pixels == solid.pixels, "aa={aa} radius={radius}");
        }
    }
}

#[test]
fn donut_keeps_its_hole() {
    for &aa in modes() {
        for (radius, inner) in [(5, 2), (8, 3), (28, 12), (60, 30)] {
            let fb = render(builder(aa, radius, 0.0).donut(inner), &[50.0, 30.0, 20.0]);
            assert_eq!(fb.get(C, C), Rgb565::WHITE, "aa={aa} radius={radius}");
        }
    }
}
