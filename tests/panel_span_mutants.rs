//! Gaps that mutation testing of `PanelTarget` and the run joining behind it
//! (`src/render/span_target.rs`) found: displays that do not start at (0, 0),
//! pixels just outside each edge, and what stays pending after a display error
//! or a panic in the pixel iterator.
//!
//! Each test compares the exact calls the display receives, since a wrong run
//! often leaves the picture unchanged.
//!
//! Integer geometry only, so this holds under every maths backend.

use embedded_charts::dashboard::PanelTarget;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use std::panic::{catch_unwind, AssertUnwindSafe};

const RED: Rgb565 = Rgb565::RED;
const BLUE: Rgb565 = Rgb565::BLUE;

/// A call the display received.
#[derive(Debug, PartialEq)]
enum Call {
    DrawIter(Vec<Pixel<Rgb565>>),
    Contiguous(Rectangle, Vec<Rgb565>),
    Solid(Rectangle, Rgb565),
    Clear(Rgb565),
}

/// Records every call. The call with the index `fail` returns that index as
/// its error.
struct Display {
    bounds: Rectangle,
    calls: Vec<Call>,
    fail: Option<usize>,
}

impl Display {
    fn new(bounds: Rectangle) -> Self {
        Self {
            bounds,
            calls: Vec::new(),
            fail: None,
        }
    }

    fn record(&mut self, call: Call) -> Result<(), usize> {
        let index = self.calls.len();
        self.calls.push(call);
        if self.fail == Some(index) {
            Err(index)
        } else {
            Ok(())
        }
    }
}

impl Dimensions for Display {
    fn bounding_box(&self) -> Rectangle {
        self.bounds
    }
}

impl DrawTarget for Display {
    type Color = Rgb565;
    type Error = usize;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        let pixels = pixels.into_iter().collect();
        self.record(Call::DrawIter(pixels))
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        let colors = colors.into_iter().collect();
        self.record(Call::Contiguous(*area, colors))
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.record(Call::Solid(*area, color))
    }

    fn clear(&mut self, color: Rgb565) -> Result<(), Self::Error> {
        self.record(Call::Clear(color))
    }
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

fn solid(x: i32, y: i32, width: u32, height: u32) -> Call {
    Call::Solid(rect(x, y, width, height), RED)
}

fn red(x: i32, y: i32) -> Pixel<Rgb565> {
    Pixel(Point::new(x, y), RED)
}

/// The calls a display of `bounds` receives for `points` in one `draw_iter`
/// call, followed by `finish`.
fn calls_for(bounds: Rectangle, points: &[(i32, i32)]) -> Vec<Call> {
    let mut display = Display::new(bounds);
    let mut target = PanelTarget::new(&mut display);
    target
        .draw_iter(points.iter().map(|&(x, y)| red(x, y)))
        .unwrap();
    target.finish().unwrap();
    display.calls
}

/// A display that does not start at (0, 0): columns 10 to 17, rows 20 to 25.
fn offset() -> Rectangle {
    rect(10, 20, 8, 6)
}

#[test]
fn the_bounding_box_is_that_of_the_display() {
    let mut display = Display::new(offset());
    let target = PanelTarget::new(&mut display);
    assert_eq!(target.bounding_box(), offset());
}

#[test]
fn pixels_on_each_edge_are_written() {
    // All of the top and bottom rows and of the left and right columns.
    let top: Vec<_> = (10..18).map(|x| (x, 20)).collect();
    assert_eq!(calls_for(offset(), &top), [solid(10, 20, 8, 1)]);
    let bottom: Vec<_> = (10..18).map(|x| (x, 25)).collect();
    assert_eq!(calls_for(offset(), &bottom), [solid(10, 25, 8, 1)]);
    let left: Vec<_> = (20..26).map(|y| (10, y)).collect();
    assert_eq!(calls_for(offset(), &left), [solid(10, 20, 1, 6)]);
    let right: Vec<_> = (20..26).map(|y| (17, y)).collect();
    assert_eq!(calls_for(offset(), &right), [solid(17, 20, 1, 6)]);
}

#[test]
fn runs_are_cut_at_each_edge() {
    // Each line starts two pixels before an edge or ends two pixels after it.
    let row: Vec<_> = (8..20).map(|x| (x, 22)).collect();
    assert_eq!(calls_for(offset(), &row), [solid(10, 22, 8, 1)]);
    let column: Vec<_> = (18..28).map(|y| (12, y)).collect();
    assert_eq!(calls_for(offset(), &column), [solid(12, 20, 1, 6)]);
}

#[test]
fn a_pixel_outside_the_display_leaves_the_run_pending() {
    for outside in [(9, 22), (18, 22), (12, 19), (12, 26), (0, 0)] {
        assert_eq!(
            calls_for(offset(), &[(11, 22), outside, (12, 22)]),
            [solid(11, 22, 2, 1)],
            "{outside:?}"
        );
    }
}

#[test]
fn runs_at_the_ends_of_the_coordinate_range() {
    let low = rect(i32::MIN, i32::MIN, 4, 4);
    assert_eq!(
        calls_for(
            low,
            &[
                (i32::MIN, i32::MIN),
                (i32::MIN + 1, i32::MIN),
                (i32::MAX, i32::MIN),
                (i32::MIN + 2, i32::MIN),
            ]
        ),
        [solid(i32::MIN, i32::MIN, 3, 1)]
    );

    // The last column and row of this display are `i32::MAX - 1`.
    let high = rect(i32::MAX - 4, i32::MAX - 4, 4, 4);
    let end = i32::MAX - 1;
    assert_eq!(
        calls_for(
            high,
            &[(end - 1, end), (end, end), (i32::MAX, end), (i32::MIN, end)]
        ),
        [solid(end - 1, end, 2, 1)]
    );
    assert_eq!(
        calls_for(
            high,
            &[(end, end - 1), (end, end), (end, i32::MAX), (end, i32::MIN)]
        ),
        [solid(end, end - 1, 1, 2)]
    );
}

#[test]
fn a_run_is_one_row_or_one_column_without_gaps() {
    let screen = rect(0, 0, 32, 32);
    // A column does not widen into the pixel right of its first one, and a row
    // does not grow into the pixel below its first one.
    assert_eq!(
        calls_for(screen, &[(3, 3), (3, 4), (4, 3)]),
        [solid(3, 3, 1, 2), solid(4, 3, 1, 1)]
    );
    assert_eq!(
        calls_for(screen, &[(3, 3), (4, 3), (3, 4)]),
        [solid(3, 3, 2, 1), solid(3, 4, 1, 1)]
    );
    // One missing pixel ends the run.
    assert_eq!(
        calls_for(screen, &[(3, 3), (5, 3)]),
        [solid(3, 3, 1, 1), solid(5, 3, 1, 1)]
    );
    assert_eq!(
        calls_for(screen, &[(3, 3), (3, 5)]),
        [solid(3, 3, 1, 1), solid(3, 5, 1, 1)]
    );
}

#[test]
fn a_pixel_of_another_colour_does_not_grow_the_run() {
    for next in [Point::new(4, 3), Point::new(3, 4)] {
        let mut display = Display::new(rect(0, 0, 8, 8));
        let mut target = PanelTarget::new(&mut display);
        target.draw_iter([red(3, 3), Pixel(next, BLUE)]).unwrap();
        target.finish().unwrap();
        assert_eq!(
            display.calls,
            [
                solid(3, 3, 1, 1),
                Call::Solid(Rectangle::new(next, Size::new(1, 1)), BLUE),
            ]
        );
    }
}

#[test]
fn a_display_error_leaves_nothing_pending() {
    // The failing run starts in an earlier call or in the failing one.
    for earlier in [2, 0] {
        let mut display = Display::new(rect(0, 0, 32, 32));
        display.fail = Some(0);
        let mut target = PanelTarget::new(&mut display);
        let pixels = [red(0, 0), red(1, 0), red(5, 0), red(9, 0)];
        target.draw_iter(pixels[..earlier].iter().copied()).unwrap();
        let mut pulled = earlier;
        let rest = pixels[earlier..].iter().copied();
        let result = target.draw_iter(rest.inspect(|_| pulled += 1));
        assert_eq!(result, Err(0));
        // The third pixel ends the run, and nothing is read after the error.
        assert_eq!(pulled, 3);
        // Neither the failed run nor the pixel that ended it is written again.
        assert_eq!(target.finish(), Ok(()));
        assert_eq!(display.calls, [solid(0, 0, 2, 1)]);
    }
}

#[test]
fn a_panic_in_the_pixel_iterator_keeps_the_pending_run() {
    // `before` arrive in the panicking call, ahead of the panic.
    for (before, expected) in [
        // The run of an earlier call is still pending.
        (vec![], vec![solid(0, 0, 2, 1)]),
        // It has grown.
        (vec![red(2, 0)], vec![solid(0, 0, 3, 1)]),
        // It was written, and another one is pending.
        (vec![red(5, 0)], vec![solid(0, 0, 2, 1), solid(5, 0, 1, 1)]),
    ] {
        let mut display = Display::new(rect(0, 0, 32, 32));
        let mut target = PanelTarget::new(&mut display);
        target.draw_iter([red(0, 0), red(1, 0)]).unwrap();
        let panics = std::iter::from_fn(|| -> Option<Pixel<Rgb565>> { panic!("iterator") });
        let caught = catch_unwind(AssertUnwindSafe(|| {
            target.draw_iter(before.iter().copied().chain(panics))
        }));
        assert!(caught.is_err());
        target.finish().unwrap();
        assert_eq!(display.calls, expected, "{before:?}");
    }
}

#[test]
fn other_calls_reach_the_display_unchanged_and_in_order() {
    // Larger than the display: the display clips it, not the wrapper.
    let area = rect(-1, -1, 4, 3);
    let colors = vec![BLUE; 12];
    let mut display = Display::new(rect(0, 0, 8, 8));
    let mut target = PanelTarget::new(&mut display);
    target.draw_iter([red(0, 0)]).unwrap();
    target.fill_solid(&area, BLUE).unwrap();
    target.draw_iter([red(1, 0)]).unwrap();
    target
        .fill_contiguous(&area, colors.iter().copied())
        .unwrap();
    target.draw_iter([red(2, 0)]).unwrap();
    target.clear(BLUE).unwrap();
    target.finish().unwrap();
    assert_eq!(
        display.calls,
        [
            solid(0, 0, 1, 1),
            Call::Solid(area, BLUE),
            solid(1, 0, 1, 1),
            Call::Contiguous(area, colors),
            solid(2, 0, 1, 1),
            Call::Clear(BLUE),
        ]
    );
}

#[test]
fn an_error_from_the_pending_run_stops_the_next_call() {
    let area = rect(0, 0, 2, 2);
    type Draw = fn(&mut PanelTarget<'_, Display>, Rectangle) -> Result<(), usize>;
    let calls: [Draw; 3] = [
        |target, area| target.fill_solid(&area, BLUE),
        |target, area| target.fill_contiguous(&area, [BLUE; 4]),
        |target, _| target.clear(BLUE),
    ];
    for call in calls {
        let mut display = Display::new(rect(0, 0, 8, 8));
        display.fail = Some(0);
        let mut target = PanelTarget::new(&mut display);
        target.draw_iter([red(3, 3)]).unwrap();
        assert_eq!(call(&mut target, area), Err(0));
        assert_eq!(target.finish(), Ok(()));
        assert_eq!(display.calls, [solid(3, 3, 1, 1)]);
    }
}
