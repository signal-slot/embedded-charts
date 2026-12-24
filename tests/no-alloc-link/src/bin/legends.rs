//! No-alloc link guard (issue #50): legend builders, legend types, positions,
//! styles and the default and standard renderers. Compact and custom legends
//! have no renderer of their own, so their entries draw their symbols.
#![no_std]
#![no_main]

#[path = "../common.rs"]
mod common;

use common::{NullTarget, H, W};
use core::hint::black_box;
use embedded_charts::legend::{
    builder::presets,
    style::{Margins, Padding, SymbolQuality, TextAlignment},
    types::{
        CompactLegendEntry, CustomLayoutParams, CustomLegendEntry, MarkerShape, MarkerStyle,
        StandardLegendEntry, SymbolShape,
    },
    BackgroundStyle, CompactLegend, CompactLegendBuilder, CustomLegend, CustomLegendBuilder,
    DefaultLegend, DefaultLegendEntry, DefaultLegendRenderer, Legend, LegendAlignment,
    LegendBuilder, LegendEntry, LegendEntryType, LegendMargins, LegendOrientation, LegendPosition,
    LegendRenderer, LegendStyle, PositionCalculator, SpacingStyle, StandardLegend,
    StandardLegendBuilder, StandardLegendRenderer, SymbolStyle, TextStyle,
};
use embedded_charts::style::LinePattern;
use embedded_graphics::{
    geometry::Size,
    pixelcolor::{Rgb565, WebColors},
    prelude::{Point, RgbColor},
    primitives::Rectangle,
};

const ORIENTATIONS: [LegendOrientation; 2] =
    [LegendOrientation::Vertical, LegendOrientation::Horizontal];

/// Every marker shape with the line pattern and fill it is drawn with.
const MARKERS: [(MarkerShape, LinePattern, bool); 6] = [
    (MarkerShape::Circle, LinePattern::Solid, true),
    (MarkerShape::Square, LinePattern::Dashed, false),
    (MarkerShape::Triangle, LinePattern::Dotted, true),
    (MarkerShape::Diamond, LinePattern::DashDot, false),
    (MarkerShape::Cross, LinePattern::Custom, true),
    (MarkerShape::Plus, LinePattern::Solid, false),
];

const SHAPES: [SymbolShape; 6] = [
    SymbolShape::Circle,
    SymbolShape::Square,
    SymbolShape::Triangle,
    SymbolShape::Diamond,
    SymbolShape::Star,
    SymbolShape::Cross,
];

// The sections in `main` are kept out of line: merged into one frame, their
// legends take more than half of the RAM as stack.

/// Folds `v` into the running result, so that computed values stay used.
fn mix(sum: &mut u32, v: u32) {
    *sum = sum.rotate_left(5).wrapping_add(black_box(v));
}

fn mix_size(sum: &mut u32, size: Size) {
    mix(sum, size.width);
    mix(sum, size.height);
}

fn mix_rect(sum: &mut u32, rect: Rectangle) {
    mix(sum, rect.top_left.x as u32);
    mix(sum, rect.top_left.y as u32);
    mix_size(sum, rect.size);
}

fn viewport() -> Rectangle {
    black_box(Rectangle::new(Point::new(2, 2), Size::new(W - 4, H - 4)))
}

/// Line with each marker, bordered bar, pie and each custom symbol.
fn entry_type(i: usize) -> LegendEntryType<Rgb565> {
    let color = black_box(Rgb565::CSS_ORANGE);
    match i {
        0..=5 => {
            let (shape, pattern, filled) = MARKERS[i];
            LegendEntryType::Line {
                color,
                width: black_box(1),
                pattern: black_box(pattern),
                marker: Some(MarkerStyle::new(
                    black_box(shape),
                    color,
                    black_box(9),
                    black_box(filled),
                )),
            }
        }
        6 => LegendEntryType::Bar {
            color,
            border_color: Some(Rgb565::WHITE),
            border_width: black_box(2),
        },
        7 => LegendEntryType::Pie {
            color,
            border_color: None,
            border_width: black_box(0),
        },
        _ => LegendEntryType::Custom {
            color,
            shape: black_box(SHAPES[(i - 8) % SHAPES.len()]),
            size: black_box(9),
        },
    }
}

const ENTRY_TYPES: usize = 8 + SHAPES.len();

/// The `LegendEntry` methods, the same for all four entry types.
fn exercise_entry<E: LegendEntry<Rgb565>>(
    entry: &mut E,
    style: &LegendStyle<Rgb565>,
    target: &mut NullTarget,
    sum: &mut u32,
) {
    let _ = entry.set_label(black_box("Flow"));
    mix(sum, entry.label().len() as u32);
    entry.set_visible(black_box(false));
    mix(sum, u32::from(entry.is_visible()));
    entry.set_visible(black_box(true));
    for i in 0..ENTRY_TYPES {
        entry.set_entry_type(entry_type(i));
        black_box(entry.entry_type());
        mix_size(sum, entry.calculate_size(style));
        let bounds = black_box(Rectangle::new(Point::new(4, 4), Size::new(20, 12)));
        let _ = entry.render_symbol(bounds, &style.symbol, target);
    }
}

/// The `Legend` trait methods, the same for all four legend types.
fn exercise_legend<L: Legend<Rgb565>>(legend: &mut L, sum: &mut u32) {
    for position in positions() {
        legend.set_position(black_box(position));
        black_box(legend.position());
    }
    for orientation in ORIENTATIONS {
        legend.set_orientation(black_box(orientation));
        black_box(legend.orientation());
        mix_size(sum, legend.calculate_size());
    }
    for entry in legend.entries_mut() {
        entry.set_visible(black_box(true));
    }
    mix(sum, legend.entries().len() as u32);
    mix(sum, legend.visible_entry_count() as u32);
    let _ = legend.remove_entry(black_box(0));
    legend.clear_entries();
    mix(sum, u32::from(legend.is_empty()));
}

fn positions() -> [LegendPosition; 10] {
    let point = black_box(Point::new(3, 5));
    [
        LegendPosition::Top,
        LegendPosition::Bottom,
        LegendPosition::Left,
        LegendPosition::Right,
        LegendPosition::TopLeft,
        LegendPosition::TopRight,
        LegendPosition::BottomLeft,
        LegendPosition::BottomRight,
        LegendPosition::Custom(point),
        LegendPosition::Floating(point),
    ]
}

#[inline(never)]
fn styles(sum: &mut u32) -> [LegendStyle<Rgb565>; 6] {
    let color = black_box(Rgb565::CYAN);
    let n = black_box(3u32);

    let padding = [
        Padding::all(n),
        Padding::symmetric(n, n + 1),
        Padding::new(n, n + 1, n + 2, n + 3),
        Padding::default(),
    ];
    for p in black_box(padding) {
        mix(sum, p.horizontal());
        mix(sum, p.vertical());
    }
    let margins = [
        Margins::all(n),
        Margins::symmetric(n, n + 1),
        Margins::new(n, n + 1, n + 2, n + 3),
        Margins::default(),
    ];
    for m in black_box(margins) {
        mix(sum, m.horizontal());
        mix(sum, m.vertical());
    }

    let mut text = TextStyle::<Rgb565>::default()
        .with_color(color)
        .with_font_size(n)
        .with_line_height(black_box(11))
        .with_char_width(black_box(6))
        .with_max_text_width(black_box(40));
    for alignment in [
        TextAlignment::default(),
        TextAlignment::Center,
        TextAlignment::Right,
    ] {
        text = text.with_alignment(black_box(alignment));
    }
    let mut symbol = SymbolStyle::<Rgb565>::default()
        .with_size(n)
        .with_border_width(n)
        .with_default_color(color);
    for quality in [
        SymbolQuality::Fast,
        SymbolQuality::default(),
        SymbolQuality::High,
    ] {
        symbol = symbol.with_quality(black_box(quality));
    }
    let background = BackgroundStyle::<Rgb565>::default()
        .with_color(Some(color))
        .with_border_color(Some(color))
        .with_border_width(n)
        .with_corner_radius(n)
        .with_opacity(black_box(200));
    let spacing = SpacingStyle::default()
        .with_symbol_width(black_box(20))
        .with_symbol_text_gap(n)
        .with_entry_spacing(black_box(1))
        .with_padding(black_box(padding[0]))
        .with_margins(black_box(margins[0]));

    let custom = LegendStyle::new()
        .with_text(text)
        .with_symbol(symbol)
        .with_background(background)
        .with_spacing(spacing);

    black_box([
        custom,
        LegendStyle::new(),
        LegendStyle::default(),
        LegendStyle::minimal(),
        LegendStyle::professional(),
        LegendStyle::compact(),
    ])
}

#[inline(never)]
fn position_calculator(sum: &mut u32) {
    let chart = black_box(Rectangle::new(Point::zero(), Size::new(W, H)));
    let plot = black_box(Rectangle::new(Point::new(4, 4), Size::new(40, 30)));
    let n = black_box(2u32);
    let margins = [
        LegendMargins::default(),
        LegendMargins::all(n),
        LegendMargins::symmetric(n, n + 1),
        LegendMargins::new(n, n + 1, n + 2, n + 3),
        LegendMargins::all(n)
            .with_top(n + 1)
            .with_right(n + 2)
            .with_bottom(n + 3)
            .with_left(n + 4),
    ];
    for m in black_box(margins) {
        mix(sum, m.horizontal());
        mix(sum, m.vertical());
        for alignment in [
            LegendAlignment::Start,
            LegendAlignment::Center,
            LegendAlignment::End,
        ] {
            let calculator = PositionCalculator::new(chart, plot)
                .with_margins(m)
                .with_alignment(black_box(alignment));
            for position in positions() {
                let size = black_box(Size::new(20, 10));
                if let Ok(rect) = calculator.calculate_legend_rect(position, size) {
                    mix_rect(sum, rect);
                }
                if let Ok(rect) = calculator.calculate_adjusted_plot_area(position, size) {
                    mix_rect(sum, rect);
                }
                if let Ok(fits) = calculator.validate_legend_fit(position, size) {
                    mix(sum, u32::from(fits));
                }
            }
        }
    }
}

#[inline(never)]
fn default_legend(styles: &[LegendStyle<Rgb565>; 6], target: &mut NullTarget, sum: &mut u32) {
    let mut legend = DefaultLegend::<Rgb565>::new(black_box(LegendPosition::Right));
    for i in 0..3 {
        let _ = legend.add_entry(black_box("Temp"), entry_type(i * 3));
    }
    if let Ok(entry) = DefaultLegendEntry::new(black_box("Hidden"), entry_type(6)) {
        let _ = Legend::add_entry(&mut legend, entry.with_visible(black_box(false)));
    }
    if let Ok(mut entry) = DefaultLegendEntry::new(black_box("Rain"), entry_type(7)) {
        exercise_entry(&mut entry, &styles[0], target, sum);
        let _ = Legend::add_entry(&mut legend, entry);
    }

    let renderer = DefaultLegendRenderer::<Rgb565>::new();
    for style in styles {
        legend.set_style(style.clone());
        for orientation in ORIENTATIONS {
            legend.set_orientation(black_box(orientation));
            mix_size(sum, legend.calculate_size());
            let _ = renderer.render(black_box(&legend), viewport(), target);
            if let Ok(layout) = renderer.calculate_layout(&legend, viewport()) {
                for (entry, &bounds) in legend.entries().iter().zip(&layout) {
                    let _ = renderer.render_entry(entry, bounds, target);
                }
            }
        }
    }
    black_box((legend.position(), legend.orientation(), legend.style()));
    exercise_legend(&mut legend, sum);
}

/// A standard legend with one entry from each of the builder's add methods.
fn standard_builder(style: LegendStyle<Rgb565>) -> Option<StandardLegend<Rgb565>> {
    let color = black_box(Rgb565::GREEN);
    let marker = MarkerStyle::new(MarkerShape::Circle, color, black_box(5), false)
        .with_shape(black_box(MarkerShape::Diamond))
        .with_color(color)
        .with_size(black_box(7))
        .with_filled(black_box(true));
    StandardLegendBuilder::<Rgb565>::default()
        .add_line_entry(black_box("Gone"), color)
        .ok()?
        .clear_entries()
        .minimal_style()
        .professional_style()
        .compact_style()
        .style(style)
        .position(black_box(LegendPosition::Bottom))
        .orientation(black_box(LegendOrientation::Horizontal))
        .alignment(black_box(LegendAlignment::Center))
        .margins(black_box(LegendMargins::all(1)))
        .add_line_entry(black_box("A"), color)
        .ok()?
        .add_line_entry_with_marker(black_box("B"), color, marker)
        .ok()?
        .add_bar_entry(black_box("C"), color)
        .ok()?
        .add_bar_entry_with_border(black_box("D"), color, Rgb565::WHITE, black_box(1))
        .ok()?
        .add_pie_entry(black_box("E"), color)
        .ok()?
        .add_custom_entry(black_box("F"), color, black_box(SymbolShape::Star), 9)
        .ok()?
        .add_entry(black_box("G"), entry_type(3))
        .ok()?
        .build()
        .ok()
}

#[inline(never)]
fn standard_legend(styles: &[LegendStyle<Rgb565>; 6], target: &mut NullTarget, sum: &mut u32) {
    let renderer = StandardLegendRenderer::<Rgb565>::new();
    for style in styles {
        let Some(mut legend) = standard_builder(style.clone()) else {
            continue;
        };
        for orientation in ORIENTATIONS {
            legend.set_orientation(black_box(orientation));
            mix_size(sum, legend.calculate_size());
            let _ = renderer.render(black_box(&legend), viewport(), target);
            if let Ok(layout) = renderer.calculate_layout(&legend, viewport()) {
                for (entry, &bounds) in legend.entries().iter().zip(&layout) {
                    let _ = renderer.render_entry(entry, bounds, target);
                }
            }
        }
    }

    let mut legend = StandardLegend::<Rgb565>::new(black_box(LegendPosition::Left));
    legend.set_style(styles[0].clone());
    black_box(legend.style());
    if let Ok(mut entry) = StandardLegendEntry::new(black_box("Std"), entry_type(0)) {
        exercise_entry(&mut entry, &styles[0], target, sum);
        let _ = legend.add_entry(entry);
    }
    exercise_legend(&mut legend, sum);

    // The presets.
    let builders = [
        presets::right_legend::<Rgb565>(),
        presets::bottom_legend(),
        presets::professional_legend(),
        presets::floating_legend(black_box(Point::new(6, 6))),
        StandardLegendBuilder::new(),
    ];
    for builder in builders {
        if let Ok(legend) = builder
            .add_bar_entry(black_box("P"), Rgb565::RED)
            .and_then(LegendBuilder::build)
        {
            let _ = renderer.render(black_box(&legend), viewport(), target);
        }
    }
}

#[inline(never)]
fn compact_legend(styles: &[LegendStyle<Rgb565>; 6], target: &mut NullTarget, sum: &mut u32) {
    for builder in [
        CompactLegendBuilder::<Rgb565>::new(),
        CompactLegendBuilder::default(),
        presets::minimal_legend(),
    ] {
        let builder = builder
            .position(black_box(LegendPosition::TopLeft))
            .orientation(black_box(LegendOrientation::Horizontal))
            .add_simple_entry(black_box("cpu"), Rgb565::YELLOW);
        if let Ok(legend) = builder.and_then(LegendBuilder::build) {
            for entry in black_box(&legend).entries() {
                let _ = entry.render_symbol(viewport(), &styles[5].symbol, target);
            }
        }
    }

    let mut legend = CompactLegend::<Rgb565>::new(black_box(LegendPosition::Top));
    legend.set_orientation(black_box(LegendOrientation::Horizontal));
    legend.set_style(styles[5].clone());
    if let Ok(mut entry) = CompactLegendEntry::new(black_box("ram"), entry_type(1)) {
        exercise_entry(&mut entry, &styles[5], target, sum);
        let _ = legend.add_entry(entry.clone().with_visible(black_box(false)));
        let _ = Legend::add_entry(&mut legend, entry);
    }
    exercise_legend(&mut legend, sum);
}

#[inline(never)]
fn custom_legend(styles: &[LegendStyle<Rgb565>; 6], target: &mut NullTarget, sum: &mut u32) {
    let params = CustomLayoutParams::default()
        .with_entry_spacing(black_box(2))
        .with_symbol_size(black_box(10))
        .with_text_offset(black_box(Point::new(12, 0)))
        .with_auto_layout(black_box(false));
    for builder in [
        CustomLegendBuilder::<Rgb565>::new(),
        CustomLegendBuilder::default(),
    ] {
        let built = builder
            .position(black_box(LegendPosition::BottomRight))
            .orientation(black_box(LegendOrientation::Horizontal))
            .layout_params(params.clone())
            .entry_spacing(black_box(3))
            .symbol_size(black_box(8))
            .auto_layout(black_box(true))
            .build();
        if let Ok(legend) = built {
            mix_size(sum, black_box(&legend).calculate_size());
        }
    }

    let mut legend = CustomLegend::<Rgb565>::new(black_box(LegendPosition::BottomLeft));
    legend.set_orientation(black_box(LegendOrientation::Horizontal));
    legend.set_style(styles[0].clone());
    legend.set_layout_params(black_box(params));
    if let Ok(mut entry) = CustomLegendEntry::new(black_box("net"), entry_type(2)) {
        exercise_entry(&mut entry, &styles[0], target, sum);
        let _ = legend.add_entry(entry.clone());
        let _ = Legend::add_entry(&mut legend, entry);
    }
    exercise_legend(&mut legend, sum);
}

#[cfg_attr(target_arch = "arm", cortex_m_rt::entry)]
#[cfg_attr(target_arch = "riscv32", riscv_rt::entry)]
fn main() -> ! {
    let mut target = NullTarget::new();
    let mut sum = 0;

    let styles = styles(&mut sum);
    position_calculator(&mut sum);
    default_legend(&styles, &mut target, &mut sum);
    standard_legend(&styles, &mut target, &mut sum);
    compact_legend(&styles, &mut target, &mut sum);
    custom_legend(&styles, &mut target, &mut sum);

    black_box((sum, target.checksum()));
    loop {
        core::hint::spin_loop();
    }
}
