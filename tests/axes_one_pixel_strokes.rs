//! A stroke one pixel long keeps its direction: its width goes across it.

use embedded_charts::axes::{
    Axis, AxisOrientation, AxisPosition, AxisRenderer, AxisStyle, DefaultAxisRenderer, LinearAxis,
    TickStyle,
};
use embedded_charts::error::ChartError;
use embedded_charts::style::LineStyle;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use std::collections::BTreeSet;

fn rect(x: i32, y: i32, w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(w, h))
}

/// Every pixel drawn, also outside its 64x64 area.
struct Canvas(BTreeSet<(i32, i32)>);

impl OriginDimensions for Canvas {
    fn size(&self) -> Size {
        Size::new(64, 64)
    }
}

impl DrawTarget for Canvas {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.0.extend(pixels.into_iter().map(|p| (p.0.x, p.0.y)));
        Ok(())
    }
}

fn cells(x: core::ops::Range<i32>, y: core::ops::Range<i32>) -> BTreeSet<(i32, i32)> {
    x.flat_map(|x| y.clone().map(move |y| (x, y))).collect()
}

fn draw(vertical: bool, line: bool, area: Rectangle) -> BTreeSet<(i32, i32)> {
    let (orientation, position) = if vertical {
        (AxisOrientation::Vertical, AxisPosition::Left)
    } else {
        (AxisOrientation::Horizontal, AxisPosition::Bottom)
    };
    let stroke = LineStyle::solid(Rgb565::RED).width(3);
    let style = AxisStyle::new()
        .with_axis_line(stroke)
        .with_grid_lines(stroke)
        .with_major_ticks(TickStyle::new(Rgb565::RED, 0).with_width(3));
    // One tick, in the middle
    let axis = LinearAxis::new(5.0f32, 5.0, orientation, position)
        .with_style(style)
        .show_line(line)
        .show_ticks(!line)
        .show_labels(false);
    let mut canvas = Canvas(BTreeSet::new());
    axis.draw(area, &mut canvas).unwrap();
    canvas.0
}

#[test]
fn an_axis_line_one_pixel_long_is_as_wide_as_a_longer_one() {
    assert_eq!(draw(true, true, rect(10, 20, 31, 1)), cells(9..12, 20..21));
    assert_eq!(draw(true, true, rect(10, 20, 31, 2)), cells(9..12, 20..22));
    assert_eq!(
        draw(false, true, rect(10, 20, 1, 31)),
        cells(10..11, 49..52)
    );
}

#[test]
fn a_tick_of_length_zero_is_as_wide_as_a_longer_one() {
    assert_eq!(
        draw(false, false, rect(10, 20, 31, 11)),
        cells(24..27, 30..31)
    );
    assert_eq!(
        draw(true, false, rect(10, 20, 31, 11)),
        cells(10..11, 24..27)
    );
}

#[test]
fn a_grid_line_one_pixel_long_is_as_wide_as_a_longer_one() {
    let stroke = LineStyle::solid(Rgb565::RED).width(3);
    let axis = LinearAxis::new(
        5.0f32,
        5.0,
        AxisOrientation::Horizontal,
        AxisPosition::Bottom,
    )
    .with_style(AxisStyle::new().with_grid_lines(stroke))
    .show_grid(true);
    let area = rect(10, 20, 31, 1);
    let mut canvas = Canvas(BTreeSet::new());
    axis.draw_grid_lines(area, area, &mut canvas).unwrap();
    assert_eq!(canvas.0, cells(24..27, 20..21));
}

/// Even widths have their extra pixel on the same side as a longer line.
#[test]
fn a_vertical_line_one_pixel_long_is_in_the_columns_of_a_longer_one() {
    let columns = |width: u32, height: u32| -> BTreeSet<i32> {
        let axis = LinearAxis::new(5.0f32, 5.0, AxisOrientation::Vertical, AxisPosition::Left)
            .with_style(AxisStyle::new().with_axis_line(LineStyle::solid(Rgb565::RED).width(width)))
            .show_ticks(false)
            .show_labels(false);
        let mut canvas = Canvas(BTreeSet::new());
        axis.draw(rect(20, 20, 31, height), &mut canvas).unwrap();
        canvas.0.into_iter().map(|(x, _)| x).collect()
    };
    for width in 1..=8 {
        assert_eq!(columns(width, 1).len(), width as usize);
        assert_eq!(columns(width, 1), columns(width, 2), "width {width}");
    }
}

/// The grid lines of a vertical axis are horizontal.
#[test]
fn a_horizontal_grid_line_one_pixel_long_is_as_wide_as_a_longer_one() {
    let stroke = LineStyle::solid(Rgb565::RED).width(3);
    let axis = LinearAxis::new(5.0f32, 5.0, AxisOrientation::Vertical, AxisPosition::Left)
        .with_style(AxisStyle::new().with_grid_lines(stroke))
        .show_grid(true);
    let area = rect(10, 20, 1, 31);
    let mut canvas = Canvas(BTreeSet::new());
    axis.draw_grid_lines(area, area, &mut canvas).unwrap();
    assert_eq!(canvas.0, cells(10..11, 34..37));
}

/// The renderer is not told a direction: a point is a horizontal line.
#[test]
fn a_line_from_a_point_to_itself_is_horizontal() {
    let (renderer, stroke) = (
        DefaultAxisRenderer::new(),
        LineStyle::solid(Rgb565::RED).width(3),
    );
    let at = Point::new(10, 20);
    let mut canvas = Canvas(BTreeSet::new());
    renderer
        .draw_axis_line(at, at, &stroke, &mut canvas)
        .unwrap();
    assert_eq!(canvas.0, cells(10..11, 19..22));
}

/// A wide line beside the display still reaches into it.
#[test]
fn the_visible_part_of_a_wide_line_is_drawn() {
    let stroke = LineStyle::solid(Rgb565::RED).width(7);
    let axis = LinearAxis::new(5.0f32, 5.0, AxisOrientation::Vertical, AxisPosition::Left)
        .with_style(AxisStyle::new().with_axis_line(stroke))
        .show_ticks(false)
        .show_labels(false);
    let mut canvas = Canvas(BTreeSet::new());
    axis.draw(rect(-3, 20, 31, 5), &mut canvas).unwrap();
    assert!(canvas.0.is_superset(&cells(0..1, 20..25)));
}

/// A display whose corner is the first point of `i32`
struct Corner(Vec<Rectangle>);

impl Dimensions for Corner {
    fn bounding_box(&self) -> Rectangle {
        rect(i32::MIN, i32::MIN, 64, 64)
    }
}

impl DrawTarget for Corner {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        _: I,
    ) -> Result<(), Self::Error> {
        unreachable!("lines are filled rectangles");
    }

    fn fill_solid(&mut self, area: &Rectangle, _: Rgb565) -> Result<(), Self::Error> {
        self.0.push(*area);
        Ok(())
    }
}

#[test]
fn a_line_one_pixel_long_at_the_end_of_i32_does_not_overflow() {
    let axis = LinearAxis::new(5.0f32, 5.0, AxisOrientation::Vertical, AxisPosition::Left)
        .with_style(AxisStyle::new().with_axis_line(LineStyle::solid(Rgb565::RED).width(3)))
        .show_ticks(false)
        .show_labels(false);
    let mut corner = Corner(Vec::new());
    axis.draw(rect(i32::MIN, i32::MIN, 31, 1), &mut corner)
        .unwrap();
    assert_eq!(corner.0.len(), 1);
    assert_eq!(corner.0[0].top_left, Point::new(i32::MIN, i32::MIN));
}

/// A display that takes no pixel
struct Broken;

impl OriginDimensions for Broken {
    fn size(&self) -> Size {
        Size::new(64, 64)
    }
}

impl DrawTarget for Broken {
    type Color = Rgb565;
    type Error = ();

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(&mut self, _: I) -> Result<(), ()> {
        Err(())
    }
}

#[test]
fn a_line_that_cannot_be_drawn_is_a_rendering_error() {
    let axis =
        LinearAxis::<f32, Rgb565>::new(0.0, 1.0, AxisOrientation::Horizontal, AxisPosition::Bottom)
            .show_ticks(false)
            .show_labels(false);
    assert_eq!(
        axis.draw(rect(10, 20, 31, 11), &mut Broken),
        Err(ChartError::RenderingError)
    );
}
