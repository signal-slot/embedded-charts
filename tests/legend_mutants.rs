//! Legend results that no other test noticed, found by changing `src/legend/**`
//! one piece at a time and looking for changes that every test accepted.
//!
//! Expected values follow from the documentation named at each test. The
//! exceptions are the tests whose names end in `of_0_4_0`: no document states
//! those defaults, so they come from the published 0.4.0 crate. A deliberate
//! change of a default should update them.
//!
//! Integer geometry only, so everything holds under every maths backend.

use embedded_charts::{
    error::ChartError,
    legend::{
        builder::presets,
        style::{
            BackgroundStyle, Margins, Padding, SpacingStyle, SymbolQuality, SymbolStyle,
            TextAlignment, TextStyle,
        },
        types::{
            CompactLegend, CompactLegendEntry, CustomLayoutParams, CustomLegend, CustomLegendEntry,
            MarkerShape, MarkerStyle, StandardLegend, StandardLegendEntry, SymbolShape,
        },
        CompactLegendBuilder, CustomLegendBuilder, DefaultLegend, DefaultLegendEntry,
        DefaultLegendRenderer, Legend, LegendAlignment, LegendBuilder, LegendEntry,
        LegendEntryType, LegendMargins, LegendOrientation, LegendPosition, LegendRenderer,
        LegendStyle, PositionCalculator, StandardLegendBuilder, StandardLegendRenderer,
    },
    style::LinePattern,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const MAX: u32 = u32::MAX;
const MARK: Rgb565 = Rgb565::GREEN;
const BACK: Rgb565 = Rgb565::BLUE;
const ORIENTATIONS: [LegendOrientation; 2] =
    [LegendOrientation::Vertical, LegendOrientation::Horizontal];

fn bar() -> LegendEntryType<Rgb565> {
    LegendEntryType::Bar {
        color: Rgb565::RED,
        border_color: None,
        border_width: 0,
    }
}

fn rect(x: i32, y: i32, w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(w, h))
}

/// A style with the given sizes and nothing else set apart from the default.
fn style(
    line_height: u32,
    char_width: u32,
    symbol: u32,
    gap: u32,
    entry: u32,
) -> LegendStyle<Rgb565> {
    LegendStyle::new()
        .with_text(
            TextStyle::new()
                .with_line_height(line_height)
                .with_char_width(char_width),
        )
        .with_spacing(
            SpacingStyle::new()
                .with_symbol_width(symbol)
                .with_symbol_text_gap(gap)
                .with_entry_spacing(entry),
        )
}

/// Records solid fills; pixels drawn one by one are ignored.
#[derive(Default)]
struct Fills(Vec<(Rectangle, Rgb565)>);

impl OriginDimensions for Fills {
    fn size(&self) -> Size {
        Size::new(320, 240)
    }
}

impl DrawTarget for Fills {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        _: I,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.0.push((*area, color));
        Ok(())
    }
}

// ---- presets and defaults --------------------------------------------------

/// The doc comments of the presets: "at the top right, with vertical
/// orientation", "on the right side".
#[test]
fn presets_are_where_their_documentation_says() {
    let minimal = presets::minimal_legend::<Rgb565>().build().unwrap();
    assert_eq!(minimal.position(), LegendPosition::TopRight);
    assert_eq!(minimal.orientation(), LegendOrientation::Vertical);

    let right = presets::right_legend::<Rgb565>().build().unwrap();
    assert_eq!(right.position(), LegendPosition::Right);
}

/// "Vertical layout" is the default orientation, `Right` the default position,
/// and a builder that is told nothing uses both.
#[test]
fn legends_start_on_the_right_of_0_4_0() {
    assert_eq!(LegendPosition::default(), LegendPosition::Right);
    assert_eq!(LegendOrientation::default(), LegendOrientation::Vertical);
    assert_eq!(LegendAlignment::default(), LegendAlignment::Start);
    assert_eq!(TextAlignment::default(), TextAlignment::Left);
    assert_eq!(SymbolQuality::default(), SymbolQuality::Standard);

    let standard = StandardLegendBuilder::<Rgb565>::new().build().unwrap();
    assert_eq!(standard.position(), LegendPosition::Right);
    let compact = CompactLegendBuilder::<Rgb565>::new().build().unwrap();
    assert_eq!(compact.position(), LegendPosition::Right);
    let custom = CustomLegendBuilder::<Rgb565>::new().build().unwrap();
    assert_eq!(custom.position(), LegendPosition::Right);
    let professional = presets::professional_legend::<Rgb565>().build().unwrap();
    assert_eq!(professional.position(), LegendPosition::Right);
}

/// `LegendMargins::default()` is 8 on every side (the `validate_legend_fit`
/// documentation computes with "margins of 8"), and a new calculator uses it
/// with `Start` alignment.
#[test]
fn a_new_calculator_has_margins_of_8_and_start_alignment() {
    assert_eq!(LegendMargins::default(), LegendMargins::all(8));
    let calculator = PositionCalculator::new(rect(0, 0, 200, 150), rect(0, 0, 200, 150));
    let corner = |position| {
        calculator
            .calculate_legend_rect(position, Size::new(60, 40))
            .unwrap()
            .top_left
    };
    assert_eq!(corner(LegendPosition::Top), Point::new(8, 8));
    assert_eq!(corner(LegendPosition::Left), Point::new(8, 8));
}

fn debug(value: impl core::fmt::Debug) -> String {
    format!("{value:?}")
}

/// `CompactLegend` and `CustomLegend` have no style getter; `Debug` shows it.
#[test]
fn compact_and_custom_legends_keep_the_style_they_are_given() {
    let marked = style(16, 6, 4321, 8, 4);

    let mut compact = CompactLegend::<Rgb565>::new(LegendPosition::Top);
    assert!(debug(&compact).contains(&debug(LegendStyle::<Rgb565>::compact())));
    compact.set_style(marked.clone());
    assert!(debug(&compact).contains(&debug(&marked)));

    let mut custom = CustomLegend::<Rgb565>::new(LegendPosition::Top);
    assert!(debug(&custom).contains(&debug(LegendStyle::<Rgb565>::new())));
    custom.set_style(marked.clone());
    assert!(debug(&custom).contains(&debug(&marked)));

    // The builders hand their own style over: compact and default.
    let compact = CompactLegendBuilder::<Rgb565>::new().build().unwrap();
    assert!(debug(&compact).contains(&debug(LegendStyle::<Rgb565>::compact())));
    let custom = CustomLegendBuilder::<Rgb565>::new().build().unwrap();
    assert!(debug(&custom).contains(&debug(LegendStyle::<Rgb565>::new())));
}

#[test]
fn style_defaults_are_those_of_0_4_0() {
    let text = |t: TextStyle<Rgb565>| {
        let sizes = (t.font_size, t.line_height, t.char_width, t.max_text_width);
        (t.color, t.alignment, sizes)
    };
    let left = TextAlignment::Left;
    assert_eq!(
        text(TextStyle::new()),
        (Rgb565::BLACK, left, (12, 16, 6, 120))
    );
    assert_eq!(text(TextStyle::minimal()).0, Rgb565::BLACK);
    assert_eq!(text(TextStyle::minimal()).1, left);
    // "Dark gray".
    assert_eq!(text(TextStyle::professional()).0, Rgb565::new(8, 16, 8));
    assert_eq!(text(TextStyle::professional()).1, left);
    assert_eq!(text(TextStyle::compact()).0, Rgb565::BLACK);
    assert_eq!(text(TextStyle::compact()).1, left);

    let symbol = SymbolStyle::<Rgb565>::new();
    assert_eq!((symbol.size, symbol.border_width), (16, 1));
    assert_eq!(symbol.quality, SymbolQuality::Standard);
    assert_eq!(symbol.default_color, Rgb565::BLUE);
    assert_eq!(SymbolStyle::<Rgb565>::minimal().default_color, Rgb565::BLUE);
    assert_eq!(SymbolStyle::<Rgb565>::compact().default_color, Rgb565::BLUE);
    // "Neutral grey".
    let grey = SymbolStyle::<Rgb565>::professional().default_color;
    assert_eq!(grey, Rgb565::new(14, 28, 14));

    // "Transparent by default", without a border, square corners, opaque.
    for b in [
        BackgroundStyle::<Rgb565>::new(),
        BackgroundStyle::minimal(),
        BackgroundStyle::compact(),
    ] {
        assert_eq!((b.color, b.border_color), (None, None));
        assert_eq!((b.border_width, b.corner_radius, b.opacity), (0, 0, 255));
    }
    // "Gray".
    let border = BackgroundStyle::<Rgb565>::professional().border_color;
    assert_eq!(border, Some(Rgb565::new(16, 32, 16)));

    let s = SpacingStyle::new();
    assert_eq!(
        (s.symbol_width, s.symbol_text_gap, s.entry_spacing),
        (20, 8, 4)
    );
    assert_eq!((s.padding, s.margins), (Padding::all(8), Margins::all(4)));
    assert_eq!(Padding::default(), Padding::all(4));
    assert_eq!(Margins::default(), Margins::all(2));

    let p = CustomLayoutParams::default();
    assert_eq!((p.entry_spacing, p.symbol_size), (8, 16));
    assert_eq!((p.text_offset, p.auto_layout), (Point::new(20, 0), true));
}

/// Plain bar and pie entries have no border, a simple entry is an 8 px circle,
/// and a line entry stores a width of 2 (as `LegendEntryType::Line` documents).
#[test]
fn builder_entries_are_those_of_0_4_0() {
    let marker = MarkerStyle::new(MarkerShape::Plus, MARK, 5, true);
    let legend = StandardLegendBuilder::<Rgb565>::new()
        .add_line_entry("a", Rgb565::RED)
        .unwrap()
        .add_line_entry_with_marker("b", Rgb565::RED, marker)
        .unwrap()
        .add_bar_entry("c", Rgb565::RED)
        .unwrap()
        .add_pie_entry("d", Rgb565::RED)
        .unwrap()
        .build()
        .unwrap();
    for (i, entry) in legend.entries().iter().enumerate() {
        match entry.entry_type() {
            LegendEntryType::Line {
                width,
                pattern,
                marker,
                ..
            } => {
                assert_eq!((*width, *pattern), (2, LinePattern::Solid), "entry {i}");
                assert_eq!(marker.is_some(), i == 1, "entry {i}");
            }
            LegendEntryType::Bar {
                border_color,
                border_width,
                ..
            }
            | LegendEntryType::Pie {
                border_color,
                border_width,
                ..
            } => {
                assert_eq!((*border_color, *border_width), (None, 0), "entry {i}");
            }
            other => panic!("entry {i}: {other:?}"),
        }
    }

    let compact = CompactLegendBuilder::<Rgb565>::new()
        .add_simple_entry("a", Rgb565::RED)
        .unwrap()
        .build()
        .unwrap();
    match compact.entries()[0].entry_type() {
        LegendEntryType::Custom { color, shape, size } => {
            assert_eq!(*color, Rgb565::RED);
            assert_eq!((*shape, *size), (SymbolShape::Circle, 8));
        }
        other => panic!("{other:?}"),
    }
}

// ---- limits and errors -----------------------------------------------------

/// Adds entries until one is refused; gives their number and the error.
fn fill<L: Legend<Rgb565>>(legend: &mut L, new_entry: fn() -> L::Entry) -> (usize, ChartError) {
    loop {
        if let Err(error) = legend.add_entry(new_entry()) {
            return (legend.entries().len(), error);
        }
    }
}

/// The `add_entry` documentation: 16, 8 and 12 entries, then
/// `InvalidConfiguration`. The changelog gives the same error to all legends.
#[test]
fn a_full_legend_refuses_an_entry_with_the_documented_error() {
    const FULL: ChartError = ChartError::InvalidConfiguration;
    let at = LegendPosition::Top;
    let mut standard = StandardLegend::<Rgb565>::new(at);
    let entry = || StandardLegendEntry::new("a", bar()).unwrap();
    assert_eq!(fill(&mut standard, entry), (16, FULL));

    let mut compact = CompactLegend::<Rgb565>::new(at);
    let entry = || CompactLegendEntry::new("a", bar()).unwrap();
    assert_eq!(fill(&mut compact, entry), (8, FULL));
    // The inherent method shadows the trait's.
    assert_eq!(compact.add_entry(entry()), Err(FULL));

    let mut custom = CustomLegend::<Rgb565>::new(at);
    let entry = || CustomLegendEntry::new("a", bar()).unwrap();
    assert_eq!(fill(&mut custom, entry), (12, FULL));
    assert_eq!(custom.add_entry(entry()), Err(FULL));
}

/// `calculate_layout` returns at most 8 rectangles, so a full `DefaultLegend`
/// must not hold more: its layout would be an error.
#[test]
fn a_full_default_legend_still_has_a_layout() {
    let mut legend = DefaultLegend::<Rgb565>::new(LegendPosition::Top);
    let entry = || DefaultLegendEntry::new("a", bar()).unwrap();
    let (count, error) = fill(&mut legend, entry);
    assert_eq!(error, ChartError::InvalidConfiguration);
    assert_eq!(legend.add_entry("a", bar()), Err(error));
    let layout = DefaultLegendRenderer::new()
        .calculate_layout(&legend, rect(0, 0, 200, 200))
        .unwrap();
    assert_eq!((count, layout.len()), (8, 8));
}

/// More entries than the 8 rectangles `calculate_layout` can return.
#[test]
fn a_layout_of_more_than_8_entries_is_a_configuration_error() {
    let mut legend = StandardLegend::<Rgb565>::new(LegendPosition::Top);
    for _ in 0..9 {
        legend
            .add_entry(StandardLegendEntry::new("a", bar()).unwrap())
            .unwrap();
    }
    let layout = StandardLegendRenderer::new().calculate_layout(&legend, rect(0, 0, 200, 200));
    assert_eq!(layout, Err(ChartError::InvalidConfiguration));
}

/// Label limits in bytes: 64, 16 and 32 in the documentation of `new` and
/// `set_label`, 32 for the public `DefaultLegendEntry::label` field.
#[test]
fn a_label_that_is_too_long_is_refused_with_the_documented_error() {
    fn check<E: LegendEntry<Rgb565>>(limit: usize, new: fn(&str) -> Result<E, ChartError>) {
        let fits = "a".repeat(limit);
        let too_long = "a".repeat(limit + 1);
        assert_eq!(new(&too_long).err(), Some(ChartError::InvalidConfiguration));
        let mut entry = new("old").unwrap();
        assert_eq!(
            entry.set_label(&too_long),
            Err(ChartError::InvalidConfiguration)
        );
        // "The entry keeps its old label."
        assert_eq!(entry.label(), "old");
        entry.set_label(&fits).unwrap();
        assert_eq!(entry.label(), fits);
        assert_eq!(new(&fits).unwrap().label(), fits);
    }
    check(64, |l| StandardLegendEntry::new(l, bar()));
    check(16, |l| CompactLegendEntry::new(l, bar()));
    check(32, |l| CustomLegendEntry::new(l, bar()));
    check(32, |l| DefaultLegendEntry::new(l, bar()));

    let mut legend = DefaultLegend::<Rgb565>::new(LegendPosition::Top);
    let refused = legend.add_entry(&"a".repeat(33), bar());
    assert_eq!(refused, Err(ChartError::InvalidConfiguration));
    assert!(legend.entries().is_empty());
}

/// A display that fails as soon as a pixel is drawn.
struct Broken;

impl OriginDimensions for Broken {
    fn size(&self) -> Size {
        Size::new(320, 240)
    }
}

impl DrawTarget for Broken {
    type Color = Rgb565;
    type Error = ();

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(&mut self, pixels: I) -> Result<(), ()> {
        match pixels.into_iter().next() {
            Some(_) => Err(()),
            None => Ok(()),
        }
    }
}

/// `ChartError::RenderingError` is the error of the drawing code.
#[test]
fn a_failing_display_is_a_rendering_error() {
    fn check(entry: &impl LegendEntry<Rgb565>) {
        let drawn = entry.render_symbol(rect(0, 0, 20, 16), &SymbolStyle::new(), &mut Broken);
        assert_eq!(
            drawn,
            Err(ChartError::RenderingError),
            "{:?}",
            entry.entry_type()
        );
    }
    let line = LegendEntryType::Line {
        color: Rgb565::RED,
        width: 1,
        pattern: LinePattern::Solid,
        marker: None,
    };
    let custom = LegendEntryType::Custom {
        color: Rgb565::RED,
        shape: SymbolShape::Square,
        size: 8,
    };
    for ty in [line, bar(), custom] {
        check(&DefaultLegendEntry::new("a", ty.clone()).unwrap());
        check(&StandardLegendEntry::new("a", ty.clone()).unwrap());
        check(&CompactLegendEntry::new("a", ty.clone()).unwrap());
        check(&CustomLegendEntry::new("a", ty).unwrap());
    }
}

/// The same for what the renderers draw themselves: background and label.
#[test]
fn a_failing_display_is_a_rendering_error_in_both_renderers() {
    // A custom symbol of size 0 has no pixels, so without a background the
    // label is the first thing that reaches the display.
    let nothing = LegendEntryType::Custom {
        color: Rgb565::RED,
        shape: SymbolShape::Triangle,
        size: 0,
    };
    let filled = LegendStyle::new().with_background(BackgroundStyle::new().with_color(Some(BACK)));
    for style in [LegendStyle::new(), filled] {
        let mut standard = StandardLegend::new(LegendPosition::Top);
        standard.set_style(style.clone());
        let entry = StandardLegendEntry::new("a", nothing.clone()).unwrap();
        standard.add_entry(entry).unwrap();
        let mut default = DefaultLegend::new(LegendPosition::Top);
        default.set_style(style);
        default.add_entry("a", nothing.clone()).unwrap();

        let area = rect(0, 0, 100, 50);
        let drawn = StandardLegendRenderer::new().render(&standard, area, &mut Broken);
        assert_eq!(drawn, Err(ChartError::RenderingError));
        let drawn = DefaultLegendRenderer::new().render(&default, area, &mut Broken);
        assert_eq!(drawn, Err(ChartError::RenderingError));
    }
}

// ---- sizes -----------------------------------------------------------------

#[test]
fn emptiness_and_the_visible_count_follow_the_entries() {
    let mut legend = StandardLegend::<Rgb565>::new(LegendPosition::Top);
    assert!(legend.is_empty());
    for hidden in [false, true, false] {
        let mut entry = StandardLegendEntry::new("a", bar()).unwrap();
        entry.set_visible(!hidden);
        legend.add_entry(entry).unwrap();
    }
    assert!(!legend.is_empty());
    assert_eq!(legend.visible_entry_count(), 2);
}

/// Only that there is a size and that it grows: the numbers are about to change.
#[test]
fn a_compact_legend_takes_more_room_with_more_entries() {
    let size = |count, orientation| {
        let mut legend = CompactLegend::<Rgb565>::new(LegendPosition::Top);
        legend.set_orientation(orientation);
        for _ in 0..count {
            legend
                .add_entry(CompactLegendEntry::new("a", bar()).unwrap())
                .unwrap();
        }
        legend.calculate_size()
    };
    let [column, row] = ORIENTATIONS;
    assert!(size(1, column).width > 0 && size(1, row).height > 0);
    assert!(size(2, column).height > size(1, column).height);
    assert!(size(2, row).width > size(1, row).width);
}

/// Size of a default and a standard legend with the entries `labels`, which
/// must agree.
fn size_of(labels: &[&str], style: &LegendStyle<Rgb565>, orientation: LegendOrientation) -> Size {
    let mut default = DefaultLegend::new(LegendPosition::Top);
    default.set_style(style.clone());
    default.set_orientation(orientation);
    let mut standard = StandardLegend::new(LegendPosition::Top);
    standard.set_style(style.clone());
    standard.set_orientation(orientation);
    for label in labels {
        default.add_entry(label, bar()).unwrap();
        standard
            .add_entry(StandardLegendEntry::new(label, bar()).unwrap())
            .unwrap();
    }
    let size = standard.calculate_size();
    assert_eq!(default.calculate_size(), size, "{labels:?} {orientation:?}");
    size
}

/// The changelog: "`calculate_size` of the standard, compact, custom and default
/// legends, their entry sizes [...] now saturate". Each case overflows in one
/// step of the sum, so a result that wrapped there is not `u32::MAX`.
#[test]
fn legend_sizes_saturate_in_every_step() {
    let [column, row] = ORIENTATIONS;
    let half = MAX / 2 + 2;

    // Column: line heights, then gaps, then both together.
    assert_eq!(
        size_of(&["a", "a"], &style(half, 6, 20, 8, 0), column).height,
        MAX
    );
    assert_eq!(
        size_of(&["a"; 3], &style(1, 6, 20, 8, half), column).height,
        MAX
    );
    assert_eq!(
        size_of(&["a", "a"], &style(16, 6, 20, 8, MAX - 1), column).height,
        MAX
    );

    // Row: entries, then gaps, then both together.
    assert_eq!(
        size_of(&["a", "a"], &style(16, 6, half, 8, 0), row).width,
        MAX
    );
    assert_eq!(
        size_of(&["a"; 3], &style(16, 6, 20, 8, half), row).width,
        MAX
    );
    assert_eq!(
        size_of(&["a", "a"], &style(16, 6, 20, 8, MAX - 1), row).width,
        MAX
    );

    // One entry: symbol and gap, then the label, then its characters.
    for orientation in ORIENTATIONS {
        for style in [
            style(16, 6, MAX, 8, 4),
            style(16, 6, 20, MAX - 10, 4),
            style(16, MAX - 10, 20, 8, 4),
        ] {
            assert_eq!(size_of(&["a"], &style, orientation).width, MAX);
        }
        let characters = style(16, half, 20, 8, 4);
        assert_eq!(size_of(&["ab"], &characters, orientation).width, MAX);
    }
}

#[test]
fn entry_sizes_saturate_in_every_step() {
    fn check(entry: &impl LegendEntry<Rgb565>) {
        for style in [
            style(16, 6, MAX, 8, 4),
            style(16, 6, 20, MAX - 10, 4),
            style(16, MAX / 2 + 2, 20, 8, 4),
        ] {
            assert_eq!(entry.calculate_size(&style), Size::new(MAX, 16));
        }
    }
    check(&DefaultLegendEntry::new("ab", bar()).unwrap());
    check(&StandardLegendEntry::new("ab", bar()).unwrap());
    check(&CompactLegendEntry::new("ab", bar()).unwrap());
    check(&CustomLegendEntry::new("ab", bar()).unwrap());
}

#[test]
fn custom_legend_sizes_saturate_in_every_step() {
    let size = |symbol, spacing, orientation| {
        let mut legend = CustomLegend::<Rgb565>::new(LegendPosition::Top);
        legend.set_orientation(orientation);
        legend.set_layout_params(
            CustomLayoutParams::default()
                .with_symbol_size(symbol)
                .with_entry_spacing(spacing),
        );
        for _ in 0..3 {
            legend
                .add_entry(CustomLegendEntry::new("a", bar()).unwrap())
                .unwrap();
        }
        legend.calculate_size()
    };
    let [column, row] = ORIENTATIONS;
    let half = MAX / 2 + 2;
    // A symbol as large as possible leaves no room for anything else.
    assert_eq!(size(MAX, 8, column), Size::new(MAX, MAX));
    assert_eq!(size(MAX, 8, row), Size::new(MAX, MAX));
    // The gaps alone are too large.
    assert_eq!(size(16, half, column).height, MAX);
    assert_eq!(size(16, half, row).width, MAX);
    // The gaps fit, but not together with the entries.
    assert_eq!(size(16, MAX - 10, column).height, MAX);
    assert_eq!(size(16, MAX - 10, row).width, MAX);
}

// ---- symbols ---------------------------------------------------------------

/// What a filled marker of `size` covers, as its area in pixels.
fn marker_rows(shape: MarkerShape, size: u32) -> Vec<(Rectangle, Rgb565)> {
    let ty = LegendEntryType::Line {
        color: Rgb565::RED,
        width: 1,
        pattern: LinePattern::Solid,
        marker: Some(MarkerStyle::new(shape, MARK, size, true)),
    };
    let mut target = Fills::default();
    DefaultLegendEntry::new("a", ty)
        .unwrap()
        .render_symbol(rect(0, 0, 40, 40), &SymbolStyle::new(), &mut target)
        .unwrap();
    target.0.retain(|(_, color)| *color == MARK);
    target.0
}

/// `MarkerStyle`: "Below 5 pixels, triangle, diamond, cross and plus are drawn
/// as the square", which fills its `size` x `size` box.
#[test]
fn a_small_marker_fills_its_box() {
    for shape in [
        MarkerShape::Square,
        MarkerShape::Triangle,
        MarkerShape::Diamond,
        MarkerShape::Cross,
        MarkerShape::Plus,
    ] {
        for size in 1..5 {
            let corner = 20 - size as i32 / 2;
            let whole = (rect(corner, corner, size, size), MARK);
            assert_eq!(marker_rows(shape, size), [whole], "{shape:?} {size}");
        }
    }
}

/// `diagonal_cross_row`: "The two diagonals, each `(n / 4) | 1` pixels wide",
/// so 5 px at a size of 17, cut off at the box in the corners.
#[test]
fn a_large_cross_has_thick_diagonals() {
    let marker = marker_rows(MarkerShape::Cross, 17);
    let row = |y: i32| -> Vec<(i32, u32)> {
        let y = 20 - 8 + y;
        let mut spans: Vec<_> = marker
            .iter()
            .filter(|(area, _)| area.rows().contains(&y))
            .map(|(area, _)| (area.top_left.x - (20 - 8), area.size.width))
            .collect();
        spans.sort_unstable();
        spans
    };
    // Row 3: the diagonals run through columns 3 and 13, 2 px to either side.
    assert_eq!(row(3), [(1, 5), (11, 5)]);
    assert_eq!(row(13), [(1, 5), (11, 5)]);
    // Row 0: columns 0 and 16, without what lies outside the box.
    assert_eq!(row(0), [(0, 3), (14, 3)]);
}

// ---- extreme viewports -----------------------------------------------------

/// `rect_fits_i32`: a viewport whose far edge is still below `i32::MAX` can be
/// handed to `embedded-graphics`, so its background is filled.
#[test]
fn a_background_that_ends_just_inside_i32_is_filled() {
    let style = LegendStyle::new().with_background(BackgroundStyle::new().with_color(Some(BACK)));
    let mut legend = StandardLegend::<Rgb565>::new(LegendPosition::Top);
    legend.set_style(style);
    legend
        .add_entry(StandardLegendEntry::new("a", bar()).unwrap())
        .unwrap();
    const LAST: i32 = i32::MAX - 1;
    for viewport in [rect(LAST - 100, 0, 100, 20), rect(0, LAST - 100, 20, 100)] {
        let mut target = Fills::default();
        StandardLegendRenderer::new()
            .render(&legend, viewport, &mut target)
            .unwrap();
        assert!(target.0.contains(&(viewport, BACK)), "{viewport:?}");
    }
}

/// The changelog: "the entry layout in the legend renderers [...] now saturate".
/// The viewport is as wide as it can be, so that the entry lies inside it.
#[test]
fn the_width_of_a_row_entry_saturates_in_every_step() {
    for style in [
        style(16, 6, MAX, 8, 4),
        style(16, 6, 20, MAX - 10, 4),
        style(16, MAX / 2 + 2, 20, 8, 4),
    ] {
        let mut standard = StandardLegend::<Rgb565>::new(LegendPosition::Top);
        standard.set_orientation(LegendOrientation::Horizontal);
        standard.set_style(style.clone());
        standard
            .add_entry(StandardLegendEntry::new("ab", bar()).unwrap())
            .unwrap();
        let mut default = DefaultLegend::<Rgb565>::new(LegendPosition::Top);
        default.set_orientation(LegendOrientation::Horizontal);
        default.set_style(style);
        default.add_entry("ab", bar()).unwrap();

        let viewport = rect(0, 0, MAX, 16);
        let layout = StandardLegendRenderer::new().calculate_layout(&standard, viewport);
        assert_eq!(layout.unwrap()[..], [viewport]);
        let layout = DefaultLegendRenderer::new().calculate_layout(&default, viewport);
        assert_eq!(layout.unwrap()[..], [viewport]);
    }
}

/// `calculate_adjusted_plot_area`: "A legend and margins larger than the plot
/// area leave it empty along that side".
#[test]
fn a_legend_larger_than_the_plot_area_leaves_it_empty() {
    let plot = rect(20, 20, 160, 110);
    let calculator = PositionCalculator::new(rect(0, 0, 200, 150), plot);
    // Larger with its margins only, on its own, and beyond `u32`.
    for size in [
        Size::new(150, 100),
        Size::new(1000, 1000),
        Size::new(MAX, MAX),
    ] {
        for (position, empty) in [
            (LegendPosition::Top, Size::new(160, 0)),
            (LegendPosition::Bottom, Size::new(160, 0)),
            (LegendPosition::Left, Size::new(0, 110)),
            (LegendPosition::Right, Size::new(0, 110)),
        ] {
            let left = calculator
                .calculate_adjusted_plot_area(position, size)
                .unwrap();
            assert_eq!(left.size, empty, "{position:?} {size:?}");
        }
    }
}

/// A custom symbol of `size` px, as one string per row of its box.
fn symbol_rows(shape: SymbolShape, size: u32) -> Vec<String> {
    let ty = LegendEntryType::Custom {
        color: MARK,
        shape,
        size,
    };
    let mut target = Fills::default();
    DefaultLegendEntry::new("a", ty)
        .unwrap()
        .render_symbol(rect(0, 0, size, size), &SymbolStyle::new(), &mut target)
        .unwrap();
    let mut rows = vec![vec!['.'; size as usize]; size as usize];
    for (area, _) in target.0 {
        for p in area.points() {
            rows[p.y as usize][p.x as usize] = '#';
        }
    }
    rows.into_iter()
        .map(|row| row.into_iter().collect())
        .collect()
}

/// `symbol_row`: the arms of the cross "are about a quarter wide, with the
/// parity of `n` so they centre": 1 of 5 px and 4 of 16 px.
#[test]
fn the_arms_of_a_cross_are_a_quarter_wide() {
    for (size, arm) in [(5, 1), (16, 4)] {
        let side = (size - arm) / 2;
        let narrow = [".".repeat(side), "#".repeat(arm), ".".repeat(side)].concat();
        let rows = symbol_rows(SymbolShape::Cross, size as u32);
        for (y, row) in rows.iter().enumerate() {
            if (side..side + arm).contains(&y) {
                assert_eq!(*row, "#".repeat(size), "size {size}, row {y}");
            } else {
                assert_eq!(*row, narrow, "size {size}, row {y}");
            }
        }
    }
}

/// The largest star against the outline that `symbol.rs` documents: a regular
/// five-pointed star, apex up, with an inner radius of 0.45, stretched to fill
/// its box, on a grid of 1024. A pixel is filled if its centre is at most 3/8 px
/// to the left or right of the outline. Centres within 1/128 px of that limit
/// are not compared, because the library rounds to 1/256 px.
#[test]
fn the_largest_star_has_the_documented_outline() {
    const SIZE: usize = 256;
    let corner = |i: usize| {
        let radius = if i.is_multiple_of(2) { 1.0 } else { 0.45 };
        let angle = (i as f64 * 36.0).to_radians();
        // Half as wide as the outer corners at 72 degrees, and as high as from
        // the apex to the outer corners at 144 degrees.
        let x = radius * angle.sin() / 72f64.to_radians().sin() * 512.0;
        let y = (1.0 - radius * angle.cos()) / (1.0 + 36f64.to_radians().cos()) * 1024.0;
        let pixels = SIZE as f64 / 1024.0;
        (128.0 + x.round() * pixels, y.round() * pixels)
    };
    let rows = symbol_rows(SymbolShape::Star, SIZE as u32);
    for (row, drawn) in rows.iter().enumerate() {
        let y = row as f64 + 0.5;
        let mut crossings = Vec::new();
        for i in 0..10 {
            let (a, b) = (corner(i), corner((i + 1) % 10));
            if (a.1 <= y) != (b.1 <= y) {
                crossings.push(a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1));
            }
        }
        crossings.sort_by(f64::total_cmp);
        for (column, pixel) in drawn.chars().enumerate() {
            let x = column as f64 + 0.5;
            // How far the centre is inside the padded outline, in pixels.
            let depth = crossings
                .chunks(2)
                .map(|span| (x - span[0]).min(span[1] - x) + 0.375)
                .fold(f64::MIN, f64::max);
            if depth.abs() > 1.0 / 128.0 {
                assert_eq!(pixel == '#', depth > 0.0, "column {column}, row {row}");
            }
        }
    }
}

/// `star_row`: "mirrored edges round alike", and every other shape is centred in
/// its box, so each row reads the same from both ends at every size.
#[test]
fn symbols_are_symmetric_at_every_size() {
    for shape in [
        SymbolShape::Triangle,
        SymbolShape::Diamond,
        SymbolShape::Star,
        SymbolShape::Cross,
    ] {
        for size in 1..=256 {
            for row in symbol_rows(shape, size) {
                assert!(row.chars().eq(row.chars().rev()), "{shape:?} {size}: {row}");
            }
        }
    }
}

/// `LegendEntryType::Line::pattern`: "The line is 3 pixels shorter than the
/// symbol area is wide (17 in the legend renderers)", however wide the entry is.
#[test]
fn both_renderers_draw_a_line_of_17_pixels() {
    let line = LegendEntryType::Line {
        color: MARK,
        width: 1,
        pattern: LinePattern::Solid,
        marker: None,
    };
    let mut standard = StandardLegend::<Rgb565>::new(LegendPosition::Top);
    standard
        .add_entry(StandardLegendEntry::new("a", line.clone()).unwrap())
        .unwrap();
    let mut default = DefaultLegend::<Rgb565>::new(LegendPosition::Top);
    default.add_entry("a", line).unwrap();

    let viewport = rect(10, 10, 200, 100);
    let mut targets = [Fills::default(), Fills::default()];
    StandardLegendRenderer::new()
        .render(&standard, viewport, &mut targets[0])
        .unwrap();
    DefaultLegendRenderer::new()
        .render(&default, viewport, &mut targets[1])
        .unwrap();
    for mut target in targets {
        target.0.retain(|(_, color)| *color == MARK);
        // From 2 px inside the area, in the middle of the 16 px high entry.
        assert_eq!(target.0, [(rect(12, 18, 17, 1), MARK)]);
    }
}
