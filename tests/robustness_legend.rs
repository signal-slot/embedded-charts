//! Robustness properties for legends (`src/legend/**`): no panic and no
//! overflow for adversarial entry counts, labels, styles and areas.
#![cfg(feature = "line")]
#![allow(dead_code)]

mod robustness_support;

use embedded_charts::legend::{
    position::{LegendAlignment, LegendMargins, PositionCalculator},
    traits::{LegendRenderer, StandardLegendRenderer},
    types::{CompactLegendEntry, CustomLegendEntry, LegendEntryType, StandardLegendEntry},
    CompactLegend, CustomLegend, Legend, LegendEntry, LegendOrientation, LegendPosition,
    LegendStyle, StandardLegend,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use robustness_support::*;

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
