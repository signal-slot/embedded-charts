//! Every pixel of a pie or donut is drawn: none is left out between two
//! slices, at the rim or at the edge of the donut hole.
//!
//! The disc is the pixels whose centre is at most `radius + 0.5` from the pie
//! centre. With anti-aliasing the outermost of them are hardly covered, down to
//! a thousandth; there the disc is the pixels at least one eighth covered, up
//! to `radius + 0.375`. The checks ask only whether a pixel is drawn, so they hold for
//! every math backend. Offsets are from the pie centre, y down.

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
const ONE_TO_SEVEN: [f32; 7] = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
const VALUES: [&[f32]; 6] = [
    &[1.0, 1.0],
    &[1.0, 1.0, 1.0],
    &[1.0, 5.0],
    &ONE_TO_SEVEN,
    &[1.0; 16],
    &[30.0, 25.0, 20.0, 15.0, 10.0],
];

/// Without anti-aliasing, and with it if the feature is on.
const MODES: &[bool] = if cfg!(feature = "anti-aliasing") {
    &[false, true]
} else {
    &[false]
};

/// Square framebuffer; `None` = not drawn.
struct Fb {
    side: i32,
    pixels: Vec<Option<Rgb565>>,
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

impl Fb {
    /// The pixel at (`dx`, `dy`) from the centre.
    fn at(&self, dx: i32, dy: i32) -> Option<Rgb565> {
        let c = self.side / 2;
        self.pixels[((c + dy) * self.side + c + dx) as usize]
    }
}

fn draw(values: &[f32], radius: u32, hole: u32, start: f32, anti_aliased: bool) -> Fb {
    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for (i, &value) in values.iter().enumerate() {
        data.push(Point2D::new(i as f32, value)).unwrap();
    }
    let builder = PieChart::builder()
        .radius(radius)
        .start_angle(start)
        .colors(&COLORS);
    let builder = if hole > 0 {
        builder.donut(hole)
    } else {
        builder
    };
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

/// The pixels of the disc that `draw` left out.
fn holes(
    values: &[f32],
    radius: u32,
    hole: u32,
    start: f32,
    anti_aliased: bool,
) -> Vec<(i32, i32)> {
    let fb = draw(values, radius, hole, start, anti_aliased);
    let r = radius as i32;
    let limit = r * r + if anti_aliased { r * 3 / 4 } else { r };
    (-r..=r)
        .flat_map(|dy| (-r..=r).map(move |dx| (dx, dy)))
        .filter(|&(dx, dy)| dx * dx + dy * dy <= limit && fb.at(dx, dy).is_none())
        .collect()
}

#[track_caller]
fn assert_no_hole(values: &[f32], radius: u32, hole: u32, start: f32) {
    for &anti_aliased in MODES {
        assert_eq!(
            holes(values, radius, hole, start, anti_aliased),
            [],
            "undrawn: {values:?}, radius {radius}, hole {hole}, start {start}, \
             anti-aliased {anti_aliased}"
        );
    }
}

// The last slice ended a hair before the start of the first one, and the
// pixel lay between the two edges.

#[test]
fn halves_from_10_5_degrees_meet() {
    assert_no_hole(&[1.0, 1.0], 40, 0, 10.5); // (38, -7)
}

#[test]
fn thirds_from_240_degrees_meet() {
    assert_no_hole(&[1.0, 1.0, 1.0], 40, 0, 240.0); // (-15, 26)
}

#[test]
fn one_and_five_from_330_degrees_meet() {
    assert_no_hole(&[1.0, 5.0], 40, 0, 330.0); // (26, 15)
}

/// The first slice starts just past angle 0 and the last one, by rounding,
/// ends just short of it: the ray at angle 0 lies between the two.
#[test]
fn slices_meet_on_the_ray_at_angle_0() {
    for values in VALUES {
        for start in [1e-6, 3e-6, 1e-5, 2e-5, 1e-4, -1e-6, -1e-5, 359.999_97] {
            for (radius, hole) in [(1, 0), (10, 0), (10, 5), (40, 0)] {
                assert_no_hole(values, radius, hole, start);
            }
        }
    }
}

/// Start angles of ten turns once opened a crack from the centre to the rim.
#[test]
fn no_crack_after_whole_turns() {
    for hole in [0, 5] {
        assert_no_hole(&[1.0; 4], 10, hole, 3600.0);
        assert_no_hole(&[1.0, 5.0], 10, hole, 3690.0);
    }
}

/// The anti-aliased rim pixel at (radius, 0) was once left out here.
#[test]
fn rim_pixel_at_angle_0_is_drawn() {
    for start in [45.0, 90.0, 180.0, 270.0] {
        assert_no_hole(&[1.0; 16], 40, 0, start);
    }
    assert_no_hole(&ONE_TO_SEVEN, 40, 0, 450.0);
}

/// Every 1.5 degrees, which includes the three seam cases above; the slower
/// anti-aliased pies every 7.5 degrees.
#[test]
fn no_hole_at_any_start_angle() {
    for values in VALUES {
        for step in 0..240 {
            let start = step as f32 * 1.5;
            for &anti_aliased in MODES {
                if anti_aliased && step % 5 != 0 {
                    continue;
                }
                for (radius, hole) in [(40, 0), (10, 5)] {
                    assert_eq!(
                        holes(values, radius, hole, start, anti_aliased),
                        [],
                        "undrawn: {values:?}, radius {radius}, hole {hole}, \
                         start {start}, anti-aliased {anti_aliased}"
                    );
                }
            }
        }
    }
}

#[cfg(feature = "anti-aliasing")]
mod anti_aliased {
    use super::*;

    /// The square root of the squared distance came out as exactly half a
    /// pixel inside the hole edge, which was taken as empty.
    #[test]
    fn pixel_at_the_edge_of_the_hole_has_the_hole_colour() {
        let plain = draw(&[1.0, 1.0], 420, 409, 0.0, false);
        let smooth = draw(&[1.0, 1.0], 420, 409, 0.0, true);
        for (dx, dy) in [(66, 403), (66, -403), (189, 362), (-403, 66)] {
            assert_eq!(smooth.at(dx, dy), Some(Rgb565::WHITE), "({dx}, {dy})");
        }
        // As without anti-aliasing.
        assert_eq!(plain.at(66, 403), Some(Rgb565::WHITE));
    }

    /// The centre is half a pixel inside the edge of a hole of radius 1.
    #[test]
    fn centre_of_the_smallest_hole_has_the_hole_colour() {
        for radius in [2, 10, 40] {
            let fb = draw(&[1.0, 1.0], radius, 1, 0.0, true);
            assert_eq!(fb.at(0, 0), Some(Rgb565::WHITE), "radius {radius}");
            assert_no_hole(&[1.0, 1.0], radius, 1, 0.0);
        }
    }

    /// Pixels at the edges of holes of many sizes; only the first quadrant,
    /// as the distance does not depend on the signs.
    #[test]
    fn no_pinhole_at_the_edge_of_any_hole() {
        for hole in (1..64).chain((100..500).step_by(67)) {
            let radius = hole + 5;
            let fb = draw(&[3.0], radius, hole, 0.0, true);
            let h = hole as i32;
            for dy in 0..=h {
                for dx in 0..=h {
                    let d2 = dx * dx + dy * dy;
                    if ((h - 1) * (h - 1)..=h * h).contains(&d2) {
                        assert!(fb.at(dx, dy).is_some(), "hole {hole}: ({dx}, {dy})");
                    }
                }
            }
        }
    }

    /// The approximate square root is up to an eighth of a percent too long,
    /// more than half a pixel at some radii from about 350: pixels on the rim
    /// came out as beyond it.
    #[test]
    fn no_gap_at_the_rim_of_a_large_pie() {
        for radius in [100, 200, 300, 360, 363, 420, 512] {
            assert_no_hole(&[1.0, 1.0], radius, 0, 0.0);
        }
        assert_no_hole(&[1.0, 1.0], 420, 409, 0.0);
    }
}
