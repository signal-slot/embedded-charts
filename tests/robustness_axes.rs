//! Robustness properties for axes, scales, ticks, ranges and grids.
//!
//! Every property asserts that nothing panics (tests run in debug, so integer
//! overflow counts). Drawing goes to an in-memory `RecordingTarget`.
//!
//! Pixel containment (`assert_inside`) is only asserted for grid drawing with
//! solid lines, where it must hold. Axis drawing is intentionally not checked:
//! tick marks and labels sit outside the viewport by design (they are drawn in
//! the margin next to the plot area), and the text rasteriser may overhang.

mod robustness_support;

use embedded_charts::axes::{
    calculate_nice_range, calculate_nice_ranges_from_bounds, calculate_nice_ranges_separate_config,
    presets, Axis, AxisOrientation, AxisPosition, AxisScale, AxisScaleType, AxisStyle,
    CustomTickGenerator, LinearAxis, LinearAxisBuilder, LinearTickGenerator, LogTickGenerator,
    LogarithmicScale, RangeCalculationConfig, ScaleConfig, ScaleTransform, TickGenerator,
};
use embedded_charts::data::DataBounds;
use embedded_charts::grid::{
    types::{CustomGrid, LinearGrid, TickBasedGrid},
    Grid, GridContainer, GridOrientation, GridSpacing, GridStyle, GridSystem,
};
use embedded_graphics::{
    pixelcolor::Rgb565, prelude::*, primitives::Rectangle, primitives::Rectangle as Rect,
};
use proptest::prelude::*;
use robustness_support::*;

/// Viewport for drawing tests: any position in i32 space, but sizes bounded so
/// that a filled line stays cheap (the target counts every covered pixel).
fn draw_viewport() -> impl Strategy<Value = Rectangle> {
    (
        prop_oneof![
            Just(i32::MIN),
            Just(i32::MAX),
            (0i32..64).prop_map(|d| i32::MIN + d),
            (0i32..64).prop_map(|d| i32::MAX - d),
            -300i32..300,
            any::<i32>()
        ],
        prop_oneof![Just(i32::MIN), Just(i32::MAX), -300i32..300, any::<i32>()],
        prop_oneof![Just(0u32), Just(1), Just(2), 3u32..64, 64u32..1024],
        prop_oneof![Just(0u32), Just(1), Just(2), 3u32..64, 64u32..1024],
    )
        .prop_map(|(x, y, w, h)| Rectangle::new(Point::new(x, y), Size::new(w, h)))
}

fn orientation() -> impl Strategy<Value = (AxisOrientation, AxisPosition)> {
    prop_oneof![
        Just((AxisOrientation::Horizontal, AxisPosition::Bottom)),
        Just((AxisOrientation::Horizontal, AxisPosition::Top)),
        Just((AxisOrientation::Vertical, AxisPosition::Left)),
        Just((AxisOrientation::Vertical, AxisPosition::Right)),
    ]
}

fn big_u32() -> impl Strategy<Value = u32> {
    prop_oneof![
        Just(0u32),
        Just(1),
        2u32..64,
        Just(u32::MAX),
        Just(u32::MAX / 2),
        any::<u32>()
    ]
}

fn any_count() -> impl Strategy<Value = usize> {
    prop_oneof![
        Just(0usize),
        Just(1),
        2usize..40,
        Just(usize::MAX),
        Just(usize::MAX / 2),
        any::<usize>()
    ]
}

fn style_strategy() -> impl Strategy<Value = AxisStyle<Rgb565>> {
    // Tick length and line width stay small: the recording target visits every
    // covered pixel, so a 2^31 pixel tick would only test the harness.
    (big_u32(), 0u32..1024, 0u32..64, big_u32()).prop_map(|(off, len, w, fs)| {
        let mut s = AxisStyle::<Rgb565>::new();
        s.label_offset = off;
        s.major_ticks.length = len;
        s.minor_ticks.length = len;
        s.axis_line.width = w;
        s.major_ticks.line.width = w;
        s.labels.font_size = fs;
        s
    })
}

fn bounds_of(a: f32, b: f32, c: f32, d: f32) -> DataBounds<f32, f32> {
    DataBounds {
        min_x: a,
        max_x: b,
        min_y: c,
        max_y: d,
    }
}

proptest! {
    // ---- ticks -------------------------------------------------------------
    #[test]
    fn linear_ticks_f32(min in adversarial_f32(), max in adversarial_f32(), n in any_count(), pref in any_count(), minor in 0usize..8) {
        let mut g = LinearTickGenerator::new(pref);
        if minor > 0 { g = g.with_minor_ticks(minor); }
        let t = g.generate_ticks(min, max, n);
        prop_assert!(t.len() <= 32);
    }

    #[test]
    fn linear_ticks_i32(min in any::<i32>(), max in any::<i32>(), n in any_count(), pref in any_count()) {
        let g = LinearTickGenerator::new(pref);
        let t = g.generate_ticks(min, max, n);
        prop_assert!(t.len() <= 32);
    }

    #[test]
    fn log_ticks(min in adversarial_f32(), max in adversarial_f32(), n in any_count(), base in adversarial_f32(), minor in any::<bool>()) {
        let mut g = LogTickGenerator::with_base(base);
        if minor { g = g.with_minor_ticks(); }
        let t = g.generate_ticks(min, max, n);
        prop_assert!(t.len() <= 32);
        let _ = LogTickGenerator::new().generate_ticks(min, max, n);
    }

    #[test]
    fn custom_ticks(min in adversarial_f32(), max in adversarial_f32(), n in any_count(),
                    vals in proptest::collection::vec(adversarial_f32(), 0..50)) {
        let mut g = CustomTickGenerator::<f32>::new();
        for v in &vals { g = g.add_major_tick(*v, "x").add_minor_tick(*v); }
        let t = g.generate_ticks(min, max, n);
        prop_assert!(t.len() <= 32);
    }

    // ---- ranges ------------------------------------------------------------
    #[test]
    fn nice_range(min in adversarial_f32(), max in adversarial_f32(), count in any_count(),
                  zt in adversarial_f32(), nm in adversarial_f32(), fm in adversarial_f32()) {
        let cfg = RangeCalculationConfig::new()
            .with_target_tick_count(count)
            .with_zero_threshold(zt)
            .with_negative_margin(nm)
            .with_far_from_zero_margin(fm);
        let _ = calculate_nice_range(min, max, cfg);
        let _ = calculate_nice_range(min, max, RangeCalculationConfig::default());
        let b = bounds_of(min, max, max, min);
        let _ = calculate_nice_ranges_from_bounds(&b, cfg);
        let _ = calculate_nice_ranges_separate_config(&b, cfg, RangeCalculationConfig::default());
    }

    #[test]
    fn nice_range_all_equal(v in adversarial_f32()) {
        let _ = calculate_nice_range(v, v, RangeCalculationConfig::default());
    }

    // ---- scales ------------------------------------------------------------
    #[test]
    fn scales(min in adversarial_f32(), max in adversarial_f32(), base in adversarial_f32(),
              v in adversarial_f32(), norm in adversarial_f32(), count in any_count(),
              zero in any::<bool>(), nice in any::<bool>()) {
        let cfg = ScaleConfig::new(min, max).with_include_zero(zero).with_nice_bounds(nice);
        for ty in [AxisScaleType::Linear, AxisScaleType::Log10, AxisScaleType::LogE, AxisScaleType::LogBase(base)] {
            if let Ok(s) = AxisScale::new(ty, cfg) {
                let _ = s.transform(v);
                let _ = s.inverse(norm);
                let t = s.get_ticks(count);
                if let Ok(t) = t { prop_assert!(t.len() <= 16); }
                let _ = s.format_value(v);
                let _ = s.format_value(min);
            }
        }
        if let Ok(s) = LogarithmicScale::new(cfg, base) {
            let _ = s.get_ticks(count);
        }
    }

    /// Valid-looking logarithmic ranges over huge spans: ticks stay bounded.
    #[test]
    fn log_scale_valid_range(lo_exp in -38i32..38, span in 0i32..76, v in adversarial_f32(), norm in 0.0f32..=1.0) {
        let min = 10f32.powi(lo_exp);
        let max = 10f32.powi((lo_exp + span).min(38));
        if let Ok(s) = LogarithmicScale::base10(ScaleConfig::new(min, max)) {
            let t = s.get_ticks(10).unwrap();
            prop_assert!(t.len() <= 16);
            let _ = s.transform(v);
            let _ = s.inverse(norm);
            let _ = s.format_value(v);
        }
    }

    // ---- axis --------------------------------------------------------------
    #[test]
    fn axis_builder(min in adversarial_f32(), max in adversarial_f32(), n in any_count(),
                    (o, p) in orientation(), ratio in any_count(), use_minor in any::<bool>()) {
        let mut b = LinearAxisBuilder::<f32, Rgb565>::new(o, p).range(min, max).tick_count(n);
        if use_minor { b = b.with_minor_ticks(ratio); }
        let _ = b.build();
        let _ = LinearAxisBuilder::<f32, Rgb565>::new(o, p).build();
        let _ = LinearAxisBuilder::<f32, Rgb565>::new(o, p).min(min).build();
        let _ = LinearAxisBuilder::<f32, Rgb565>::new(o, p).max(max).build();
        let _ = presets::x_axis_bottom(min, max).build();
        let _ = presets::professional_y_axis(min, max).build();
        let _ = presets::time_axis(min, max).build();
    }

    #[test]
    fn axis_builder_i32(min in any::<i32>(), max in any::<i32>(), n in any_count(), (o, p) in orientation()) {
        let _ = LinearAxisBuilder::<i32, Rgb565>::new(o, p).range(min, max).tick_count(n).build();
    }

    #[test]
    fn axis_transform_f32(min in adversarial_f32(), max in adversarial_f32(), v in adversarial_f32(),
                          c in any::<i32>(), vp in adversarial_viewport(), (o, p) in orientation()) {
        let a = LinearAxis::<f32, Rgb565>::new(min, max, o, p);
        let _ = a.transform_value(v, vp);
        let _ = a.inverse_transform(c, vp);
        let _ = a.required_space();
    }

    #[test]
    fn axis_transform_i32(min in any::<i32>(), max in any::<i32>(), v in any::<i32>(),
                          c in any::<i32>(), vp in adversarial_viewport(), (o, p) in orientation()) {
        let a = LinearAxis::<i32, Rgb565>::new(min, max, o, p);
        let _ = a.transform_value(v, vp);
        let _ = a.inverse_transform(c, vp);
    }

    #[test]
    fn axis_draw_f32(min in adversarial_f32(), max in adversarial_f32(), vp in draw_viewport(),
                     (o, p) in orientation(), style in style_strategy(), pref in 0usize..40,
                     grid in any::<bool>()) {
        let a = LinearAxis::<f32, Rgb565>::new(min, max, o, p)
            .with_style(style)
            .with_tick_generator(LinearTickGenerator::new(pref).with_minor_ticks(2))
            .show_grid(grid);
        let mut t = RecordingTarget::<Rgb565>::new();
        let _ = a.draw(vp, &mut t);
        let _ = a.draw_axis_only(vp, &mut t);
        let _ = a.draw_grid_lines(vp, vp, &mut t);
    }

    #[test]
    fn axis_draw_i32(min in any::<i32>(), max in any::<i32>(), vp in draw_viewport(),
                     (o, p) in orientation(), style in style_strategy()) {
        let a = LinearAxis::<i32, Rgb565>::new(min, max, o, p).with_style(style);
        let mut t = RecordingTarget::<Rgb565>::new();
        let _ = a.draw(vp, &mut t);
        let _ = a.draw_axis_only(vp, &mut t);
    }

    #[test]
    fn axis_draw_normal_viewport(min in adversarial_f32(), max in adversarial_f32(), vp in normal_viewport(),
                                 (o, p) in orientation()) {
        let a = LinearAxis::<f32, Rgb565>::new(min, max, o, p);
        let mut t = RecordingTarget::<Rgb565>::new();
        let _ = a.draw(vp, &mut t);
    }

    // ---- grids -------------------------------------------------------------
    #[test]
    fn linear_grid_draw(spacing in prop_oneof![
                            big_u32().prop_map(GridSpacing::Pixels),
                            adversarial_f32().prop_map(GridSpacing::DataUnits),
                            Just(GridSpacing::Auto)],
                        horizontal in any::<bool>(), vp in draw_viewport(), width in 0u32..64,
                        pattern in 0u8..4, opacity in adversarial_f32(), subdiv in big_u32()) {
        let mut style = GridStyle::<Rgb565>::new();
        style.major.line.line_style.width = width;
        style.minor.line.line_style.width = width;
        style.minor.subdivisions = subdiv;
        style.opacity = opacity;
        style.minor.spacing = opacity;
        style.major.spacing = opacity;
        let pat = [
            embedded_charts::style::LinePattern::Solid,
            embedded_charts::style::LinePattern::Dashed,
            embedded_charts::style::LinePattern::Dotted,
            embedded_charts::style::LinePattern::DashDot,
        ][pattern as usize];
        style.major.line.line_style.pattern = pat;
        style.minor.line.line_style.pattern = pat;
        let o = if horizontal { GridOrientation::Horizontal } else { GridOrientation::Vertical };
        let g = LinearGrid::<Rgb565>::new(o, spacing).with_style(style);
        let _ = g.calculate_positions(vp);
        let mut t = RecordingTarget::<Rgb565>::new();
        let _ = g.draw(vp, &mut t);
        let mut sys = GridSystem::<Rgb565>::new();
        sys.set_horizontal_grid(GridContainer::Linear(g));
        let _ = sys.draw(vp, &mut t);
    }

    /// Solid grid lines stay inside the viewport. Intended exception: a grid
    /// line runs to `top_left + size` inclusive, one pixel past the last
    /// row/column, so the allowed area is grown by one pixel on each far side.
    /// (Recorded in the handoff; changing it would alter the grid baselines.)
    #[test]
    fn linear_grid_inside(px in 1u32..200, vp in normal_viewport(), horizontal in any::<bool>()) {
        let o = if horizontal { GridOrientation::Horizontal } else { GridOrientation::Vertical };
        let g = LinearGrid::<Rgb565>::new(o, GridSpacing::Pixels(px));
        let allowed = Rectangle::new(vp.top_left, Size::new(vp.size.width + 1, vp.size.height + 1));
        let mut t = RecordingTarget::<Rgb565>::with_allowed(allowed);
        g.draw(vp, &mut t).unwrap();
        t.assert_inside();
    }

    #[test]
    fn custom_grid(positions in proptest::collection::vec(any::<i32>(), 0..100), vp in draw_viewport(),
                   horizontal in any::<bool>()) {
        let o = if horizontal { GridOrientation::Horizontal } else { GridOrientation::Vertical };
        let mut g = CustomGrid::<Rgb565>::new(o);
        for p in &positions {
            if g.add_line(*p).is_err() { break; }
        }
        g.add_lines(&positions);
        let pos = g.calculate_positions(vp);
        prop_assert!(pos.len() <= 64);
        let mut t = RecordingTarget::<Rgb565>::new();
        let _ = g.draw(vp, &mut t);
    }

    #[test]
    fn tick_grid_draw(min in adversarial_f32(), max in adversarial_f32(), vp in draw_viewport(),
                      (o, p) in orientation(), major_only in any::<bool>(), horizontal in any::<bool>()) {
        use embedded_charts::grid::TickAlignedGrid;
        let go = if horizontal { GridOrientation::Horizontal } else { GridOrientation::Vertical };
        let axis = LinearAxis::<f32, Rgb565>::new(min, max, o, p)
            .with_tick_generator(LinearTickGenerator::new(5).with_minor_ticks(2));
        let g = TickBasedGrid::<f32, Rgb565>::new(go).with_major_ticks_only(major_only);
        let pos = g.calculate_tick_positions(vp, &axis);
        prop_assert!(pos.len() <= 64);
        let mut t = RecordingTarget::<Rgb565>::new();
        let _ = g.draw_with_axis(vp, &axis, &mut t);
        let _ = g.draw(vp, &mut t);
    }

    #[test]
    fn grid_system_with_axes(min in adversarial_f32(), max in adversarial_f32(), vp in draw_viewport()) {
        let xa = LinearAxis::<f32, Rgb565>::new(min, max, AxisOrientation::Horizontal, AxisPosition::Bottom);
        let ya = LinearAxis::<f32, Rgb565>::new(min, max, AxisOrientation::Vertical, AxisPosition::Left);
        let sys = GridSystem::<Rgb565>::builder()
            .horizontal_tick_based_f32()
            .vertical_tick_based_f32()
            .build();
        let mut t = RecordingTarget::<Rgb565>::new();
        let _ = sys.draw_with_axes(vp, Some(&xa), Some(&ya), &mut t);
        let _ = sys.draw(vp, &mut t);
    }
}

// ---- degenerate viewports, deterministic ----------------------------------

#[test]
fn zero_one_and_negative_viewports() {
    for (w, h) in [(0u32, 0u32), (1, 1), (0, 10), (10, 0), (1, 100), (3, 3)] {
        for tl in [
            Point::new(0, 0),
            Point::new(i32::MIN, i32::MIN),
            Point::new(i32::MAX, i32::MAX),
            Point::new(-5, -5),
        ] {
            let vp = Rect::new(tl, Size::new(w, h));
            let mut t = RecordingTarget::<Rgb565>::new();
            for (o, p) in [
                (AxisOrientation::Horizontal, AxisPosition::Bottom),
                (AxisOrientation::Horizontal, AxisPosition::Top),
                (AxisOrientation::Vertical, AxisPosition::Left),
                (AxisOrientation::Vertical, AxisPosition::Right),
            ] {
                let a = LinearAxis::<f32, Rgb565>::new(0.0, 100.0, o, p);
                let _ = a.draw(vp, &mut t);
                let _ = a.draw_axis_only(vp, &mut t);
            }
        }
    }
}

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
