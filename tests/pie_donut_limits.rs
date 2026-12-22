//! The donut hole stays inside the pie and takes the background of the config
//! passed to `draw`, and a start angle that is not a number is the default one.
//!
//! Every check looks at renderings made by the same build, so it holds for
//! each math backend; with `anti-aliasing` it covers that path too.

#![cfg(feature = "pie")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig},
        PieChart, PieChartBuilder,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const SIDE: usize = 72;
const RADIUS: u32 = 30;
/// A colour no chart here draws, so untouched pixels can be told apart.
const UNTOUCHED: Rgb565 = Rgb565::new(1, 2, 3);

/// Heap-backed framebuffer (tests run on std).
#[derive(PartialEq)]
struct Fb(Vec<Rgb565>);

impl Fb {
    fn get(&self, x: i32, y: i32) -> Rgb565 {
        self.0[y as usize * SIDE + x as usize]
    }

    fn count(&self, color: Rgb565) -> usize {
        self.0.iter().filter(|&&c| c == color).count()
    }
}

impl OriginDimensions for Fb {
    fn size(&self) -> Size {
        Size::new(SIDE as u32, SIDE as u32)
    }
}

impl DrawTarget for Fb {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < SIDE && (p.y as usize) < SIDE {
                self.0[p.y as usize * SIDE + p.x as usize] = c;
            }
        }
        Ok(())
    }
}

/// Both rendering paths this build has (`true`: anti-aliased).
fn modes() -> &'static [bool] {
    if cfg!(feature = "anti-aliasing") {
        &[true, false]
    } else {
        &[false]
    }
}

fn builder(anti_aliased: bool, radius: u32) -> PieChartBuilder<Rgb565> {
    let builder =
        PieChart::builder()
            .radius(radius)
            .colors(&[Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE]);
    #[cfg(feature = "anti-aliasing")]
    let builder = if anti_aliased {
        builder.anti_alias(Rgb565::BLACK)
    } else {
        builder
    };
    let _ = anti_aliased;
    builder
}

/// Draw with `background` in the config passed to `draw`, whatever the
/// chart's stored config says.
fn render_with(chart: &PieChart<Rgb565>, background: Option<Rgb565>) -> Fb {
    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for (i, v) in [50.0, 30.0, 20.0].iter().enumerate() {
        data.push(Point2D::new(i as f32, *v)).unwrap();
    }
    let config: ChartConfig<Rgb565> = ChartConfig {
        background_color: background,
        ..ChartConfig::default()
    };
    let mut fb = Fb(vec![UNTOUCHED; SIDE * SIDE]);
    let viewport = Rectangle::new(Point::zero(), Size::new(SIDE as u32, SIDE as u32));
    chart.draw(&data, &config, viewport, &mut fb).unwrap();
    fb
}

/// Draw with the chart's own config.
fn render(chart: &PieChart<Rgb565>) -> Fb {
    render_with(chart, chart.config().background_color)
}

/// The centre pixel of the pie in [`render`].
const C: i32 = SIDE as i32 / 2;

// --- hole size ---------------------------------------------------------------

/// No pixel further from the centre than the pie reaches is touched.
fn assert_inside_pie(fb: &Fb, radius: u32, what: &str) {
    let reach = radius as f32 + 0.71;
    for y in 0..SIDE as i32 {
        for x in 0..SIDE as i32 {
            let (dx, dy) = ((x - C) as f32, (y - C) as f32);
            if dx * dx + dy * dy > reach * reach {
                assert_eq!(fb.get(x, y), UNTOUCHED, "{what}: ({x}, {y})");
            }
        }
    }
}

#[test]
fn oversized_hole_draws_the_thinnest_ring_inside_the_pie() {
    for &aa in modes() {
        let thinnest = render(&builder(aa, RADIUS).donut(RADIUS - 1).build().unwrap());
        for inner in [RADIUS, RADIUS + 1, 200, 8192, 8193, u32::MAX] {
            let fb = render(&builder(aa, RADIUS).donut(inner).build().unwrap());
            let what = format!("aa={aa} inner={inner}");
            assert_inside_pie(&fb, RADIUS, &what);
            assert!(fb == thinnest, "{what}: not the ring of {}", RADIUS - 1);
        }
        let full = render(&builder(aa, RADIUS).donut_percentage(100).build().unwrap());
        assert!(full == thinnest, "aa={aa}: donut_percentage(100)");
        // The ring still shows every slice. Anti-aliased, its pixels may all
        // be blends, so look for each colour's channel leading the others.
        let leads = |c: Rgb565| {
            let (r, g, b) = (c.r(), c.g() / 2, c.b());
            [r > g && r > b, g > r && g > b, b > r && b > g]
        };
        for (i, color) in ["red", "green", "blue"].iter().enumerate() {
            let shown = thinnest.0.iter().any(|&c| c != UNTOUCHED && leads(c)[i]);
            assert!(shown, "aa={aa}: no {color}");
        }
    }
}

#[test]
fn oversized_hole_set_through_style_or_set_radius_is_limited_too() {
    for &aa in modes() {
        let mut chart = builder(aa, 60).donut(40).build().unwrap();
        chart.set_radius(RADIUS);
        let expected = render(&builder(aa, RADIUS).donut(RADIUS - 1).build().unwrap());
        assert!(render(&chart) == expected, "aa={aa}");
    }
}

#[test]
fn radius_of_one_or_less_has_no_room_for_a_hole() {
    for &aa in modes() {
        for radius in [0, 1] {
            let solid = render(&builder(aa, radius).build().unwrap());
            let fb = render(&builder(aa, radius).donut(5).build().unwrap());
            assert!(fb == solid, "aa={aa} radius={radius}");
        }
    }
}

// --- hole colour -------------------------------------------------------------

const PASSED: Rgb565 = Rgb565::CSS_PURPLE;
const STORED: Rgb565 = Rgb565::CSS_ORANGE;

#[test]
fn passed_background_fills_the_hole() {
    for &aa in modes() {
        for stored in [None, Some(STORED)] {
            let mut b = builder(aa, RADIUS).donut(12);
            if let Some(color) = stored {
                b = b.background_color(color);
            }
            let fb = render_with(&b.build().unwrap(), Some(PASSED));
            let what = format!("aa={aa} stored={stored:?}");
            assert_eq!(fb.get(C, C), PASSED, "{what}");
            assert_eq!(fb.get(C - 6, C + 3), PASSED, "{what}");
            assert_eq!(fb.count(Rgb565::WHITE), 0, "{what}");
            assert_eq!(fb.count(STORED), 0, "{what}");
        }
    }
}

#[test]
fn without_a_passed_background_the_hole_is_as_before() {
    for &aa in modes() {
        let stored = builder(aa, RADIUS).donut(12).background_color(STORED);
        let fb = render_with(&stored.build().unwrap(), None);
        assert_eq!(fb.get(C, C), STORED, "aa={aa}");
        let plain = builder(aa, RADIUS).donut(12).build().unwrap();
        assert_eq!(
            render_with(&plain, None).get(C, C),
            Rgb565::WHITE,
            "aa={aa}"
        );
    }
}

// --- start angle -------------------------------------------------------------

#[test]
fn start_angle_that_is_not_finite_is_the_default_one() {
    for &aa in modes() {
        for inner in [None, Some(12)] {
            let chart = |angle: Option<f32>| {
                let mut b = builder(aa, RADIUS);
                if let Some(inner) = inner {
                    b = b.donut(inner);
                }
                if let Some(angle) = angle {
                    b = b.start_angle(angle);
                }
                b.build().unwrap()
            };
            let default = render(&chart(None));
            assert!(default.count(Rgb565::RED) > 0);
            for angle in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
                let fb = render(&chart(Some(angle)));
                assert!(fb == default, "aa={aa} inner={inner:?} angle={angle}");
            }
        }
    }
}
