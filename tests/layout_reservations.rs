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

#[test]
fn a_legend_must_fit_in_both_dimensions() {
    use LegendPosition::{Bottom, Left, Right, Top};

    for (position, size) in [
        (Right, Size::new(50, 1000)),
        (Left, Size::new(50, 301)),
        (Bottom, Size::new(1000, 20)),
        (Top, Size::new(401, 20)),
    ] {
        assert!(
            matches!(
                layout().with_legend(position, size),
                Err(LayoutError::InsufficientSpace)
            ),
            "{position:?} {size:?}"
        );
    }

    // As long as the chart area across the legend is enough.
    for (position, size) in [
        (Right, Size::new(50, 300)),
        (Left, Size::new(50, 300)),
        (Bottom, Size::new(400, 20)),
        (Top, Size::new(400, 20)),
    ] {
        let layout = layout().with_legend(position, size).unwrap();
        assert_eq!(layout.legend_area.unwrap().size, size, "{position:?}");
    }
}

#[test]
fn both_axis_orders_give_the_same_areas() {
    let start = || layout().with_margins(Margins::all(10));
    let xy = start().with_x_axis(20).unwrap().with_y_axis(30).unwrap();
    let yx = start().with_y_axis(30).unwrap().with_x_axis(20).unwrap();

    for layout in [xy, yx] {
        assert_eq!(layout.chart_area, rect(40, 10, 350, 260));
        assert_eq!(layout.x_axis_area, Some(rect(40, 270, 350, 20)));
        assert_eq!(layout.y_axis_area, Some(rect(10, 10, 30, 280)));
    }
}

#[test]
fn a_y_axis_does_not_run_into_a_legend_under_the_chart() {
    let layout = layout()
        .with_x_axis(20)
        .unwrap()
        .with_legend(LegendPosition::Bottom, Size::new(400, 50))
        .unwrap()
        .with_y_axis(30)
        .unwrap();
    assert_eq!(layout.legend_area, Some(rect(0, 230, 400, 50)));
    assert_eq!(layout.y_axis_area, Some(rect(0, 0, 30, 230)));
    assert_eq!(layout.x_axis_area, Some(rect(30, 280, 370, 20)));
}

#[test]
fn distribution_rejects_a_component_larger_than_the_container() {
    let container = rect(10, 20, 100, 50);
    let small = Size::new(10, 10);

    for large in [Size::new(10, 51), Size::new(101, 10)] {
        for sizes in [[small, large], [large, small]] {
            let horizontal = ComponentPositioning::distribute_horizontal(&sizes, container, 0);
            let vertical = ComponentPositioning::distribute_vertical(&sizes, container, 0);
            assert!(
                matches!(horizontal, Err(LayoutError::InsufficientSpace)),
                "horizontal {sizes:?}: {horizontal:?}"
            );
            assert!(
                matches!(vertical, Err(LayoutError::InsufficientSpace)),
                "vertical {sizes:?}: {vertical:?}"
            );
        }
    }
}

#[test]
fn distribution_accepts_a_component_as_large_as_the_container() {
    let container = rect(10, 20, 100, 50);
    let sizes = [container.size];

    let horizontal = ComponentPositioning::distribute_horizontal(&sizes, container, 7).unwrap();
    let vertical = ComponentPositioning::distribute_vertical(&sizes, container, 7).unwrap();
    assert_eq!(horizontal.as_slice(), [container.top_left]);
    assert_eq!(vertical.as_slice(), [container.top_left]);
}

#[test]
fn data_just_outside_the_bounds_is_not_visible() {
    let viewport = Viewport::new(rect(0, 0, 100, 100));
    let data = rect(0, 0, 1000, 1000);

    let screen = viewport.transform_point(Point::new(-9, -9), data);
    assert_eq!(screen, Point::new(-1, -1));
    assert!(!viewport.is_point_visible(screen));

    // In-range data is unchanged.
    let screen = viewport.transform_point(Point::new(9, 19), data);
    assert_eq!(screen, Point::new(0, 1));
}

#[test]
fn transform_point_does_not_panic_on_extreme_values() {
    let coordinates = [i32::MIN, -1, 0, 1, i32::MAX];
    let sizes = [0, 1, u32::MAX];
    let zooms = [f32::NAN, f32::NEG_INFINITY, -1.0, 0.0, 1.0, f32::INFINITY];

    for position in coordinates {
        for value in coordinates {
            for size in sizes {
                for zoom in zooms {
                    let area = rect(position, position, size, size);
                    let mut viewport =
                        Viewport::new(area).with_offset(Point::new(position, position));
                    viewport.zoom = zoom;
                    viewport.transform_point(Point::new(value, value), area);
                }
            }
        }
    }
}
