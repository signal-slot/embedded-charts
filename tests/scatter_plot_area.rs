//! Where `ScatterChart` puts things: the margins of the passed config, and
//! points that have no place inside the plot area.
//!
//! Most tests compare whole pictures, so they hold for every math backend.
#![cfg(feature = "scatter")]

use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
use embedded_charts::chart::traits::{Chart, Margins};
use embedded_charts::chart::{
    CollisionSettings, CollisionStrategy, ColorMapping, ColorMappingStrategy, ConnectionStyle,
    LinePattern, ScatterChart,
};
use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
use embedded_charts::error::{ChartError, DataError};
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Point, Size},
    pixelcolor::{Rgb565, RgbColor},
    primitives::Rectangle,
    Pixel,
};

const W: usize = 100;
const H: usize = 100;
const MARKER: Rgb565 = Rgb565::MAGENTA;
const LINE: Rgb565 = Rgb565::GREEN;

#[derive(PartialEq)]
struct Fb {
    px: [Rgb565; W * H],
}

impl Fb {
    /// Pixels of `color` as `(x, y)`, row by row.
    fn pixels(&self, color: Rgb565) -> impl Iterator<Item = (i32, i32)> + '_ {
        (0..W * H)
            .filter(move |i| self.px[*i] == color)
            .map(|i| ((i % W) as i32, (i / W) as i32))
    }

    /// `(left, top, right, bottom)` of the pixels of `color`.
    fn extent(&self, color: Rgb565) -> Option<(i32, i32, i32, i32)> {
        self.pixels(color).fold(None, |e, (x, y)| {
            let (l, t, r, b) = e.unwrap_or((x, y, x, y));
            Some((l.min(x), t.min(y), r.max(x), b.max(y)))
        })
    }
}

impl core::fmt::Debug for Fb {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "Fb {{ markers: {:?}, lines: {:?} }}",
            self.extent(MARKER),
            self.extent(LINE)
        )
    }
}

impl OriginDimensions for Fb {
    fn size(&self) -> Size {
        Size::new(W as u32, H as u32)
    }
}

impl DrawTarget for Fb {
    type Color = Rgb565;
    type Error = core::convert::Infallible;
    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        it: I,
    ) -> Result<(), Self::Error> {
        for Pixel(p, c) in it {
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < W && (p.y as usize) < H {
                self.px[p.y as usize * W + p.x as usize] = c;
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct Setup {
    collisions: bool,
    connections: bool,
    marker: u32,
    x_range: Option<(f32, f32)>,
    y_range: Option<(f32, f32)>,
}

/// Both axes fixed to 0..10, markers and connections on.
const FIXED: Setup = Setup {
    collisions: false,
    connections: true,
    marker: 5,
    x_range: Some((0.0, 10.0)),
    y_range: Some((0.0, 10.0)),
};

/// No explicit axes.
const AUTO: Setup = Setup {
    x_range: None,
    y_range: None,
    ..FIXED
};

fn chart(setup: Setup, margins: Margins) -> ScatterChart<Rgb565> {
    let mut b = ScatterChart::<Rgb565>::builder()
        .margins(margins)
        .point_color(MARKER)
        .point_size(setup.marker);
    if setup.connections {
        b = b.with_connections(ConnectionStyle {
            color: LINE,
            width: 1,
            pattern: LinePattern::Solid,
        });
    }
    if setup.collisions {
        b = b.with_collision_detection(CollisionSettings {
            enabled: true,
            min_distance: 2,
            strategy: CollisionStrategy::Hide,
        });
    }
    if let Some((min, max)) = setup.x_range {
        b = b.with_x_axis(LinearAxis::new(
            min,
            max,
            AxisOrientation::Horizontal,
            AxisPosition::Bottom,
        ));
    }
    if let Some((min, max)) = setup.y_range {
        b = b.with_y_axis(LinearAxis::new(
            min,
            max,
            AxisOrientation::Vertical,
            AxisPosition::Left,
        ));
    }
    b.build().unwrap()
}

fn draw(
    chart: &ScatterChart<Rgb565>,
    passed: Margins,
    points: &[(f32, f32)],
) -> Result<Fb, ChartError> {
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    for &(x, y) in points {
        data.push(Point2D::new(x, y)).unwrap();
    }
    let mut config = chart.config().clone();
    config.margins = passed;
    let mut fb = Fb {
        px: [Rgb565::BLACK; W * H],
    };
    let viewport = Rectangle::new(Point::zero(), Size::new(W as u32, H as u32));
    chart.draw(&data, &config, viewport, &mut fb)?;
    Ok(fb)
}

/// Plot area `x = 10..90`, `y = 10..90`.
fn render(setup: Setup, points: &[(f32, f32)]) -> Fb {
    let margins = Margins::all(10);
    draw(&chart(setup, margins), margins, points).unwrap()
}

fn both_paths(setup: Setup) -> [Setup; 2] {
    [false, true].map(|collisions| Setup {
        collisions,
        ..setup
    })
}

/// Lines only: a marker of size 0 draws nothing.
fn lines_only(setup: Setup) -> Setup {
    Setup { marker: 0, ..setup }
}

#[test]
fn passed_margins_win_over_stored_margins() {
    let points = [(0.0, 0.0), (5.0, 7.0), (10.0, 10.0)];
    let passed = Margins::all(30);
    for setup in both_paths(AUTO).into_iter().chain(both_paths(FIXED)) {
        let stored_differs = draw(&chart(setup, Margins::all(5)), passed, &points).unwrap();
        let stored_matches = draw(&chart(setup, passed), passed, &points).unwrap();
        assert_eq!(stored_differs, stored_matches);
    }
}

#[test]
fn points_follow_the_passed_margins() {
    for setup in both_paths(AUTO) {
        let chart = chart(setup, Margins::all(5));
        let fb = draw(&chart, Margins::all(30), &[(0.0, 0.0), (10.0, 10.0)]).unwrap();
        // Corners of the plot area 30..70, plus the marker radius.
        assert_eq!(fb.extent(MARKER), Some((28, 28, 71, 71)));
    }
}

#[test]
fn out_of_range_markers_are_left_out() {
    let inside = [(2.0, 3.0), (7.0, 6.0)];
    let outside = [
        (-1.0, 5.0),
        (11.0, 5.0),
        (5.0, -0.5),
        (5.0, 10.5),
        (-3.0, 30.0),
    ];
    for setup in both_paths(FIXED) {
        let setup = Setup {
            connections: false,
            ..setup
        };
        for out in outside {
            let points = [inside[0], out, inside[1]];
            assert_eq!(render(setup, &points), render(setup, &inside), "{out:?}");
        }
    }
}

#[test]
fn only_a_configured_axis_limits_its_coordinate() {
    let x_only = Setup {
        y_range: None,
        connections: false,
        ..FIXED
    };
    for setup in both_paths(x_only) {
        // The last point is left out, but y still spans all finite data
        // (-200..500), which keeps the other markers clear of the X axis.
        let fb = render(setup, &[(2.0, -100.0), (7.0, 500.0), (11.0, -200.0)]);
        assert_eq!(fb.extent(MARKER), Some((23, 8, 67, 80)));
    }
}

#[test]
fn values_on_the_limits_are_drawn() {
    for setup in both_paths(FIXED) {
        let fb = render(
            Setup {
                connections: false,
                ..setup
            },
            &[(0.0, 0.0), (10.0, 10.0)],
        );
        // Both corners; the axis lines are drawn over some marker pixels.
        assert!(fb.pixels(MARKER).any(|(x, y)| x < 15 && y > 85));
        assert!(fb.pixels(MARKER).any(|(x, y)| x > 85 && y < 15));
    }
}

#[test]
fn non_finite_points_are_left_out() {
    let bad = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
    let inside = [(2.0, 3.0), (7.0, 6.0)];
    for setup in both_paths(AUTO).into_iter().chain(both_paths(FIXED)) {
        let setup = Setup {
            connections: false,
            ..setup
        };
        for v in bad {
            for point in [(v, 5.0), (5.0, v), (v, v)] {
                let points = [inside[0], point, inside[1]];
                assert_eq!(render(setup, &points), render(setup, &inside), "{point:?}");
            }
        }
    }
}

#[test]
fn data_without_a_finite_point_draws_no_marker() {
    for setup in both_paths(AUTO) {
        let margins = Margins::all(10);
        let chart = chart(setup, margins);
        let fb = draw(&chart, margins, &[(f32::INFINITY, 1.0), (1.0, f32::NAN)]).unwrap();
        assert_eq!(fb.extent(MARKER), None);
        assert_eq!(fb.extent(LINE), None);
        // Only NaN points: no bounds at all, as before.
        assert_eq!(
            draw(&chart, margins, &[(f32::NAN, f32::NAN)]).unwrap_err(),
            ChartError::DataError(DataError::InsufficientData)
        );
    }
}

#[test]
fn left_out_points_do_not_hide_others() {
    // Each first point used to be drawn where the second one is, and to hide
    // it. The colour tells which of the two is on the screen.
    const FIRST: Rgb565 = Rgb565::CYAN;
    let cases = [
        ((15.0, 5.0), (10.0, 5.0)),
        ((5.0, -5.0), (5.0, 0.0)),
        ((f32::NAN, 5.0), (0.0, 5.0)),
    ];
    let mut style = chart(FIXED, Margins::all(10)).style().clone();
    style.show_connections = false;
    style.collision_detection = CollisionSettings {
        enabled: true,
        min_distance: 2,
        strategy: CollisionStrategy::Hide,
    };
    style.color_mapping = Some(ColorMapping {
        colors: [FIRST, MARKER].into_iter().collect(),
        strategy: ColorMappingStrategy::IndexBased,
    });
    for (out, real) in cases {
        let mut chart = chart(FIXED, Margins::all(10));
        chart.set_style(style.clone());
        let fb = draw(&chart, Margins::all(10), &[out, real]).unwrap();
        assert_eq!(fb.extent(FIRST), None, "{out:?}");
        assert!(fb.extent(MARKER).is_some(), "{out:?}");
    }
}

#[test]
fn a_non_finite_point_breaks_the_line() {
    let points = [(1.0, 1.0), (3.0, 8.0), (7.0, 2.0), (9.0, 9.0)];
    // The middle of the segment from the second to the third point, both with
    // automatic bounds (1..9) and with fixed ones (0..10).
    let middle = (49, 50);
    for setup in both_paths(AUTO).into_iter().chain(both_paths(FIXED)) {
        let setup = lines_only(setup);
        let joined = render(setup, &points);
        assert!(joined.pixels(LINE).any(|p| p == middle));
        for v in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            for bad in [(v, 5.0), (5.0, v)] {
                let broken = render(setup, &[points[0], points[1], bad, points[2], points[3]]);
                assert!(broken.pixels(LINE).all(|p| p != middle), "{bad:?}");
                // Both halves are still there.
                assert!(broken.pixels(LINE).any(|(x, _)| x < 25), "{bad:?}");
                assert!(broken.pixels(LINE).any(|(x, _)| x > 75), "{bad:?}");
            }
        }
    }
}

#[test]
fn the_line_is_clipped_with_its_slope() {
    // (segment with ends outside 0..10, the part of it inside)
    let cases = [
        ([(5.0, 5.0), (15.0, 10.0)], [(5.0, 5.0), (10.0, 7.5)]),
        ([(-5.0, 0.0), (5.0, 5.0)], [(0.0, 2.5), (5.0, 5.0)]),
        ([(2.0, 6.0), (6.0, 14.0)], [(2.0, 6.0), (4.0, 10.0)]),
        ([(4.0, -10.0), (6.0, 10.0)], [(5.0, 0.0), (6.0, 10.0)]),
        // Both ends outside, crossing the plot.
        ([(-5.0, -5.0), (15.0, 15.0)], [(0.0, 0.0), (10.0, 10.0)]),
        ([(5.0, 30.0), (5.0, -30.0)], [(5.0, 10.0), (5.0, 0.0)]),
        // Far away, but finite.
        ([(5.0, 5.0), (1.0e30, 5.0)], [(5.0, 5.0), (10.0, 5.0)]),
        ([(1.0e30, 1.0e30), (0.0, 0.0)], [(10.0, 10.0), (0.0, 0.0)]),
    ];
    for setup in both_paths(FIXED) {
        let setup = lines_only(setup);
        for (given, inside) in cases {
            let expected = render(setup, &inside);
            assert!(expected.extent(LINE).is_some());
            assert_eq!(render(setup, &given), expected, "{given:?}");
        }
    }
}

#[test]
fn a_segment_that_misses_the_plot_is_not_drawn() {
    let cases = [
        [(11.0, 1.0), (15.0, 9.0)],
        [(-5.0, 8.0), (2.0, 15.0)],
        [(1.0, -1.0), (9.0, -2.0)],
    ];
    for setup in both_paths(FIXED) {
        for points in cases {
            let fb = render(lines_only(setup), &points);
            assert_eq!(fb.extent(LINE), None, "{points:?}");
        }
    }
}

#[test]
fn the_line_leaves_and_re_enters_the_plot() {
    let given = [(2.0, 5.0), (4.0, 15.0), (6.0, 15.0), (8.0, 5.0)];
    for setup in both_paths(FIXED) {
        let setup = lines_only(setup);
        let mut expected = render(setup, &[(2.0, 5.0), (3.0, 10.0)]);
        let back = render(setup, &[(7.0, 10.0), (8.0, 5.0)]);
        for (x, y) in back.pixels(LINE) {
            expected.px[y as usize * W + x as usize] = LINE;
        }
        assert_eq!(render(setup, &given), expected);
    }
}
