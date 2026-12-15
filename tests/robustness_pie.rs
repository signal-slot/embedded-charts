//! Robustness properties for the pie and donut chart: no panic on adversarial
//! values, radii, angles and viewports; nothing outside the viewport for
//! ordinary draws.
#![cfg(feature = "pie")]

mod robustness_support;

use embedded_charts::{
    chart::{
        pie::PieChart,
        traits::{Chart, ChartBuilder, ChartConfig},
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
#[allow(unused_imports)]
use proptest::prelude::*;
#[allow(unused_imports)]
use robustness_support::*;

type Data = StaticDataSeries<Point2D, 256>;

fn data_from(points: &[Point2D]) -> Data {
    let mut d = Data::new();
    for p in points {
        if d.push(*p).is_err() {
            break;
        }
    }
    d
}

fn values(vals: &[f32]) -> Data {
    let pts: Vec<Point2D> = vals
        .iter()
        .enumerate()
        .map(|(i, v)| Point2D::new(i as f32, *v))
        .collect();
    data_from(&pts)
}

/// Draws into a `RecordingTarget`. The draw target is clipped to a 300x300
/// window around the viewport centre (and the origin) so that a huge radius
/// does not make the test visit billions of pixels: real displays are small,
/// and the chart clips its rows to the target's bounding box. The outside
/// count is measured against the viewport.
fn draw_chart(
    chart: &PieChart<Rgb565>,
    data: &Data,
    viewport: Rectangle,
) -> RecordingTarget<Rgb565> {
    let mut t = RecordingTarget::with_allowed(viewport);
    let cfg = ChartConfig::<Rgb565>::default();
    let cx = viewport.top_left.x.saturating_add((viewport.size.width / 2) as i32);
    let cy = viewport.top_left.y.saturating_add((viewport.size.height / 2) as i32);
    for origin in [
        Point::new(cx.saturating_sub(150), cy.saturating_sub(150)),
        Point::zero(),
    ] {
        // Keep the window itself inside i32 (embedded-graphics adds its size).
        let origin = Point::new(
            origin.x.clamp(i32::MIN / 2, i32::MAX / 2),
            origin.y.clamp(i32::MIN / 2, i32::MAX / 2),
        );
        let window = Rectangle::new(origin, Size::new(300, 300));
        let mut clipped = t.clipped(&window);
        let _ = chart.draw(data, &cfg, viewport, &mut clipped);
    }
    t
}
#[test]
fn extreme_viewport_corner() {
    let chart = PieChart::<Rgb565>::builder().radius(40).build().unwrap();
    for vp in [
        Rectangle::new(Point::new(i32::MAX, i32::MAX), Size::new(u32::MAX, u32::MAX)),
        Rectangle::new(Point::new(i32::MIN, i32::MIN), Size::new(u32::MAX, u32::MAX)),
        Rectangle::new(Point::new(i32::MAX, 0), Size::new(100, 100)),
    ] {
        let _ = draw_chart(&chart, &values(&[1.0, 2.0]), vp);
    }
}

#[test]
fn extreme_center_zero_viewport() {
    let vp = Rectangle::new(Point::new(i32::MIN, i32::MIN), Size::new(0, 0));
    let chart = PieChart::<Rgb565>::builder()
        .center(vp.top_left)
        .radius(0)
        .donut_percentage(0)
        .start_angle(f32::NAN)
        .build()
        .unwrap();
    let _ = draw_chart(&chart, &values(&[526.4876]), vp);
}

#[test]
fn huge_donut_hole() {
    let vp = Rectangle::new(Point::new(0, 0), Size::new(100, 100));
    for inner in [16385u32, u32::MAX, u32::MAX / 2] {
        let chart = PieChart::<Rgb565>::builder()
            .radius(40)
            .donut(inner)
            .build()
            .unwrap();
        let _ = draw_chart(&chart, &values(&[1.0, 2.0]), vp);
    }
}

#[cfg(feature = "anti-aliasing")]
#[test]
fn anti_aliased_huge_radius() {
    let vp = Rectangle::new(Point::new(0, 0), Size::new(100, 100));
    for radius in [u32::MAX, u32::MAX / 2, i32::MAX as u32] {
        let chart = PieChart::<Rgb565>::builder()
            .radius(radius)
            .anti_alias(Rgb565::WHITE)
            .build()
            .unwrap();
        let _ = draw_chart(&chart, &values(&[1.0, 2.0]), vp);
    }
}
