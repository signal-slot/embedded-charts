//! Removing a legend entry keeps the order of the others.

use embedded_charts::error::ChartError;
use embedded_charts::legend::types::{CompactLegendEntry, CustomLegendEntry, StandardLegendEntry};
use embedded_charts::legend::{
    CompactLegend, CustomLegend, DefaultLegend, DefaultLegendEntry, Legend, LegendEntry,
    LegendEntryType, LegendPosition, StandardLegend,
};
use embedded_graphics::pixelcolor::{Rgb565, RgbColor};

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
