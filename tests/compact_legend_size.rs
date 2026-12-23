//! `calculate_size` of `CompactLegend` and `CustomLegend` counts the visible
//! entries and their labels, not a fixed guess per entry.

use embedded_charts::legend::{
    types::{CompactLegendEntry, CustomLayoutParams, CustomLegendEntry},
    CompactLegend, CustomLegend, Legend, LegendEntry, LegendEntryType, LegendOrientation,
    LegendPosition, LegendStyle,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

const ORIENTATIONS: [LegendOrientation; 2] =
    [LegendOrientation::Vertical, LegendOrientation::Horizontal];

/// One character, the longest ASCII label and non-ASCII labels of a
/// `CompactLegendEntry` (16 bytes).
const COMPACT_LABELS: [&str; 4] = ["a", "abcdefghijklmnop", "éàüöéàüö", "温度湿度気"];
/// The same for a `CustomLegendEntry` (32 bytes).
const CUSTOM_LABELS: [&str; 4] = [
    "a",
    "abcdefghijklmnopqrstuvwxyz012345",
    "éàüöéàüöéàüöéàüö",
    "温度湿度気圧風向風速",
];

fn bar() -> LegendEntryType<Rgb565> {
    LegendEntryType::Bar {
        color: Rgb565::RED,
        border_color: None,
        border_width: 0,
    }
}

/// A compact legend of the given `(label, visible)` entries.
fn compact(o: LegendOrientation, entries: &[(&str, bool)]) -> CompactLegend<Rgb565> {
    let mut legend = CompactLegend::new(LegendPosition::Right);
    Legend::set_orientation(&mut legend, o);
    for &(label, visible) in entries {
        let entry = CompactLegendEntry::new(label, bar()).unwrap();
        legend.add_entry(entry.with_visible(visible)).unwrap();
    }
    legend
}

fn custom(o: LegendOrientation, entries: &[(&str, bool)]) -> CustomLegend<Rgb565> {
    let mut legend = CustomLegend::new(LegendPosition::Right);
    Legend::set_orientation(&mut legend, o);
    for &(label, visible) in entries {
        let mut entry = CustomLegendEntry::new(label, bar()).unwrap();
        entry.set_visible(visible);
        legend.add_entry(entry).unwrap();
    }
    legend
}

/// The visible entries stacked with `gap` between them.
fn stacked(o: LegendOrientation, sizes: &[Size], gap: u32) -> Size {
    let gaps = gap * (sizes.len() as u32).saturating_sub(1);
    let max = |f: fn(&Size) -> u32| sizes.iter().map(f).max().unwrap_or(0);
    let sum = |f: fn(&Size) -> u32| sizes.iter().map(f).sum::<u32>();
    if sizes.is_empty() {
        return Size::zero();
    }
    match o {
        LegendOrientation::Horizontal => Size::new(sum(|s| s.width) + gaps, max(|s| s.height)),
        _ => Size::new(max(|s| s.width), sum(|s| s.height) + gaps),
    }
}

/// Checks `legend` against the sizes its visible entries report for `style`.
fn check<L: Legend<Rgb565>>(legend: &L, style: &LegendStyle<Rgb565>, gap: u32, what: &str) {
    let sizes: Vec<Size> = legend
        .entries()
        .iter()
        .filter(|e| e.is_visible())
        .map(|e| e.calculate_size(style))
        .collect();
    let size = legend.calculate_size();
    for entry in &sizes {
        assert!(size.width >= entry.width, "{what}: narrower than an entry");
        assert!(size.height >= entry.height, "{what}: lower than an entry");
    }
    assert_eq!(size, stacked(legend.orientation(), &sizes, gap), "{what}");
}

/// Empty, fully hidden, partly hidden and single-label cases of `labels`.
fn cases<'a>(labels: &[&'a str; 4]) -> Vec<Vec<(&'a str, bool)>> {
    let mut cases = vec![
        vec![],
        vec![(labels[0], false)],
        labels.iter().map(|&l| (l, false)).collect(),
        labels.iter().map(|&l| (l, true)).collect(),
        // The longest label is hidden: it must not widen the legend.
        vec![(labels[0], true), (labels[1], false), (labels[2], true)],
        vec![(labels[1], false), (labels[0], true)],
    ];
    cases.extend(labels.iter().map(|&l| vec![(l, true)]));
    cases
}

#[test]
fn compact_legend_size_follows_its_visible_entries() {
    let style = LegendStyle::<Rgb565>::compact();
    for o in ORIENTATIONS {
        for case in cases(&COMPACT_LABELS) {
            let legend = compact(o, &case);
            let what = format!("compact {o:?} {case:?}");
            check(&legend, &style, style.spacing.entry_spacing, &what);
        }
    }
}

#[test]
fn custom_legend_size_follows_its_visible_entries() {
    let style = LegendStyle::<Rgb565>::new();
    let gap = CustomLayoutParams::default().entry_spacing;
    for o in ORIENTATIONS {
        for case in cases(&CUSTOM_LABELS) {
            let legend = custom(o, &case);
            let what = format!("custom {o:?} {case:?}");
            check(&legend, &style, gap, &what);
        }
    }
}

#[test]
fn empty_and_fully_hidden_legends_have_no_size() {
    for o in ORIENTATIONS {
        for case in [&[][..], &[("a", false)][..]] {
            assert_eq!(compact(o, case).calculate_size(), Size::zero(), "{o:?}");
            assert_eq!(custom(o, case).calculate_size(), Size::zero(), "{o:?}");
        }
    }
}

/// `set_style` changes the entry sizes and, for the compact legend only, the
/// gap. The custom legend takes its gap from the layout parameters.
#[test]
fn style_and_layout_parameters_reach_the_size() {
    let entries = [("ab", true), ("abcd", true)];
    let mut style = LegendStyle::<Rgb565>::compact();
    style.text.char_width = 10;
    style.text.line_height = 30;
    style.spacing.entry_spacing = 7;
    for o in ORIENTATIONS {
        let mut legend = compact(o, &entries);
        legend.set_style(style.clone());
        check(&legend, &style, 7, "compact restyled");

        let mut legend = custom(o, &entries);
        legend.set_style(style.clone());
        let gap = CustomLayoutParams::default().entry_spacing;
        check(&legend, &style, gap, "custom restyled");
        legend.set_layout_params(CustomLayoutParams::default().with_entry_spacing(11));
        check(&legend, &style, 11, "custom spaced");
    }
}

/// A `symbol_size` wider than the style's symbol area or taller than its line
/// makes every entry that much larger.
#[test]
fn custom_symbol_size_enlarges_the_entries() {
    let style = LegendStyle::<Rgb565>::new();
    let entry = CustomLegendEntry::new("ab", bar()).unwrap();
    let plain = entry.calculate_size(&style);
    let size = 50;
    let enlarged = Size::new(plain.width + size - style.spacing.symbol_width, size);
    for o in ORIENTATIONS {
        let mut legend = custom(o, &[("ab", true), ("ab", true)]);
        legend.set_layout_params(CustomLayoutParams::default().with_symbol_size(size));
        assert_eq!(
            legend.calculate_size(),
            stacked(o, &[enlarged, enlarged], 8),
            "{o:?}"
        );
    }
}

#[test]
fn huge_style_values_saturate() {
    let mut style = LegendStyle::<Rgb565>::new();
    style.text.char_width = u32::MAX;
    style.text.line_height = u32::MAX;
    style.spacing.symbol_width = u32::MAX;
    style.spacing.entry_spacing = u32::MAX;
    let params = CustomLayoutParams::default()
        .with_entry_spacing(u32::MAX)
        .with_symbol_size(u32::MAX);
    let entries = [("ab", true), ("cd", true)];
    for o in ORIENTATIONS {
        let mut c = compact(o, &entries);
        c.set_style(style.clone());
        let mut cu = custom(o, &entries);
        cu.set_style(style.clone());
        cu.set_layout_params(params.clone());
        for size in [c.calculate_size(), cu.calculate_size()] {
            assert_eq!(size, Size::new(u32::MAX, u32::MAX), "{o:?}");
        }
    }
}
