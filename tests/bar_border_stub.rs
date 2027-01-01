//! Bars that do not fit: one whose slot begins at or past the end of the plot
//! leaves nothing behind, not even its border. Bars that are cut off partly,
//! and bars of value zero or close to it, keep their border.
//!
//! Every expected picture is built from rectangles given by hand, so the checks
//! hold for every maths backend.

#![cfg(feature = "bar")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig, Margins},
        BarChart, BarOrientation, BarWidth,
    },
    data::{point::Point2D, series::StaticDataSeries},
    style::{BorderStyle, LineStyle},
};
use embedded_graphics::{
    mock_display::MockDisplay,
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
};
use BarOrientation::{Horizontal, Vertical};

const MARGIN: u32 = 5;
/// Extent of the plot across the values' axis, that is along which bars grow.
const DEPTH: u32 = 30;
const FILL: Rgb565 = Rgb565::BLUE;
const EDGE: Rgb565 = Rgb565::RED;
const BORDER: u32 = 2;

/// `(along the row of bars, from the baseline)` to display coordinates, for a
/// plot whose corner is at (`MARGIN`, `MARGIN`).
fn rect(o: BarOrientation, pos: u32, width: u32, from: u32, length: u32) -> Rectangle {
    let m = MARGIN as i32;
    match o {
        Vertical => Rectangle::new(
            Point::new(m + pos as i32, m + (DEPTH - from - length) as i32),
            Size::new(width, length),
        ),
        Horizontal => Rectangle::new(
            Point::new(m + from as i32, m + pos as i32),
            Size::new(length, width),
        ),
    }
}

fn display() -> MockDisplay<Rgb565> {
    let mut display = MockDisplay::new();
    display.set_allow_overdraw(true);
    display.set_allow_out_of_bounds_drawing(true);
    display
}

/// What the chart shows for `values` in a plot `extent` long in the direction
/// the bars follow each other, inside a margin that a border could spill into.
fn drawn(
    o: BarOrientation,
    width: BarWidth,
    spacing: u32,
    extent: u32,
    values: &[f32],
) -> MockDisplay<Rgb565> {
    let chart = BarChart::builder()
        .orientation(o)
        .bar_width(width)
        .spacing(spacing)
        .colors(&[FILL])
        .with_border(BorderStyle::new(LineStyle::solid(EDGE).width(BORDER)))
        .build()
        .unwrap();
    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for (i, y) in values.iter().enumerate() {
        data.push(Point2D::new(i as f32, *y)).unwrap();
    }
    let config: ChartConfig<Rgb565> = ChartConfig {
        margins: Margins::all(MARGIN),
        background_color: None,
        ..ChartConfig::default()
    };
    let (w, h) = match o {
        Vertical => (extent, DEPTH),
        Horizontal => (DEPTH, extent),
    };
    let viewport = Rectangle::new(Point::zero(), Size::new(w + 2 * MARGIN, h + 2 * MARGIN));
    let mut display = display();
    chart.draw(&data, &config, viewport, &mut display).unwrap();
    display
}

/// The picture of bordered bars with exactly these rectangles.
fn bars(rects: &[Rectangle]) -> MockDisplay<Rgb565> {
    let mut display = display();
    for bar in rects {
        bar.into_styled(PrimitiveStyle::with_fill(FILL))
            .draw(&mut display)
            .unwrap();
        bar.into_styled(PrimitiveStyle::with_stroke(EDGE, BORDER))
            .draw(&mut display)
            .unwrap();
    }
    display
}

/// Bars of one value, which fill the depth of the plot: `slots` are the
/// position and visible width of each bar that should be there.
#[track_caller]
fn assert_bars(
    o: BarOrientation,
    width: BarWidth,
    spacing: u32,
    extent: u32,
    count: usize,
    slots: &[(u32, u32)],
) {
    let rects: Vec<_> = slots
        .iter()
        .map(|&(pos, w)| rect(o, pos, w, 0, DEPTH))
        .collect();
    drawn(o, width, spacing, extent, &vec![10.0; count]).assert_eq(&bars(&rects));
}

/// Fixed(20) in a plot 40 long: the third slot begins exactly at the end.
fn slot_at_the_end(o: BarOrientation) {
    assert_bars(o, BarWidth::Fixed(20), 0, 40, 12, &[(0, 20), (20, 20)]);
}

/// Fixed(20) and spacing 5 in a plot 40 long: the third slot begins at 50.
fn slot_past_the_end(o: BarOrientation) {
    assert_bars(o, BarWidth::Fixed(20), 5, 40, 12, &[(0, 20), (25, 15)]);
}

/// Auto bars are at least 1 wide: twelve, 5 apart, do not fit in 20.
fn auto_slots_past_the_end(o: BarOrientation) {
    let slots = [(0, 1), (6, 1), (12, 1), (18, 1)];
    assert_bars(o, BarWidth::Auto, 5, 20, 12, &slots);
}

/// A percentage with no whole pixel per slot: 1 pixel bars, every 5th pixel.
fn percentage_slots_past_the_end(o: BarOrientation) {
    let slots = [(0, 1), (5, 1), (10, 1), (15, 1)];
    assert_bars(o, BarWidth::Percentage(0.5), 4, 20, 12, &slots);
}

/// The third bar is cut off by the end of the plot and keeps its border there.
fn partly_cut_off(o: BarOrientation) {
    let slots = [(0, 20), (20, 20), (40, 5)];
    assert_bars(o, BarWidth::Fixed(20), 0, 45, 3, &slots);
    // Only the last pixel of the third slot is inside.
    assert_bars(
        o,
        BarWidth::Fixed(20),
        0,
        41,
        3,
        &[(0, 20), (20, 20), (40, 1)],
    );
}

/// Zero, and a value that rounds to no pixel, are 1 pixel long with a border.
fn zero_and_tiny_values(o: BarOrientation) {
    let expected = bars(&[
        rect(o, 0, 10, 0, DEPTH),
        rect(o, 10, 10, 0, 1),
        rect(o, 20, 10, 0, 1),
    ]);
    drawn(o, BarWidth::Fixed(10), 0, 40, &[1000.0, 0.0, 0.001]).assert_eq(&expected);
}

/// A share of 0 gives bars of no width: inside the plot their border is still
/// stroked, as a line in the middle of each slot.
fn zero_width_inside_the_plot(o: BarOrientation) {
    let expected = bars(&[rect(o, 10, 0, 0, DEPTH), rect(o, 30, 0, 0, DEPTH)]);
    drawn(o, BarWidth::Percentage(0.0), 0, 40, &[10.0, 10.0]).assert_eq(&expected);
}

macro_rules! both_orientations {
    ($($case:ident),*) => {
        mod vertical {
            $(#[test] fn $case() { super::$case(super::Vertical) })*
        }
        mod horizontal {
            $(#[test] fn $case() { super::$case(super::Horizontal) })*
        }
    };
}

both_orientations!(
    slot_at_the_end,
    slot_past_the_end,
    auto_slots_past_the_end,
    percentage_slots_past_the_end,
    partly_cut_off,
    zero_and_tiny_values,
    zero_width_inside_the_plot
);
