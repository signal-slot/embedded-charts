//! Axis labels wholly below the target are skipped before they are formatted.
//! Every axis drawn into a target must give the fill calls and pixels of the
//! same axis drawn into a larger target, cropped to the smaller one.

use core::cell::Cell;
use core::fmt::Write;
use embedded_charts::axes::{traits::Axis, traits::AxisValue, LinearAxis};
use embedded_charts::axes::{AxisOrientation, AxisPosition};
use embedded_graphics::{draw_target::DrawTarget, pixelcolor::Rgb565, prelude::*, Pixel};
use embedded_graphics::{geometry::Dimensions, primitives::Rectangle};
use std::collections::BTreeMap;

use AxisOrientation::{Horizontal, Vertical};
use AxisPosition::{Bottom, Left, Right, Top};

/// Every pair, the four that are drawn as a default included.
const AXES: [(AxisOrientation, AxisPosition); 8] = [
    (Horizontal, Bottom),
    (Horizontal, Top),
    (Horizontal, Left),
    (Horizontal, Right),
    (Vertical, Left),
    (Vertical, Right),
    (Vertical, Bottom),
    (Vertical, Top),
];

/// Default `label_offset`.
const OFFSET: i32 = 8;
/// Rows of a glyph cell above the label position.
const ABOVE: i32 = 7;

/// Records the fill calls made on a target with the given bounding box.
struct Recorder {
    area: Rectangle,
    fills: Vec<(Rectangle, Rgb565)>,
}

impl Dimensions for Recorder {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl DrawTarget for Recorder {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, _: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        panic!("axes draw with fill_solid only");
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.fills.push((*area, color));
        Ok(())
    }
}

thread_local! {
    /// How often a label of [`Text`] was formatted on this thread.
    static FORMATTED: Cell<usize> = const { Cell::new(0) };
}

/// An axis value whose label is the `N`th of [`LABELS`].
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
struct Text<const N: usize>(f32);

/// The backtick is the only glyph of the font with pixels in the top row of its
/// cell; the others have further lines below the first.
const LABELS: [&str; 3] = ["`", "`\n`", "1\n\n2"];

impl<const N: usize> core::fmt::Display for Text<N> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.fmt(f)
    }
}

impl<const N: usize> AxisValue for Text<N> {
    fn to_f32(self) -> f32 {
        self.0
    }

    fn from_f32(value: f32) -> Self {
        Self(value)
    }

    fn nice_step(range: Self) -> Self {
        Self(f32::nice_step(range.0))
    }

    fn format(&self) -> heapless::String<16> {
        FORMATTED.with(|count| count.set(count.get() + 1));
        let mut label = heapless::String::new();
        label.write_str(LABELS[N]).unwrap();
        label
    }
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

fn draw<T: AxisValue>(
    axis: &LinearAxis<T, Rgb565>,
    viewport: Rectangle,
    area: Rectangle,
) -> Vec<(Rectangle, Rgb565)> {
    let mut target = Recorder {
        area,
        fills: Vec::new(),
    };
    axis.draw(viewport, &mut target).unwrap();
    target.fills
}

/// The part of `fill` inside `area`, in `i64` so that no coordinate overflows.
fn crop(fill: Rectangle, area: Rectangle) -> Option<Rectangle> {
    let span = |a: i32, al: u32, b: i32, bl: u32| {
        let start = i64::from(a.max(b));
        let end = (i64::from(a) + i64::from(al))
            .min(i64::from(b) + i64::from(bl))
            .min(i64::from(i32::MAX));
        (end > start).then(|| (start as i32, (end - start) as u32))
    };
    let (x, width) = span(
        fill.top_left.x,
        fill.size.width,
        area.top_left.x,
        area.size.width,
    )?;
    let (y, height) = span(
        fill.top_left.y,
        fill.size.height,
        area.top_left.y,
        area.size.height,
    )?;
    Some(rect(x, y, width, height))
}

fn pixels(fills: &[(Rectangle, Rgb565)]) -> BTreeMap<(i32, i32), Rgb565> {
    let mut map = BTreeMap::new();
    for &(area, color) in fills {
        for point in area.points() {
            map.insert((point.y, point.x), color);
        }
    }
    map
}

/// The fill calls on a target of `area`, cut to it: the axis and tick lines
/// may be filled a few pixels past the target, which shows nothing.
fn visible<T: AxisValue>(
    axis: &LinearAxis<T, Rgb565>,
    viewport: Rectangle,
    area: Rectangle,
) -> Vec<(Rectangle, Rgb565)> {
    cropped(draw(axis, viewport, area), area)
}

fn cropped(fills: Vec<(Rectangle, Rgb565)>, area: Rectangle) -> Vec<(Rectangle, Rgb565)> {
    fills
        .into_iter()
        .filter_map(|(fill, color)| crop(fill, area).map(|fill| (fill, color)))
        .collect()
}

/// Draws into `area` and into `larger`, which contains it, and compares.
#[track_caller]
fn check<T: AxisValue>(
    axis: &LinearAxis<T, Rgb565>,
    viewport: Rectangle,
    area: Rectangle,
    larger: Rectangle,
) {
    let expected = cropped(draw(axis, viewport, larger), area);
    let actual = visible(axis, viewport, area);
    let context = (axis.orientation(), axis.position(), viewport, area);
    assert_eq!(pixels(&actual), pixels(&expected), "{context:?}");
    assert_eq!(actual, expected, "{context:?}");
}

const VIEWPORT: Rectangle = Rectangle::new(Point::new(100, 100), Size::new(80, 60));
const LARGER: Rectangle = Rectangle::new(Point::new(0, 0), Size::new(300, 300));

/// Moves each edge of the target over the axis and its labels, one row or
/// column at a time, so that labels are cut off fully, partly (by one row too)
/// and not at all. The fixed edges leave the target's origin away from zero.
fn sweep<T: AxisValue>(min: T, max: T) {
    for (orientation, position) in AXES {
        let axis = LinearAxis::<T, Rgb565>::new(min, max, orientation, position);
        for edge in 30u32..=250 {
            let far = 300 - edge;
            for area in [
                rect(3, 5, 290, edge - 5),
                rect(3, edge as i32, 290, far),
                rect(5, 3, edge - 5, 290),
                rect(edge as i32, 3, far, 290),
                // A band of one row, and one of no rows
                rect(3, edge as i32, 290, 1),
                rect(3, edge as i32, 290, 0),
            ] {
                check(&axis, VIEWPORT, area, LARGER);
            }
        }
    }
}

#[test]
fn number_labels_match_the_cropped_target() {
    sweep(0.0f32, 40.0);
    sweep(-1.0f32, 1.0);
    // Limits that are equal or reversed
    sweep(5.0f32, 5.0);
    sweep(10.0f32, 0.0);
    sweep(0i32, 30);
}

#[test]
fn top_row_and_multi_line_labels_match_the_cropped_target() {
    sweep(Text::<0>(0.0), Text(40.0));
    sweep(Text::<1>(0.0), Text(40.0));
    sweep(Text::<2>(0.0), Text(40.0));
}

/// The bottom axis of `VIEWPORT` has its label position at this row plus
/// `OFFSET`.
const LINE_ROW: i32 = 159;
/// Top row of the glyph cells of its labels.
const CELL_TOP: i32 = LINE_ROW + OFFSET - ABOVE;

/// The rows below the axis line and its ticks that have a pixel.
fn label_rows<T: AxisValue>(min: T, max: T, bottom: i32) -> Vec<i32> {
    let axis = LinearAxis::<T, Rgb565>::new(min, max, Horizontal, Bottom).show_ticks(false);
    let area = rect(20, 30, 250, (bottom - 30) as u32);
    check(&axis, VIEWPORT, area, LARGER);
    let mut rows: Vec<i32> = pixels(&visible(&axis, VIEWPORT, area))
        .into_keys()
        .map(|(y, _)| y)
        // The axis line is three rows wide
        .filter(|&y| y > LINE_ROW + 1)
        .collect();
    rows.dedup();
    rows
}

#[test]
fn a_label_with_exactly_one_visible_row_is_drawn() {
    // The axis line reaches the row below `LINE_ROW`, which is `CELL_TOP`, so
    // look at the glyph fills alone there.
    let axis = LinearAxis::<Text<0>, Rgb565>::new(Text(0.0), Text(40.0), Horizontal, Bottom)
        .show_ticks(false)
        .show_line(false);
    let area = rect(20, 30, 250, (CELL_TOP + 1 - 30) as u32);
    check(&axis, VIEWPORT, area, LARGER);
    let drawn = pixels(&visible(&axis, VIEWPORT, area));
    assert!(!drawn.is_empty());
    assert!(drawn.keys().all(|&(y, _)| y == CELL_TOP), "{drawn:?}");

    // Digits start one row lower, below the axis line
    assert_eq!(label_rows(0.0f32, 40.0, CELL_TOP + 1), Vec::<i32>::new());
    assert_eq!(label_rows(0.0f32, 40.0, CELL_TOP + 2), [CELL_TOP + 1]);
}

#[test]
fn labels_below_the_target_are_not_formatted() {
    let formatted = |orientation, position, bottom: i32| {
        let axis = LinearAxis::<Text<0>, Rgb565>::new(Text(0.0), Text(40.0), orientation, position);
        FORMATTED.with(|count| count.set(0));
        draw(&axis, VIEWPORT, rect(20, 30, 250, (bottom - 30) as u32));
        FORMATTED.with(Cell::get)
    };
    assert_eq!(formatted(Horizontal, Bottom, CELL_TOP), 0);
    assert_eq!(formatted(Horizontal, Bottom, CELL_TOP + 1), 5);
    // All of a vertical axis below the target
    assert_eq!(formatted(Vertical, Left, 90), 0);
    assert_eq!(formatted(Vertical, Right, 90), 0);
    // Cut in the middle, only the labels that reach it are formatted: the
    // values 30 and 40, at rows 115 and 100
    assert_eq!(formatted(Vertical, Left, 120), 2);
}

#[test]
fn extreme_coordinates_match_the_cropped_target() {
    for (orientation, position) in AXES {
        let axis = LinearAxis::<f32, Rgb565>::new(0.0, 40.0, orientation, position);
        // The far ends of the coordinate range, and label positions that
        // saturate there
        for y in [i32::MIN, i32::MIN + 5, i32::MAX - 70, i32::MAX - 5] {
            let viewport = rect(100, y, 80, 60);
            let larger = rect(0, y.saturating_sub(100), 300, 300);
            for offset in [0, 1, 7, 8, 64, 100, 140] {
                let area = rect(3, larger.top_left.y.saturating_add(offset), 290, 100);
                check(&axis, viewport, area, larger);
            }
        }
    }
}
