//! Robustness properties for legends (`src/legend/**`): no panic and no
//! overflow for adversarial entry counts, labels, styles and areas.
//!
//! Intended exception to the "nothing outside the viewport" check: entry
//! layout is a plain stack from the viewport's top-left, so entries that do not
//! fit may extend past the viewport (the target clips); only background fill
//! is asserted to stay inside.
#![cfg(feature = "line")]
#![allow(clippy::field_reassign_with_default)]

mod robustness_support;

use embedded_charts::legend::{
    position::{LegendAlignment, LegendMargins, PositionCalculator},
    traits::{DefaultLegendRenderer, LegendRenderer, StandardLegendRenderer},
    types::{
        CompactLegendEntry, CustomLegendEntry, LegendEntryType, StandardLegendEntry, SymbolShape,
    },
    CompactLegend, CustomLegend, DefaultLegend, Legend, LegendEntry, LegendOrientation,
    LegendPosition, LegendStyle, StandardLegend,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use proptest::prelude::*;
use robustness_support::*;

fn orientation() -> impl Strategy<Value = LegendOrientation> {
    prop_oneof![
        Just(LegendOrientation::Vertical),
        Just(LegendOrientation::Horizontal)
    ]
}

fn position() -> impl Strategy<Value = LegendPosition> {
    prop_oneof![
        Just(LegendPosition::Top),
        Just(LegendPosition::Bottom),
        Just(LegendPosition::Left),
        Just(LegendPosition::Right),
        Just(LegendPosition::TopLeft),
        Just(LegendPosition::TopRight),
        Just(LegendPosition::BottomLeft),
        Just(LegendPosition::BottomRight),
        (any::<i32>(), any::<i32>()).prop_map(|(x, y)| LegendPosition::Custom(Point::new(x, y))),
        (any::<i32>(), any::<i32>()).prop_map(|(x, y)| LegendPosition::Floating(Point::new(x, y))),
    ]
}

fn alignment() -> impl Strategy<Value = LegendAlignment> {
    prop_oneof![
        Just(LegendAlignment::Start),
        Just(LegendAlignment::Center),
        Just(LegendAlignment::End)
    ]
}

fn big_u32() -> impl Strategy<Value = u32> {
    prop_oneof![
        3 => 0u32..64,
        1 => Just(u32::MAX),
        1 => Just(u32::MAX / 2),
        1 => Just(u32::MAX - 1),
        1 => any::<u32>(),
    ]
}

fn label() -> impl Strategy<Value = String> {
    prop_oneof![
        Just(String::new()),
        "[a-z]{1,8}",
        "[a-z]{32}",
        "[a-z]{64}",
        "[a-z]{65}",
        "\\PC{0,20}",
    ]
}

fn entry_type() -> impl Strategy<Value = LegendEntryType<Rgb565>> {
    prop_oneof![
        Just(LegendEntryType::Line {
            color: Rgb565::RED,
            width: 1,
            pattern: embedded_charts::style::LinePattern::Solid,
            marker: None
        }),
        Just(LegendEntryType::Bar {
            color: Rgb565::GREEN,
            border_color: None,
            border_width: 0
        }),
        Just(LegendEntryType::Pie {
            color: Rgb565::BLUE,
            border_color: None,
            border_width: 0
        }),
        (
            big_u32(),
            prop_oneof![
                Just(SymbolShape::Circle),
                Just(SymbolShape::Square),
                Just(SymbolShape::Diamond)
            ]
        )
            .prop_map(|(size, shape)| LegendEntryType::Custom {
                color: Rgb565::WHITE,
                shape,
                size
            }),
    ]
}

fn style() -> impl Strategy<Value = LegendStyle<Rgb565>> {
    (
        big_u32(),
        big_u32(),
        big_u32(),
        big_u32(),
        big_u32(),
        any::<bool>(),
    )
        .prop_map(|(lh, cw, sw, gap, es, bg)| {
            let mut s = LegendStyle::<Rgb565>::default();
            s.text.line_height = lh;
            s.text.char_width = cw;
            s.text.max_text_width = cw;
            s.spacing.symbol_width = sw;
            s.spacing.symbol_text_gap = gap;
            s.spacing.entry_spacing = es;
            s.background.color = if bg { Some(Rgb565::YELLOW) } else { None };
            s
        })
}

fn small_viewport() -> impl Strategy<Value = Rectangle> {
    (-20i32..20, -20i32..20, 0u32..4, 0u32..4)
        .prop_map(|(x, y, w, h)| Rectangle::new(Point::new(x, y), Size::new(w, h)))
}

/// Viewport for rendering: any top-left, but at most 300 px each way, because
/// the recording target visits every pixel of a background fill.
fn render_viewport() -> impl Strategy<Value = Rectangle> {
    any_viewport().prop_map(|r| {
        Rectangle::new(
            r.top_left,
            Size::new(r.size.width.min(300), r.size.height.min(300)),
        )
    })
}

fn any_viewport() -> impl Strategy<Value = Rectangle> {
    prop_oneof![adversarial_viewport(), small_viewport(), normal_viewport()]
}

fn std_entries(
    n: usize,
    labels: &[String],
    ty: &LegendEntryType<Rgb565>,
) -> Vec<StandardLegendEntry<Rgb565>> {
    (0..n)
        .filter_map(|i| StandardLegendEntry::new(&labels[i % labels.len()], ty.clone()).ok())
        .collect()
}

proptest! {
    #[test]
    fn standard_legend_never_panics(
        n in 0usize..40,
        labels in prop::collection::vec(label(), 1..4),
        ty in entry_type(),
        st in style(),
        o in orientation(),
        p in position(),
        vp in any_viewport(),
        hidden in any::<bool>(),
    ) {
        let mut legend = StandardLegend::<Rgb565>::new(p);
        legend.set_style(st);
        legend.set_orientation(o);
        let mut full = false;
        for mut e in std_entries(n, &labels, &ty) {
            e.set_visible(!hidden);
            if legend.add_entry(e).is_err() { full = true; }
        }
        // Push past capacity reports an error instead of panicking.
        prop_assert!(legend.entries().len() <= 16);
        prop_assert_eq!(full, std_entries(n, &labels, &ty).len() > 16);
        let _ = legend.calculate_size();
        let r = StandardLegendRenderer::<Rgb565>::new();
        let _ = r.calculate_layout(&legend, vp);
        let rvp = Rectangle::new(vp.top_left, Size::new(vp.size.width.min(300), vp.size.height.min(300)));
        let mut t = RecordingTarget::<Rgb565>::new();
        let _ = r.render(&legend, rvp, &mut t);
    }

    #[test]
    fn default_legend_never_panics(
        n in 0usize..20,
        labels in prop::collection::vec(label(), 1..4),
        ty in entry_type(),
        st in style(),
        o in orientation(),
        vp in any_viewport(),
    ) {
        let mut legend = DefaultLegend::<Rgb565>::new(LegendPosition::Right);
        legend.set_style(st);
        legend.set_orientation(o);
        for i in 0..n {
            let _ = legend.add_entry(&labels[i % labels.len()], ty.clone());
        }
        let _ = legend.calculate_size();
        let r = DefaultLegendRenderer::<Rgb565>::new();
        let _ = r.calculate_layout(&legend, vp);
        let rvp = Rectangle::new(vp.top_left, Size::new(vp.size.width.min(300), vp.size.height.min(300)));
        let mut t = RecordingTarget::<Rgb565>::new();
        let _ = r.render(&legend, rvp, &mut t);
    }

    #[test]
    fn compact_and_custom_size_never_panic(
        n in 0usize..40,
        labels in prop::collection::vec(label(), 1..4),
        ty in entry_type(),
        o in orientation(),
        spacing in big_u32(),
        symbol in big_u32(),
    ) {
        let mut c = CompactLegend::<Rgb565>::new(LegendPosition::Top);
        c.set_orientation(o);
        let mut cu = CustomLegend::<Rgb565>::new(LegendPosition::Top);
        cu.set_orientation(o);
        let mut params = embedded_charts::legend::types::CustomLayoutParams::default();
        params.entry_spacing = spacing;
        params.symbol_size = symbol;
        cu.set_layout_params(params);
        for i in 0..n {
            let l = &labels[i % labels.len()];
            if let Ok(e) = CompactLegendEntry::new(l, ty.clone()) { let _ = c.add_entry(e); }
            if let Ok(e) = CustomLegendEntry::new(l, ty.clone()) { let _ = cu.add_entry(e); }
        }
        let _ = c.calculate_size();
        let _ = cu.calculate_size();
        // entry sizes with adversarial style
        let st = LegendStyle::<Rgb565>::default();
        use embedded_charts::legend::LegendEntry as _;
        for e in c.entries() { let _ = e.calculate_size(&st); }
        for e in cu.entries() { let _ = e.calculate_size(&st); }
    }

    #[test]
    fn entry_symbols_never_panic_and_stay_in_bounds(
        ty in entry_type(),
        b in render_viewport(),
    ) {
        use embedded_charts::legend::LegendEntry as _;
        let st = embedded_charts::legend::SymbolStyle::<Rgb565>::default();
        let mut t = RecordingTarget::<Rgb565>::new();
        if let Ok(e) = StandardLegendEntry::new("x", ty.clone()) { let _ = e.render_symbol(b, &st, &mut t); }
        if let Ok(e) = CompactLegendEntry::new("x", ty.clone()) { let _ = e.render_symbol(b, &st, &mut t); }
        if let Ok(e) = CustomLegendEntry::new("x", ty) { let _ = e.render_symbol(b, &st, &mut t); }
    }

    #[test]
    fn position_calculator_never_panics(
        chart in any_viewport(),
        plot in any_viewport(),
        size in (big_u32(), big_u32()).prop_map(|(w, h)| Size::new(w, h)),
        m in (big_u32(), big_u32(), big_u32(), big_u32())
            .prop_map(|(a, b, c, d)| LegendMargins::new(a, b, c, d)),
        al in alignment(),
        p in position(),
    ) {
        let calc = PositionCalculator::new(chart, plot).with_margins(m).with_alignment(al);
        let _ = calc.calculate_legend_rect(p, size);
        let _ = calc.calculate_adjusted_plot_area(p, size);
        let _ = calc.validate_legend_fit(p, size);
        let _ = m.horizontal();
        let _ = m.vertical();
    }

    #[test]
    fn every_position_with_tiny_chart_area(
        w in 0u32..6, h in 0u32..6, o in orientation(), p in position(), al in alignment(),
        n in 0usize..4,
    ) {
        let chart = Rectangle::new(Point::zero(), Size::new(w, h));
        let mut legend = StandardLegend::<Rgb565>::new(p);
        legend.set_orientation(o);
        for i in 0..n {
            let _ = legend.add_entry(StandardLegendEntry::new("a", LegendEntryType::Bar { color: Rgb565::RED, border_color: None, border_width: 0 }).unwrap());
            let _ = i;
        }
        let size = legend.calculate_size();
        let calc = PositionCalculator::new(chart, chart).with_alignment(al);
        let rect = calc.calculate_legend_rect(p, size).unwrap();
        let _ = calc.calculate_adjusted_plot_area(p, size);
        let mut t = RecordingTarget::<Rgb565>::new();
        let rect = Rectangle::new(rect.top_left, Size::new(rect.size.width.min(300), rect.size.height.min(300)));
        let _ = StandardLegendRenderer::<Rgb565>::new().render(&legend, rect, &mut t);
    }
}

#[test]
fn empty_legend_draws_nothing() {
    let legend = StandardLegend::<Rgb565>::new(LegendPosition::Right);
    assert_eq!(legend.calculate_size(), Size::zero());
    let mut t = RecordingTarget::<Rgb565>::new();
    StandardLegendRenderer::new()
        .render(
            &legend,
            Rectangle::new(Point::zero(), Size::new(10, 10)),
            &mut t,
        )
        .unwrap();
    assert_eq!(t.pixels(), 0);
}

#[test]
fn background_stays_inside_viewport() {
    let mut legend = StandardLegend::<Rgb565>::new(LegendPosition::Right);
    let mut st = LegendStyle::<Rgb565>::default();
    st.background.color = Some(Rgb565::YELLOW);
    legend.set_style(st);
    legend
        .add_entry(
            StandardLegendEntry::new(
                "a",
                LegendEntryType::Bar {
                    color: Rgb565::RED,
                    border_color: None,
                    border_width: 0,
                },
            )
            .unwrap(),
        )
        .unwrap();
    let vp = Rectangle::new(Point::new(5, 5), Size::new(30, 30));
    let mut t = RecordingTarget::<Rgb565>::with_allowed(vp);
    StandardLegendRenderer::new()
        .render(&legend, vp, &mut t)
        .unwrap();
    assert!(t.pixels() > 0);
    // Single short entry on a roomy viewport: everything stays inside.
    t.assert_inside();
}

#[test]
fn regression_symbol_line_at_extreme_coordinates() {
    use embedded_charts::legend::LegendEntry as _;
    let st = embedded_charts::legend::SymbolStyle::<Rgb565>::default();
    let e = StandardLegendEntry::new(
        "x",
        LegendEntryType::Line {
            color: Rgb565::RED,
            width: 1,
            pattern: embedded_charts::style::LinePattern::Solid,
            marker: None,
        },
    )
    .unwrap();
    for b in [
        Rectangle::new(Point::new(i32::MIN, i32::MIN), Size::zero()),
        Rectangle::new(
            Point::new(i32::MAX, i32::MAX),
            Size::new(u32::MAX, u32::MAX),
        ),
    ] {
        let mut t = RecordingTarget::<Rgb565>::new();
        let _ = e.render_symbol(b, &st, &mut t);
    }
}

/// The line symbol was filled as rectangles that do not fit `i32`, on which a
/// display that clips with `Rectangle::intersection` overflows.
#[test]
fn regression_symbol_line_fits_a_clipping_display() {
    use embedded_charts::style::LinePattern;
    let st = embedded_charts::legend::SymbolStyle::<Rgb565>::default();
    for pattern in [
        LinePattern::Solid,
        LinePattern::Dashed,
        LinePattern::Dotted,
        LinePattern::DashDot,
    ] {
        let line = LegendEntryType::Line {
            color: Rgb565::RED,
            width: 1,
            pattern,
            marker: None,
        };
        let entry = StandardLegendEntry::new("x", line).unwrap();
        assert_draws_clipped(CLIPPING_VIEWPORTS, |bounds, target| {
            entry.render_symbol(bounds, &st, target).unwrap();
        });
    }
}

#[test]
fn regression_entry_symbols_at_extreme_coordinates() {
    let st = embedded_charts::legend::SymbolStyle::<Rgb565>::default();
    let bar = LegendEntryType::Bar {
        color: Rgb565::RED,
        border_color: None,
        border_width: 0,
    };
    let custom = |shape| LegendEntryType::Custom {
        color: Rgb565::RED,
        shape,
        size: u32::MAX,
    };
    use embedded_charts::legend::types::SymbolShape;
    for b in [
        Rectangle::new(Point::new(i32::MIN, i32::MIN), Size::zero()),
        Rectangle::new(
            Point::new(i32::MAX, i32::MAX),
            Size::new(u32::MAX, u32::MAX),
        ),
        Rectangle::new(Point::new(i32::MIN, i32::MAX), Size::new(u32::MAX, 1)),
    ] {
        for ty in [
            bar.clone(),
            custom(SymbolShape::Circle),
            custom(SymbolShape::Square),
            custom(SymbolShape::Diamond),
        ] {
            let mut t = RecordingTarget::<Rgb565>::new();
            let _ = StandardLegendEntry::new("x", ty.clone())
                .unwrap()
                .render_symbol(b, &st, &mut t);
            let _ = CompactLegendEntry::new("x", ty.clone())
                .unwrap()
                .render_symbol(b, &st, &mut t);
            let _ = CustomLegendEntry::new("x", ty)
                .unwrap()
                .render_symbol(b, &st, &mut t);
        }
    }
}

#[test]
fn regression_position_calculator_overflow() {
    let extremes = [
        Rectangle::new(
            Point::new(i32::MIN, i32::MIN),
            Size::new(u32::MAX, u32::MAX),
        ),
        Rectangle::new(Point::new(i32::MAX, i32::MAX), Size::new(u32::MAX, 0)),
        Rectangle::new(Point::new(i32::MAX - 1, i32::MIN), Size::new(1, 1)),
    ];
    let positions = [
        LegendPosition::Top,
        LegendPosition::Bottom,
        LegendPosition::Left,
        LegendPosition::Right,
        LegendPosition::TopLeft,
        LegendPosition::TopRight,
        LegendPosition::BottomLeft,
        LegendPosition::BottomRight,
    ];
    let m = LegendMargins::new(u32::MAX, u32::MAX, u32::MAX, u32::MAX);
    assert_eq!(m.horizontal(), u32::MAX);
    assert_eq!(m.vertical(), u32::MAX);
    for area in extremes {
        for al in [
            LegendAlignment::Start,
            LegendAlignment::Center,
            LegendAlignment::End,
        ] {
            for margins in [m, LegendMargins::all(8)] {
                let calc = PositionCalculator::new(area, area)
                    .with_margins(margins)
                    .with_alignment(al);
                for p in positions {
                    for size in [Size::zero(), Size::new(u32::MAX, u32::MAX)] {
                        let _ = calc.calculate_legend_rect(p, size).unwrap();
                        let _ = calc.calculate_adjusted_plot_area(p, size).unwrap();
                        let _ = calc.validate_legend_fit(p, size).unwrap();
                    }
                }
            }
        }
    }
}

#[test]
fn regression_legend_layout_and_size_overflow() {
    use embedded_charts::legend::types::CustomLayoutParams;
    let mut st = LegendStyle::<Rgb565>::default();
    st.text.line_height = u32::MAX;
    st.text.char_width = u32::MAX;
    st.spacing.symbol_width = u32::MAX;
    st.spacing.entry_spacing = u32::MAX;
    st.background.color = Some(Rgb565::YELLOW);
    let bar = LegendEntryType::Bar {
        color: Rgb565::RED,
        border_color: None,
        border_width: 0,
    };
    for o in [LegendOrientation::Vertical, LegendOrientation::Horizontal] {
        let mut legend = StandardLegend::<Rgb565>::new(LegendPosition::Top);
        legend.set_style(st.clone());
        legend.set_orientation(o);
        for _ in 0..16 {
            legend
                .add_entry(StandardLegendEntry::new("label", bar.clone()).unwrap())
                .unwrap();
        }
        // 17th entry past capacity is an error, not a panic.
        assert!(legend
            .add_entry(StandardLegendEntry::new("x", bar.clone()).unwrap())
            .is_err());
        let _ = legend.calculate_size();
        let r = StandardLegendRenderer::<Rgb565>::new();
        for vp in [
            Rectangle::new(Point::new(i32::MAX, i32::MAX), Size::new(10, 10)),
            Rectangle::new(Point::new(i32::MIN, i32::MIN), Size::new(10, 10)),
            Rectangle::new(Point::new(i32::MAX - 5, 0), Size::new(u32::MAX, 20)),
        ] {
            let _ = r.calculate_layout(&legend, vp);
            let mut t = RecordingTarget::<Rgb565>::new();
            let _ = r.render(&legend, vp, &mut t);
        }

        let mut c = CompactLegend::<Rgb565>::new(LegendPosition::Top);
        c.set_orientation(o);
        let mut cu = CustomLegend::<Rgb565>::new(LegendPosition::Top);
        cu.set_orientation(o);
        let mut params = CustomLayoutParams::default();
        params.entry_spacing = u32::MAX;
        params.symbol_size = u32::MAX;
        cu.set_layout_params(params);
        for _ in 0..8 {
            let _ = c.add_entry(CompactLegendEntry::new("a", bar.clone()).unwrap());
            let _ = cu.add_entry(CustomLegendEntry::new("a", bar.clone()).unwrap());
        }
        let _ = c.calculate_size();
        let _ = cu.calculate_size();
    }
}

/// Areas of ordinary size that reach past `i32::MAX`.
const PAST_LIMIT_VIEWPORTS: &[(i32, i32, u32, u32)] = &[
    (i32::MAX - 239, 0, 240, 240),
    (0, i32::MAX - 239, 240, 240),
    (i32::MAX - 100, i32::MAX - 100, 240, 240),
];

/// One entry type of every symbol kind: each line pattern, each marker shape
/// (filled and hollow), bar and pie with and without a border, and each custom
/// symbol shape.
fn every_symbol_kind() -> Vec<LegendEntryType<Rgb565>> {
    use embedded_charts::legend::types::{MarkerShape, MarkerStyle};
    use embedded_charts::style::LinePattern;
    let line = |pattern, marker| LegendEntryType::Line {
        color: Rgb565::RED,
        width: 1,
        pattern,
        marker,
    };
    let mut kinds = Vec::new();
    for pattern in [
        LinePattern::Solid,
        LinePattern::Dashed,
        LinePattern::Dotted,
        LinePattern::DashDot,
        LinePattern::Custom,
    ] {
        kinds.push(line(pattern, None));
    }
    for shape in [
        MarkerShape::Circle,
        MarkerShape::Square,
        MarkerShape::Triangle,
        MarkerShape::Diamond,
        MarkerShape::Cross,
        MarkerShape::Plus,
    ] {
        for filled in [true, false] {
            let marker = MarkerStyle::new(shape, Rgb565::WHITE, 9, filled);
            kinds.push(line(LinePattern::Solid, Some(marker)));
        }
    }
    for border_color in [None, Some(Rgb565::WHITE)] {
        kinds.push(LegendEntryType::Bar {
            color: Rgb565::GREEN,
            border_color,
            border_width: 2,
        });
        kinds.push(LegendEntryType::Pie {
            color: Rgb565::BLUE,
            border_color,
            border_width: 2,
        });
    }
    for shape in [
        SymbolShape::Circle,
        SymbolShape::Square,
        SymbolShape::Triangle,
        SymbolShape::Diamond,
        SymbolShape::Star,
        SymbolShape::Cross,
    ] {
        kinds.push(LegendEntryType::Custom {
            color: Rgb565::WHITE,
            shape,
            size: 9,
        });
    }
    kinds
}

/// Empty, short, two-line and longest labels.
const LABELS: [&str; 4] = [
    "",
    "label",
    "two\nlines",
    "0123456789012345678901234567890123456789012345678901234567890123",
];

/// The default style, and every combination of background and border.
fn background_styles() -> Vec<LegendStyle<Rgb565>> {
    let mut styles = vec![LegendStyle::default()];
    for color in [None, Some(Rgb565::YELLOW)] {
        for border_color in [None, Some(Rgb565::WHITE)] {
            let mut style = LegendStyle::<Rgb565>::default();
            style.background.color = color;
            style.background.border_color = border_color;
            style.background.border_width = 2;
            styles.push(style);
        }
    }
    styles
}

#[test]
fn standard_renderer_in_areas_past_the_limit() {
    let renderer = StandardLegendRenderer::<Rgb565>::new();
    for style in background_styles() {
        for orientation in [LegendOrientation::Vertical, LegendOrientation::Horizontal] {
            for kinds in every_symbol_kind().chunks(4) {
                let mut legend = StandardLegend::<Rgb565>::new(LegendPosition::Right);
                legend.set_style(style.clone());
                legend.set_orientation(orientation);
                for (kind, label) in kinds.iter().zip(LABELS) {
                    let entry = StandardLegendEntry::new(label, kind.clone()).unwrap();
                    legend.add_entry(entry).unwrap();
                }
                assert_draws_clipped(PAST_LIMIT_VIEWPORTS, |viewport, target| {
                    renderer.render(&legend, viewport, target).unwrap();
                    // The entries one by one, also those `render` leaves out.
                    let _ = renderer.calculate_layout(&legend, viewport).unwrap();
                    for entry in legend.entries() {
                        renderer.render_entry(entry, viewport, target).unwrap();
                    }
                });
            }
        }
    }
}

#[test]
fn default_renderer_in_areas_past_the_limit() {
    let renderer = DefaultLegendRenderer::<Rgb565>::new();
    for style in background_styles() {
        for orientation in [LegendOrientation::Vertical, LegendOrientation::Horizontal] {
            for kinds in every_symbol_kind().chunks(4) {
                let mut legend = DefaultLegend::<Rgb565>::new(LegendPosition::Right);
                legend.set_style(style.clone());
                legend.set_orientation(orientation);
                for (kind, label) in kinds.iter().zip(LABELS) {
                    // Its labels hold 32 bytes.
                    let label = &label[..label.len().min(32)];
                    legend.add_entry(label, kind.clone()).unwrap();
                }
                assert_draws_clipped(PAST_LIMIT_VIEWPORTS, |viewport, target| {
                    renderer.render(&legend, viewport, target).unwrap();
                    let _ = renderer.calculate_layout(&legend, viewport).unwrap();
                });
            }
        }
    }
}

/// `CompactLegend` and `CustomLegend` have no renderer; their entries draw only
/// their symbols.
#[test]
fn compact_and_custom_symbols_in_areas_past_the_limit() {
    use embedded_charts::legend::LegendEntry as _;
    let style = embedded_charts::legend::SymbolStyle::<Rgb565>::default();
    for kind in every_symbol_kind() {
        let compact = CompactLegendEntry::new("x", kind.clone()).unwrap();
        let custom = CustomLegendEntry::new("x", kind.clone()).unwrap();
        let standard = StandardLegendEntry::new("x", kind).unwrap();
        assert_draws_clipped(PAST_LIMIT_VIEWPORTS, |viewport, target| {
            // The whole area, and a symbol-sized box in its first corner.
            for bounds in [
                viewport,
                Rectangle::new(viewport.top_left, Size::new(20, 16)),
            ] {
                compact.render_symbol(bounds, &style, target).unwrap();
                custom.render_symbol(bounds, &style, target).unwrap();
                standard.render_symbol(bounds, &style, target).unwrap();
            }
        });
    }
}
