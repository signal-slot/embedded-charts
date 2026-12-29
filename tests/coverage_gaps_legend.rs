//! Legend style setters and the documented label and entry limits.

use embedded_charts::error::ChartError;
use embedded_charts::legend::types::{
    CompactLegendEntry, CustomLegendEntry, MarkerShape, MarkerStyle, StandardLegendEntry,
};
use embedded_charts::legend::{
    style::{SymbolQuality, TextAlignment},
    CompactLegend, CustomLegend, DefaultLegend, DefaultLegendEntry, Legend, LegendEntry,
    LegendEntryType, LegendPosition, LegendStyle, SpacingStyle, StandardLegend, SymbolStyle,
    TextStyle,
};
use embedded_graphics::pixelcolor::{Rgb565, RgbColor};

fn bar() -> LegendEntryType<Rgb565> {
    LegendEntryType::Bar {
        color: Rgb565::RED,
        border_color: None,
        border_width: 0,
    }
}

#[test]
fn marker_style_setters_replace_one_field_each() {
    let base = MarkerStyle::new(MarkerShape::Circle, Rgb565::RED, 3, false);
    let style = base
        .with_shape(MarkerShape::Diamond)
        .with_color(Rgb565::BLUE)
        .with_size(9)
        .with_filled(true);
    assert_eq!(style.shape, MarkerShape::Diamond);
    assert_eq!(style.color, Rgb565::BLUE);
    assert_eq!(style.size, 9);
    assert!(style.filled);
}

#[test]
fn text_style_setters_set_their_field() {
    let base = LegendStyle::<Rgb565>::default().text;
    let text: TextStyle<Rgb565> = base
        .with_line_height(31)
        .with_char_width(11)
        .with_max_text_width(123)
        .with_alignment(TextAlignment::Right);
    assert_eq!(text.line_height, 31);
    assert_eq!(text.char_width, 11);
    assert_eq!(text.max_text_width, 123);
    assert_eq!(text.alignment, TextAlignment::Right);
}

#[test]
fn symbol_style_setters_set_their_field() {
    let symbol: SymbolStyle<Rgb565> = LegendStyle::<Rgb565>::default()
        .symbol
        .with_size(21)
        .with_border_width(4)
        .with_default_color(Rgb565::GREEN)
        .with_quality(SymbolQuality::High);
    assert_eq!(symbol.size, 21);
    assert_eq!(symbol.border_width, 4);
    assert_eq!(symbol.default_color, Rgb565::GREEN);
    assert_eq!(symbol.quality, SymbolQuality::High);
}

#[test]
fn legend_style_takes_a_symbol_and_a_spacing_style() {
    let base = LegendStyle::<Rgb565>::default();
    let symbol = base.symbol.clone().with_size(33);
    let spacing: SpacingStyle = base.spacing.clone().with_entry_spacing(17);
    let style = base.with_symbol(symbol).with_spacing(spacing);
    assert_eq!(style.symbol.size, 33);
    assert_eq!(style.spacing.entry_spacing, 17);
}

#[test]
fn compact_entry_visibility() {
    let entry = CompactLegendEntry::new("a", bar()).unwrap();
    assert!(entry.visible);
    assert!(!entry.clone().with_visible(false).visible);
    assert!(entry.with_visible(false).with_visible(true).visible);
}

/// "A longer label is refused, not truncated. The entry keeps its old label."
fn refuses_long_labels<E: LegendEntry<Rgb565>>(mut entry: E, limit: usize) {
    let fits = "x".repeat(limit);
    let long = "x".repeat(limit + 1);
    assert_eq!(
        entry.set_label(&long),
        Err(ChartError::InvalidConfiguration),
        "limit {limit}"
    );
    assert_eq!(entry.label(), "old");
    entry.set_label(&fits).unwrap();
    assert_eq!(entry.label(), fits);
}

#[test]
fn set_label_refuses_a_long_label_and_keeps_the_old_one() {
    refuses_long_labels(DefaultLegendEntry::new("old", bar()).unwrap(), 32);
    refuses_long_labels(StandardLegendEntry::new("old", bar()).unwrap(), 64);
    refuses_long_labels(CompactLegendEntry::new("old", bar()).unwrap(), 16);
    refuses_long_labels(CustomLegendEntry::new("old", bar()).unwrap(), 32);
}

#[test]
fn default_entry_refuses_a_long_label() {
    assert!(DefaultLegendEntry::new(&"x".repeat(32), bar()).is_ok());
    assert!(matches!(
        DefaultLegendEntry::new(&"x".repeat(33), bar()),
        Err(ChartError::InvalidConfiguration)
    ));
}

/// The legend holds `limit` entries; the next is refused and dropped.
fn refuses_one_more<L: Legend<Rgb565>>(mut legend: L, limit: usize, entry: L::Entry)
where
    L::Entry: Clone,
{
    for _ in 0..limit {
        legend.add_entry(entry.clone()).unwrap();
    }
    assert_eq!(
        legend.add_entry(entry),
        Err(ChartError::InvalidConfiguration),
        "limit {limit}"
    );
    assert_eq!(legend.entries().len(), limit);
}

#[test]
fn a_full_legend_refuses_another_entry() {
    let at = LegendPosition::Top;
    refuses_one_more(
        DefaultLegend::<Rgb565>::new(at),
        8,
        DefaultLegendEntry::new("e", bar()).unwrap(),
    );
    refuses_one_more(
        CompactLegend::<Rgb565>::new(at),
        8,
        CompactLegendEntry::new("e", bar()).unwrap(),
    );
    refuses_one_more(
        CustomLegend::<Rgb565>::new(at),
        12,
        CustomLegendEntry::new("e", bar()).unwrap(),
    );
    refuses_one_more(
        StandardLegend::<Rgb565>::new(at),
        16,
        StandardLegendEntry::new("e", bar()).unwrap(),
    );
}
