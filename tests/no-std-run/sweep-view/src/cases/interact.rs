//! Zoom, pan and nearest-point calls.

use super::{area, limits, COLORS};
use crate::{Frame, Rng, Sum};
use embedded_charts::data::{bounds::FloatBounds, Point2D};
use embedded_charts::interaction::{
    draw_highlight, find_nearest_point, highlight_bounds, DataViewport, HighlightStyle,
};
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{Point, Size},
    primitives::Rectangle,
};

const POINTS: usize = 12;

/// A sequence of 4 to 16 calls on one viewport over two series, with every
/// result in the checksum, then the visible points and the hits as a picture.
pub fn interact(rng: &mut Rng, frame: &mut Frame, sum: &mut Sum) -> bool {
    let (x, y) = (limits(rng), limits(rng));
    let Ok(full) = FloatBounds::new(x.0, x.1, y.0, y.1) else {
        return false;
    };
    let mut view = DataViewport::new(full);
    if rng.flag() {
        view.set_zoom_limits(rng.ratio(10, 30, 10), rng.ratio(10, 5_000, 10));
    }
    let screen = area(rng, 16, 16);
    let mut series = [[Point2D::new(0.0, 0.0); POINTS]; 2];
    for point in series.iter_mut().flatten() {
        *point = data_point(rng, &full);
    }
    let series: [&[Point2D]; 2] = [&series[0], &series[1]];

    for _ in 0..rng.int(4, 16) {
        match rng.index(8) {
            0 | 1 => view.zoom(factor(rng), data_point(rng, &full)),
            2 | 3 => view.zoom_at_screen(factor(rng), pixel(rng, screen), screen),
            4 => {
                let share = |rng: &mut Rng| rng.ratio(-60, 60, 100);
                view.pan(
                    share(rng) * (full.max_x - full.min_x),
                    share(rng) * (full.max_y - full.min_y),
                );
            }
            5 => view.pan_screen(rng.int(-90, 90), rng.int(-50, 50), screen),
            6 if rng.one_in(3) => view.reset(),
            _ => {
                let at = pixel(rng, screen);
                let hit = find_nearest_point(&series, &view, screen, at, rng.uint(0, 60));
                sum.bool(hit.is_some());
                if let Some(hit) = hit {
                    sum.usize(hit.series_index);
                    sum.usize(hit.point_index);
                    sum.point(hit.screen_point);
                    sum.u32(hit.distance_sq);
                    let color = rng.pick(&COLORS);
                    let size = rng.uint(0, 6);
                    let style = if rng.flag() {
                        HighlightStyle::crosshair(color, size)
                    } else {
                        HighlightStyle::square(color, size)
                    };
                    sum.rect(highlight_bounds(&hit, &style));
                    if draw_highlight(&hit, &style, frame).is_err() {
                        return false;
                    }
                }
            }
        }
        let window = view.visible();
        for value in [window.min_x, window.max_x, window.min_y, window.max_y] {
            sum.f32(value);
        }
        sum.f32(view.zoom_level());
        let at = view.screen_to_data(pixel(rng, screen), screen);
        sum.f32(at.x);
        sum.f32(at.y);
    }

    for (points, color) in series.iter().zip([COLORS[2], COLORS[4]]) {
        for point in *points {
            let at = view.data_to_screen(*point, screen);
            sum.point(at);
            sum.bool(view.contains(*point));
            if view.contains(*point) {
                let mark = Rectangle::new(at, Size::new(2, 2));
                if frame.fill_solid(&mark, color).is_err() {
                    return false;
                }
            }
        }
    }
    true
}

/// A point inside `full`, on a grid of hundredths of it.
fn data_point(rng: &mut Rng, full: &FloatBounds) -> Point2D {
    let x = full.min_x + rng.ratio(0, 100, 100) * (full.max_x - full.min_x);
    let y = full.min_y + rng.ratio(0, 100, 100) * (full.max_y - full.min_y);
    Point2D::new(x, y)
}

/// A pixel inside `screen` or up to 4 pixels outside.
fn pixel(rng: &mut Rng, screen: Rectangle) -> Point {
    let Size { width, height } = screen.size;
    screen.top_left
        + Point::new(
            rng.int(-4, width as i32 + 3),
            rng.int(-4, height as i32 + 3),
        )
}

/// Mostly 0.4 to 2.2, so that points stay in view; now and then up to 200.
fn factor(rng: &mut Rng) -> f32 {
    if rng.one_in(20) {
        rng.ratio(1, 200, 1)
    } else {
        rng.ratio(40, 220, 100)
    }
}
