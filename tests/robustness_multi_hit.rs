//! Robustness properties of `find_nearest_point` on a `MultiSeries`.
//!
//! Every answer is checked against the rustdoc of `find_nearest_point`,
//! written out as a plain search. `HitResult::distance_sq` is a `u32`, so it
//! is only compared where the real squared distance fits one.
#![cfg(feature = "interaction")]

mod robustness_support;

use embedded_charts::data::{FloatBounds, MultiSeries, Point2D, StaticDataSeries};
use embedded_charts::interaction::{find_nearest_point, DataViewport, PointSeriesSet};
use embedded_graphics::{prelude::*, primitives::Rectangle};
use proptest::prelude::*;
use robustness_support::*;

const SERIES: usize = 4;
const POINTS: usize = 8;

type Multi = MultiSeries<Point2D, SERIES, POINTS>;

fn multi_of(data: &[Vec<Point2D>]) -> Multi {
    let mut multi = Multi::new();
    for points in data {
        let mut series = StaticDataSeries::new();
        for p in points {
            series.push(*p).unwrap();
        }
        multi.add_series(series).unwrap();
    }
    multi
}

/// Adversarial points, and points of a small grid so that ties and hits are
/// common.
fn point() -> impl Strategy<Value = Point2D> {
    prop_oneof![
        adversarial_point(),
        (-3i8..=3, -3i8..=3).prop_map(|(x, y)| Point2D::new(x.into(), y.into())),
    ]
}

fn points(len: impl Into<proptest::collection::SizeRange>) -> impl Strategy<Value = Vec<Point2D>> {
    proptest::collection::vec(point(), len)
}

/// The series of a `MultiSeries`: none at all, any mix of lengths, empty ones
/// between filled ones, one point each, every slot full, all points equal.
fn series_data() -> impl Strategy<Value = Vec<Vec<Point2D>>> {
    let all_equal =
        (point(), 0..=SERIES, 0..=POINTS).prop_map(|(p, series, len)| vec![vec![p; len]; series]);
    let gaps = (points(1..=POINTS), points(1..=POINTS))
        .prop_map(|(a, b)| vec![Vec::new(), a, Vec::new(), b]);
    prop_oneof![
        1 => Just(Vec::new()),
        4 => proptest::collection::vec(points(0..=POINTS), 0..=SERIES),
        2 => gaps,
        1 => proptest::collection::vec(points(1), 1..=SERIES),
        2 => proptest::collection::vec(points(POINTS), SERIES),
        1 => all_equal,
    ]
}

/// The full bounds of the viewport.
#[derive(Debug, Clone)]
enum Bounds {
    /// Around the finite data, so that points are visible.
    Fit,
    /// Built field by field: NaN, infinite and reversed limits included.
    Raw(f32, f32, f32, f32),
}

fn bounds() -> impl Strategy<Value = Bounds> {
    prop_oneof![
        3 => Just(Bounds::Fit),
        1 => (adversarial_f32(), adversarial_f32(), adversarial_f32(), adversarial_f32())
            .prop_map(|(a, b, c, d)| Bounds::Raw(a, b, c, d)),
    ]
}

fn full_bounds(bounds: &Bounds, data: &[Vec<Point2D>]) -> FloatBounds {
    let (min_x, max_x, min_y, max_y) = match *bounds {
        Bounds::Raw(a, b, c, d) => (a, b, c, d),
        Bounds::Fit => {
            let range = |values: &mut dyn Iterator<Item = f32>| {
                values
                    .filter(|v| v.is_finite())
                    .fold(None, |r: Option<(f32, f32)>, v| {
                        Some(r.map_or((v, v), |(lo, hi)| (lo.min(v), hi.max(v))))
                    })
                    .unwrap_or((0.0, 0.0))
            };
            let (min_x, max_x) = range(&mut data.iter().flatten().map(|p| p.x));
            let (min_y, max_y) = range(&mut data.iter().flatten().map(|p| p.y));
            (min_x, max_x, min_y, max_y)
        }
    };
    FloatBounds {
        min_x,
        max_x,
        min_y,
        max_y,
    }
}

fn coordinate() -> impl Strategy<Value = i32> {
    prop_oneof![Just(i32::MIN), Just(i32::MAX), -100i32..700, any::<i32>()]
}

/// Plot areas: of size 0 and 1, at the `i32` limits, and ordinary ones.
fn screen() -> impl Strategy<Value = Rectangle> {
    let tiny = (coordinate(), coordinate(), 0u32..2, 0u32..2)
        .prop_map(|(x, y, w, h)| Rectangle::new(Point::new(x, y), Size::new(w, h)));
    prop_oneof![adversarial_viewport(), normal_viewport(), tiny]
}

#[derive(Debug, Clone)]
enum Touch {
    At(i32, i32),
    /// A few pixels away from where one of the points is drawn.
    Near(prop::sample::Index, i32, i32),
}

fn touch() -> impl Strategy<Value = Touch> {
    prop_oneof![
        (coordinate(), coordinate()).prop_map(|(x, y)| Touch::At(x, y)),
        (any::<prop::sample::Index>(), -3i32..=3, -3i32..=3)
            .prop_map(|(i, dx, dy)| Touch::Near(i, dx, dy)),
    ]
}

fn position(touch: &Touch, data: &[Vec<Point2D>], vp: &DataViewport, screen: Rectangle) -> Point {
    match *touch {
        Touch::At(x, y) => Point::new(x, y),
        Touch::Near(index, dx, dy) => {
            let all: Vec<_> = data.iter().flatten().collect();
            let near = if all.is_empty() {
                screen.top_left
            } else {
                vp.data_to_screen(*all[index.index(all.len())], screen)
            };
            Point::new(near.x.saturating_add(dx), near.y.saturating_add(dy))
        }
    }
}

fn radius() -> impl Strategy<Value = u32> {
    prop_oneof![
        Just(0u32),
        Just(1),
        2u32..16,
        Just(65_535),
        Just(65_536),
        Just(u32::MAX),
        any::<u32>(),
    ]
}

#[derive(Debug, Clone)]
enum Zoom {
    Data(f32, Point2D),
    Screen(f32, i32, i32),
}

fn zooms() -> impl Strategy<Value = Vec<Zoom>> {
    let factor = || {
        prop_oneof![
            Just(0.0f32),
            Just(-1.0),
            Just(f32::NAN),
            Just(f32::INFINITY),
            Just(f32::MAX),
            Just(1.0e30),
            0.25f32..8.0,
            adversarial_f32(),
        ]
    };
    let zoom = prop_oneof![
        (factor(), point()).prop_map(|(f, anchor)| Zoom::Data(f, anchor)),
        (factor(), coordinate(), coordinate()).prop_map(|(f, x, y)| Zoom::Screen(f, x, y)),
    ];
    proptest::collection::vec(zoom, 0..5)
}

fn viewport(full: FloatBounds, zooms: &[Zoom], screen: Rectangle) -> DataViewport {
    let mut vp = DataViewport::new(full);
    for zoom in zooms {
        match *zoom {
            Zoom::Data(f, anchor) => vp.zoom(f, anchor),
            Zoom::Screen(f, x, y) => vp.zoom_at_screen(f, Point::new(x, y), screen),
        }
    }
    vp
}

fn distance_sq(a: Point, b: Point) -> u128 {
    let d = |a: i32, b: i32| u128::from((i64::from(a) - i64::from(b)).unsigned_abs());
    d(a.x, b.x).pow(2) + d(a.y, b.y).pow(2)
}

/// Searches `multi` and compares the answer with what the rustdoc says.
fn check(
    multi: &Multi,
    vp: &DataViewport,
    screen: Rectangle,
    at: Point,
    radius: u32,
) -> Result<(), TestCaseError> {
    let hit = find_nearest_point(multi, vp, screen, at, radius);
    let max_sq = u128::from(radius).pow(2);

    if let Some(hit) = hit {
        prop_assert!(hit.series_index < multi.series_count());
        let series = multi.get_series(hit.series_index).unwrap().as_slice();
        prop_assert!(hit.point_index < series.len());
        let stored = series[hit.point_index];
        prop_assert_eq!(hit.point.x.to_bits(), stored.x.to_bits());
        prop_assert_eq!(hit.point.y.to_bits(), stored.y.to_bits());
        prop_assert!(hit.point.x.is_finite() && hit.point.y.is_finite());
        prop_assert!(vp.contains(hit.point));
        prop_assert_eq!(hit.screen_point, vp.data_to_screen(hit.point, screen));
        let d = distance_sq(hit.screen_point, at);
        prop_assert!(d <= max_sq, "{d} is beyond the radius {radius}");
        if let Ok(d) = u32::try_from(d) {
            prop_assert_eq!(hit.distance_sq, d);
        }
    }

    // Nearest visible point within the radius; `min_by_key` keeps the first of
    // equal ones, which is the lowest series and then point index.
    let expected = (0..multi.series_count())
        .flat_map(|s| {
            let points = multi.get_series(s).unwrap().as_slice();
            points.iter().enumerate().map(move |(i, p)| (s, i, *p))
        })
        .filter(|&(_, _, p)| vp.contains(p))
        .map(|(s, i, p)| (distance_sq(vp.data_to_screen(p, screen), at), s, i))
        .filter(|&(d, _, _)| d <= max_sq)
        .min_by_key(|&(d, _, _)| d)
        .map(|(_, s, i)| (s, i));
    prop_assert_eq!(hit.map(|h| (h.series_index, h.point_index)), expected);
    Ok(())
}

proptest! {
    #[test]
    fn hit_on_multi_series_follows_the_documentation(
        data in series_data(),
        bounds in bounds(),
        screen in screen(),
        zooms in zooms(),
        touch in touch(),
        radius in radius(),
    ) {
        let multi = multi_of(&data);
        prop_assert_eq!(PointSeriesSet::series_count(&multi), data.len());
        prop_assert!(multi.series_points(data.len()).is_empty());
        prop_assert!(multi.series_points(usize::MAX).is_empty());

        let vp = viewport(full_bounds(&bounds, &data), &zooms, screen);
        let at = position(&touch, &data, &vp, screen);
        check(&multi, &vp, screen, at, radius)?;
    }

    #[test]
    fn one_series_gives_the_answer_of_that_series_alone(
        data in prop_oneof![points(0..=POINTS), points(POINTS)],
        bounds in bounds(),
        screen in screen(),
        zooms in zooms(),
        touch in touch(),
        radius in radius(),
    ) {
        let data = [data];
        let multi = multi_of(&data);
        let vp = viewport(full_bounds(&bounds, &data), &zooms, screen);
        let at = position(&touch, &data, &vp, screen);
        prop_assert_eq!(
            find_nearest_point(&multi, &vp, screen, at, radius),
            find_nearest_point(multi.get_series(0).unwrap(), &vp, screen, at, radius)
        );
    }
}

/// Every series and every point slot full, the last point being the only one
/// under the touch.
#[test]
fn full_multi_series_reaches_the_last_slot() {
    let data: Vec<Vec<Point2D>> = (0..SERIES)
        .map(|s| {
            (0..POINTS)
                .map(|p| Point2D::new(p as f32, s as f32))
                .collect()
        })
        .collect();
    let mut multi = multi_of(&data);
    assert!(multi.add_series(StaticDataSeries::new()).is_err());
    assert!(multi.push_series("one too many").is_err());
    let last = multi.get_series_mut(SERIES - 1).unwrap();
    assert!(last.push(Point2D::new(0.0, 0.0)).is_err());

    let screen = Rectangle::new(Point::zero(), Size::new(71, 31));
    let vp = DataViewport::new(full_bounds(&Bounds::Fit, &data));
    let at = Point::new(70, 0);
    let hit = find_nearest_point(&multi, &vp, screen, at, 0).unwrap();
    assert_eq!(
        (hit.series_index, hit.point_index),
        (SERIES - 1, POINTS - 1)
    );
    check(&multi, &vp, screen, at, u32::MAX).unwrap();
}

/// Containers without any slot.
#[test]
fn multi_series_without_capacity_has_no_hit() {
    let vp = DataViewport::new(full_bounds(&Bounds::Fit, &[]));
    let screen = Rectangle::new(Point::zero(), Size::new(10, 10));

    let none = MultiSeries::<Point2D, 0, 0>::new();
    assert!(find_nearest_point(&none, &vp, screen, Point::zero(), u32::MAX).is_none());

    let mut empty = MultiSeries::<Point2D, 2, 0>::new();
    empty.add_series(StaticDataSeries::new()).unwrap();
    empty.add_series(StaticDataSeries::new()).unwrap();
    assert!(find_nearest_point(&empty, &vp, screen, Point::zero(), u32::MAX).is_none());
}
