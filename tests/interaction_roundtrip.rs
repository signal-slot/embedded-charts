//! `DataViewport::screen_to_data` maps a pixel back to the same pixel,
//! `zoom_at_screen` keeps the data under the pointer on its pixel, and
//! `data_to_screen` names the pixel `LineChart` draws.

#![cfg(feature = "interaction")]

use embedded_charts::data::bounds::FloatBounds;
use embedded_charts::data::point::Point2D;
use embedded_charts::interaction::DataViewport;
use embedded_graphics::{prelude::*, primitives::Rectangle};

fn bounds(min_x: f32, max_x: f32, min_y: f32, max_y: f32) -> FloatBounds {
    FloatBounds::new(min_x, max_x, min_y, max_y).unwrap()
}

fn rect(x: i32, y: i32, w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(w, h))
}

fn plots() -> [Rectangle; 6] {
    [
        rect(7, 9, 131, 97),
        rect(0, 0, 2, 2),
        rect(0, 0, 17, 9),
        rect(10, 20, 101, 101),
        rect(-40, -30, 320, 240),
        rect(3, 5, 799, 479),
    ]
}

fn full_bounds() -> [FloatBounds; 6] {
    [
        bounds(0.0, 100.0, -50.0, 75.0),
        bounds(-1.0, 1.0, -1.0, 1.0),
        bounds(0.1, 0.7, -0.3, 1234.5),
        bounds(-1.0e-3, 2.0e-3, -3.0e9, 7.0e9),
        bounds(1000.0, 1001.0, -1001.0, -1000.0),
        // Coarse `f32` spacing (1/16), still finer than one pixel.
        bounds(1.0e6, 1.0e6 + 1024.0, -1.0e6 - 1024.0, -1.0e6),
    ]
}

const FACTORS: [f32; 7] = [1.0, 1.13, 1.7, 2.0, 3.33, 6.07, 17.9];

/// The pixels of `plot` for which `data_to_screen(screen_to_data(p)) != p`,
/// counted along the columns and rows.
fn mismatches(viewport: &DataViewport, plot: Rectangle) -> u32 {
    let mut bad = 0;
    let (left, top) = (plot.top_left.x, plot.top_left.y);
    let (w, h) = (plot.size.width as i32, plot.size.height as i32);
    // The axes are independent: the diagonal covers every column and row.
    for i in 0..w.max(h) {
        let p = Point::new(left + i.min(w - 1), top + i.min(h - 1));
        let back = viewport.data_to_screen(viewport.screen_to_data(p, plot), plot);
        bad += u32::from(back.x != p.x && i < w) + u32::from(back.y != p.y && i < h);
    }
    bad
}

#[test]
fn every_pixel_round_trips() {
    let mut bad = 0;
    for plot in plots() {
        for full in full_bounds() {
            for factor in FACTORS {
                let mut viewport = DataViewport::new(full);
                let at = plot.top_left + Point::new(1, 1);
                viewport.zoom_at_screen(factor, at, plot);
                bad += mismatches(&viewport, plot);
                // And a window away from the corner.
                viewport.pan(
                    (full.max_x - full.min_x) * 0.137,
                    (full.max_y - full.min_y) * -0.291,
                );
                bad += mismatches(&viewport, plot);
            }
        }
    }
    assert_eq!(bad, 0);
}

#[test]
fn whole_plot_area_round_trips() {
    let plot = rect(7, 9, 131, 97);
    let mut bad = 0;
    for factor in FACTORS {
        let mut viewport = DataViewport::new(bounds(0.0, 100.0, -50.0, 75.0));
        viewport.zoom_at_screen(factor, Point::new(50, 40), plot);
        for p in plot.points() {
            let back = viewport.data_to_screen(viewport.screen_to_data(p, plot), plot);
            bad += u32::from(back != p);
        }
    }
    assert_eq!(bad, 0);
}

#[test]
fn too_coarse_for_every_pixel_stays_within_the_f32_spacing() {
    // `f32` values are 8 apart here; the 101 columns are 0.64 apart.
    let viewport = DataViewport::new(bounds(1.0e8, 1.0e8 + 64.0, 0.0, 1.0));
    let plot = rect(0, 0, 101, 11);
    for x in 0..101 {
        let d = viewport.screen_to_data(Point::new(x, 0), plot);
        assert!(d.x >= 1.0e8 && d.x <= 1.0e8 + 64.0);
        let back = viewport.data_to_screen(d, plot);
        assert!((back.x - x).abs() <= 13, "{x} -> {}", back.x);
    }
}

/// Whether zooming `before` by `factor` around the pointer at the fraction
/// `f` of the window stays inside `min..max` without being shifted.
fn fits(before: (f32, f32), f: f64, factor: f32, full: (f32, f32)) -> bool {
    let w = f64::from(before.1) - f64::from(before.0);
    let anchor = f64::from(before.0) + f * w;
    let new_w = w / f64::from(factor);
    let min = anchor - f * new_w;
    new_w <= f64::from(full.1) - f64::from(full.0)
        && min >= f64::from(full.0)
        && min + new_w <= f64::from(full.1)
}

#[test]
fn zoom_at_screen_keeps_the_data_under_the_pointer() {
    let mut checked = 0;
    let mut bad = 0;
    for plot in plots() {
        for full in full_bounds() {
            let mut start = DataViewport::new(full);
            start.zoom(
                2.7,
                Point2D::new(
                    full.min_x + (full.max_x - full.min_x) * 0.41,
                    full.min_y + (full.max_y - full.min_y) * 0.63,
                ),
            );
            let span = plot.size - Size::new(1, 1);
            for i in 0..=16 {
                let at = plot.top_left
                    + Point::new((span.width * i / 16) as i32, (span.height * i / 16) as i32);
                let d = start.screen_to_data(at, plot);
                let fx = f64::from(at.x - plot.top_left.x) / f64::from(span.width);
                let fy = 1.0 - f64::from(at.y - plot.top_left.y) / f64::from(span.height);
                for factor in [0.8, 1.13, 1.5, 2.0, 6.07] {
                    let v = start.visible();
                    let mut zoomed = start;
                    zoomed.zoom_at_screen(factor, at, plot);
                    let back = zoomed.data_to_screen(d, plot);
                    if fits((v.min_x, v.max_x), fx, factor, (full.min_x, full.max_x)) {
                        checked += 1;
                        bad += u32::from(back.x != at.x);
                    }
                    if fits((v.min_y, v.max_y), fy, factor, (full.min_y, full.max_y)) {
                        checked += 1;
                        bad += u32::from(back.y != at.y);
                    }
                }
            }
        }
    }
    assert!(checked > 4000, "{checked}");
    assert_eq!(bad, 0, "of {checked}");
}

#[test]
fn repeated_zoom_in_and_out_at_one_point_does_not_drift() {
    let plot = rect(7, 9, 131, 97);
    for factor in [1.13, 2.0, 3.33, 6.07] {
        let mut viewport = DataViewport::new(bounds(0.0, 100.0, -50.0, 75.0));
        viewport.zoom(4.0, Point2D::new(43.0, 11.0));
        let start = viewport.visible();
        for at in [
            Point::new(8, 10),
            Point::new(61, 47),
            Point::new(137, 105),
            Point::new(99, 33),
        ] {
            let d = viewport.screen_to_data(at, plot);
            for _ in 0..200 {
                viewport.zoom_at_screen(factor, at, plot);
                assert_eq!(viewport.data_to_screen(d, plot), at);
                viewport.zoom_at_screen(1.0 / factor, at, plot);
                assert_eq!(viewport.data_to_screen(d, plot), at);
            }
            let v = viewport.visible();
            // 200 round trips move no edge by more than 1/20 pixel.
            for (now, then, pixel) in [
                (v.min_x, start.min_x, 25.0 / 130.0),
                (v.max_x, start.max_x, 25.0 / 130.0),
                (v.min_y, start.min_y, 31.25 / 96.0),
                (v.max_y, start.max_y, 31.25 / 96.0),
            ] {
                let moved: f32 = now - then;
                assert!(
                    moved < pixel / 20.0 && moved > -pixel / 20.0,
                    "{factor} {at:?}: {v:?} from {start:?}"
                );
            }
        }
    }
}

/// `data_to_screen` against the pixels `LineChart` really draws: one-pixel
/// markers on a chart whose data spans the visible window.
///
/// The values are quarters over a 128-unit window, which every math backend
/// except `integer-math` holds exactly.
#[cfg(feature = "line")]
#[test]
fn data_to_screen_is_where_line_chart_draws() {
    use embedded_charts::chart::{ChartBuilder, LineChart};
    use embedded_charts::data::series::StaticDataSeries;
    use embedded_charts::prelude::*;
    use embedded_graphics::mock_display::MockDisplay;
    use embedded_graphics::pixelcolor::Rgb565;

    let marker = MarkerStyle {
        shape: MarkerShape::Square,
        size: 1,
        color: Rgb565::RED,
        visible: true,
    };
    let chart = LineChart::builder()
        .line_color(Rgb565::BLUE)
        .with_markers(marker)
        .margins(Margins::all(0))
        .build()
        .unwrap();
    // 57x41 pixels: neither span divides the window evenly.
    let plot = rect(3, 2, 57, 41);
    let viewport = DataViewport::new(bounds(0.0, 128.0, 0.0, 128.0));

    // `integer-math` holds whole numbers only, and the chart truncates the
    // normalised position itself: compare the window's corners there.
    let exact = !cfg!(all(
        feature = "integer-math",
        not(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point",
            feature = "cordic-math"
        ))
    ));
    let inner: &[(f32, f32)] = if exact {
        &[(32.0, 96.0), (64.0, 64.0), (96.0, 32.0)]
    } else {
        &[]
    };

    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    data.push(Point2D::new(0.0, 0.0)).unwrap();
    for &(x, y) in inner {
        data.push(Point2D::new(x, y)).unwrap();
    }
    data.push(Point2D::new(128.0, 128.0)).unwrap();

    let mut display = MockDisplay::<Rgb565>::new();
    display.set_allow_overdraw(true);
    chart
        .draw(&data, chart.config(), plot, &mut display)
        .unwrap();

    let drawn = display
        .bounding_box()
        .points()
        .filter(|&p| display.get_pixel(p) == Some(Rgb565::RED))
        .count();
    assert_eq!(drawn, data.len());
    for point in data.iter() {
        let p = viewport.data_to_screen(point, plot);
        assert_eq!(
            display.get_pixel(p),
            Some(Rgb565::RED),
            "{point:?} at {p:?}"
        );
    }
}

/// Windows where `f32` is coarser than a pixel of a 101x101 plot, and one
/// where it is not.
const COARSE: [(f32, f32); 4] = [(1.0e7, 64.0), (1.0e8, 64.0), (1.0e8, 640.0), (1000.0, 64.0)];

/// Assert that `zoom_at_screen(factor, ..)` leaves `viewport` alone wherever
/// the pointer is, on every column and row of a 101x101 plot.
fn assert_unchanged(viewport: DataViewport, factor: f32) {
    let plot = rect(0, 0, 101, 101);
    for i in 0..101 {
        for at in [Point::new(i, 50), Point::new(50, i), Point::new(i, i)] {
            let mut zoomed = viewport;
            zoomed.zoom_at_screen(factor, at, plot);
            assert_eq!(zoomed, viewport, "factor {factor} at {at:?}");
        }
    }
}

#[test]
fn ignored_factors_leave_a_coarse_window_unchanged() {
    for (base, width) in COARSE {
        let full = bounds(base, base + width, base, base + width);
        let mut zoomed = DataViewport::new(full);
        zoomed.zoom(2.0, Point2D::new(base + width * 0.5, base + width * 0.5));
        for viewport in [DataViewport::new(full), zoomed] {
            for factor in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, -1.0] {
                assert_unchanged(viewport, factor);
            }
        }
    }
}

#[test]
fn zooming_past_a_limit_leaves_a_coarse_window_unchanged() {
    let plot = rect(0, 0, 101, 101);
    for (base, width) in COARSE {
        let full = bounds(base, base + width, base, base + width);

        let mut at_max = DataViewport::new(full).with_zoom_limits(1.0, 2.0);
        at_max.zoom_at_screen(2.0, Point::new(50, 50), plot);
        assert_eq!(at_max.zoom_level(), 2.0, "{base} {width}");
        assert_unchanged(at_max, 2.0);

        let at_min = DataViewport::new(full).with_zoom_limits(2.0, 8.0);
        assert_eq!(at_min.zoom_level(), 2.0, "{base} {width}");
        assert_unchanged(at_min, 0.5);

        assert_unchanged(DataViewport::new(full), 0.5);
        assert_unchanged(DataViewport::new(full), 1.0);
    }
}
