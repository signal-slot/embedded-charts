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
