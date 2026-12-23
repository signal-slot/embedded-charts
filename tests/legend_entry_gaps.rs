//! Legend entries, containers and symbols: results that no other test looked at.

use embedded_charts::legend::{
    types::{
        CompactLegend, CompactLegendEntry, CustomLayoutParams, CustomLegend, CustomLegendEntry,
        MarkerShape, MarkerStyle, StandardLegend, StandardLegendEntry, SymbolShape,
    },
    DefaultLegend, DefaultLegendEntry, DefaultLegendRenderer, Legend, LegendEntry, LegendEntryType,
    LegendOrientation, LegendPosition, LegendRenderer, LegendStyle, StandardLegendRenderer,
    SymbolStyle,
};
use embedded_charts::style::LinePattern;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const FILL: Rgb565 = Rgb565::RED;
const MARK: Rgb565 = Rgb565::GREEN;
const BACK: Rgb565 = Rgb565::BLUE;

/// Records the draw calls without rasterising areas, so huge ones are cheap.
#[derive(Default)]
struct Calls {
    solid: Vec<(Rectangle, Rgb565)>,
    pixels: usize,
}

impl OriginDimensions for Calls {
    fn size(&self) -> Size {
        Size::new(320, 240)
    }
}

impl DrawTarget for Calls {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        self.pixels += pixels.into_iter().count();
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.solid.push((*area, color));
        Ok(())
    }
}

fn rect(x: i32, y: i32, w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(w, h))
}

fn bar() -> LegendEntryType<Rgb565> {
    LegendEntryType::Bar {
        color: FILL,
        border_color: None,
        border_width: 0,
    }
}

fn pie() -> LegendEntryType<Rgb565> {
    LegendEntryType::Pie {
        color: FILL,
        border_color: None,
        border_width: 0,
    }
}

fn custom(shape: SymbolShape, size: u32) -> LegendEntryType<Rgb565> {
    LegendEntryType::Custom {
        color: FILL,
        shape,
        size,
    }
}

fn line(pattern: LinePattern, marker: Option<MarkerStyle<Rgb565>>) -> LegendEntryType<Rgb565> {
    LegendEntryType::Line {
        color: FILL,
        width: 1,
        pattern,
        marker,
    }
}

fn draw(ty: LegendEntryType<Rgb565>, bounds: Rectangle) -> Calls {
    let mut calls = Calls::default();
    DefaultLegendEntry::new("x", ty)
        .unwrap()
        .render_symbol(bounds, &SymbolStyle::default(), &mut calls)
        .unwrap();
    calls
}

// ---- entries -------------------------------------------------------------

fn check_entry<E: LegendEntry<Rgb565>>(mut entry: E) {
    assert!(entry.is_visible());
    entry.set_visible(false);
    assert!(!entry.is_visible());
    entry.set_visible(true);
    assert!(entry.is_visible());

    entry.set_label("new").unwrap();
    assert_eq!(entry.label(), "new");

    entry.set_entry_type(pie());
    assert!(matches!(entry.entry_type(), LegendEntryType::Pie { .. }));
}

#[test]
fn every_entry_type_keeps_what_is_set() {
    check_entry(DefaultLegendEntry::new("old", bar()).unwrap());
    check_entry(StandardLegendEntry::new("old", bar()).unwrap());
    check_entry(CompactLegendEntry::new("old", bar()).unwrap());
    check_entry(CustomLegendEntry::new("old", bar()).unwrap());
}

// ---- containers ----------------------------------------------------------

/// Every `Legend` method of a container that holds nothing yet.
fn check_container<L: Legend<Rgb565>>(mut legend: L, new_entry: fn() -> L::Entry) {
    assert_eq!(legend.position(), LegendPosition::BottomLeft);
    legend.set_position(LegendPosition::Top);
    assert_eq!(legend.position(), LegendPosition::Top);

    assert_eq!(legend.orientation(), LegendOrientation::Vertical);
    legend.set_orientation(LegendOrientation::Horizontal);
    assert_eq!(legend.orientation(), LegendOrientation::Horizontal);

    legend.add_entry(new_entry()).unwrap();
    legend.add_entry(new_entry()).unwrap();
    assert_eq!(legend.entries().len(), 2);
    legend.entries_mut()[1].set_visible(false);
    assert_eq!(legend.visible_entry_count(), 1);
    legend.clear_entries();
    assert!(legend.is_empty());
}

#[test]
fn every_container_keeps_what_is_set() {
    let at = LegendPosition::BottomLeft;
    check_container(DefaultLegend::<Rgb565>::new(at), || {
        DefaultLegendEntry::new("a", bar()).unwrap()
    });
    check_container(StandardLegend::<Rgb565>::new(at), || {
        StandardLegendEntry::new("a", bar()).unwrap()
    });
    check_container(CompactLegend::<Rgb565>::new(at), || {
        CompactLegendEntry::new("a", bar()).unwrap()
    });
    check_container(CustomLegend::<Rgb565>::new(at), || {
        CustomLegendEntry::new("a", bar()).unwrap()
    });
}

/// The inherent methods of `DefaultLegend`, which shadow the trait's.
#[test]
fn default_legend_accessors_report_what_is_set() {
    let mut legend = DefaultLegend::<Rgb565>::new(LegendPosition::BottomLeft);
    legend.add_entry("a", bar()).unwrap();
    legend.set_orientation(LegendOrientation::Horizontal);
    let mut style = LegendStyle::<Rgb565>::new();
    style.spacing.symbol_width = 33;
    legend.set_style(style);

    assert_eq!(legend.entries().len(), 1);
    assert_eq!(legend.entries()[0].label, "a");
    assert_eq!(legend.position(), LegendPosition::BottomLeft);
    assert_eq!(legend.orientation(), LegendOrientation::Horizontal);
    assert_eq!(legend.style().spacing.symbol_width, 33);
    assert_eq!(
        Legend::calculate_size(&legend),
        DefaultLegend::calculate_size(&legend)
    );
    assert_ne!(Legend::calculate_size(&legend), Size::zero());
}

#[test]
fn compact_and_custom_inherent_methods_take_effect() {
    let mut compact = CompactLegend::<Rgb565>::new(LegendPosition::Top);
    compact
        .add_entry(CompactLegendEntry::new("a", bar()).unwrap())
        .unwrap();
    assert_eq!(compact.entries().len(), 1);
    compact.set_orientation(LegendOrientation::Horizontal);
    assert_eq!(compact.orientation(), LegendOrientation::Horizontal);

    let mut own = CustomLegend::<Rgb565>::new(LegendPosition::Top);
    own.add_entry(CustomLegendEntry::new("a", bar()).unwrap())
        .unwrap();
    assert_eq!(own.entries().len(), 1);
    own.set_orientation(LegendOrientation::Horizontal);
    assert_eq!(own.orientation(), LegendOrientation::Horizontal);
}

/// Layout parameters change the size of a custom legend. Only the direction of
/// the change is checked, not the size itself.
#[test]
fn custom_layout_parameters_have_an_effect() {
    let size = |symbol, spacing, orientation| {
        let mut own = CustomLegend::<Rgb565>::new(LegendPosition::Top);
        for _ in 0..2 {
            own.add_entry(CustomLegendEntry::new("a", bar()).unwrap())
                .unwrap();
        }
        own.set_orientation(orientation);
        own.set_layout_params(
            CustomLayoutParams::default()
                .with_symbol_size(symbol)
                .with_entry_spacing(spacing),
        );
        Legend::calculate_size(&own)
    };
    for orientation in [LegendOrientation::Vertical, LegendOrientation::Horizontal] {
        let base = size(40, 2, orientation);
        let larger_symbol = size(50, 2, orientation);
        assert!(larger_symbol.width > base.width || larger_symbol.height > base.height);
        let wider_spacing = size(40, 20, orientation);
        assert!(wider_spacing.width > base.width || wider_spacing.height > base.height);
    }
}

#[test]
fn layout_parameter_setters_keep_the_other_values() {
    let params = CustomLayoutParams::default()
        .with_entry_spacing(1)
        .with_symbol_size(2)
        .with_text_offset(Point::new(3, 4))
        .with_auto_layout(false);
    assert_eq!(params.entry_spacing, 1);
    assert_eq!(params.symbol_size, 2);
    assert_eq!(params.text_offset, Point::new(3, 4));
    assert!(!params.auto_layout);
}

// ---- symbols -------------------------------------------------------------

/// A pattern is cut off where the line ends.
#[test]
fn a_dash_is_cut_off_at_the_right_end() {
    let calls = draw(line(LinePattern::Dashed, None), rect(0, 0, 10, 16));
    assert_eq!(
        calls.solid,
        [(rect(2, 8, 4, 1), FILL), (rect(8, 8, 1, 1), FILL)]
    );
}

#[test]
fn markers_below_five_pixels_are_the_square() {
    let marked = |shape, size| {
        let marker = MarkerStyle::new(shape, MARK, size, true);
        draw(line(LinePattern::Solid, Some(marker)), rect(0, 0, 20, 16)).solid
    };
    for size in 1..5 {
        for shape in [
            MarkerShape::Triangle,
            MarkerShape::Diamond,
            MarkerShape::Cross,
            MarkerShape::Plus,
        ] {
            assert_eq!(
                marked(shape, size),
                marked(MarkerShape::Square, size),
                "{shape:?} {size}"
            );
        }
    }
}

/// The two middle rows of a 6 px cross are one 2 x 2 block, not two columns.
#[test]
fn touching_diagonals_are_one_span() {
    let marker = MarkerStyle::new(MarkerShape::Cross, MARK, 6, true);
    let calls = draw(line(LinePattern::Solid, Some(marker)), rect(0, 0, 20, 16));
    let marks = calls.solid.iter().filter(|c| c.1 == MARK).count();
    assert_eq!(marks, 9, "{:?}", calls.solid);
}

#[test]
fn a_box_border_makes_no_empty_draw_calls() {
    for w in 2..=16 {
        for h in 2..=12 {
            for width in [1, 3, 8] {
                let ty = LegendEntryType::Bar {
                    color: FILL,
                    border_color: Some(MARK),
                    border_width: width,
                };
                for (area, _) in draw(ty, rect(0, 0, w, h)).solid {
                    assert!(
                        area.size.width > 0 && area.size.height > 0,
                        "{w} x {h}, border {width}: {area:?}"
                    );
                }
            }
        }
    }
}

/// Symbol arithmetic is skipped from `1 << 28` on.
#[test]
fn custom_symbols_at_the_coordinate_limit_are_skipped() {
    const LIMIT: i32 = 1 << 28;
    let ty = custom(SymbolShape::Square, 8);
    for (x, y) in [(LIMIT, 0), (0, LIMIT), (-LIMIT, 0), (0, -LIMIT)] {
        let calls = draw(ty.clone(), rect(x - 10, y - 10, 20, 20));
        assert!(calls.solid.is_empty(), "{x} {y}: {:?}", calls.solid);
        assert_eq!(calls.pixels, 0, "{x} {y}");
    }
    let calls = draw(ty, rect(LIMIT - 11, 0, 20, 20));
    assert_eq!(calls.solid.len(), 1);
}

/// At 64 px a star vertex lies exactly on the scan line of row 22.
#[test]
fn a_large_star_has_no_hole_where_a_vertex_is_on_the_scan_line() {
    let calls = draw(custom(SymbolShape::Star, 64), rect(0, 0, 64, 64));
    for x in 23..=40 {
        let p = Point::new(x, 22);
        assert!(
            calls.solid.iter().any(|(area, _)| area.contains(p)),
            "column {x}"
        );
    }
}

// ---- background of extreme viewports -------------------------------------

/// Whether the two renderers fill the background of `viewport`.
fn background_filled(viewport: Rectangle) -> [bool; 2] {
    let mut style = LegendStyle::<Rgb565>::new();
    style.background.color = Some(BACK);

    let mut default = DefaultLegend::<Rgb565>::new(LegendPosition::Top);
    default.add_entry("a", bar()).unwrap();
    default.set_style(style.clone());
    let mut standard = StandardLegend::<Rgb565>::new(LegendPosition::Top);
    standard
        .add_entry(StandardLegendEntry::new("a", bar()).unwrap())
        .unwrap();
    standard.set_style(style);

    let mut calls = [Calls::default(), Calls::default()];
    DefaultLegendRenderer::<Rgb565>::new()
        .render(&default, viewport, &mut calls[0])
        .unwrap();
    StandardLegendRenderer::<Rgb565>::new()
        .render(&standard, viewport, &mut calls[1])
        .unwrap();
    calls.map(|c| c.solid.contains(&(viewport, BACK)))
}

#[test]
fn background_is_filled_only_if_the_viewport_ends_fit_i32() {
    assert_eq!(
        background_filled(rect(70_000, 70_000, 40_000, 40_000)),
        [true; 2]
    );
    assert_eq!(
        background_filled(rect(i32::MAX - 100, 0, 100, 20)),
        [false; 2]
    );
    assert_eq!(
        background_filled(rect(0, i32::MAX - 100, 20, 100)),
        [false; 2]
    );
}
