//! `PieChart::draw` keeps the pie inside its viewport, and its title visible.

#![cfg(feature = "pie")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig},
        PieChart, PieChartBuilder,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{
    pixelcolor::{BinaryColor, Rgb565},
    prelude::*,
    primitives::Rectangle,
};

/// Color no chart draws; marks pixels left untouched.
const UNTOUCHED: Rgb565 = Rgb565::new(1, 2, 3);
const W: i32 = 200;
const H: i32 = 160;

/// Anti-aliasing settings to test.
const AA: &[bool] = if cfg!(feature = "anti-aliasing") {
    &[false, true]
} else {
    &[false]
};

/// A frame larger than the viewports, so that pixels outside them show up.
#[derive(PartialEq)]
struct Fb<C: PixelColor> {
    px: Vec<C>,
}

impl<C: PixelColor> Fb<C> {
    fn new(fill: C) -> Self {
        Self {
            px: vec![fill; (W * H) as usize],
        }
    }

    /// Every pixel that is not `fill`.
    fn drawn(&self, fill: C) -> impl Iterator<Item = (Point, C)> + '_ {
        self.px
            .iter()
            .enumerate()
            .filter(move |(_, &c)| c != fill)
            .map(|(i, &c)| (Point::new(i as i32 % W, i as i32 / W), c))
    }
}

impl<C: PixelColor> OriginDimensions for Fb<C> {
    fn size(&self) -> Size {
        Size::new(W as u32, H as u32)
    }
}

impl<C: PixelColor> DrawTarget for Fb<C> {
    type Color = C;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<C>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        for Pixel(p, c) in pixels {
            if (0..W).contains(&p.x) && (0..H).contains(&p.y) {
                self.px[(p.y * W + p.x) as usize] = c;
            }
        }
        Ok(())
    }
}

fn data() -> StaticDataSeries<Point2D, 256> {
    let mut s = StaticDataSeries::new();
    for (i, v) in [30.0, 25.0, 20.0, 25.0].into_iter().enumerate() {
        s.push(Point2D::new(i as f32, v)).unwrap();
    }
    s
}

fn builder(anti_aliased: bool, radius: u32) -> PieChartBuilder<Rgb565> {
    let b = PieChart::builder().radius(radius);
    #[cfg(feature = "anti-aliasing")]
    if anti_aliased {
        return b.anti_alias(UNTOUCHED);
    }
    let _ = anti_aliased;
    b
}

fn render(b: PieChartBuilder<Rgb565>, title: Option<&str>, view: Rectangle) -> Fb<Rgb565> {
    let chart = b.build().unwrap();
    let config = ChartConfig {
        title: title.map(|t| t.try_into().unwrap()),
        ..ChartConfig::default()
    };
    let mut fb = Fb::new(UNTOUCHED);
    chart.draw(&data(), &config, view, &mut fb).unwrap();
    fb
}

fn view(x: i32, y: i32, w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(w, h))
}

#[track_caller]
fn assert_inside(fb: &Fb<Rgb565>, view: Rectangle, what: &str) {
    for (p, _) in fb.drawn(UNTOUCHED) {
        assert!(view.contains(p), "{what}: {p:?} is outside {view:?}");
    }
}

const SIZES: [(u32, u32); 12] = [
    (40, 30),
    (30, 40),
    (64, 48),
    (97, 71),
    (128, 64),
    (80, 80),
    (81, 81),
    (12, 9),
    (3, 3),
    (2, 2),
    (1, 1),
    (1, 50),
];

#[test]
fn pie_and_donut_stay_inside_the_viewport() {
    for &aa in AA {
        for (w, h) in SIZES {
            for radius in [14, 40, 100, u32::MAX] {
                let area = view(20, 30, w, h);
                for (name, b) in [
                    ("pie", builder(aa, radius)),
                    ("donut", builder(aa, radius).donut(15)),
                    ("ring", builder(aa, radius).donut(u32::MAX)),
                ] {
                    let fb = render(b, None, area);
                    let what = format!("{name} aa={aa} {w}x{h} radius={radius}");
                    assert_inside(&fb, area, &what);
                    assert!(fb.drawn(UNTOUCHED).next().is_some(), "{what}: empty");
                }
            }
        }
    }
}

/// The radius drawn in a viewport too small for the configured one is the
/// largest that fits: `(min(width, height below the title) - 1) / 2`.
#[test]
fn a_limited_pie_is_the_largest_that_fits() {
    for &aa in AA {
        for (w, h) in SIZES {
            for title in [None, Some("T")] {
                let rows = h.saturating_sub(if title.is_some() { 30 } else { 0 });
                if rows == 0 {
                    continue;
                }
                let fit = (w.min(rows) - 1) / 2;
                if fit >= 40 {
                    continue;
                }
                let area = view(20, 30, w, h);
                let limited = render(builder(aa, 40), title, area);
                let exact = render(builder(aa, fit), title, area);
                assert!(limited == exact, "aa={aa} {w}x{h} {title:?} radius={fit}");
            }
        }
    }
}

/// The donut hole shrinks with the pie, rounding down.
#[test]
fn a_limited_donut_keeps_its_proportion() {
    for &aa in AA {
        // 41x41 holds a radius of 20, half of the configured 40.
        for (hole, drawn) in [(20, 10), (15, 7), (39, 19), (100, 19), (1, 0)] {
            let area = view(20, 30, 41, 41);
            let limited = render(builder(aa, 40).donut(hole), None, area);
            let exact = render(builder(aa, 20).donut(drawn), None, area);
            assert!(limited == exact, "aa={aa} hole={hole}");
        }
    }
}

/// A radius that just fits is drawn as in a viewport with room to spare.
#[test]
fn a_fitting_pie_is_unchanged() {
    for &aa in AA {
        for radius in [0, 1, 7, 20] {
            let side = 2 * radius + 1;
            for hole in [None, Some(radius / 2)] {
                let chart = |b: PieChartBuilder<Rgb565>| match hole {
                    Some(r) => b.donut(r),
                    None => b,
                };
                let tight = render(
                    chart(builder(aa, radius)),
                    None,
                    view(50 - radius as i32, 50 - radius as i32, side, side),
                );
                let roomy = render(chart(builder(aa, radius)), None, view(0, 0, 100, 100));
                assert!(tight == roomy, "aa={aa} radius={radius} hole={hole:?}");
            }
        }
    }
}

#[test]
fn titled_pie_stays_below_the_title_and_inside_the_viewport() {
    for &aa in AA {
        for (w, h) in [(128, 64), (64, 48), (40, 31), (100, 100)] {
            let area = view(20, 30, w, h);
            let fb = render(builder(aa, 40), Some("T"), area);
            assert_inside(&fb, area, &format!("aa={aa} {w}x{h}"));
            // The title ends above row 30 of the viewport; the pie starts
            // there.
            assert!(fb.drawn(UNTOUCHED).any(|(p, _)| p.y >= 30 + 30));
        }
    }
}

/// No pie fits a viewport without a column or without a row below the title.
#[test]
fn a_viewport_too_small_for_any_pie_draws_no_pie() {
    for &aa in AA {
        for (w, h) in [(0, 0), (0, 40), (40, 0)] {
            for title in [None, Some("T")] {
                let fb = render(builder(aa, 40), title, view(20, 30, w, h));
                assert!(fb.drawn(UNTOUCHED).next().is_none(), "{w}x{h} {title:?}");
            }
        }
        // Too low below the title: the title if its rows fit, and no pie.
        for h in [1, 10, 17, 18, 30] {
            let area = view(20, 30, 40, h);
            let fb = render(builder(aa, 40), Some("T"), area);
            assert_inside(&fb, area, &format!("aa={aa} 40x{h}"));
            assert!(fb.drawn(UNTOUCHED).all(|(_, c)| c == Rgb565::BLACK));
            assert_eq!(fb.drawn(UNTOUCHED).next().is_some(), h >= 18, "40x{h}");
        }
    }
}

#[test]
fn extreme_viewports_do_not_panic() {
    for &aa in AA {
        for corner in [i32::MIN, -5, i32::MAX - 5] {
            for size in [0, 1, 40, u32::MAX] {
                let area = view(corner, corner, size, size);
                render(builder(aa, 40), None, area);
                render(builder(aa, u32::MAX).donut(15), None, area);
            }
        }
    }
}

/// The colors of the title's pixels on a frame already filled with `frame`,
/// with `background` passed in the config.
fn title_colors<C>(background: Option<C>, frame: C) -> Vec<C>
where
    C: PixelColor + From<Rgb565>,
{
    let chart: PieChart<C> = PieChart::builder().radius(10).build().unwrap();
    let config = ChartConfig {
        title: Some("Sales".try_into().unwrap()),
        background_color: background,
        ..ChartConfig::default()
    };
    let mut fb = Fb::new(frame);
    let area = view(0, 0, 128, 64);
    chart.draw(&data(), &config, area, &mut fb).unwrap();
    // Every pixel of the title rows that the background did not get.
    let behind = background.unwrap_or(frame);
    fb.px[..(30 * W) as usize]
        .iter()
        .enumerate()
        .filter(|&(i, &c)| (i as i32 % W) < 128 && c != behind)
        .map(|(_, &c)| c)
        .collect()
}

#[track_caller]
fn assert_title<C: PixelColor + core::fmt::Debug>(colors: Vec<C>, want: C) {
    assert!(!colors.is_empty(), "the title cannot be seen");
    assert!(colors.iter().all(|&c| c == want), "want {want:?}");
}

#[test]
fn the_title_is_black_where_black_can_be_seen() {
    assert_title(title_colors(Some(Rgb565::WHITE), UNTOUCHED), Rgb565::BLACK);
    assert_title(title_colors(Some(Rgb565::RED), UNTOUCHED), Rgb565::BLACK);
    // No background passed: black, as before.
    assert_title(title_colors(None, Rgb565::WHITE), Rgb565::BLACK);
    assert_title(
        title_colors(Some(BinaryColor::On), BinaryColor::Off),
        BinaryColor::Off,
    );
}

#[test]
fn the_title_is_white_on_a_black_background() {
    assert_title(title_colors(Some(Rgb565::BLACK), UNTOUCHED), Rgb565::WHITE);
    assert_title(
        title_colors(Some(BinaryColor::Off), BinaryColor::Off),
        BinaryColor::On,
    );
}
