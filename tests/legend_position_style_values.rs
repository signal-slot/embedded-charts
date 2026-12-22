//! The documented values of legend placement and of the legend style presets.
//!
//! Placement results follow from the meaning of the positions, alignments and
//! margins. The preset numbers are different: they are only the present choice
//! of each preset. A deliberate change of a preset should update them here.

use embedded_charts::legend::style::{
    BackgroundStyle, Margins, Padding, SpacingStyle, SymbolQuality, SymbolStyle, TextStyle,
};
use embedded_charts::legend::{
    LegendAlignment, LegendMargins, LegendPosition, LegendStyle, PositionCalculator,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const LEGEND: Size = Size::new(60, 40);

fn rect(x: i32, y: i32, w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(w, h))
}

/// A 200x150 chart at the origin with the default margins of 8.
fn calculator() -> PositionCalculator {
    PositionCalculator::new(rect(0, 0, 200, 150), rect(20, 20, 160, 110))
}

/// A chart away from the origin with a different margin on every side.
fn aligned(alignment: LegendAlignment) -> PositionCalculator {
    PositionCalculator::new(rect(10, 20, 200, 150), rect(10, 20, 200, 150))
        .with_margins(LegendMargins::new(1, 2, 3, 4))
        .with_alignment(alignment)
}

fn legend_top_left(alignment: LegendAlignment, position: LegendPosition) -> Point {
    aligned(alignment)
        .calculate_legend_rect(position, LEGEND)
        .unwrap()
        .top_left
}

#[test]
fn top_legend_pushes_the_plot_area_down_by_its_height_and_margins() {
    let plot = calculator()
        .calculate_adjusted_plot_area(LegendPosition::Top, LEGEND)
        .unwrap();
    assert_eq!(plot, rect(20, 76, 160, 54));
}

#[test]
fn left_legend_pushes_the_plot_area_right_by_its_width_and_margins() {
    let plot = calculator()
        .calculate_adjusted_plot_area(LegendPosition::Left, LEGEND)
        .unwrap();
    assert_eq!(plot, rect(96, 20, 84, 110));
}

#[test]
fn a_custom_legend_fits_only_when_it_lies_inside_the_chart() {
    let fits = |x, y| {
        calculator()
            .validate_legend_fit(LegendPosition::Custom(Point::new(x, y)), LEGEND)
            .unwrap()
    };
    // Past the left, right, top and bottom edge.
    assert!(!fits(-1, 10));
    assert!(!fits(150, 10));
    assert!(!fits(10, -1));
    assert!(!fits(10, 120));
    // Inside, and touching the edges from inside.
    assert!(fits(10, 10));
    assert!(fits(0, 0));
    assert!(fits(140, 110));
}

#[test]
fn a_top_legend_can_be_centred_or_right_aligned() {
    let top_left = |alignment| legend_top_left(alignment, LegendPosition::Top);
    assert_eq!(top_left(LegendAlignment::Center), Point::new(80, 21));
    assert_eq!(top_left(LegendAlignment::End), Point::new(148, 21));
}

#[test]
fn a_left_legend_can_be_centred_or_bottom_aligned() {
    let top_left = |alignment| legend_top_left(alignment, LegendPosition::Left);
    assert_eq!(top_left(LegendAlignment::Center), Point::new(14, 75));
    assert_eq!(top_left(LegendAlignment::End), Point::new(14, 127));
}

#[test]
fn each_legend_margin_setter_changes_its_own_side() {
    let margins = LegendMargins::all(0)
        .with_top(1)
        .with_right(2)
        .with_bottom(3)
        .with_left(4);
    assert_eq!(margins, LegendMargins::new(1, 2, 3, 4));
}

#[test]
fn legend_style_presets_use_their_own_spacing() {
    // Present choice of each preset.
    let symbol_width = |style: LegendStyle<Rgb565>| style.spacing.symbol_width;
    assert_eq!(symbol_width(LegendStyle::minimal()), 12);
    assert_eq!(symbol_width(LegendStyle::professional()), 24);
    assert_eq!(symbol_width(LegendStyle::compact()), 16);
}

#[test]
fn text_presets_have_their_own_sizes() {
    // Present choice of each preset:
    // (font_size, line_height, char_width, max_text_width).
    let sizes = |t: TextStyle<Rgb565>| (t.font_size, t.line_height, t.char_width, t.max_text_width);
    assert_eq!(sizes(TextStyle::minimal()), (8, 10, 4, 60));
    assert_eq!(sizes(TextStyle::professional()), (14, 18, 7, 150));
    assert_eq!(sizes(TextStyle::compact()), (10, 12, 5, 80));
}

#[test]
fn symbol_presets_have_their_own_size_border_and_quality() {
    // Present choice of each preset: (size, border_width, quality).
    let values = |s: SymbolStyle<Rgb565>| (s.size, s.border_width, s.quality);
    assert_eq!(values(SymbolStyle::minimal()), (8, 0, SymbolQuality::Fast));
    assert_eq!(
        values(SymbolStyle::professional()),
        (20, 2, SymbolQuality::High)
    );
    assert_eq!(
        values(SymbolStyle::compact()),
        (12, 1, SymbolQuality::Standard)
    );
}

#[test]
fn professional_background_is_a_filled_rounded_box_with_a_border() {
    // The numbers and the white fill are the present choice of the preset.
    let background = BackgroundStyle::<Rgb565>::professional();
    assert_eq!(background.color, Some(Rgb565::WHITE));
    assert_eq!(background.border_width, 1);
    assert_eq!(background.corner_radius, 4);
    assert_eq!(background.opacity, 240);
}

#[test]
fn spacing_presets_have_their_own_gaps_padding_and_margins() {
    // Present choice of each preset:
    // (symbol_width, symbol_text_gap, entry_spacing, padding, margins).
    let values = |s: SpacingStyle| {
        (
            s.symbol_width,
            s.symbol_text_gap,
            s.entry_spacing,
            s.padding,
            s.margins,
        )
    };
    assert_eq!(
        values(SpacingStyle::minimal()),
        (12, 4, 2, Padding::all(2), Margins::all(1))
    );
    assert_eq!(
        values(SpacingStyle::professional()),
        (24, 12, 8, Padding::all(12), Margins::all(8))
    );
    assert_eq!(
        values(SpacingStyle::compact()),
        (16, 6, 3, Padding::all(4), Margins::all(2))
    );
}

#[test]
fn background_setters_keep_the_given_values() {
    let background = BackgroundStyle::<Rgb565>::new()
        .with_color(Some(Rgb565::RED))
        .with_border_color(Some(Rgb565::GREEN))
        .with_border_width(3)
        .with_corner_radius(5)
        .with_opacity(7);
    assert_eq!(background.color, Some(Rgb565::RED));
    assert_eq!(background.border_color, Some(Rgb565::GREEN));
    assert_eq!(background.border_width, 3);
    assert_eq!(background.corner_radius, 5);
    assert_eq!(background.opacity, 7);
}

#[test]
fn spacing_setters_keep_the_given_values() {
    let spacing = SpacingStyle::new()
        .with_symbol_text_gap(3)
        .with_entry_spacing(5)
        .with_padding(Padding::all(1))
        .with_margins(Margins::all(9));
    assert_eq!(spacing.symbol_text_gap, 3);
    assert_eq!(spacing.entry_spacing, 5);
    assert_eq!(spacing.padding, Padding::all(1));
    assert_eq!(spacing.margins, Margins::all(9));
}
