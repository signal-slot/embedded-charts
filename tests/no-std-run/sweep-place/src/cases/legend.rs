//! The two legends, drawn into the viewport of the case.

use super::{color, Target};
use crate::rng::Rng;
use embedded_charts::{
    heapless::String,
    legend::{
        types::{MarkerShape, MarkerStyle, SymbolShape},
        DefaultLegend, DefaultLegendRenderer, LegendBuilder, LegendEntryType, LegendOrientation,
        LegendPosition, LegendRenderer, LegendStyle, StandardLegendBuilder, StandardLegendRenderer,
    },
    prelude::*,
    style::LinePattern,
};

pub fn legend<D: Target>(rng: &mut Rng, at: Rectangle, target: &mut D) -> ChartResult<()> {
    let orientation = rng.pick(&[LegendOrientation::Vertical, LegendOrientation::Horizontal]);
    let style = style(rng);
    let entries = rng.uint(1, 6);
    if rng.one_in(2) {
        let mut b = StandardLegendBuilder::<Rgb565>::new()
            .position(LegendPosition::Right)
            .orientation(orientation)
            .style(style);
        for _ in 0..entries {
            b = b.add_entry(&label(rng), entry(rng))?;
        }
        StandardLegendRenderer::new().render(&b.build()?, at, target)
    } else {
        let mut legend = DefaultLegend::<Rgb565>::new(LegendPosition::Right);
        legend.set_orientation(orientation);
        legend.set_style(style);
        for _ in 0..entries {
            legend.add_entry(&label(rng), entry(rng))?;
        }
        DefaultLegendRenderer::new().render(&legend, at, target)
    }
}

fn style(rng: &mut Rng) -> LegendStyle<Rgb565> {
    let mut style = match rng.uint(0, 3) {
        0 => LegendStyle::new(),
        1 => LegendStyle::minimal(),
        2 => LegendStyle::professional(),
        _ => LegendStyle::compact(),
    };
    if rng.one_in(2) {
        style.background.color = Some(color(rng));
        style.spacing.entry_spacing = rng.uint(0, 8);
        style.spacing.symbol_text_gap = rng.uint(0, 8);
        style.text.line_height = rng.uint(1, 16);
    }
    style
}

/// 1 to 8 printable ASCII characters.
fn label(rng: &mut Rng) -> String<8> {
    let mut label = String::new();
    for _ in 0..rng.uint(1, 8) {
        // Never full.
        let _ = label.push(char::from(rng.uint(0x21, 0x7E) as u8));
    }
    label
}

fn entry(rng: &mut Rng) -> LegendEntryType<Rgb565> {
    let color = color(rng);
    let border_color = rng.one_in(2).then(|| super::color(rng));
    let border_width = rng.uint(0, 3);
    match rng.uint(0, 4) {
        0 => LegendEntryType::Bar {
            color,
            border_color,
            border_width,
        },
        1 => LegendEntryType::Pie {
            color,
            border_color,
            border_width,
        },
        2 => LegendEntryType::Custom {
            color,
            shape: rng.pick(&[
                SymbolShape::Circle,
                SymbolShape::Square,
                SymbolShape::Triangle,
                SymbolShape::Diamond,
                SymbolShape::Star,
                SymbolShape::Cross,
            ]),
            size: rng.uint(1, 16),
        },
        _ => LegendEntryType::Line {
            color,
            width: rng.uint(1, 4),
            pattern: rng.pick(&[LinePattern::Solid, LinePattern::Dashed, LinePattern::Dotted]),
            marker: rng.one_in(2).then(|| marker(rng)),
        },
    }
}

fn marker(rng: &mut Rng) -> MarkerStyle<Rgb565> {
    let shape = rng.pick(&[
        MarkerShape::Circle,
        MarkerShape::Square,
        MarkerShape::Triangle,
        MarkerShape::Diamond,
        MarkerShape::Cross,
        MarkerShape::Plus,
    ]);
    MarkerStyle::new(shape, color(rng), rng.uint(1, 10), rng.one_in(2))
}
