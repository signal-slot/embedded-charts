//! Clipping of a chart to the viewport it is drawn in.

use embedded_graphics::{
    draw_target::{Clipped, DrawTarget, DrawTargetExt},
    geometry::{Point, Size},
    primitives::Rectangle,
};

/// The part of `target` inside `viewport`; everything drawn elsewhere is
/// dropped.
///
/// `clipped()` itself overflows `i32` for viewports near the limits, so the
/// viewport is first cut to the target's own area, in `i64`.
pub(crate) fn clipped_to<D: DrawTarget>(target: &mut D, viewport: Rectangle) -> Clipped<'_, D> {
    let bounds = target.bounding_box();
    let (x, width) = overlap(
        (viewport.top_left.x, viewport.size.width),
        (bounds.top_left.x, bounds.size.width),
    );
    let (y, height) = overlap(
        (viewport.top_left.y, viewport.size.height),
        (bounds.top_left.y, bounds.size.height),
    );
    target.clipped(&Rectangle::new(Point::new(x, y), Size::new(width, height)))
}

/// Start and length of the overlap of two ranges, each a start and a length.
fn overlap(a: (i32, u32), b: (i32, u32)) -> (i32, u32) {
    let start = a.0.max(b.0);
    let end = |(start, length): (i32, u32)| i64::from(start) + i64::from(length);
    let end = end(a).min(end(b)).min(i64::from(i32::MAX));
    (start, (end - i64::from(start)).max(0) as u32)
}
