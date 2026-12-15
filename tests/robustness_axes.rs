//! Robustness properties for axes, scales, ticks, ranges and grids.
//!
//! Every property asserts that nothing panics (tests run in debug, so integer
//! overflow counts). Drawing goes to an in-memory `RecordingTarget`.
//!
//! Pixel containment (`assert_inside`) is only asserted for grid drawing with
//! solid lines, where it must hold. Axis drawing is intentionally not checked:
//! tick marks and labels sit outside the viewport by design (they are drawn in
//! the margin next to the plot area), and the text rasteriser may overhang.

#![allow(unused_imports)]
mod robustness_support;

use embedded_charts::axes::{
    Axis, AxisOrientation, AxisPosition, LinearAxis, LogTickGenerator, TickGenerator,
};
use embedded_charts::grid::{
    types::{CustomGrid, LinearGrid},
    Grid, GridOrientation, GridSpacing, GridStyle,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle as Rect};
use robustness_support::*;

// ---- regressions -----------------------------------------------------------

/// Axis transform, inverse transform, line, ticks and labels overflowed `i32`
/// for viewports at the edge of the coordinate space.
#[test]
fn regression_axis_extreme_viewport() {
    let vps = [
        Rect::new(Point::new(i32::MAX, i32::MAX), Size::new(100, 100)),
        Rect::new(Point::new(i32::MIN, i32::MIN), Size::new(100, 100)),
        Rect::new(Point::new(i32::MIN, i32::MIN), Size::new(0, 0)),
        Rect::new(Point::new(i32::MAX - 1, 0), Size::new(u32::MAX, u32::MAX)),
        Rect::new(Point::new(5, 5), Size::new(0, 0)),
    ];
    for vp in vps {
        for (o, p) in [
            (AxisOrientation::Horizontal, AxisPosition::Bottom),
            (AxisOrientation::Horizontal, AxisPosition::Top),
            (AxisOrientation::Vertical, AxisPosition::Left),
            (AxisOrientation::Vertical, AxisPosition::Right),
        ] {
            let a = LinearAxis::<f32, Rgb565>::new(0.0, 100.0, o, p);
            let _ = a.transform_value(50.0, vp);
            let _ = a.transform_value(f32::NAN, vp);
            let _ = a.inverse_transform(i32::MIN, vp);
            let _ = a.inverse_transform(i32::MAX, vp);
            let flat = LinearAxis::<f32, Rgb565>::new(1.0, 1.0, o, p);
            let _ = flat.transform_value(1.0, vp);
            if vp.size.width < 4096 && vp.size.height < 4096 {
                let mut t = RecordingTarget::<Rgb565>::new();
                let _ = a.draw(vp, &mut t);
                let _ = a.draw_axis_only(vp, &mut t);
            }
        }
    }
}

/// Grid positions, line ends and dash/dot placement overflowed `i32` for
/// viewports and spacings near the limits.
#[test]
fn regression_grid_extreme_viewport() {
    let vps = [
        Rect::new(
            Point::new(i32::MAX - 10, i32::MAX - 10),
            Size::new(100, 100),
        ),
        Rect::new(Point::new(i32::MIN, i32::MIN), Size::new(100, 100)),
        Rect::new(Point::new(i32::MAX, 0), Size::new(u32::MAX, 5)),
    ];
    for vp in vps {
        for o in [GridOrientation::Horizontal, GridOrientation::Vertical] {
            for sp in [
                GridSpacing::Pixels(u32::MAX),
                GridSpacing::Pixels(1),
                GridSpacing::Auto,
            ] {
                let g = LinearGrid::<Rgb565>::new(o, sp);
                assert!(g.calculate_positions(vp).len() <= 64);
            }
            for pattern in [
                embedded_charts::style::LinePattern::Dashed,
                embedded_charts::style::LinePattern::Dotted,
                embedded_charts::style::LinePattern::DashDot,
            ] {
                let mut style = GridStyle::<Rgb565>::new();
                style.major.line.line_style.pattern = pattern;
                let mut g = CustomGrid::<Rgb565>::new(o).with_style(style);
                g.add_lines(&[i32::MIN, i32::MAX, 0]);
                let mut t = RecordingTarget::<Rgb565>::new();
                if vp.size.width < 4096 {
                    let _ = g.draw(vp, &mut t);
                }
            }
        }
    }
}

/// A NaN lower bound with an infinite upper bound made the loop run for
/// `i32::MAX` powers without ever finding a tick.
#[test]
fn regression_log_ticks_nan_min_inf_max() {
    let g = LogTickGenerator::new();
    assert!(g
        .generate_ticks(f32::NAN, f32::INFINITY, usize::MAX)
        .is_empty());
    assert!(g.generate_ticks(1.0, f32::INFINITY, usize::MAX).is_empty());
    assert!(g.generate_ticks(f32::NAN, f32::NAN, 10).is_empty());
}
