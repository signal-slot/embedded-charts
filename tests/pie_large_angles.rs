//! `PieChartStyle::start_angle` drops whole turns, so a large angle draws every
//! slice, exactly as the equal angle within one turn does.
//!
//! Every check compares renderings made by the same build, so it holds for each
//! math backend; with `anti-aliasing` it covers that path too.

#![cfg(feature = "pie")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder},
        PieChart,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

const COLORS: [Rgb565; 3] = [Rgb565::BLUE, Rgb565::RED, Rgb565::GREEN];
const VALUES: [&[f32]; 5] = [
    &[1.0, 1.0],
    &[1.0, 5.0],
    &[30.0, 25.0, 20.0, 15.0, 10.0],
    &[1.0; 16],
    &[3.0],
];

/// Square framebuffer; `None` = not drawn.
#[derive(PartialEq)]
struct Fb {
    side: i32,
    pixels: Vec<Option<Rgb565>>,
}

impl Fb {
    fn drawn(&self) -> usize {
        self.pixels.iter().flatten().count()
    }
}

impl OriginDimensions for Fb {
    fn size(&self) -> Size {
        Size::new(self.side as u32, self.side as u32)
    }
}

impl DrawTarget for Fb {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, color) in pixels {
            if self.bounding_box().contains(p) {
                self.pixels[(p.y * self.side + p.x) as usize] = Some(color);
            }
        }
        Ok(())
    }
}

/// A pie of `radius` whose centre is pixel (`radius + 2`, `radius + 2`).
fn draw(values: &[f32], radius: u32, hole: u32, start: f32, anti_aliased: bool) -> Fb {
    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for (i, &value) in values.iter().enumerate() {
        data.push(Point2D::new(i as f32, value)).unwrap();
    }
    let builder = PieChart::builder()
        .radius(radius)
        .donut(hole)
        .start_angle(start)
        .colors(&COLORS);
    #[cfg(feature = "anti-aliasing")]
    let builder = if anti_aliased {
        builder.anti_alias(Rgb565::BLACK)
    } else {
        builder
    };
    let _ = anti_aliased;
    let chart = builder.build().unwrap();

    let side = 2 * radius as i32 + 5;
    let mut fb = Fb {
        side,
        pixels: vec![None; (side * side) as usize],
    };
    let viewport = fb.bounding_box();
    chart
        .draw(&data, chart.config(), viewport, &mut fb)
        .unwrap();
    fb
}

/// `angle` and `same` give the same picture, in every kind of pie.
fn assert_same_picture(angle: f32, same: f32) {
    for values in VALUES {
        for (radius, hole) in [(1, 0), (10, 0), (10, 5), (40, 0), (40, 20)] {
            for anti_aliased in [false, cfg!(feature = "anti-aliasing")] {
                let fb = draw(values, radius, hole, angle, anti_aliased);
                assert!(
                    fb == draw(values, radius, hole, same, anti_aliased),
                    "start {angle} is not {same}: {values:?}, radius {radius}, \
                     hole {hole}, anti-aliased {anti_aliased}, {} pixels",
                    fb.drawn()
                );
            }
        }
    }
}

#[test]
fn angles_equal_modulo_360_give_the_same_picture() {
    for angle in [
        450.0,
        -630.0,
        23130.0,
        23490.0,
        36090.0,
        -35910.0,
        -46350.0,
        3_600_090.0,
    ] {
        assert_same_picture(angle, 90.0);
    }
}

#[test]
fn a_large_angle_draws_the_whole_disc() {
    for angle in [90.0, 23130.0, 23490.0, 36090.0, -35910.0, -46350.0] {
        assert_eq!(
            draw(&[1.0, 1.0], 10, 0, angle, false).drawn(),
            349,
            "{angle}"
        );
    }
}

#[test]
fn whole_turns_are_dropped_exactly() {
    for angle in [360.0, -360.0, 720.0, 36000.0, -36000.0] {
        assert_same_picture(angle, 0.0);
    }
    // The last f32 before a full turn, and fractions of a degree.
    assert_same_picture(-360.000_03, 359.999_97);
    assert_same_picture(36022.5, 22.5);
    assert_same_picture(-36022.5, 337.5);
}

#[test]
fn angles_too_large_for_single_degrees_still_draw_every_slice() {
    // 2^24 + 1 is not an f32; it rounds to 2^24 = 46603 * 360 + 136.
    assert_same_picture(16_777_217.0, 136.0);
    // 1e30 is a multiple of 8 as an f32, so its remainder is a whole degree.
    for angle in [1e30, f32::MAX] {
        assert_same_picture(angle, angle % 360.0);
        assert_same_picture(-angle, 360.0 - angle % 360.0);
    }
}

/// The pixels on the ray at angle 0 had no slice if a slice edge lies so close
/// past it that it snaps onto it.
#[cfg(feature = "anti-aliasing")]
#[test]
fn anti_aliased_pie_draws_the_ray_at_angle_0() {
    for start in [1e-6, 1e-4] {
        for radius in [1, 10, 40] {
            let c = radius as i32 + 2;
            let rim = (c * (2 * c + 1) + c + radius as i32) as usize;
            let pixel = |values: &[f32], aa| draw(values, radius, 0, start, aa).pixels[rim];
            // The last slice ends past the ray; the plain path agrees.
            assert_eq!(pixel(&[1.0, 1.0], false), Some(Rgb565::RED));
            for values in VALUES {
                assert!(pixel(values, true).is_some(), "{values:?} {start} {radius}");
            }
        }
    }
}

/// No pixel of the disc or ring is missing, whichever slice edge is at angle 0.
#[cfg(feature = "anti-aliasing")]
#[test]
fn anti_aliased_pie_has_no_gap() {
    for start in [0.0, 1e-6, 1e-4, 22.5, 45.0, 90.0, 180.0, 270.0, -90.0] {
        for (radius, hole) in [(1, 0), (10, 0), (10, 5), (40, 0), (40, 20)] {
            // A single slice covers the full disc and has no edge.
            let whole = draw(&[3.0], radius, hole, start, true).drawn();
            for values in VALUES {
                let drawn = draw(values, radius, hole, start, true).drawn();
                assert_eq!(drawn, whole, "{values:?} {start} {radius} {hole}");
            }
        }
    }
}
