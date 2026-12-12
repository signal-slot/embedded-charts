//! Anti-aliased circular scatter markers: blended edges, solid centres,
//! bounded extent, and crisp square markers.
#![cfg(all(feature = "anti-aliasing", feature = "scatter"))]

mod common;
use common::aa_pixels::*;

use embedded_charts::chart::scatter::{BorderStyle, PointShape, ScatterChart};
use embedded_charts::chart::traits::{Chart, ChartConfig};
use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
use embedded_graphics::{
    mock_display::MockDisplay,
    pixelcolor::{Rgb565, RgbColor},
    prelude::*,
    primitives::Rectangle,
};

const BG: Rgb565 = Rgb565::WHITE;
const FG: Rgb565 = Rgb565::RED;
const EDGE: Rgb565 = Rgb565::BLUE;

/// Draw two markers (left and right of a 64x64 viewport) and
/// return the display. Markers are far apart, so each half holds one.
fn render(
    shape: PointShape,
    size: u32,
    border: Option<BorderStyle<Rgb565>>,
    aa: bool,
) -> MockDisplay<Rgb565> {
    let mut series: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    series.push(Point2D::new(0.0, 0.0)).unwrap();
    series.push(Point2D::new(10.0, 10.0)).unwrap();
    let mut builder = ScatterChart::builder()
        .point_shape(shape)
        .point_size(size)
        .point_color(FG);
    if let Some(b) = border {
        builder = builder.point_border(b);
    }
    if aa {
        builder = builder.anti_alias(BG);
    }
    let chart = builder.build().unwrap();
    let config: ChartConfig<Rgb565> = ChartConfig {
        background_color: None,
        ..ChartConfig::default()
    };
    let viewport = Rectangle::new(Point::new(0, 0), Size::new(64, 64));
    let mut d = aa_display();
    chart.draw(&series, &config, viewport, &mut d).unwrap();
    d
}

/// Bounding-box centre (continuous coordinates) of the drawn pixels inside
/// `region`, or `None` when nothing is drawn there.
fn cluster_center(d: &MockDisplay<Rgb565>, region: Rectangle) -> Option<(f32, f32)> {
    let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for (p, _) in drawn_pixels(d) {
        if region.contains(p) {
            x0 = x0.min(p.x);
            y0 = y0.min(p.y);
            x1 = x1.max(p.x);
            y1 = y1.max(p.y);
        }
    }
    (x0 != i32::MAX).then(|| ((x0 + x1 + 1) as f32 / 2.0, (y0 + y1 + 1) as f32 / 2.0))
}

fn halves() -> [Rectangle; 2] {
    [
        Rectangle::new(Point::new(0, 0), Size::new(32, 64)),
        Rectangle::new(Point::new(32, 0), Size::new(32, 64)),
    ]
}

#[test]
fn circles_have_blended_edges_solid_centres_and_bounded_extent() {
    for size in [6u32, 9, 12, 15] {
        let d = render(PointShape::Circle, size, None, true);
        assert!(
            count_blended(&d, BG, FG) > 0,
            "size {size}: no blended edge"
        );
        for half in halves() {
            let (cx, cy) = cluster_center(&d, half).expect("marker drawn");
            // The marker centre is solid.
            assert_eq!(
                d.get_pixel(Point::new(cx as i32, cy as i32)),
                Some(FG),
                "size {size}: centre not solid"
            );
        }
        // Per-marker disc check (solid inside, nothing beyond radius + 1.5):
        // blank the other half by checking against a single-marker region.
        for half in halves() {
            let (cx, cy) = cluster_center(&d, half).unwrap();
            let mut single = aa_display();
            for (p, c) in drawn_pixels(&d) {
                if half.contains(p) {
                    Pixel(p, c).draw(&mut single).unwrap();
                }
            }
            assert_eq!(
                check_disc(&single, (cx, cy), size as f32 / 2.0 - 0.5, FG),
                Ok(()),
                "size {size}"
            );
        }
    }
}

#[test]
fn blended_pixels_lie_between_background_and_marker() {
    let d = render(PointShape::Circle, 12, None, true);
    for (p, c) in drawn_pixels(&d) {
        assert!(is_between(c, BG, FG, 1), "pixel {p:?} = {c:?} not between");
    }
}

#[test]
fn bordered_circle_blends_both_edges() {
    let border = BorderStyle {
        color: EDGE,
        width: 2,
    };
    let d = render(PointShape::Circle, 14, Some(border), true);
    let (cx, cy) = cluster_center(&d, halves()[0]).unwrap();
    assert_eq!(d.get_pixel(Point::new(cx as i32, cy as i32)), Some(FG));
    // Outer edge blends border and background.
    assert!(count_blended(&d, BG, EDGE) > 0);
    // Some pixel in the ring is solid border colour.
    assert!(drawn_pixels(&d).iter().any(|(_, c)| *c == EDGE));
    // Nothing beyond radius + 1.5 from the marker centre.
    for (p, _) in drawn_pixels(&d) {
        if halves()[0].contains(p) {
            let dx = p.x as f32 + 0.5 - cx;
            let dy = p.y as f32 + 0.5 - cy;
            assert!((dx * dx + dy * dy).sqrt() <= 7.0 + 1.5, "{p:?} too far");
        }
    }
}

#[test]
fn square_markers_stay_crisp() {
    let d = render(PointShape::Square, 9, None, true);
    assert_eq!(count_blended(&d, BG, FG), 0);
    assert!(drawn_pixels(&d).iter().all(|(_, c)| *c == FG));
    for half in halves() {
        let (cx, cy) = cluster_center(&d, half).unwrap();
        let rect = Rectangle::new(
            Point::new((cx - 4.5) as i32, (cy - 4.5) as i32),
            Size::new(9, 9),
        );
        assert_eq!(check_solid_rect(&d, rect, FG), Ok(()));
    }
}

#[test]
fn anti_aliasing_is_opt_in() {
    // Without calling anti_alias(), circles stay hard-edged.
    let d = render(PointShape::Circle, 12, None, false);
    assert_eq!(count_blended(&d, BG, FG), 0);
}
