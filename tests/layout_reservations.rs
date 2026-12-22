//! `ChartLayout` reservations and the positioning helpers of `layout`.

use embedded_charts::{
    chart::traits::Margins,
    error::LayoutError,
    layout::{ChartLayout, ComponentPositioning, LegendPosition, Viewport},
};
use embedded_graphics::{prelude::*, primitives::Rectangle};

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

fn layout() -> ChartLayout {
    ChartLayout::new(rect(0, 0, 400, 300))
}

#[test]
fn margins_after_a_title_stay_below_it() {
    let layout = layout()
        .with_title(30)
        .unwrap()
        .with_margins(Margins::all(10));
    assert_eq!(layout.title_area, Some(rect(0, 0, 400, 30)));
    assert_eq!(layout.chart_area, rect(10, 40, 380, 250));
}

#[test]
fn zero_margins_after_an_axis_keep_it_reserved() {
    let layout = layout()
        .with_x_axis(20)
        .unwrap()
        .with_margins(Margins::all(0));
    assert_eq!(layout.chart_area, rect(0, 0, 400, 280));
}

#[test]
fn margins_first_are_taken_from_the_total_area() {
    let margins = Margins::new(1, 2, 3, 4);
    let total = rect(5, 6, 400, 300);
    assert_eq!(
        ChartLayout::new(total).with_margins(margins).chart_area,
        margins.apply_to(total)
    );
}
