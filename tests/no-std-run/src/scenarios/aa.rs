//! Anti-aliased drawing scenarios. Compiled only with `floating-point`, the
//! backend that the library's `anti-aliasing` feature forces.
//!
//! The line, pie (and donut) and scatter builders offer `anti_alias`. The bar
//! and curve builders do not, so there is no anti-aliased bar or curve chart
//! here. The `render::aa` functions are also called directly.

use crate::{FrameBuffer, Scenario};
use core::hint::black_box;
use embedded_charts::chart::traits::{Chart, ChartBuilder, Margins};
use embedded_charts::chart::{LineChart, PieChart, ScatterChart};
use embedded_charts::data::{Point2D, StaticDataSeries};
use embedded_charts::render::aa::{
    draw_aa_polyline, draw_aa_polyline_iter, draw_aa_ring, fill_aa_circle, fill_aa_sector,
    AntiAlias,
};
use embedded_graphics::{
    geometry::{Point, Size},
    pixelcolor::{Rgb565, RgbColor},
    primitives::Rectangle,
};

/// The scenarios of this family.
pub static SCENARIOS: &[Scenario] = &[
    Scenario::draw("aa_line", line),
    Scenario::draw("aa_line_wide", line_wide),
    Scenario::draw("aa_pie", pie),
    Scenario::draw("aa_donut", donut),
    Scenario::draw("aa_scatter", scatter),
    Scenario::draw("aa_polyline", polyline),
    Scenario::draw("aa_polyline_iter", polyline_iter),
    Scenario::draw("aa_circle", circle),
    Scenario::draw("aa_ring", ring),
    Scenario::draw("aa_sector", sector),
];

fn frame() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(128, 64))
}

fn series(values: &[(f32, f32)]) -> Option<StaticDataSeries<Point2D, 256>> {
    let mut data = StaticDataSeries::new();
    for &(x, y) in values {
        data.push(Point2D::new(black_box(x), black_box(y))).ok()?;
    }
    Some(data)
}

/// Slopes that are not multiples of 45 degrees, so that edges are blended.
fn trend() -> Option<StaticDataSeries<Point2D, 256>> {
    series(&[
        (0.0, 1.0),
        (1.0, 6.5),
        (2.0, 3.0),
        (3.0, 8.25),
        (4.0, 2.5),
        (5.0, 7.0),
    ])
}

fn draw_line(fb: &mut FrameBuffer, width: u32, marked: bool) -> bool {
    let Some(data) = trend() else { return false };
    let mut builder = LineChart::builder()
        .line_color(black_box(Rgb565::GREEN))
        .line_width(black_box(width))
        .anti_alias(black_box(Rgb565::BLACK));
    if marked {
        builder = builder.fill_area(black_box(Rgb565::BLUE));
    }
    let Ok(chart) = builder.build() else {
        return false;
    };
    chart.draw(&data, chart.config(), frame(), fb).is_ok()
}

#[inline(never)]
fn line(fb: &mut FrameBuffer) -> bool {
    draw_line(fb, 1, false)
}

/// A wide line over a filled area.
#[inline(never)]
fn line_wide(fb: &mut FrameBuffer) -> bool {
    draw_line(fb, 3, true)
}

fn draw_pie(fb: &mut FrameBuffer, hole: u32) -> bool {
    let Some(data) = series(&[(0.0, 5.0), (1.0, 3.0), (2.0, 1.5), (3.0, 0.5)]) else {
        return false;
    };
    let mut builder = PieChart::builder()
        .center(Point::new(64, 32))
        .radius(black_box(29))
        .colors(&[Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE, Rgb565::YELLOW])
        .start_angle(black_box(17.0))
        // The colour of the donut hole; white if not set.
        .background_color(black_box(Rgb565::BLACK))
        .anti_alias(black_box(Rgb565::BLACK));
    if hole > 0 {
        builder = builder.donut(black_box(hole));
    }
    let Ok(chart) = builder.build() else {
        return false;
    };
    chart.draw(&data, chart.config(), frame(), fb).is_ok()
}

#[inline(never)]
fn pie(fb: &mut FrameBuffer) -> bool {
    draw_pie(fb, 0)
}

#[inline(never)]
fn donut(fb: &mut FrameBuffer) -> bool {
    draw_pie(fb, 13)
}

#[inline(never)]
fn scatter(fb: &mut FrameBuffer) -> bool {
    let Some(data) = trend() else { return false };
    let Ok(chart) = ScatterChart::builder()
        .point_color(black_box(Rgb565::CYAN))
        .point_size(black_box(9))
        .margins(Margins::new(8, 8, 8, 8))
        .anti_alias(black_box(Rgb565::BLACK))
        .build()
    else {
        return false;
    };
    chart.draw(&data, chart.config(), frame(), fb).is_ok()
}

/// Fractional coordinates, a segment that leaves the frame and a NaN point,
/// which drops the segments on both sides of it.
fn path() -> [(f32, f32); 7] {
    [
        (2.5, 3.25),
        (black_box(31.75), 58.5),
        (55.0, 7.5),
        (black_box(f32::NAN), 20.0),
        (70.5, 40.25),
        (101.0, black_box(12.125)),
        (140.0, 70.0),
    ]
}

#[inline(never)]
fn polyline(fb: &mut FrameBuffer) -> bool {
    let aa = AntiAlias::over(black_box(Rgb565::BLACK));
    let points = path();
    draw_aa_polyline(&points, black_box(1.0), Rgb565::WHITE, &aa, fb).is_ok()
}

/// The points are produced on the fly, and the background is changed with
/// `with_background`.
#[inline(never)]
fn polyline_iter(fb: &mut FrameBuffer) -> bool {
    let aa = AntiAlias::over(Rgb565::BLACK).with_background(black_box(Rgb565::BLUE));
    let points = path()
        .into_iter()
        .map(|(x, y)| (x, y * black_box(0.75) + 4.0));
    draw_aa_polyline_iter(points, black_box(4.5), Rgb565::YELLOW, &aa, fb).is_ok()
}

#[inline(never)]
fn circle(fb: &mut FrameBuffer) -> bool {
    let aa = AntiAlias::over(black_box(Rgb565::BLACK));
    let center = (black_box(40.25), black_box(30.5));
    // The second disc is clipped by the frame.
    fill_aa_circle(center, black_box(22.75), Rgb565::RED, &aa, fb).is_ok()
        && fill_aa_circle((black_box(120.5), 58.0), 15.5, Rgb565::GREEN, &aa, fb).is_ok()
}

#[inline(never)]
fn ring(fb: &mut FrameBuffer) -> bool {
    let aa = AntiAlias::over(black_box(Rgb565::BLACK));
    let center = (black_box(63.5), black_box(31.5));
    draw_aa_ring(
        center,
        black_box(29.25),
        black_box(20.5),
        Rgb565::MAGENTA,
        &aa,
        fb,
    )
    .is_ok()
}

/// A narrow slice, a sweep above half a turn, one that wraps past 0 with a
/// hole, and a full turn.
#[inline(never)]
fn sector(fb: &mut FrameBuffer) -> bool {
    let aa = AntiAlias::over(black_box(Rgb565::BLACK));
    let slices = [
        ((30.5, 31.5), 29.0, 0.0, 0.2, 0.65, Rgb565::RED),
        ((30.5, 31.5), 26.0, 0.0, 1.0, 5.25, Rgb565::GREEN),
        ((92.0, 31.5), 28.0, 12.5, 4.75, 0.9, Rgb565::BLUE),
        ((118.0, 12.0), 7.5, 0.0, 0.0, 7.0, Rgb565::YELLOW),
    ];
    black_box(slices)
        .iter()
        .all(|&(center, outer, inner, start, end, color)| {
            fill_aa_sector(center, outer, inner, start, end, color, &aa, fb).is_ok()
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Body;

    fn run(s: &Scenario) -> FrameBuffer {
        let Body::Draw(f) = s.body else {
            panic!("{} does not draw", s.name)
        };
        let mut fb = FrameBuffer::new();
        assert!(f(&mut fb), "{} failed", s.name);
        fb
    }

    #[test]
    fn the_family_has_these_scenarios() {
        let names: Vec<_> = SCENARIOS.iter().map(|s| s.name).collect();
        assert_eq!(
            names,
            [
                "aa_line",
                "aa_line_wide",
                "aa_pie",
                "aa_donut",
                "aa_scatter",
                "aa_polyline",
                "aa_polyline_iter",
                "aa_circle",
                "aa_ring",
                "aa_sector",
            ]
        );
    }

    /// Without anti-aliasing a frame holds only the pure colours it was drawn
    /// with: every RGB565 channel empty or full.
    #[test]
    fn every_scenario_lights_pixels_and_blends_edges() {
        for s in SCENARIOS {
            let fb = run(s);
            assert!(fb.lit() > 0, "{} drew nothing", s.name);
            let blended = fb.pixels().iter().any(|&p| {
                let channel = |shift: u16, max: u16| (p >> shift) & max;
                [(11, 31), (5, 63), (0, 31)]
                    .iter()
                    .any(|&(shift, max)| !matches!(channel(shift, max), v if v == 0 || v == max))
            });
            assert!(blended, "{} has no blended pixel", s.name);
        }
    }

    #[test]
    fn the_donut_has_a_hole() {
        let lit_at_center = |name| {
            let s = SCENARIOS.iter().find(|s| s.name == name).unwrap();
            run(s).pixels()[32 * crate::FB_WIDTH + 64] != 0
        };
        assert!(lit_at_center("aa_pie"));
        assert!(!lit_at_center("aa_donut"));
    }
}
