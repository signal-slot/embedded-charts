//! Legends: entries, styles, layout and position.

use super::{area, COLORS, PATTERNS};
use crate::{Frame, Rng, Sum};
use embedded_charts::heapless::String;
use embedded_charts::legend::types::{MarkerShape, MarkerStyle, SymbolShape};
use embedded_charts::legend::{
    DefaultLegend, DefaultLegendRenderer, Legend, LegendAlignment, LegendBuilder, LegendEntry,
    LegendEntryType, LegendMargins, LegendOrientation, LegendPosition, LegendRenderer, LegendStyle,
    PositionCalculator, StandardLegendBuilder, StandardLegendRenderer,
};
use embedded_graphics::{
    geometry::{Dimensions, Point, Size},
    pixelcolor::Rgb565,
};

pub fn legend(rng: &mut Rng, frame: &mut Frame, sum: &mut Sum) -> bool {
    let position = position(rng);
    let orientation = rng.pick(&[LegendOrientation::Vertical, LegendOrientation::Horizontal]);
    let style = style(rng);
    // The two kinds hold 16 and 8 entries.
    if rng.flag() {
        let mut builder = StandardLegendBuilder::<Rgb565>::new()
            .position(position)
            .orientation(orientation)
            .style(style);
        for _ in 0..rng.index(11) {
            builder = match builder.add_entry(&label(rng), entry(rng)) {
                Ok(builder) => builder,
                Err(_) => return false,
            };
        }
        let Ok(mut legend) = builder.build() else {
            return false;
        };
        for entry in legend.entries_mut() {
            if rng.one_in(8) {
                entry.set_visible(false);
            }
        }
        let size = legend.calculate_size();
        draw(
            rng,
            &StandardLegendRenderer::new(),
            &legend,
            position,
            size,
            frame,
            sum,
        )
    } else {
        let mut legend = DefaultLegend::<Rgb565>::new(position);
        legend.set_orientation(orientation);
        legend.set_style(style);
        for _ in 0..rng.index(9) {
            if legend.add_entry(&label(rng), entry(rng)).is_err() {
                return false;
            }
        }
        let size = legend.calculate_size();
        draw(
            rng,
            &DefaultLegendRenderer::new(),
            &legend,
            position,
            size,
            frame,
            sum,
        )
    }
}

/// Places a legend of `size` in the frame and draws it there.
fn draw<R: LegendRenderer<Rgb565>>(
    rng: &mut Rng,
    renderer: &R,
    legend: &R::Legend,
    position: LegendPosition,
    size: Size,
    frame: &mut Frame,
    sum: &mut Sum,
) -> bool {
    let calculator = PositionCalculator::new(frame.bounding_box(), area(rng, 16, 16))
        .with_margins(LegendMargins::new(
            rng.uint(0, 9),
            rng.uint(0, 9),
            rng.uint(0, 9),
            rng.uint(0, 9),
        ))
        .with_alignment(rng.pick(&[
            LegendAlignment::Start,
            LegendAlignment::Center,
            LegendAlignment::End,
        ]));
    let (Ok(at), Ok(plot), Ok(fits)) = (
        calculator.calculate_legend_rect(position, size),
        calculator.calculate_adjusted_plot_area(position, size),
        calculator.validate_legend_fit(position, size),
    ) else {
        return false;
    };
    sum.rect(at);
    sum.rect(plot);
    sum.bool(fits);
    // An error for more than 8 visible entries, which are drawn all the same.
    let layout = renderer.calculate_layout(legend, at);
    sum.bool(layout.is_ok());
    for bounds in layout.iter().flatten() {
        sum.rect(*bounds);
    }
    renderer.render(legend, at, frame).is_ok()
}

fn position(rng: &mut Rng) -> LegendPosition {
    let point = Point::new(rng.int(-20, 100), rng.int(-10, 50));
    rng.pick(&[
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
    ])
}

fn style(rng: &mut Rng) -> LegendStyle<Rgb565> {
    let mut style = match rng.index(4) {
        0 => LegendStyle::new(),
        1 => LegendStyle::minimal(),
        2 => LegendStyle::professional(),
        _ => LegendStyle::compact(),
    };
    if rng.flag() {
        style.background.color = Some(rng.pick(&COLORS));
        style.spacing.entry_spacing = rng.uint(0, 8);
        style.spacing.symbol_text_gap = rng.uint(0, 8);
        style.text.line_height = rng.uint(1, 16);
    }
    style
}

/// Up to 9 characters, printable ASCII and a few that the font does not have.
fn label(rng: &mut Rng) -> String<32> {
    let mut label = String::new();
    for _ in 0..rng.index(10) {
        let c = if rng.one_in(12) {
            rng.pick(&['°', 'é', 'µ', '電'])
        } else {
            char::from(rng.uint(0x20, 0x7E) as u8)
        };
        // Never full: 9 characters of at most 3 bytes.
        let _ = label.push(c);
    }
    label
}

fn entry(rng: &mut Rng) -> LegendEntryType<Rgb565> {
    let color = rng.pick(&COLORS);
    let border_color = rng.flag().then(|| rng.pick(&COLORS));
    let border_width = rng.uint(0, 4);
    match rng.index(5) {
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
            size: rng.uint(0, 20),
        },
        _ => LegendEntryType::Line {
            color,
            width: rng.uint(0, 4),
            pattern: rng.pick(&PATTERNS),
            marker: rng.flag().then(|| marker(rng)),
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
    MarkerStyle::new(shape, rng.pick(&COLORS), rng.uint(0, 16), rng.flag())
}
