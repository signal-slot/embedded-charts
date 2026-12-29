//! Pie chart behaviour that a mutation survey found untested: clipping to the
//! target, pixels exactly on a slice edge, and the limits of the donut hole.
//!
//! The anti-aliased tests pin exact blended colours, so a deliberate change to
//! rounding or blending has to update them.

#![cfg(feature = "pie")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder},
        PieChart,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use std::collections::BTreeMap;

/// Records the pixels inside `bounds` and every `fill_solid` area.
struct Recorder {
    bounds: Rectangle,
    pixels: BTreeMap<(i32, i32), Rgb565>,
    fills: Vec<Rectangle>,
}

impl Recorder {
    fn new(bounds: Rectangle) -> Self {
        Self {
            bounds,
            pixels: BTreeMap::new(),
            fills: Vec::new(),
        }
    }
}

impl Dimensions for Recorder {
    fn bounding_box(&self) -> Rectangle {
        self.bounds
    }
}

impl DrawTarget for Recorder {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            if self.bounds.contains(p) {
                self.pixels.insert((p.x, p.y), c);
            }
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.fills.push(*area);
        for p in area.intersection(&self.bounds).points() {
            self.pixels.insert((p.x, p.y), color);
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

/// A blue, red and green pie, not anti-aliased.
fn pie(radius: u32, start: f32, hole: Option<u32>) -> PieChart<Rgb565> {
    let mut chart = PieChart::builder()
        .radius(radius)
        .start_angle(start)
        .colors(&[Rgb565::BLUE, Rgb565::RED, Rgb565::GREEN])
        .build()
        .unwrap();
    let mut style = chart.style().clone();
    style.donut_inner_radius = hole;
    chart.set_style(style);
    chart
}

/// Draw `chart` into a viewport it just fits; the keys are offsets from the
/// centre, y down.
fn picture(chart: &PieChart<Rgb565>, values: &[f32]) -> BTreeMap<(i32, i32), Rgb565> {
    let side = 2 * chart.radius() + 5;
    let viewport = Rectangle::new(Point::zero(), Size::new(side, side));
    let mut target = Recorder::new(viewport);
    chart
        .draw(&series(values), chart.config(), viewport, &mut target)
        .unwrap();
    let c = (side / 2) as i32;
    let pixels = target.pixels.into_iter();
    pixels.map(|((x, y), v)| ((x - c, y - c), v)).collect()
}

// --- clipping ----------------------------------------------------------------

#[test]
fn spans_stay_inside_a_small_target() {
    let bounds = Rectangle::new(Point::zero(), Size::new(60, 60));
    let viewport = Rectangle::new(Point::zero(), Size::new(100, 100));
    let mut target = Recorder::new(bounds);
    let chart = pie(40, 0.0, None);
    chart
        .draw(&series(&[1.0, 1.0]), chart.config(), viewport, &mut target)
        .unwrap();
    assert!(!target.fills.is_empty());
    for area in &target.fills {
        assert_eq!(area.intersection(&bounds), *area, "outside the target");
    }
}

#[test]
fn no_pie_in_the_title_rows_at_the_end_of_the_i32_range() {
    let bounds = Rectangle::new(Point::new(0, i32::MAX - 99), Size::new(100, 99));
    let viewport = Rectangle::new(Point::new(0, i32::MAX - 5), Size::new(100, 17));
    let chart: PieChart<Rgb565> = PieChart::builder()
        .radius(40)
        .with_title("t")
        .build()
        .unwrap();
    let mut target = Recorder::new(bounds);
    chart
        .draw(&series(&[1.0, 1.0]), chart.config(), viewport, &mut target)
        .unwrap();
    assert!(target.pixels.is_empty(), "{} pixels", target.pixels.len());
}

// --- pixels on a slice edge --------------------------------------------------

#[test]
fn centre_is_painted_when_no_slice_holds_the_zero_ray() {
    let p = picture(&pie(1, 1e-6, None), &[1.0; 8]);
    assert_eq!(p.get(&(0, 0)), Some(&Rgb565::RED));
}

#[test]
fn zero_ray_belongs_to_the_first_slice_when_the_sum_falls_short() {
    let p = picture(&pie(10, 0.0, None), &[1.0, 5.0]);
    assert_eq!(p.get(&(5, 0)), Some(&Rgb565::BLUE));
}

#[test]
fn edge_a_hair_past_an_axis_lies_on_the_axis() {
    let p = picture(&pie(1, 0.0001, None), &[1.0, 1.0]);
    assert_eq!(p.get(&(-1, 0)), Some(&Rgb565::RED));
}

// --- donut hole limits -------------------------------------------------------

/// Whether a donut of radius 10 with a hole of 5, centred on (`cx`, `cy`),
/// has its hole.
fn has_hole_at(cx: i32, cy: i32) -> bool {
    let chart = pie(10, 0.0, Some(5));
    let viewport = Rectangle::new(Point::new(cx - 12, cy - 12), Size::new(25, 25));
    let mut target = Recorder::new(Rectangle::new(Point::new(cx, cy), Size::new(1, 1)));
    chart
        .draw(&series(&[1.0, 1.0]), chart.config(), viewport, &mut target)
        .unwrap();
    target.pixels[&(cx, cy)] == Rgb565::WHITE
}

#[test]
fn hole_is_left_out_beyond_a_quarter_of_the_i32_range() {
    let limit = i32::MAX / 4;
    assert_eq!(limit, 536_870_911); // as documented
    for (cx, cy, dx, dy) in [
        (-limit + 5, 0, -1, 0),
        (limit - 5, 0, 1, 0),
        (0, -limit + 5, 0, -1),
        (0, limit - 5, 0, 1),
    ] {
        assert!(has_hole_at(cx, cy), "at the limit ({cx}, {cy})");
        assert!(!has_hole_at(cx + dx, cy + dy), "past it ({cx}, {cy})");
    }
}

#[test]
fn largest_hole_has_a_radius_of_8192() {
    let has_hole = |inner: u32| {
        let chart = pie(9000, 0.0, Some(inner));
        let viewport = Rectangle::new(Point::new(-9002, -9002), Size::new(18005, 18005));
        let mut target = Recorder::new(Rectangle::new(Point::zero(), Size::new(1, 1)));
        chart
            .draw(&series(&[1.0, 1.0]), chart.config(), viewport, &mut target)
            .unwrap();
        target.pixels[&(0, 0)] == Rgb565::WHITE
    };
    assert!(has_hole(8192));
    assert!(!has_hole(8193));
}

// --- anti-aliased ------------------------------------------------------------

#[cfg(feature = "anti-aliasing")]
mod anti_aliased {
    use super::*;
    use embedded_charts::render::aa::AntiAlias;
    use embedded_graphics::pixelcolor::raw::RawU16;

    /// The pixel at (`dx`, `dy`) from the centre, y down.
    fn pixel(values: &[f32], radius: u32, start: f32, (dx, dy): (i32, i32)) -> Option<Rgb565> {
        let mut chart = pie(radius, start, None);
        let mut style = chart.style().clone();
        style.anti_alias = Some(AntiAlias::over(Rgb565::BLACK));
        chart.set_style(style);
        picture(&chart, values).get(&(dx, dy)).copied()
    }

    fn raw(v: u16) -> Option<Rgb565> {
        Some(RawU16::new(v).into())
    }

    #[test]
    fn rim_pixel_on_the_first_start_ray_goes_to_the_first_slice() {
        assert_eq!(pixel(&[1.0, 1.0], 1, 45.0, (1, -1)), raw(3));
    }

    #[test]
    fn rim_pixel_below_the_centre_goes_to_the_later_slice() {
        assert_eq!(pixel(&[1.0, 1.0], 1, 90.0, (0, 1)), raw(32768));
    }

    #[test]
    fn seam_next_to_the_centre_is_blended() {
        let values = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
        assert_eq!(pixel(&values, 2, 0.0, (1, 0)), raw(1008));
    }

    /// The first slice has a sweep above 0 that wraps to 0.
    #[test]
    fn slice_too_thin_for_a_wedge_does_not_panic() {
        let red = Some(Rgb565::RED);
        assert_eq!(pixel(&[5e-8, 1.0, 1.0], 10, -90.0, (5, 0)), red);
    }
}
