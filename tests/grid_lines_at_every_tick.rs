//! Grid lines drawn with an axis are at every tick that the axis has.

use embedded_charts::axes::{
    presets,
    traits::{Axis, TickGenerator},
    LinearAxis,
};
use embedded_charts::grid::{traits::TickAlignedGrid, GridSystem, TickBasedGrid};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle, Pixel};
use std::collections::BTreeSet;

/// Records the columns of the pixels in one row.
struct Columns(BTreeSet<i32>);

impl OriginDimensions for Columns {
    fn size(&self) -> Size {
        Size::new(201, 201)
    }
}

impl DrawTarget for Columns {
    type Color = Rgb565;
    type Error = core::convert::Infallible;
    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        p: I,
    ) -> Result<(), Self::Error> {
        let row = p.into_iter().filter(|pixel| pixel.0.y == 7);
        self.0.extend(row.map(|pixel| pixel.0.x));
        Ok(())
    }
}

fn check(max: f32, count: usize, minor: bool) {
    let area = Rectangle::new(Point::zero(), Size::new(201, 201));
    let mut builder = presets::x_axis_bottom(0.0, max).tick_count(count);
    if minor {
        builder = builder.with_minor_ticks(4);
    }
    let axis = builder.build().unwrap();
    let ticks = axis.tick_generator().generate_ticks(0.0, max, 32);
    let expected: BTreeSet<i32> = ticks
        .iter()
        .map(|tick| axis.transform_value(tick.value, area))
        .collect();

    let mut target = Columns(BTreeSet::new());
    GridSystem::<Rgb565>::new()
        .draw_with_axes::<f32, _, _, _>(
            area,
            Some(&axis),
            None::<&LinearAxis<f32, Rgb565>>,
            &mut target,
        )
        .unwrap();
    assert_eq!(
        target.0, expected,
        "draw_with_axes, 0..{max}, {count} ticks"
    );

    let grid = TickBasedGrid::<f32, Rgb565>::vertical().with_major_ticks_only(false);
    let positions = grid.calculate_tick_positions(area, &axis);
    assert_eq!(positions.into_iter().collect::<BTreeSet<_>>(), expected);
    let mut target = Columns(BTreeSet::new());
    grid.draw_with_axis(area, &axis, &mut target).unwrap();
    assert_eq!(
        target.0, expected,
        "draw_with_axis, 0..{max}, {count} ticks"
    );
}

#[test]
fn lines_of_an_axis_with_minor_ticks() {
    check(1.0, 5, true);
    check(100.0, 5, true);
}

#[test]
fn lines_of_an_axis_with_many_ticks() {
    check(1.0, 20, false);
    check(0.95, 20, false);
    check(95.0, 20, false);
}
