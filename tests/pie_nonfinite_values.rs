//! Values a pie chart cannot show (NaN, infinite, negative) are skipped, and
//! the other slices fill the circle.
//!
//! Every check compares two renderings made by the same build, so it holds for
//! each math backend; with `anti-aliasing` it covers that path too.

#![cfg(feature = "pie")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig},
        PieChart,
    },
    data::{point::Point2D, series::StaticDataSeries},
    error::{ChartError, ChartResult},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const SIDE: usize = 72;
const RADIUS: u32 = 30;

/// Heap-backed framebuffer (tests run on std).
#[derive(PartialEq)]
struct Fb(Vec<Rgb565>);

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
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < SIDE && (p.y as usize) < SIDE {
                self.0[p.y as usize * SIDE + p.x as usize] = c;
            }
        }
        Ok(())
    }
}

fn series(values: &[f32]) -> StaticDataSeries<Point2D, 256> {
    let mut s = StaticDataSeries::new();
    for (i, v) in values.iter().enumerate() {
        s.push(Point2D::new(i as f32, *v)).unwrap();
    }
    s
}

fn chart(anti_aliased: bool) -> PieChart<Rgb565> {
    let builder = PieChart::builder().radius(RADIUS).colors(&[
        Rgb565::RED,
        Rgb565::GREEN,
        Rgb565::BLUE,
        Rgb565::YELLOW,
    ]);
    #[cfg(feature = "anti-aliasing")]
    let builder = if anti_aliased {
        builder.anti_alias(Rgb565::BLACK)
    } else {
        builder
    };
    let _ = anti_aliased;
    builder.build().unwrap()
}

/// Both rendering paths this build has.
fn modes() -> &'static [bool] {
    if cfg!(feature = "anti-aliasing") {
        &[false, true]
    } else {
        &[false]
    }
}

fn render(chart: &PieChart<Rgb565>, values: &[f32]) -> ChartResult<Fb> {
    let mut fb = Fb(vec![Rgb565::BLACK; SIDE * SIDE]);
    chart.draw(
        &series(values),
        &ChartConfig::default(),
        Rectangle::new(Point::zero(), Size::new(SIDE as u32, SIDE as u32)),
        &mut fb,
    )?;
    Ok(fb)
}

/// `values` draws the same pixels as `same_as`.
fn assert_same(values: &[f32], same_as: &[f32]) {
    for &aa in modes() {
        let chart = chart(aa);
        let got = render(&chart, values).unwrap();
        let want = render(&chart, same_as).unwrap();
        assert!(want.0.iter().any(|&p| p != Rgb565::BLACK));
        assert!(
            got == want,
            "{values:?} != {same_as:?} (anti-aliased: {aa})"
        );
    }
}

const SKIPPED: [f32; 4] = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -3.0];

#[test]
fn skipped_value_in_any_place_draws_as_without_it() {
    for bad in SKIPPED {
        for values in [[bad, 1.0, 2.0], [1.0, bad, 2.0], [1.0, 2.0, bad]] {
            assert_same(&values, &[1.0, 2.0]);
        }
    }
}

#[test]
fn several_skipped_values_leave_the_colours_in_order() {
    assert_same(
        &[
            f32::NAN,
            1.0,
            f32::INFINITY,
            -1.0,
            2.0,
            f32::NEG_INFINITY,
            3.0,
        ],
        &[1.0, 2.0, 3.0],
    );
}

#[test]
fn skipped_values_do_not_count_towards_the_slice_limit() {
    let mut values = vec![f32::NAN; 40];
    values.extend([1.0; 16]);
    values.push(f32::INFINITY);
    assert_same(&values, &[1.0; 16]);
}

#[test]
fn no_usable_value_is_insufficient_data() {
    for &aa in modes() {
        let chart = chart(aa);
        for values in [
            &[-1.0, -2.0][..],
            &[f32::NAN],
            &[f32::INFINITY],
            &[f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0],
            &[0.0, f32::INFINITY],
        ] {
            assert_eq!(
                render(&chart, values).err(),
                Some(ChartError::InsufficientData),
                "{values:?} (anti-aliased: {aa})"
            );
        }
    }
}

#[test]
fn finite_values_whose_sum_overflows_keep_their_shares() {
    let max = f32::MAX;
    assert_same(&[max, max], &[1.0, 1.0]);
    assert_same(&[max, max / 2.0, max / 2.0], &[2.0, 1.0, 1.0]);
    assert_same(&[max / 2.0, f32::NAN, max, max / 2.0], &[1.0, 2.0, 1.0]);
}
