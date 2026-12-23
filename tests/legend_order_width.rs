//! Removing a legend entry keeps the order of the others, and label widths
//! count characters rather than bytes.

use embedded_charts::error::ChartError;
use embedded_charts::legend::types::{CompactLegendEntry, CustomLegendEntry, StandardLegendEntry};
use embedded_charts::legend::{
    CompactLegend, CustomLegend, DefaultLegend, DefaultLegendEntry, Legend, LegendEntry,
    LegendEntryType, LegendOrientation, LegendPosition, LegendStyle, StandardLegend,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

fn bar() -> LegendEntryType<Rgb565> {
    LegendEntryType::Bar {
        color: Rgb565::RED,
        border_color: None,
        border_width: 0,
    }
}

/// (starting labels, index to remove, labels afterwards or `None` for an error)
type RemovalCase = (
    &'static [&'static str],
    usize,
    Option<&'static [&'static str]>,
);

const ABCD: &[&str] = &["a", "b", "c", "d"];

const REMOVAL_CASES: &[RemovalCase] = &[
    (ABCD, 0, Some(&["b", "c", "d"])),
    (ABCD, 1, Some(&["a", "c", "d"])),
    (ABCD, 2, Some(&["a", "b", "d"])),
    (ABCD, 3, Some(&["a", "b", "c"])),
    (&["a", "b", "c"], 0, Some(&["b", "c"])),
    (&["a"], 0, Some(&[])),
    (ABCD, 4, None),
    (ABCD, usize::MAX, None),
    (&[], 0, None),
];

fn check_removal<L>(new_legend: fn() -> L, new_entry: fn(&str) -> L::Entry)
where
    L: Legend<Rgb565>,
{
    for &(start, index, expected) in REMOVAL_CASES {
        let mut legend = new_legend();
        for label in start {
            legend.add_entry(new_entry(label)).unwrap();
        }
        let result = legend.remove_entry(index);
        let labels: Vec<&str> = legend.entries().iter().map(|e| e.label()).collect();
        match expected {
            Some(expected) => {
                assert_eq!(result, Ok(()), "remove {index} from {start:?}");
                assert_eq!(labels, expected, "remove {index} from {start:?}");
            }
            None => {
                assert_eq!(result, Err(ChartError::InvalidConfiguration));
                assert_eq!(labels, start, "remove {index} from {start:?}");
            }
        }
    }
}

#[test]
fn default_legend_removal_keeps_order() {
    check_removal(
        || DefaultLegend::new(LegendPosition::Right),
        |l| DefaultLegendEntry::new(l, bar()).unwrap(),
    );
}

#[test]
fn standard_legend_removal_keeps_order() {
    check_removal(
        || StandardLegend::new(LegendPosition::Right),
        |l| StandardLegendEntry::new(l, bar()).unwrap(),
    );
}

#[test]
fn compact_legend_removal_keeps_order() {
    check_removal(
        || CompactLegend::new(LegendPosition::Right),
        |l| CompactLegendEntry::new(l, bar()).unwrap(),
    );
}

#[test]
fn custom_legend_removal_keeps_order() {
    check_removal(
        || CustomLegend::new(LegendPosition::Right),
        |l| CustomLegendEntry::new(l, bar()).unwrap(),
    );
}

/// (label, number of characters). The non-ASCII ones use two and three bytes
/// per character and stay within the smallest label capacity (16 bytes).
const LABELS: &[(&str, u32)] = &[
    ("", 0),
    ("abc", 3),
    ("ééé", 3),
    ("€€€", 3),
    ("aé€", 3),
    ("ééééé", 5),
    ("€€€€€", 5),
    ("abcde", 5),
];

/// Symbol width plus gap of the default style, and its character width.
fn expected_width(chars: u32) -> u32 {
    let style: LegendStyle<Rgb565> = LegendStyle::default();
    style.spacing.symbol_width + style.spacing.symbol_text_gap + chars * style.text.char_width
}

fn check_entry_width<E: LegendEntry<Rgb565>>(new_entry: fn(&str) -> E) {
    let style: LegendStyle<Rgb565> = LegendStyle::default();
    for &(label, chars) in LABELS {
        assert_eq!(
            new_entry(label).calculate_size(&style),
            Size::new(expected_width(chars), style.text.line_height),
            "label {label:?}"
        );
    }
}

#[test]
fn default_entry_width_counts_characters() {
    assert_eq!(expected_width(3), 46);
    check_entry_width(|l| DefaultLegendEntry::new(l, bar()).unwrap());
}

#[test]
fn standard_entry_width_counts_characters() {
    check_entry_width(|l| StandardLegendEntry::new(l, bar()).unwrap());
}

#[test]
fn compact_entry_width_counts_characters() {
    check_entry_width(|l| CompactLegendEntry::new(l, bar()).unwrap());
}

#[test]
fn custom_entry_width_counts_characters() {
    check_entry_width(|l| CustomLegendEntry::new(l, bar()).unwrap());
}

#[test]
fn horizontal_default_legend_width_counts_characters() {
    let style: LegendStyle<Rgb565> = LegendStyle::default();
    for &(label, chars) in LABELS {
        let mut legend = DefaultLegend::<Rgb565>::new(LegendPosition::Top);
        legend.set_orientation(LegendOrientation::Horizontal);
        legend.add_entry(label, bar()).unwrap();
        legend.add_entry(label, bar()).unwrap();
        assert_eq!(
            legend.calculate_size(),
            Size::new(
                2 * expected_width(chars) + style.spacing.entry_spacing,
                style.text.line_height
            ),
            "label {label:?}"
        );
    }
}

/// A vertical legend reserves `max_text_width`, so the labels do not matter.
#[test]
fn vertical_default_legend_width_does_not_depend_on_labels() {
    let style: LegendStyle<Rgb565> = LegendStyle::default();
    let width =
        style.spacing.symbol_width + style.spacing.symbol_text_gap + style.text.max_text_width;
    for &(label, _) in LABELS {
        let mut legend = DefaultLegend::<Rgb565>::new(LegendPosition::Right);
        legend.add_entry(label, bar()).unwrap();
        assert_eq!(legend.calculate_size().width, width, "label {label:?}");
    }
}
