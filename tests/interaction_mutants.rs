//! What the documentation of `interaction` promises where no other test looked:
//! `zoom_at_screen` on coarse `f32` data, windows next to a power of two or to
//! `f32::MAX`, and a marker larger than the screen.
//!
//! The expected values come from the documentation of `DataViewport` and
//! `draw_highlight`. Most inputs sit where `f32` values are far apart, because
//! the rounding the documentation speaks of only shows there.

#![cfg(feature = "interaction")]

use embedded_charts::data::bounds::FloatBounds;
use embedded_charts::data::point::Point2D;
use embedded_charts::interaction::{
    draw_highlight, DataViewport, HighlightStyle, HitResult, DEFAULT_MAX_ZOOM,
};
use embedded_graphics::{pixelcolor::BinaryColor, prelude::*, primitives::Rectangle};

/// `f32` values are 1 apart just below this and 2 apart just above it.
const P24: f32 = 16_777_216.0;

/// `f32` values are 1/256 apart just below this and 1/128 apart just above it.
const P16: f32 = 65_536.0;

/// The step between the two largest `f32` values, 2^104.
const TOP_STEP: f32 = f32::MAX - f32::from_bits(f32::MAX.to_bits() - 1);

fn view(x: (f32, f32), y: (f32, f32), max_zoom: f32) -> DataViewport {
    DataViewport::new(FloatBounds::new(x.0, x.1, y.0, y.1).unwrap()).with_zoom_limits(1.0, max_zoom)
}

fn square(min: f32, max: f32, max_zoom: f32) -> DataViewport {
    view((min, max), (min, max), max_zoom)
}

fn plot(width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(width, height))
}

/// "The data under the pointer, `screen_to_data` of `at`, stays on the pixel
/// `at`", along the axes the zoom did not have to shift back inside the full
/// bounds.
#[track_caller]
fn assert_pointer_keeps_its_data(
    mut view: DataViewport,
    factor: f32,
    at: (i32, i32),
    screen: Rectangle,
) {
    let at = Point::new(at.0, at.1);
    let data = view.screen_to_data(at, screen);
    assert_eq!(view.data_to_screen(data, screen), at, "before the zoom");

    view.zoom_at_screen(factor, at, screen);

    let (window, full) = (view.visible(), view.full_bounds());
    let now = view.data_to_screen(data, screen);
    if window.min_x != full.min_x && window.max_x != full.max_x {
        assert_eq!(now.x, at.x, "column of {data:?} in {window:?}");
    }
    if window.min_y != full.min_y && window.max_y != full.max_y {
        assert_eq!(now.y, at.y, "row of {data:?} in {window:?}");
    }
}

#[test]
fn pointer_keeps_its_data_across_a_power_of_two() {
    let y = (0.0, 100.0);
    let mut v = view((P16 - 0.5, P16 + 0.5), y, 100.0);
    v.zoom(2.0, Point2D::new(P16 - 0.25, 100.0));
    assert_pointer_keeps_its_data(v, 1.5, (89, 0), plot(101, 101));

    let mut v = square(P16 - 0.25, P16 + 0.75, 1.0e9);
    v.zoom(4.0, Point2D::new(P16 - 0.25, P16 - 0.25));
    assert_pointer_keeps_its_data(v, 1.5, (96, 66), plot(101, 101));
}

#[test]
fn pointer_keeps_its_data_on_large_negative_values() {
    let mut v = view((-P24 - 32.0, -P24 + 32.0), (0.0, 100.0), 100.0);
    v.zoom(2.0, Point2D::new(-P24 + 32.0, 100.0));
    assert_pointer_keeps_its_data(v, 1.5, (3, 20), plot(101, 101));
}

#[test]
fn pointer_keeps_its_data_when_a_pixel_is_many_steps_wide() {
    // `f32` values are 8 apart, a pixel is about 400 wide.
    let v = view((99_998_980.0, 100_003_070.0), (0.0, 100.0), 4.0);
    assert_pointer_keeps_its_data(v, 3.0, (1, 0), plot(11, 11));

    let mut v = view((f32::MAX / 2.0, f32::MAX), (62_382.08, P16), 1000.0);
    v.zoom(1.7, Point2D::new(2.557_271_8e38, 64_449.16));
    assert_pointer_keeps_its_data(v, 100.0, (48, 79), plot(101, 101));
}

/// Zooming in as far as `f32` allows, from a window that is still wide.
#[test]
fn pointer_keeps_its_data_at_the_precision_limit() {
    let v = view(
        (P24 - 2048.0, P24 + 2048.0),
        (P24 - 52.0, P24 + 12.0),
        1.0e9,
    );
    assert_pointer_keeps_its_data(v, 100.0, (4, 1), plot(5, 9));
}

/// `zoom_at_screen` is a `zoom`: "the window shrinks by `factor`", and grows
/// for a factor below 1. Keeping the pointer's data on its pixel may only take
/// back rounding, far less than a pixel.
#[test]
fn zoom_at_screen_changes_the_size_by_the_factor() {
    for (mut v, at, side) in [
        {
            let mut v = square(9.0, 10.0, 100.0);
            v.zoom(4.0, Point2D::new(9.75, 10.0));
            (v, Point::new(6, 2), 101)
        },
        {
            let mut v = square(0.0, 4.0, 4.0);
            v.zoom(4.0, Point2D::new(4.0, 0.0));
            (v, Point::new(0, 8), 11)
        },
        {
            let mut v = square(1.0, 5.0, 4.0);
            v.zoom(4.0, Point2D::new(5.0, 1.0));
            (v, Point::new(2, 9), 11)
        },
        {
            let mut v = square(0.5, 1.5, 4.0);
            v.zoom(4.0, Point2D::new(1.25, 1.5));
            (v, Point::new(0, 0), 11)
        },
    ] {
        let before = v.visible();
        v.zoom_at_screen(0.5, at, plot(side, side));
        let after = v.visible();
        for (got, old) in [
            (after.max_x - after.min_x, before.max_x - before.min_x),
            (after.max_y - after.min_y, before.max_y - before.min_y),
        ] {
            let want = old / 0.5;
            // A hundredth of a pixel.
            assert!(
                (got - want).abs() <= want / (side - 1) as f32 / 100.0,
                "{got} wide instead of {want}: {after:?}"
            );
        }
    }
}

/// "A window edge resting on a full bound stays on it, even where that leaves
/// the data a pixel off."
#[test]
fn zoom_at_screen_leaves_an_edge_on_the_full_bound() {
    let mut v = square(1.0, 2.0, 4.0);
    v.zoom(2.0, Point2D::new(1.0, 2.0));
    let at = Point::new(4, 2);
    let mut plain = v;
    plain.zoom(0.5, v.screen_to_data(at, plot(11, 11)));
    assert_eq!(plain.visible(), v.full_bounds(), "zoomed all the way out");

    v.zoom_at_screen(0.5, at, plot(11, 11));
    assert_eq!(v.visible(), v.full_bounds());
}

/// "Along each axis the window is at least 4 steps (at the larger magnitude of
/// its two edges) wide" and it is inside the full bounds.
#[track_caller]
fn assert_x_is_wide_enough(view: &DataViewport, step: f32) {
    let (w, full) = (view.visible(), view.full_bounds());
    assert!(w.max_x - w.min_x >= 4.0 * step, "too narrow: {w:?}");
    assert!(
        w.min_x >= full.min_x && w.max_x <= full.max_x,
        "outside: {w:?}"
    );
}

#[test]
fn zoom_at_screen_keeps_four_steps_at_a_power_of_two() {
    let mut v = view((P24 - 16.0, P24), (0.0, 100.0), 100.0);
    v.zoom(4.0, Point2D::new(P24 - 4.0, 0.0));
    v.zoom_at_screen(0.5, Point::new(0, 8), plot(11, 11));
    assert_x_is_wide_enough(&v, 1.0);
}

#[test]
fn zoom_keeps_four_steps_of_the_larger_edge() {
    // The left edge has the larger magnitude, with steps of 2.
    let mut v = view((-P24 - 4.0, -P24 + 12.0), (0.0, 100.0), 4.0);
    v.zoom(2.0, Point2D::new(-P24 + 4.0, 0.0));
    v.zoom_at_screen(4.0, Point::new(0, 0), plot(11, 11));
    assert_x_is_wide_enough(&v, 2.0);

    // The right edge has it, with steps of 1/128.
    let mut v = view((P16 - 1.0, P16), (0.0, 100.0), 100.0);
    v.zoom(4.0, Point2D::new(P16, 0.0));
    v.zoom_at_screen(10.0, Point::new(10, 0), plot(11, 11));
    // `P16` itself may count with the step below it.
    assert_x_is_wide_enough(&v, 1.0 / 256.0);
    // Past it the step above counts.
    v.pan(1.0, 0.0);
    v.zoom(0.5, Point2D::new(P16, 0.0));
    v.zoom(100.0, Point2D::new(P16, 0.0));
    let w = v.visible();
    let step = if w.max_x > P16 {
        1.0 / 128.0
    } else {
        1.0 / 256.0
    };
    assert_x_is_wide_enough(&v, step);
}

/// Bounds that end at `f32::MAX` zoom like any others.
#[test]
fn zoom_at_the_largest_values() {
    let mut v = view((0.0, f32::MAX), (0.0, 100.0), DEFAULT_MAX_ZOOM);
    v.zoom(2.0, Point2D::new(f32::MAX, 50.0));
    let w = v.visible();
    assert_eq!((w.min_x, w.max_x), (f32::MAX / 2.0, f32::MAX));
    assert_eq!(v.zoom_level(), 2.0);
}

#[test]
fn deepest_zoom_at_the_largest_values_keeps_four_steps() {
    for end in [f32::MAX, -f32::MAX] {
        let x = if end > 0.0 { (0.0, end) } else { (end, 0.0) };
        let mut v = view(x, (0.0, 100.0), 1.0e9);
        v.zoom(1.0e9, Point2D::new(end, 50.0));
        assert_x_is_wide_enough(&v, TOP_STEP);
    }
}

/// A target that keeps the pixels inside its 8 x 8 area, so that markers of
/// any size can be drawn on it.
struct Panel([[bool; 8]; 8]);

impl OriginDimensions for Panel {
    fn size(&self) -> Size {
        Size::new(8, 8)
    }
}

impl DrawTarget for Panel {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<BinaryColor>>,
    {
        for Pixel(p, color) in pixels {
            if (0..8).contains(&p.x) && (0..8).contains(&p.y) {
                self.0[p.y as usize][p.x as usize] = color.is_on();
            }
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: BinaryColor) -> Result<(), Self::Error> {
        let area = area.intersection(&self.bounding_box());
        self.draw_iter(area.points().map(|p| Pixel(p, color)))
    }
}

/// An "arm of `size` pixels" longer than the screen reaches its edges, and a
/// square that far from its centre is off the screen.
#[test]
fn a_marker_larger_than_the_screen_is_clipped_to_it() {
    let hit = HitResult {
        series_index: 0,
        point_index: 0,
        point: Point2D::new(0.0, 0.0),
        screen_point: Point::new(3, 5),
        distance_sq: 0,
    };
    for size in [1000, i32::MAX as u32, u32::MAX] {
        let mut panel = Panel([[false; 8]; 8]);
        draw_highlight(
            &hit,
            &HighlightStyle::crosshair(BinaryColor::On, size),
            &mut panel,
        )
        .unwrap();
        for (y, row) in panel.0.iter().enumerate() {
            for (x, &on) in row.iter().enumerate() {
                assert_eq!(on, x == 3 || y == 5, "size {size} at {x},{y}");
            }
        }

        let mut panel = Panel([[false; 8]; 8]);
        draw_highlight(
            &hit,
            &HighlightStyle::square(BinaryColor::On, size),
            &mut panel,
        )
        .unwrap();
        assert_eq!(panel.0, [[false; 8]; 8], "size {size}");
    }
}
