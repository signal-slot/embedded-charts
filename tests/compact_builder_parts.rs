//! `CompactLegendBuilder::build` moves its entries into the legend as a whole.
//! The result must be the legend that `CompactLegend::new`, `set_orientation`,
//! `set_style` and `add_entry` make.

use embedded_charts::error::ChartError;
use embedded_charts::legend::types::{CompactLegendEntry, SymbolShape};
use embedded_charts::legend::{
    CompactLegend, CompactLegendBuilder, Legend, LegendBuilder, LegendEntryType, LegendOrientation,
    LegendPosition, LegendStyle,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

const LABELS: [&str; 8] = ["a", "bb", "North", "East", "South", "West", "éééééééé", "h"];
const COLORS: [Rgb565; 8] = [
    Rgb565::RED,
    Rgb565::GREEN,
    Rgb565::BLUE,
    Rgb565::YELLOW,
    Rgb565::CYAN,
    Rgb565::MAGENTA,
    Rgb565::WHITE,
    Rgb565::BLACK,
];
const POSITION: LegendPosition = LegendPosition::BottomLeft;

fn entry(label: &str, color: Rgb565) -> CompactLegendEntry<Rgb565> {
    let entry_type = LegendEntryType::Custom {
        color,
        shape: SymbolShape::Circle,
        size: 8,
    };
    CompactLegendEntry::new(label, entry_type).unwrap()
}

fn builder(count: usize, orientation: LegendOrientation) -> CompactLegendBuilder<Rgb565> {
    let mut builder = CompactLegendBuilder::new()
        .position(POSITION)
        .orientation(orientation);
    for (label, color) in LABELS.iter().zip(COLORS).take(count) {
        builder = builder.add_simple_entry(label, color).unwrap();
    }
    builder
}

fn by_hand(count: usize, orientation: LegendOrientation) -> CompactLegend<Rgb565> {
    let mut legend = CompactLegend::new(POSITION);
    legend.set_orientation(orientation);
    legend.set_style(LegendStyle::compact());
    for (label, color) in LABELS.iter().zip(COLORS).take(count) {
        legend.add_entry(entry(label, color)).unwrap();
    }
    legend
}

#[test]
fn built_legend_equals_the_one_filled_by_hand() {
    for orientation in [LegendOrientation::Vertical, LegendOrientation::Horizontal] {
        for count in [0, 3, 8] {
            let built = builder(count, orientation).build().unwrap();
            let expected = by_hand(count, orientation);

            assert_eq!(built.position(), POSITION);
            assert_eq!(built.orientation(), orientation);
            assert_eq!(built.entries().len(), count);
            for (entry, label) in built.entries().iter().zip(LABELS) {
                assert_eq!(entry.label.as_str(), label);
            }
            assert_eq!(built.calculate_size(), expected.calculate_size());
            // The style has no getter; `Debug` shows every field, the entries
            // in their order included.
            assert_eq!(format!("{built:?}"), format!("{expected:?}"));
        }
    }
}

#[test]
fn a_ninth_entry_is_still_refused() {
    let orientation = LegendOrientation::Vertical;
    assert!(matches!(
        builder(8, orientation).add_simple_entry("i", Rgb565::RED),
        Err(ChartError::InvalidConfiguration)
    ));

    let mut built = builder(8, orientation).build().unwrap();
    let mut expected = by_hand(8, orientation);
    for legend in [&mut built, &mut expected] {
        assert!(matches!(
            legend.add_entry(entry("i", Rgb565::RED)),
            Err(ChartError::InvalidConfiguration)
        ));
        assert_eq!(legend.entries().len(), 8);
    }
    assert_eq!(format!("{built:?}"), format!("{expected:?}"));
}
