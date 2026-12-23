//! A vertical `DefaultLegend` is as wide as its longest visible entry, not as
//! `TextStyle::max_text_width`.

use embedded_charts::legend::types::StandardLegendEntry;
use embedded_charts::legend::{
    DefaultLegend, DefaultLegendEntry, DefaultLegendRenderer, Legend, LegendEntry, LegendEntryType,
    LegendOrientation, LegendPosition, LegendRenderer, LegendStyle, StandardLegend,
};
use embedded_graphics::{
    mock_display::MockDisplay, pixelcolor::Rgb565, prelude::*, primitives::Rectangle,
};

/// 32 bytes, the longest label an entry holds.
const FULL: &str = "abcdefghijklmnopqrstuvwxyz012345";

const LABEL_SETS: &[&[&str]] = &[
    &["Temp", "Hum"],
    &["Temp"],
    &[""],
    &["a", "Humidity", "Temp"],
    &["ééé", "€€€€€"],
    &[FULL],
    &["Hum", FULL],
];

fn bar() -> LegendEntryType<Rgb565> {
    LegendEntryType::Bar {
        color: Rgb565::RED,
        border_color: None,
        border_width: 0,
    }
}

fn legend(labels: &[&str]) -> DefaultLegend<Rgb565> {
    let mut legend = DefaultLegend::new(LegendPosition::TopLeft);
    for label in labels {
        legend.add_entry(label, bar()).unwrap();
    }
    legend
}

fn standard(labels: &[&str], style: LegendStyle<Rgb565>) -> StandardLegend<Rgb565> {
    let mut legend = StandardLegend::new(LegendPosition::TopLeft);
    legend.set_style(style);
    for label in labels {
        legend
            .add_entry(StandardLegendEntry::new(label, bar()).unwrap())
            .unwrap();
    }
    legend
}

#[test]
fn reproduction_two_short_labels() {
    assert_eq!(legend(&["Temp", "Hum"]).calculate_size(), Size::new(52, 36));
}

#[test]
fn width_follows_the_longest_label() {
    // Symbol 20, gap 8, 6 px per character.
    let cases: &[(&[&str], u32)] = &[
        (&["Temp"], 52),
        (&["a", "Humidity", "Temp"], 76),
        (&[""], 28),
        (&["ééé", "€€€€€"], 58),
        (&[FULL], 220),
        (&["Hum", FULL], 220),
    ];
    for &(labels, width) in cases {
        let legend = legend(labels);
        assert_eq!(legend.calculate_size().width, width, "{labels:?}");
        assert_eq!(Legend::calculate_size(&legend).width, width, "{labels:?}");
    }
}

#[test]
fn a_hidden_longest_entry_does_not_count() {
    let mut legend = legend(&["Temp", "Hum"]);
    let hidden = DefaultLegendEntry::new(FULL, bar())
        .unwrap()
        .with_visible(false);
    Legend::add_entry(&mut legend, hidden).unwrap();
    assert_eq!(legend.calculate_size(), Size::new(52, 36));
}

#[test]
fn max_text_width_does_not_change_the_width() {
    for max_text_width in [0, 10, 120, u32::MAX] {
        let mut style = LegendStyle::<Rgb565>::new();
        style.text.max_text_width = max_text_width;
        let mut legend = legend(&["Temp", FULL]);
        legend.set_style(style);
        assert_eq!(legend.calculate_size().width, 220, "{max_text_width}");
    }
}

#[test]
fn same_size_as_standard_legend() {
    for style in [LegendStyle::new(), LegendStyle::professional()] {
        for &labels in LABEL_SETS {
            let mut legend = legend(labels);
            legend.set_style(style.clone());
            assert_eq!(
                legend.calculate_size(),
                standard(labels, style.clone()).calculate_size(),
                "{labels:?}"
            );
        }
    }
}

#[test]
fn huge_spacing_and_char_width_saturate() {
    let mut style = LegendStyle::<Rgb565>::new();
    style.spacing.symbol_width = u32::MAX;
    style.text.char_width = u32::MAX;
    let mut legend = legend(&["Temp"]);
    legend.set_style(style);
    assert_eq!(legend.calculate_size().width, u32::MAX);
}

/// Renders into a box of the calculated size and returns the display.
fn draw(legend: &DefaultLegend<Rgb565>, size: Size) -> MockDisplay<Rgb565> {
    let mut display = MockDisplay::new();
    display.set_allow_overdraw(true);
    display.set_allow_out_of_bounds_drawing(true);
    DefaultLegendRenderer::new()
        .render(legend, Rectangle::new(Point::zero(), size), &mut display)
        .unwrap();
    display
}

/// The first column after the last one holding a pixel that `wanted` accepts.
fn right_end(display: &MockDisplay<Rgb565>, wanted: impl Fn(Rgb565) -> bool) -> u32 {
    let area = display.bounding_box();
    area.points()
        .filter(|&p| display.get_pixel(p).is_some_and(&wanted))
        .map(|p| p.x as u32 + 1)
        .max()
        .unwrap_or(0)
}

#[test]
fn background_ends_where_the_size_says() {
    // The mock display is 64 x 64, which holds labels of up to 6 characters.
    for labels in [&["Temp", "Hum"][..], &["ééé", "€€€€€"], &["a"]] {
        let mut style = LegendStyle::<Rgb565>::new();
        style.background.color = Some(Rgb565::WHITE);
        let mut legend = legend(labels);
        legend.set_style(style);
        let size = legend.calculate_size();
        let display = draw(&legend, size);
        assert_eq!(right_end(&display, |_| true), size.width, "{labels:?}");
        // The symbols and the text end inside it, less than one cell away.
        let ink = right_end(&display, |c| c != Rgb565::WHITE);
        assert!(
            ink <= size.width && ink + 9 > size.width,
            "{labels:?}: ink ends at {ink}, box at {}",
            size.width
        );
    }
}

/// The renderer starts labels at 25 px with a 6 px font whatever the style says,
/// so the size of a narrow style must still hold them.
#[test]
fn size_covers_the_labels_of_narrow_styles() {
    for style in [LegendStyle::compact(), LegendStyle::minimal()] {
        let mut legend = legend(&["Temp", "WWWWWW"]);
        legend.set_style(style);
        let size = legend.calculate_size();
        // Rendered into a wider box, so that nothing depends on the size.
        let display = draw(&legend, Size::new(64, size.height));
        let ink = right_end(&display, |c| c == Rgb565::BLACK);
        assert!(ink <= size.width, "ink ends at {ink}, size {size:?}");
    }
}

#[test]
fn horizontal_empty_and_hidden_sizes_are_unchanged() {
    let mut horizontal = legend(&["Temp", "Hum"]);
    horizontal.set_orientation(LegendOrientation::Horizontal);
    // 52 + 46 + entry spacing 4.
    assert_eq!(horizontal.calculate_size(), Size::new(102, 16));
    // A narrow style too: the entries side by side, without the floor that the
    // vertical width has.
    let compact = LegendStyle::compact();
    horizontal.set_style(compact.clone());
    let entries: u32 = Legend::entries(&horizontal)
        .iter()
        .map(|e| e.calculate_size(&compact).width)
        .sum();
    assert_eq!(
        horizontal.calculate_size(),
        Size::new(entries + compact.spacing.entry_spacing, 12)
    );

    for orientation in [LegendOrientation::Vertical, LegendOrientation::Horizontal] {
        let mut empty = legend(&[]);
        empty.set_orientation(orientation);
        assert_eq!(empty.calculate_size(), Size::zero());

        let mut hidden = legend(&["Temp"]);
        hidden.set_orientation(orientation);
        Legend::entries_mut(&mut hidden)[0].visible = false;
        assert_eq!(hidden.calculate_size(), Size::zero());
    }
}
