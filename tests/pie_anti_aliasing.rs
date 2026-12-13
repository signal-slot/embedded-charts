//! Anti-aliased pie and donut rendering.
//!
//! micromath's sqrt/atan2 move edge pixels by about one pixel between math
//! backends, so these tests assert counts and color ranges rather than
//! exact edge coordinates.

#![cfg(all(feature = "anti-aliasing", feature = "pie"))]

mod common;

use common::aa_pixels::*;
use embedded_charts::{
    chart::{
        pie::PieChart,
        traits::{Chart, ChartBuilder, ChartConfig},
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{
    mock_display::MockDisplay,
    pixelcolor::{Rgb565, RgbColor},
    prelude::*,
    primitives::Rectangle,
};

const RED: Rgb565 = Rgb565::RED;
const GREEN: Rgb565 = Rgb565::GREEN;
const BLUE: Rgb565 = Rgb565::BLUE;
const SLICES: [Rgb565; 3] = [RED, GREEN, BLUE];
/// Color the outer arc is blended against.
const BG: Rgb565 = Rgb565::BLACK;
/// Default donut hole color (no chart background configured).
const HOLE: Rgb565 = Rgb565::WHITE;

const RADIUS: u32 = 24;
const INNER: u32 = 10;
/// The viewport is the whole 64x64 display, so the drawing center is the
/// viewport center; integer coordinates are pixel centers.
const CX: f32 = 32.0;
const CY: f32 = 32.0;

/// Three equal slices: RED [0°, 120°), GREEN [120°, 240°), BLUE [240°, 360°),
/// counter-clockwise from east on screen.
fn data() -> StaticDataSeries<Point2D, 256> {
    let mut s = StaticDataSeries::new();
    for i in 0..3 {
        s.push(Point2D::new(i as f32, 1.0)).unwrap();
    }
    s
}

fn single() -> StaticDataSeries<Point2D, 256> {
    let mut s = StaticDataSeries::new();
    s.push(Point2D::new(0.0, 5.0)).unwrap();
    s
}

fn chart(donut: bool, anti_alias: bool) -> PieChart<Rgb565> {
    let mut b = PieChart::builder().radius(RADIUS).colors(&SLICES);
    if donut {
        b = b.donut(INNER);
    }
    if anti_alias {
        b = b.anti_alias(BG);
    }
    b.build().unwrap()
}

fn render(chart: &PieChart<Rgb565>, data: &StaticDataSeries<Point2D, 256>) -> MockDisplay<Rgb565> {
    let mut d = aa_display();
    chart
        .draw(
            data,
            &ChartConfig::default(),
            Rectangle::new(Point::zero(), Size::new(64, 64)),
            &mut d,
        )
        .unwrap();
    d
}

/// Distance of a pixel center from the drawing center.
fn dist(p: Point) -> f32 {
    let (dx, dy) = (p.x as f32 - CX, p.y as f32 - CY);
    (dx * dx + dy * dy).sqrt()
}

/// Math angle of a pixel in degrees, [0, 360), screen y flipped.
fn angle_deg(p: Point) -> f32 {
    let a = (-(p.y as f32 - CY)).atan2(p.x as f32 - CX).to_degrees();
    if a < 0.0 {
        a + 360.0
    } else {
        a
    }
}

/// Distance in pixels from `p` to the nearest seam ray (0°, 120°, 240°).
fn seam_distance(p: Point) -> f32 {
    let a = angle_deg(p);
    let off = [0.0f32, 120.0, 240.0, 360.0]
        .iter()
        .map(|s| (a - s).abs())
        .fold(f32::MAX, f32::min);
    let off = off.min(90.0).to_radians();
    dist(p) * off.sin()
}

fn slice_color_at(p: Point) -> Rgb565 {
    SLICES[(angle_deg(p) / 120.0) as usize % 3]
}

fn is_slice_color(c: Rgb565) -> bool {
    SLICES.contains(&c)
}

#[test]
fn outer_arc_is_blended_against_background() {
    let d = render(&chart(false, true), &data());
    let r = RADIUS as f32;
    let arc: Vec<_> = drawn_pixels(&d)
        .into_iter()
        .filter(|&(p, _)| dist(p) > r - 0.5 && seam_distance(p) > 2.0)
        .collect();
    let blended = arc
        .iter()
        .filter(|&&(p, c)| c != BG && !is_slice_color(c) && is_between(c, BG, slice_color_at(p), 1))
        .count();
    // The circumference is about 150 pixels; most edge pixels are partial.
    assert!(blended > 60, "only {blended} blended outer-arc pixels");
    // Every arc pixel is solid or a blend of its slice color and BG.
    for &(p, c) in &arc {
        assert!(
            is_between(c, BG, slice_color_at(p), 1),
            "arc pixel {p:?} is {c:?}, not between BG and its slice color"
        );
    }
}

#[test]
fn slice_interiors_are_solid() {
    let d = render(&chart(false, true), &data());
    let r = RADIUS as f32;
    let mut checked = 0;
    for y in 0..64 {
        for x in 0..64 {
            let p = Point::new(x, y);
            if dist(p) < r - 1.0 && dist(p) > 2.0 && seam_distance(p) > 1.5 {
                assert_eq!(d.get_pixel(p), Some(slice_color_at(p)), "pixel {p:?}");
                checked += 1;
            }
        }
    }
    assert!(checked > 1000, "{checked}");
}

#[test]
fn nothing_beyond_radius() {
    for donut in [false, true] {
        let d = render(&chart(donut, true), &data());
        let limit = RADIUS as f32 + 1.5;
        for (p, c) in drawn_pixels(&d) {
            assert!(dist(p) <= limit, "pixel {p:?} ({c:?}) drawn beyond r+1.5");
        }
    }
}

#[test]
fn seams_are_blended_between_slice_colors() {
    let d = render(&chart(false, true), &data());
    let r = RADIUS as f32;
    let pairs = [(BLUE, RED), (RED, GREEN), (GREEN, BLUE)];
    let seam: Vec<_> = drawn_pixels(&d)
        .into_iter()
        .filter(|&(p, _)| dist(p) > 2.0 && dist(p) < r - 1.0 && seam_distance(p) <= 1.0)
        .collect();
    let blended = seam.iter().filter(|&&(_, c)| !is_slice_color(c)).count();
    assert!(blended >= 15, "only {blended} blended seam pixels");
    for &(p, c) in &seam {
        assert!(
            pairs.iter().any(|&(a, b)| is_between(c, a, b, 1)),
            "seam pixel {p:?} is {c:?}, not a blend of two neighbouring slices"
        );
        // Blended against the slices, never against the background.
        assert_ne!(c, BG, "seam pixel {p:?}");
    }
}

#[test]
fn donut_hole_is_solid_with_blended_edge() {
    let d = render(&chart(true, true), &data());
    let inner = INNER as f32;
    let r = RADIUS as f32;
    let mut interior = 0;
    let mut edge_blended = 0;
    for (p, c) in drawn_pixels(&d) {
        let dp = dist(p);
        if dp < inner - 1.0 {
            assert_eq!(c, HOLE, "hole pixel {p:?}");
            interior += 1;
        } else if dp < inner + 1.0 && seam_distance(p) > 2.0 {
            let fg = slice_color_at(p);
            assert!(
                is_between(c, HOLE, fg, 1),
                "hole edge pixel {p:?} is {c:?}, not between hole and slice"
            );
            if c != HOLE && c != fg {
                edge_blended += 1;
            }
        } else if dp > inner + 1.0 && dp < r - 1.0 && seam_distance(p) > 1.5 {
            assert_eq!(c, slice_color_at(p), "ring pixel {p:?}");
        }
    }
    // Every pixel strictly inside the hole is drawn.
    assert!(interior > 200, "{interior}");
    assert!(
        edge_blended > 20,
        "only {edge_blended} blended hole-edge pixels"
    );
    // The outer arc of the donut is blended too.
    let outer = drawn_pixels(&d)
        .into_iter()
        .filter(|&(p, c)| dist(p) > r - 0.5 && !is_slice_color(c) && c != BG)
        .count();
    assert!(outer > 60, "{outer}");
}

#[test]
fn single_slice_is_a_clean_disc() {
    let d = render(&chart(false, true), &single());
    // check_disc uses pixel-corner coordinates: pixel center (32, 32) is
    // (32.5, 32.5). Pixels within r - 0.5 are fully covered and nothing
    // reaches past r + 0.5.
    assert_eq!(
        check_disc(&d, (CX + 0.5, CY + 0.5), RADIUS as f32 - 0.5, RED),
        Ok(())
    );
    assert!(count_blended(&d, BG, RED) > 60);
}

#[test]
fn unset_anti_alias_matches_default_output() {
    for donut in [false, true] {
        let default = render(&chart(donut, false), &data());

        let mut unset = chart(donut, true);
        let mut style = unset.style().clone();
        assert!(style.anti_alias.is_some());
        style.anti_alias = None;
        unset.set_style(style);
        assert_eq!(render(&unset, &data()), default);

        // And anti-aliasing really changes the output.
        assert_ne!(render(&chart(donut, true), &data()), default);
    }
}
