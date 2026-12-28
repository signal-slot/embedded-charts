//! A pie is complete at any start angle: whole turns do not change it, and the
//! pixels at angle 0 always belong to a slice.
//!
//! Every check compares renderings made by the same build, so it holds for
//! each math backend; with `anti-aliasing` it covers that path too.

#![cfg(feature = "pie")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig},
        PieChart,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const SIDE: i32 = 96;
/// The centre pixel of every pie drawn here.
const C: i32 = SIDE / 2;
/// A colour no chart here draws, so undrawn pixels can be told apart.
const UNTOUCHED: Rgb565 = Rgb565::new(1, 2, 3);
/// No hole, or the inner radius of a donut.
const HOLES: [Option<u32>; 2] = [None, Some(5)];

const VALUES: [&[f32]; 5] = [
    &[1.0, 1.0],
    &[1.0, 5.0],
    &[1.0; 4],
    &[1.0; 16],
    &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0],
];

struct Fb(Vec<Rgb565>);

impl Fb {
    fn get(&self, x: i32, y: i32) -> Rgb565 {
        self.0[(y * SIDE + x) as usize]
    }

    /// Offsets from the centre (y down) of the undrawn pixels at most
    /// `radius` away from it.
    fn holes(&self, radius: u32) -> Vec<(i32, i32)> {
        let r = radius as i32;
        (-r..=r)
            .flat_map(|dy| (-r..=r).map(move |dx| (dx, dy)))
            .filter(|(dx, dy)| dx * dx + dy * dy <= r * r)
            .filter(|(dx, dy)| self.get(C + dx, C + dy) == UNTOUCHED)
            .collect()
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
            if (0..SIDE).contains(&p.x) && (0..SIDE).contains(&p.y) {
                self.0[(p.y * SIDE + p.x) as usize] = c;
            }
        }
        Ok(())
    }
}

/// Both rendering paths this build has (`true`: anti-aliased).
fn modes() -> &'static [bool] {
    if cfg!(feature = "anti-aliasing") {
        &[false, true]
    } else {
        &[false]
    }
}

fn render(values: &[f32], radius: u32, hole: Option<u32>, start: f32, anti_aliased: bool) -> Fb {
    // Sixteen different colours, none of them black, white or `UNTOUCHED`.
    let colors: [Rgb565; 16] =
        core::array::from_fn(|i| Rgb565::new(31 - i as u8, 8 + 3 * i as u8, 5 + i as u8));
    let builder = PieChart::builder()
        .radius(radius)
        .start_angle(start)
        .colors(&colors);
    let builder = match hole {
        Some(inner) => builder.donut(inner),
        None => builder,
    };
    #[cfg(feature = "anti-aliasing")]
    let builder = if anti_aliased {
        builder.anti_alias(Rgb565::BLACK)
    } else {
        builder
    };
    let _ = anti_aliased;

    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for (i, v) in values.iter().enumerate() {
        data.push(Point2D::new(i as f32, *v)).unwrap();
    }
    let config: ChartConfig<Rgb565> = ChartConfig {
        background_color: None,
        ..ChartConfig::default()
    };
    let mut fb = Fb(vec![UNTOUCHED; (SIDE * SIDE) as usize]);
    let viewport = Rectangle::new(Point::zero(), fb.size());
    let chart = builder.build().unwrap();
    chart.draw(&data, &config, viewport, &mut fb).unwrap();
    fb
}

/// Each angle in `starts` gives exactly the picture of `same_as`.
fn assert_same_pictures(starts: &[f32], same_as: f32) {
    for &aa in modes() {
        for values in VALUES {
            for radius in [1, 10, 40] {
                for hole in HOLES {
                    let want = render(values, radius, hole, same_as, aa);
                    for &start in starts {
                        let got = render(values, radius, hole, start, aa);
                        let differ = got.0.iter().zip(&want.0).filter(|(a, b)| a != b).count();
                        assert_eq!(
                            differ, 0,
                            "{start} against {same_as} degrees: aa={aa} radius={radius} \
                             hole={hole:?} values={values:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn whole_turns_give_the_picture_of_90_degrees() {
    // 23130 and 23490 are 64 and 65 turns more, -46350 is 129 turns less.
    let starts = [
        450.0, 3690.0, 23_130.0, 23_490.0, 36_090.0, -630.0, -35_910.0, -46_350.0,
    ];
    assert_same_pictures(&starts, 90.0);
}

#[test]
fn whole_turns_give_the_picture_of_0_degrees() {
    let starts = [360.0, 3600.0, 36_000.0, -360.0, -36_000.0, 360.0 * 32_768.0];
    assert_same_pictures(&starts, 0.0);
}

#[test]
fn whole_turns_keep_a_fraction_of_a_degree() {
    // All of these are exact in `f32`.
    assert_same_pictures(&[360.5, 23_400.5, -359.5 - 23_040.0], 0.5);
}

/// Beyond 2^24 an `f32` has no longer every whole degree, but the pie is whole.
#[test]
fn a_huge_start_angle_draws_a_whole_pie() {
    for &aa in modes() {
        for start in [1e7, 1e9, 3e9, 1e19, 1e20, f32::MAX] {
            for start in [start, -start] {
                for hole in HOLES {
                    let fb = render(&[1.0, 1.0], 10, hole, start, aa);
                    let holes = fb.holes(9);
                    assert!(holes.is_empty(), "aa={aa} start={start}: {holes:?}");
                }
            }
        }
    }
}

/// The slices around angle 0 can meet a hair past it. The rim pixel there then
/// belongs to the one that ends, as without anti-aliasing.
#[cfg(feature = "anti-aliasing")]
#[test]
fn anti_aliased_rim_pixel_at_angle_0_is_drawn() {
    for (values, start) in [
        (VALUES[0], 1e-6),
        (VALUES[0], 1e-4),
        (VALUES[3], 45.0),
        (VALUES[3], 90.0),
        (VALUES[3], 180.0),
        (VALUES[3], 270.0),
        (VALUES[4], 450.0),
    ] {
        for radius in [1, 10, 40] {
            let holes = render(values, radius, None, start, true).holes(radius);
            assert!(
                holes.is_empty(),
                "radius={radius} start={start} values={values:?}: {holes:?}"
            );
        }
    }
}

/// The same at the edge of a donut's hole, where the ring begins.
#[cfg(feature = "anti-aliasing")]
#[test]
fn anti_aliased_donut_has_no_undrawn_pixel_at_angle_0() {
    for (values, start) in [(VALUES[0], 1e-6), (VALUES[0], 1e-4), (VALUES[3], 90.0)] {
        for (radius, inner) in [(10, 5), (28, 14), (40, 20)] {
            let holes = render(values, radius, Some(inner), start, true).holes(radius);
            assert!(
                holes.is_empty(),
                "radius={radius} inner={inner} start={start} values={values:?}: {holes:?}"
            );
        }
    }
}
