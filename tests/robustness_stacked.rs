//! Robustness properties for stacked bars and stacked lines/areas.
#![cfg(all(feature = "stacked-bars", feature = "stacked-lines"))]

mod robustness_support;

use embedded_charts::chart::stacked::{
    AnimatedStackedBarChart, AnimatedStackedLineChart, StackedBarWidth, StackedData,
};
use embedded_charts::chart::traits::{Chart, ChartConfig, Margins};
use embedded_charts::data::{series::StaticDataSeries, Point2D};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use robustness_support::*;

type Data = StackedData<Point2D, 256>;

fn build(layers: &[Vec<Point2D>]) -> Data {
    let mut d = Data::new();
    for l in layers {
        let mut s = StaticDataSeries::<Point2D, 256>::new();
        for p in l {
            let _ = s.push(*p);
        }
        let _ = d.add_layer(s, "L", Rgb565::RED);
    }
    d
}

fn drawn_outside(data: &Data, vp: Rectangle) -> u64 {
    let mut config = ChartConfig::<Rgb565>::default();
    config.margins = Margins::all(10);
    let mut t = RecordingTarget::<Rgb565>::with_allowed(vp);
    let c = AnimatedStackedBarChart::<Rgb565>::new();
    let _ = c.draw(data, &config, vp, &mut t);
    t.outside()
}

fn one_point_layers(ys: &[f32]) -> Data {
    let layers: Vec<Vec<Point2D>> = ys.iter().map(|&y| vec![Point2D::new(0.0, y)]).collect();
    build(&layers)
}

// Regression: a tiny negative cumulative over a zero maximum gave -inf, and
// `base_y - i32::MIN` overflowed in the bar draw path.
#[test]
fn bars_negative_stack_does_not_overflow() {
    let vp = Rectangle::new(Point::zero(), Size::new(40, 40));
    for ys in [
        [-1e-45f32, 0.0],
        [-1.0, -2.0],
        [f32::MIN, f32::MIN],
        [f32::MAX, f32::MAX],
    ] {
        let d = one_point_layers(&ys);
        assert_eq!(drawn_outside(&d, vp), 0);
    }
}

// Regression: Fixed(u32::MAX) bar width and a huge spacing overflowed `u32`
// arithmetic and drew far outside the viewport.
#[test]
fn bars_huge_width_and_spacing_are_clipped() {
    let vp = Rectangle::new(Point::zero(), Size::new(100, 100));
    let layers = [vec![
        Point2D::new(0.0, 1.0),
        Point2D::new(1.0, 2.0),
        Point2D::new(2.0, 3.0),
    ]];
    let d = build(&layers);
    for (w, sp) in [(u32::MAX, 0), (10, u32::MAX), (u32::MAX, u32::MAX)] {
        let mut bars = AnimatedStackedBarChart::<Rgb565>::new();
        bars.set_bar_width(StackedBarWidth::Fixed(w));
        bars.set_spacing(sp);
        let mut t = RecordingTarget::<Rgb565>::with_allowed(vp);
        bars.draw(&d, &ChartConfig::default(), vp, &mut t).unwrap();
        t.assert_inside();
    }
}

// Regression: margins larger than the viewport or a viewport at i32::MAX
// overflowed when the draw area was computed.
#[test]
fn bars_extreme_viewports_and_margins() {
    let d = one_point_layers(&[1.0, 2.0]);
    for top_left in [
        Point::new(i32::MAX, i32::MAX),
        Point::new(i32::MIN, i32::MIN),
        Point::new(i32::MAX - 5, 0),
    ] {
        for size in [Size::new(0, 0), Size::new(1, 1), Size::new(300, 300)] {
            for m in [Margins::all(u32::MAX), Margins::all(10), Margins::all(0)] {
                let mut config = ChartConfig::<Rgb565>::default();
                config.margins = m;
                let mut t = RecordingTarget::<Rgb565>::new();
                let _ = AnimatedStackedBarChart::<Rgb565>::new().draw(
                    &d,
                    &config,
                    Rectangle::new(top_left, size),
                    &mut t,
                );
            }
        }
    }
}

// Regression: a negative or NaN cumulative stack gave an `i32::MIN` y and the
// area fill scanned billions of rows; a zero-sized draw area gave x = -1.
#[test]
fn lines_negative_stack_and_empty_area() {
    let d = one_point_layers(&[-1e-45, 0.0]);
    let layers = vec![vec![Point2D::new(0.0, -1.0), Point2D::new(1.0, f32::MIN)]; 2];
    let d2 = build(&layers);
    for data in [&d, &d2] {
        for size in [Size::new(0, 0), Size::new(1, 1), Size::new(40, 40)] {
            let vp = Rectangle::new(Point::zero(), size);
            let mut config = ChartConfig::<Rgb565>::default();
            config.margins = Margins::all(10);
            let mut t = RecordingTarget::<Rgb565>::with_allowed(vp);
            AnimatedStackedLineChart::<Rgb565>::new()
                .draw(data, &config, vp, &mut t)
                .unwrap();
            t.assert_inside();
        }
    }
}
