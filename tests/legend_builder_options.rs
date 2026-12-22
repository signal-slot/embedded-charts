//! The legend builders pass what they are given on to the built legend.
//!
//! Sizes are only compared with each other, never pinned. `alignment` and
//! `margins` are known to have no effect and are not tested here.

use embedded_charts::{
    error::{ChartError, ChartResult},
    legend::{
        builder::presets,
        types::{
            CustomLayoutParams, CustomLegendEntry, MarkerShape, MarkerStyle, StandardLegendEntry,
            SymbolShape,
        },
        CompactLegendBuilder, CustomLegend, CustomLegendBuilder, Legend, LegendBuilder,
        LegendEntry, LegendEntryType, LegendOrientation, LegendPosition, LegendStyle,
        StandardLegend, StandardLegendBuilder, SymbolStyle,
    },
    style::LinePattern,
};
use embedded_graphics::{
    mock_display::MockDisplay, pixelcolor::Rgb565, prelude::*, primitives::Rectangle,
};

type Standard = StandardLegendBuilder<Rgb565>;
type Compact = CompactLegendBuilder<Rgb565>;
type Custom = CustomLegendBuilder<Rgb565>;
type Add = fn(Standard, &str) -> ChartResult<Standard>;

// Byte capacities of the label buffers and entry capacities of the builders.
const STANDARD_LABEL: usize = 64;
const STANDARD_ENTRIES: usize = 16;
const COMPACT_LABEL: usize = 16;
const COMPACT_ENTRIES: usize = 8;

fn marker() -> MarkerStyle<Rgb565> {
    MarkerStyle::new(MarkerShape::Diamond, Rgb565::GREEN, 7, false)
}

/// Every method of the standard builder that adds an entry.
const ADDS: [(&str, Add); 7] = [
    ("add_line_entry", |b, l| b.add_line_entry(l, Rgb565::RED)),
    ("add_line_entry_with_marker", |b, l| {
        b.add_line_entry_with_marker(l, Rgb565::RED, marker())
    }),
    ("add_bar_entry", |b, l| b.add_bar_entry(l, Rgb565::RED)),
    ("add_bar_entry_with_border", |b, l| {
        b.add_bar_entry_with_border(l, Rgb565::RED, Rgb565::BLUE, 2)
    }),
    ("add_pie_entry", |b, l| b.add_pie_entry(l, Rgb565::RED)),
    ("add_custom_entry", |b, l| {
        b.add_custom_entry(l, Rgb565::RED, SymbolShape::Star, 9)
    }),
    ("add_entry", |b, l| {
        b.add_entry(
            l,
            LegendEntryType::Pie {
                color: Rgb565::RED,
                border_color: None,
                border_width: 0,
            },
        )
    }),
];

fn labels<L: Legend<Rgb565>>(legend: &L) -> Vec<&str> {
    legend.entries().iter().map(|e| e.label()).collect()
}

/// `LegendStyle` has no `PartialEq`; its `Debug` output names every field.
fn assert_style(legend: &StandardLegend<Rgb565>, expected: LegendStyle<Rgb565>) {
    assert_eq!(format!("{:?}", legend.style()), format!("{expected:?}"));
}

#[test]
fn line_entry_with_marker_keeps_label_colour_and_marker() {
    let legend = Standard::new()
        .add_line_entry_with_marker("temp", Rgb565::RED, marker())
        .unwrap()
        .build()
        .unwrap();

    assert_eq!(labels(&legend), ["temp"]);
    assert!(legend.entries()[0].is_visible());
    match legend.entries()[0].entry_type() {
        LegendEntryType::Line {
            color,
            pattern,
            marker: Some(m),
            ..
        } => {
            assert_eq!(*color, Rgb565::RED);
            assert_eq!(*pattern, LinePattern::Solid);
            assert_eq!(m.shape, MarkerShape::Diamond);
            assert_eq!(m.color, Rgb565::GREEN);
            assert_eq!(m.size, 7);
            assert!(!m.filled);
        }
        other => panic!("not a line entry with marker: {other:?}"),
    }
}

#[test]
fn bar_entry_with_border_keeps_both_colours_and_width() {
    let legend = Standard::new()
        .add_bar_entry_with_border("load", Rgb565::RED, Rgb565::BLUE, 3)
        .unwrap()
        .build()
        .unwrap();

    assert_eq!(labels(&legend), ["load"]);
    match legend.entries()[0].entry_type() {
        LegendEntryType::Bar {
            color,
            border_color,
            border_width,
        } => {
            assert_eq!(*color, Rgb565::RED);
            assert_eq!(*border_color, Some(Rgb565::BLUE));
            assert_eq!(*border_width, 3);
        }
        other => panic!("not a bar entry: {other:?}"),
    }
}

#[test]
fn custom_entry_keeps_colour_shape_and_size() {
    let legend = Standard::new()
        .add_custom_entry("peak", Rgb565::YELLOW, SymbolShape::Star, 11)
        .unwrap()
        .build()
        .unwrap();

    assert_eq!(labels(&legend), ["peak"]);
    match legend.entries()[0].entry_type() {
        LegendEntryType::Custom { color, shape, size } => {
            assert_eq!(*color, Rgb565::YELLOW);
            assert_eq!(*shape, SymbolShape::Star);
            assert_eq!(*size, 11);
        }
        other => panic!("not a custom entry: {other:?}"),
    }
}

#[test]
fn clear_entries_drops_what_was_added_and_keeps_the_options() {
    let legend = Standard::new()
        .position(LegendPosition::Left)
        .orientation(LegendOrientation::Horizontal)
        .add_line_entry("old 1", Rgb565::RED)
        .unwrap()
        .add_bar_entry("old 2", Rgb565::BLUE)
        .unwrap()
        .clear_entries()
        .add_pie_entry("new", Rgb565::GREEN)
        .unwrap()
        .build()
        .unwrap();

    assert_eq!(labels(&legend), ["new"]);
    assert_eq!(legend.position(), LegendPosition::Left);
    assert_eq!(legend.orientation(), LegendOrientation::Horizontal);

    let empty = Standard::new()
        .add_line_entry("old", Rgb565::RED)
        .unwrap()
        .clear_entries()
        .build()
        .unwrap();
    assert!(empty.is_empty());
}

#[test]
fn clear_entries_makes_room_in_a_full_builder() {
    let mut builder = Standard::new();
    for _ in 0..STANDARD_ENTRIES {
        builder = builder.add_line_entry("old", Rgb565::RED).unwrap();
    }
    let legend = builder
        .clear_entries()
        .add_line_entry("new", Rgb565::RED)
        .unwrap()
        .build()
        .unwrap();
    assert_eq!(labels(&legend), ["new"]);
}

#[test]
fn style_methods_select_the_style_they_name() {
    let built = |b: Standard| b.build().unwrap();

    assert_style(
        &built(Standard::new().minimal_style()),
        LegendStyle::minimal(),
    );
    assert_style(
        &built(Standard::new().professional_style()),
        LegendStyle::professional(),
    );
    assert_style(
        &built(Standard::new().compact_style()),
        LegendStyle::compact(),
    );

    // The last call wins.
    assert_style(
        &built(Standard::new().professional_style().minimal_style()),
        LegendStyle::minimal(),
    );
}

#[test]
fn compact_builder_passes_on_position_orientation_and_entries() {
    let legend = Compact::new()
        .position(LegendPosition::BottomLeft)
        .orientation(LegendOrientation::Horizontal)
        .add_simple_entry("b", Rgb565::RED)
        .unwrap()
        .add_simple_entry("a", Rgb565::BLUE)
        .unwrap()
        .add_simple_entry("c", Rgb565::GREEN)
        .unwrap()
        .build()
        .unwrap();

    assert_eq!(legend.position(), LegendPosition::BottomLeft);
    assert_eq!(legend.orientation(), LegendOrientation::Horizontal);
    assert_eq!(labels(&legend), ["b", "a", "c"]);
    assert!(legend.entries().iter().all(|e| e.visible));
}

#[test]
fn simple_entry_symbol_is_drawn_in_the_given_colour() {
    let legend = Compact::new()
        .add_simple_entry("x", Rgb565::MAGENTA)
        .unwrap()
        .build()
        .unwrap();

    let mut display = MockDisplay::<Rgb565>::new();
    display.set_allow_overdraw(true);
    legend.entries()[0]
        .render_symbol(
            Rectangle::new(Point::new(4, 4), Size::new(20, 16)),
            &SymbolStyle::default(),
            &mut display,
        )
        .unwrap();

    let colors: Vec<Rgb565> = display
        .bounding_box()
        .points()
        .filter_map(|p| display.get_pixel(p))
        .collect();
    assert!(!colors.is_empty());
    assert!(colors.iter().all(|&c| c == Rgb565::MAGENTA));
}

#[test]
fn custom_builder_passes_on_position_and_orientation() {
    let legend = Custom::new()
        .position(LegendPosition::Custom(Point::new(3, -4)))
        .orientation(LegendOrientation::Horizontal)
        .build()
        .unwrap();

    assert_eq!(legend.position(), LegendPosition::Custom(Point::new(3, -4)));
    assert_eq!(legend.orientation(), LegendOrientation::Horizontal);
    assert!(legend.is_empty());
}

// `CustomLegendBuilder` has no method that adds entries, and `CustomLegend` has
// no renderer: its size is the only thing that shows the layout parameters.

/// Size of the built legend once it has two entries.
fn size_with_entries(builder: Custom, orientation: LegendOrientation) -> Size {
    let mut legend: CustomLegend<Rgb565> = builder.orientation(orientation).build().unwrap();
    for label in ["a", "b"] {
        let entry_type = LegendEntryType::Bar {
            color: Rgb565::RED,
            border_color: None,
            border_width: 0,
        };
        legend
            .add_entry(CustomLegendEntry::new(label, entry_type).unwrap())
            .unwrap();
    }
    legend.calculate_size()
}

#[test]
fn entry_spacing_moves_entries_apart() {
    let size = |spacing, o| size_with_entries(Custom::new().entry_spacing(spacing), o);
    let vertical = LegendOrientation::Vertical;
    let horizontal = LegendOrientation::Horizontal;

    assert!(size(30, vertical).height > size(2, vertical).height);
    assert!(size(30, horizontal).width > size(2, horizontal).width);
}

#[test]
fn symbol_size_makes_room_for_larger_symbols() {
    let size = |symbol, o| size_with_entries(Custom::new().symbol_size(symbol), o);
    let vertical = LegendOrientation::Vertical;
    let horizontal = LegendOrientation::Horizontal;

    assert!(size(40, vertical).height > size(8, vertical).height);
    assert!(size(40, horizontal).height > size(8, horizontal).height);
}

#[test]
fn layout_params_and_the_single_setters_agree() {
    let params = CustomLayoutParams::default()
        .with_entry_spacing(21)
        .with_symbol_size(33);

    for o in [LegendOrientation::Vertical, LegendOrientation::Horizontal] {
        let whole = size_with_entries(Custom::new().layout_params(params.clone()), o);
        let single = size_with_entries(Custom::new().entry_spacing(21).symbol_size(33), o);
        assert_eq!(whole, single);
        assert_ne!(whole, size_with_entries(Custom::new(), o));

        // The later call wins, in both directions.
        let overridden = Custom::new().entry_spacing(1).layout_params(params.clone());
        assert_eq!(size_with_entries(overridden, o), whole);
        let overriding = Custom::new()
            .layout_params(CustomLayoutParams::default())
            .entry_spacing(21)
            .symbol_size(33);
        assert_eq!(size_with_entries(overriding, o), whole);
    }
}

#[test]
fn auto_layout_keeps_the_other_options() {
    for enabled in [false, true] {
        let builder = Custom::new()
            .position(LegendPosition::Top)
            .entry_spacing(21)
            .auto_layout(enabled)
            .symbol_size(33);
        let legend = builder.build().unwrap();
        assert_eq!(legend.position(), LegendPosition::Top);

        let o = LegendOrientation::Vertical;
        let with = Custom::new()
            .entry_spacing(21)
            .auto_layout(enabled)
            .symbol_size(33);
        let without = Custom::new().entry_spacing(21).symbol_size(33);
        assert_eq!(size_with_entries(with, o), size_with_entries(without, o));
    }
}

#[test]
#[ignore = "known: CustomLegendBuilder::auto_layout has no effect"]
fn auto_layout_changes_the_layout() {
    let o = LegendOrientation::Vertical;
    assert_ne!(
        size_with_entries(Custom::new().auto_layout(false), o),
        size_with_entries(Custom::new().auto_layout(true), o),
    );
}

#[test]
#[ignore = "known: CustomLayoutParams::text_offset has no effect"]
fn text_offset_changes_the_layout() {
    let o = LegendOrientation::Vertical;
    let params = CustomLayoutParams::default().with_text_offset(Point::new(200, 50));
    assert_ne!(
        size_with_entries(Custom::new().layout_params(params), o),
        size_with_entries(Custom::new(), o),
    );
}

#[test]
fn bottom_preset_is_at_the_bottom() {
    let legend = presets::bottom_legend::<Rgb565>()
        .add_line_entry("first", Rgb565::RED)
        .unwrap()
        .add_bar_entry("second", Rgb565::BLUE)
        .unwrap()
        .build()
        .unwrap();

    assert_eq!(legend.position(), LegendPosition::Bottom);
    assert_eq!(labels(&legend), ["first", "second"]);
}

#[test]
fn minimal_preset_is_a_compact_legend() {
    let builder: Compact = presets::minimal_legend();
    let legend = builder
        .add_simple_entry("first", Rgb565::RED)
        .unwrap()
        .add_simple_entry("second", Rgb565::BLUE)
        .unwrap()
        .build()
        .unwrap();

    assert_eq!(labels(&legend), ["first", "second"]);
}

#[test]
fn professional_preset_has_the_professional_style() {
    let legend = presets::professional_legend::<Rgb565>()
        .add_pie_entry("share", Rgb565::RED)
        .unwrap()
        .build()
        .unwrap();

    assert_style(&legend, LegendStyle::professional());
    assert_eq!(labels(&legend), ["share"]);
}

#[test]
fn floating_preset_floats_at_the_given_point() {
    for point in [Point::new(17, 29), Point::new(-5, 0)] {
        let legend = presets::floating_legend::<Rgb565>(point)
            .add_line_entry("over", Rgb565::RED)
            .unwrap()
            .build()
            .unwrap();

        assert_eq!(legend.position(), LegendPosition::Floating(point));
        assert_eq!(labels(&legend), ["over"]);
    }
}

#[test]
fn full_standard_builder_refuses_every_kind_of_entry() {
    let names: Vec<String> = (0..STANDARD_ENTRIES).map(|i| format!("{i}")).collect();
    let full = || {
        names
            .iter()
            .enumerate()
            .fold(Standard::new(), |b, (i, name)| {
                ADDS[i % ADDS.len()].1(b, name).unwrap()
            })
    };

    let legend = full().build().unwrap();
    assert_eq!(labels(&legend), names);

    for (method, add) in ADDS {
        assert!(
            matches!(
                add(full(), "one more"),
                Err(ChartError::InvalidConfiguration)
            ),
            "{method}"
        );
    }
}

#[test]
fn full_compact_builder_refuses_another_entry() {
    let names: Vec<String> = (0..COMPACT_ENTRIES).map(|i| format!("{i}")).collect();
    let full = || {
        names.iter().fold(Compact::new(), |b, name| {
            b.add_simple_entry(name, Rgb565::RED).unwrap()
        })
    };

    assert_eq!(labels(&full().build().unwrap()), names);
    assert!(matches!(
        full().add_simple_entry("one more", Rgb565::RED),
        Err(ChartError::InvalidConfiguration)
    ));
}

#[test]
fn standard_builder_refuses_a_label_that_does_not_fit() {
    // The limit is in bytes: "é" takes two.
    let fits = ["a".repeat(STANDARD_LABEL), "é".repeat(STANDARD_LABEL / 2)];
    let too_long = [
        "a".repeat(STANDARD_LABEL + 1),
        "é".repeat(STANDARD_LABEL / 2 + 1),
    ];

    for (method, add) in ADDS {
        for label in &fits {
            let legend = add(Standard::new(), label).unwrap().build().unwrap();
            assert_eq!(labels(&legend), [label.as_str()], "{method}");
        }
        for label in &too_long {
            assert!(
                matches!(
                    add(Standard::new(), label),
                    Err(ChartError::InvalidConfiguration)
                ),
                "{method}"
            );
        }
    }

    // The same limit holds for the entry type the builder stores.
    let entry_type = LegendEntryType::Bar {
        color: Rgb565::RED,
        border_color: None,
        border_width: 0,
    };
    assert!(StandardLegendEntry::new(&too_long[0], entry_type).is_err());
}

#[test]
fn compact_builder_refuses_a_label_that_does_not_fit() {
    let fits = "a".repeat(COMPACT_LABEL);
    let legend = Compact::new()
        .add_simple_entry(&fits, Rgb565::RED)
        .unwrap()
        .build()
        .unwrap();
    assert_eq!(labels(&legend), [fits.as_str()]);

    assert!(matches!(
        Compact::new().add_simple_entry(&"a".repeat(COMPACT_LABEL + 1), Rgb565::RED),
        Err(ChartError::InvalidConfiguration)
    ));
}
