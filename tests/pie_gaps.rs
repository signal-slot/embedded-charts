//! Pie chart behaviour that a mutation survey of `src/chart/pie.rs` found no
//! other test for. Each test fails on at least one of the surviving mutants.
//!
//! The tests of the plain path hold for every math backend. The anti-aliased
//! ones pin exact colours; `anti-aliasing` always uses the floating-point one.

#![cfg(feature = "pie")]

use embedded_charts::prelude::*;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle, Pixel};
use std::collections::BTreeMap;

/// Records the pixels inside `bb` and every `fill_solid` area.
struct Rec {
    bb: Rectangle,
    px: BTreeMap<(i32, i32), Rgb565>,
    fills: Vec<Rectangle>,
}

impl Rec {
    fn new(bb: Rectangle) -> Self {
        Rec {
            bb,
            px: BTreeMap::new(),
            fills: Vec::new(),
        }
    }
}

impl Dimensions for Rec {
    fn bounding_box(&self) -> Rectangle {
        self.bb
    }
}

impl DrawTarget for Rec {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        p: I,
    ) -> Result<(), Self::Error> {
        for Pixel(p, c) in p {
            if self.bb.contains(p) {
                self.px.insert((p.x, p.y), c);
            }
        }
        Ok(())
    }

    fn fill_solid(&mut self, a: &Rectangle, c: Rgb565) -> Result<(), Self::Error> {
        self.fills.push(*a);
        for p in a.intersection(&self.bb).points() {
            self.px.insert((p.x, p.y), c);
        }
        Ok(())
    }
}

fn series(values: &[f32]) -> StaticDataSeries<Point2D, 256> {
    let mut data = StaticDataSeries::new();
    for (i, &v) in values.iter().enumerate() {
        data.push(Point2D::new(i as f32, v)).unwrap();
    }
    data
}

fn pie(radius: u32, start: f32, aa: bool) -> PieChart<Rgb565> {
    let builder = PieChart::builder()
        .radius(radius)
        .start_angle(start)
        .colors(&[Rgb565::BLUE, Rgb565::RED, Rgb565::GREEN]);
    #[cfg(feature = "anti-aliasing")]
    let builder = if aa {
        builder.anti_alias(Rgb565::BLACK)
    } else {
        builder
    };
    let _ = aa;
    builder.build().unwrap()
}

fn donut(radius: u32, inner: u32) -> PieChart<Rgb565> {
    let mut chart = pie(radius, 0.0, false);
    let mut style = chart.style().clone();
    style.donut_inner_radius = Some(inner);
    chart.set_style(style);
    chart
}

/// Draw into a square viewport of side `2 * radius + 5`; keys are offsets
/// from the pie centre, y down.
fn picture(values: &[f32], radius: u32, start: f32, aa: bool) -> BTreeMap<(i32, i32), Rgb565> {
    let side = 2 * radius + 5;
    let vp = Rectangle::new(Point::zero(), Size::new(side, side));
    let mut t = Rec::new(vp);
    let chart = pie(radius, start, aa);
    chart
        .draw(&series(values), chart.config(), vp, &mut t)
        .unwrap();
    let c = (side / 2) as i32;
    t.px.into_iter()
        .map(|((x, y), col)| ((x - c, y - c), col))
        .collect()
}

#[cfg(feature = "anti-aliasing")]
fn raw(v: u16) -> Rgb565 {
    Rgb565::from(embedded_graphics::pixelcolor::raw::RawU16::new(v))
}

#[test]
fn spans_stay_inside_a_target_smaller_than_the_pie() {
    let bb = Rectangle::new(Point::zero(), Size::new(60, 60));
    let vp = Rectangle::new(Point::zero(), Size::new(100, 100));
    let mut t = Rec::new(bb);
    let chart = pie(40, 0.0, false);
    chart
        .draw(&series(&[1.0, 1.0]), chart.config(), vp, &mut t)
        .unwrap();
    assert!(!t.fills.is_empty());
    for a in &t.fills {
        assert_eq!(a.intersection(&bb), *a, "span outside the target: {a:?}");
    }
}

#[test]
fn centre_is_painted_when_no_slice_holds_the_zero_ray() {
    let p = picture(&[1.0; 8], 1, 1e-6, false);
    assert_eq!(p.get(&(0, 0)), Some(&Rgb565::RED));
}

#[test]
fn zero_ray_belongs_to_the_first_slice_when_the_sum_falls_short() {
    let p = picture(&[1.0, 5.0], 10, 0.0, false);
    assert_eq!(p.get(&(1, 0)), Some(&Rgb565::BLUE));
    assert_eq!(p.get(&(5, 0)), Some(&Rgb565::BLUE));
}

#[test]
fn edge_within_the_axis_snap_lies_on_the_axis() {
    let p = picture(&[1.0, 1.0], 1, 0.0001, false);
    assert_eq!(p.get(&(-1, 0)), Some(&Rgb565::RED));
}

#[cfg(feature = "anti-aliasing")]
#[test]
fn aa_rim_pixel_on_the_first_slice_start_ray() {
    let p = picture(&[1.0, 1.0], 1, 45.0, true);
    assert_eq!(p.get(&(1, -1)), Some(&raw(3)));
}

#[cfg(feature = "anti-aliasing")]
#[test]
fn aa_rim_pixel_below_the_centre_goes_to_the_later_slice() {
    let p = picture(&[1.0, 1.0], 1, 90.0, true);
    assert_eq!(p.get(&(0, 1)), Some(&raw(32768)));
}

#[cfg(feature = "anti-aliasing")]
#[test]
fn aa_seam_next_to_the_centre_is_blended() {
    let p = picture(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0], 2, 0.0, true);
    assert_eq!(p.get(&(1, 0)), Some(&raw(1008)));
}

#[cfg(feature = "anti-aliasing")]
#[test]
fn aa_slice_too_thin_for_a_wedge_does_not_panic() {
    // The first slice has a sweep above 0 that wraps to 0.
    let p = picture(&[5e-8, 1.0, 1.0], 10, -90.0, true);
    assert_eq!(p.get(&(5, 0)), Some(&Rgb565::RED));
}

/// Donut of radius 10, hole 5, centred on (`cx`, `cy`); is the centre white?
fn hole_at(cx: i32, cy: i32) -> bool {
    let chart = donut(10, 5);
    let vp = Rectangle::new(Point::new(cx - 12, cy - 12), Size::new(25, 25));
    let mut t = Rec::new(Rectangle::new(Point::new(cx, cy), Size::new(1, 1)));
    chart
        .draw(&series(&[1.0, 1.0]), chart.config(), vp, &mut t)
        .unwrap();
    t.px[&(cx, cy)] == Rgb565::WHITE
}

/// The documented position limit of `PieChartStyle::donut_inner_radius`.
#[test]
fn hole_position_limit_on_each_side() {
    let limit = i32::MAX / 4;
    for (cx, cy, dx, dy) in [
        (-limit + 5, 0, -1, 0),
        (limit - 5, 0, 1, 0),
        (0, -limit + 5, 0, -1),
        (0, limit - 5, 0, 1),
    ] {
        assert!(hole_at(cx, cy), "hole at the limit ({cx}, {cy})");
        assert!(
            !hole_at(cx + dx, cy + dy),
            "hole past the limit ({cx}, {cy})"
        );
    }
}

/// Is there a hole of radius `inner` in a pie of radius 9000?
fn big_hole(inner: u32) -> bool {
    let chart = donut(9000, inner);
    let vp = Rectangle::new(Point::new(-9002, -9002), Size::new(18005, 18005));
    let mut t = Rec::new(Rectangle::new(Point::zero(), Size::new(1, 1)));
    chart
        .draw(&series(&[1.0, 1.0]), chart.config(), vp, &mut t)
        .unwrap();
    t.px[&(0, 0)] == Rgb565::WHITE
}

/// The documented size limit of `PieChartStyle::donut_inner_radius`.
#[test]
fn largest_hole_is_8192() {
    assert!(big_hole(8192));
    assert!(!big_hole(8193));
}

#[test]
fn no_pie_in_the_title_rows_at_the_end_of_i32() {
    let top = i32::MAX - 5;
    let bb = Rectangle::new(Point::new(0, i32::MAX - 99), Size::new(100, 99));
    let vp = Rectangle::new(Point::new(0, top), Size::new(100, 17));
    let chart: PieChart<Rgb565> = PieChart::builder()
        .radius(40)
        .with_title("t")
        .build()
        .unwrap();
    let mut t = Rec::new(bb);
    chart
        .draw(&series(&[1.0, 1.0]), chart.config(), vp, &mut t)
        .unwrap();
    assert!(t.px.is_empty(), "{} pixels", t.px.len());
}
