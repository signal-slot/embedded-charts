//! The gauge's background arc and threshold zones are, pixel for pixel, the
//! thick `Line` segments 0.4.0 drew, with one exception: a zone of a single
//! segment about a pixel long is stroked across the ring, where 0.4.0 could
//! stroke it along the ring (`across_the_ring` below,
//! `gauge_short_zones.rs`).
//!
//! `reference_arcs` below is the arc and zone drawing of 0.4.0 (commit
//! 83278e8, `draw_background_arc` and `draw_threshold_zones`), copied with
//! its arithmetic otherwise unchanged: 60 segments for the background, one per 3
//! degrees or more for each zone, every segment one embedded-graphics `Line`
//! with a stroke, the zones over the background and a later zone over an
//! earlier one. Each fixture renders the chart and the reference and compares
//! the two frames in full.
//!
//! The chart's frame buffer counts `draw_iter` pixels, which must stay 0: the
//! chart writes runs (`fill_solid`, `fill_contiguous`) only.
//!
//! The copy uses the crate's math backend as 0.4.0 did, so the test runs
//! under `floating-point`, `libm-math`, `fixed-point` and `cordic-math`.
//! Under `integer-math` 0.4.0 panicked (its end points were scaled by 1000
//! once too often); that backend draws the `libm-math` frame, which
//! `gauge_render_baseline.rs` and `gauge_backends_baseline.rs` pin.
//!
//! Not covered, because the builder cannot set them: an empty zone list (the
//! three default zones are always there; fixtures add 0, 1 or 3 more) and arc
//! widths other than 8. The unit tests in `src/chart/gauge.rs` compare other
//! widths with the same `Line`s.

#![cfg(all(
    feature = "gauge",
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math"
    )
))]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartConfig},
        GaugeChart, GaugeType, NeedleShape,
    },
    data::{point::Point2D, series::StaticDataSeries},
    math::{Math, NumericConversion},
};
use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{Circle, Line, PrimitiveStyle, Rectangle},
};

/// Colour no chart draws; marks pixels left untouched.
const UNTOUCHED: Rgb565 = Rgb565::new(1, 2, 3);
const NEEDLE: Rgb565 = Rgb565::BLUE;

/// Frame buffer that implements every `DrawTarget` method and counts the
/// pixels that arrive through `draw_iter`.
struct Fb {
    w: i32,
    h: i32,
    px: Vec<Rgb565>,
    draw_iter_pixels: usize,
}

impl Fb {
    fn new(w: u32, h: u32) -> Self {
        Self {
            w: w as i32,
            h: h as i32,
            px: vec![UNTOUCHED; (w * h) as usize],
            draw_iter_pixels: 0,
        }
    }

    fn set(&mut self, p: Point, c: Rgb565) {
        if p.x >= 0 && p.y >= 0 && p.x < self.w && p.y < self.h {
            self.px[(p.y * self.w + p.x) as usize] = c;
        }
    }

    fn get(&self, x: i32, y: i32) -> Rgb565 {
        self.px[(y * self.w + x) as usize]
    }
}

impl OriginDimensions for Fb {
    fn size(&self) -> Size {
        Size::new(self.w as u32, self.h as u32)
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
            self.draw_iter_pixels += 1;
            self.set(p, c);
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        for (p, c) in area.points().zip(colors) {
            self.set(p, c);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        for p in area.points() {
            self.set(p, color);
        }
        Ok(())
    }
}

// ---- The arc and zone drawing of 0.4.0 (83278e8), with one exception ----

fn get_angle_range(gauge_type: GaugeType) -> (f32, f32) {
    match gauge_type {
        GaugeType::Semicircle => (-90.0, 90.0),
        GaugeType::ThreeQuarter => (-135.0, 135.0),
        GaugeType::FullCircle => (0.0, 360.0),
        GaugeType::Custom {
            start_angle,
            end_angle,
        } => (start_angle, end_angle),
    }
}

fn value_to_angle(chart: &GaugeChart<Rgb565>, value: f32) -> f32 {
    let range = chart.value_range();
    let normalized = (value - range.min) / (range.max - range.min);
    let normalized = normalized.clamp(0.0, 1.0);

    match chart.gauge_type() {
        GaugeType::Semicircle => -90.0 + (normalized * 180.0),
        GaugeType::ThreeQuarter => -135.0 + (normalized * 270.0),
        GaugeType::FullCircle => normalized * 360.0,
        GaugeType::Custom {
            start_angle,
            end_angle,
        } => start_angle + (normalized * (end_angle - start_angle)),
    }
}

fn draw_background_arc(chart: &GaugeChart<Rgb565>, center: Point, target: &mut Fb) {
    let style = chart.style();
    let (start_angle, end_angle) = get_angle_range(chart.gauge_type());
    let radius = style.arc_style.radius;
    let segments = 60;
    let angle_step = (end_angle - start_angle) / segments as f32;

    for i in 0..segments {
        let angle1 = start_angle + (i as f32 * angle_step);
        let angle2 = start_angle + ((i + 1) as f32 * angle_step);
        let angle1_rad = angle1.to_radians();
        let angle2_rad = angle2.to_radians();
        let angle1_num = angle1_rad.to_number();
        let angle2_num = angle2_rad.to_number();
        let radius_num = (radius as f32).to_number();

        let cos1 = f32::from_number(Math::cos(angle1_num));
        let sin1 = f32::from_number(Math::sin(angle1_num));
        let cos2 = f32::from_number(Math::cos(angle2_num));
        let sin2 = f32::from_number(Math::sin(angle2_num));

        let x1 = center.x + (f32::from_number(radius_num) * cos1) as i32;
        let y1 = center.y + (f32::from_number(radius_num) * sin1) as i32;
        let x2 = center.x + (f32::from_number(radius_num) * cos2) as i32;
        let y2 = center.y + (f32::from_number(radius_num) * sin2) as i32;

        Line::new(Point::new(x1, y1), Point::new(x2, y2))
            .into_styled(PrimitiveStyle::with_stroke(
                style.arc_style.background_color,
                style.arc_style.background_width,
            ))
            .draw(target)
            .unwrap();
    }
}

fn draw_threshold_zones(chart: &GaugeChart<Rgb565>, center: Point, target: &mut Fb) {
    let style = chart.style();
    let radius = style.arc_style.radius;
    let (start_angle, end_angle) = get_angle_range(chart.gauge_type());

    for zone in &style.threshold_zones {
        let zone_start_angle = value_to_angle(chart, zone.start)
            .max(start_angle)
            .min(end_angle);
        let zone_end_angle = value_to_angle(chart, zone.end)
            .max(start_angle)
            .min(end_angle);

        if zone_start_angle >= zone_end_angle {
            continue;
        }

        let segments = ((zone_end_angle - zone_start_angle).abs() / 3.0).max(1.0) as u32;
        let angle_step = (zone_end_angle - zone_start_angle) / segments as f32;

        for i in 0..segments {
            let angle1 = zone_start_angle + (i as f32 * angle_step);
            let angle2 = zone_start_angle + ((i + 1) as f32 * angle_step);
            let angle1_rad = angle1.to_radians();
            let angle2_rad = angle2.to_radians();
            let angle1_num = angle1_rad.to_number();
            let angle2_num = angle2_rad.to_number();
            let radius_num = (radius as f32).to_number();

            let x1 = center.x + f32::from_number(radius_num * Math::cos(angle1_num)) as i32;
            let y1 = center.y + f32::from_number(radius_num * Math::sin(angle1_num)) as i32;
            let x2 = center.x + f32::from_number(radius_num * Math::cos(angle2_num)) as i32;
            let y2 = center.y + f32::from_number(radius_num * Math::sin(angle2_num)) as i32;

            let (from, mut to) = (Point::new(x1, y1), Point::new(x2, y2));
            if segments == 1 {
                to = across_the_ring(center, from, to);
            }
            Line::new(from, to)
                .into_styled(PrimitiveStyle::with_stroke(
                    zone.color,
                    style.arc_style.value_width,
                ))
                .draw(target)
                .unwrap();
        }
    }
}

/// The exception to 0.4.0: the end of a zone's only segment from `a` to `b`.
/// With no length or as a one-pixel step it could lie along the ring.
fn across_the_ring(center: Point, a: Point, b: Point) -> Point {
    let sideways = (a.x - center.x).abs() > (a.y - center.y).abs();
    match (sideways, b.x - a.x, b.y - a.y) {
        (true, -1..=1, 0) => a + Point::new(0, 1),
        (false, 0, -1 | 1) => a,
        _ => b,
    }
}

/// The background arc, then the zones in order, as 0.4.0 drew them.
fn reference_arcs(chart: &GaugeChart<Rgb565>, center: Point, target: &mut Fb) {
    draw_background_arc(chart, center, target);
    draw_threshold_zones(chart, center, target);
}

// ---- Fixtures ----

#[derive(Clone, Copy, Debug)]
struct Fixture {
    gauge_type: GaugeType,
    radius: u32,
    /// Zones added to the three default ones: 0, 1 or 3.
    extra_zones: u32,
    /// Frame size.
    frame: (u32, u32),
    /// Viewport inside the frame.
    viewport: (i32, i32, u32, u32),
}

/// The centre the gauge uses: the middle of the viewport inside the margins.
fn center_of(viewport: Rectangle, config: &ChartConfig<Rgb565>) -> Point {
    let m = &config.margins;
    let inner_w = (viewport.size.width as i32 - m.left as i32 - m.right as i32).max(0);
    let inner_h = (viewport.size.height as i32 - m.top as i32 - m.bottom as i32).max(0);
    Point::new(
        viewport.top_left.x + m.left as i32 + inner_w / 2,
        viewport.top_left.y + m.top as i32 + inner_h / 2,
    )
}

fn build(f: &Fixture, needle_width: u32) -> GaugeChart<Rgb565> {
    let mut b = GaugeChart::<Rgb565>::builder()
        .gauge_type(f.gauge_type)
        .radius(f.radius)
        .needle_style(NeedleShape::Arrow, NEEDLE, 0.8, needle_width);
    if f.extra_zones >= 1 {
        // Over the boundary of two default zones.
        b = b.add_threshold_zone(20.0, 45.0, Rgb565::CYAN);
    }
    if f.extra_zones >= 3 {
        // One narrower than a segment, one that covers an earlier zone and
        // runs past the end of the range.
        b = b
            .add_threshold_zone(60.0, 61.0, Rgb565::MAGENTA)
            .add_threshold_zone(75.0, 140.0, Rgb565::WHITE);
    }
    b.build().unwrap()
}

/// Render the chart, and the reference arcs with the chart's hub on top.
/// With a needle of width 0 the chart draws the arcs and the hub only.
fn frames(f: &Fixture, needle_width: u32) -> (Fb, Fb, Point) {
    let chart = build(f, needle_width);
    let config = ChartConfig::default();
    let viewport = Rectangle::new(
        Point::new(f.viewport.0, f.viewport.1),
        Size::new(f.viewport.2, f.viewport.3),
    );
    let mut data = StaticDataSeries::<Point2D, 1>::new();
    data.push(Point2D::new(0.0, 65.0)).unwrap();

    let mut got = Fb::new(f.frame.0, f.frame.1);
    chart.draw(&data, &config, viewport, &mut got).unwrap();

    let center = center_of(viewport, &config);
    let mut want = Fb::new(f.frame.0, f.frame.1);
    reference_arcs(&chart, center, &mut want);
    let hub = chart.style().center_style;
    Circle::new(
        Point::new(center.x - hub.radius as i32, center.y - hub.radius as i32),
        hub.radius * 2,
    )
    .into_styled(PrimitiveStyle::with_fill(hub.color))
    .draw(&mut want)
    .unwrap();
    (got, want, center)
}

/// Pixels that differ, skipping those where `skip` says so.
fn differences(got: &Fb, want: &Fb, skip: impl Fn(Rgb565) -> bool) -> Vec<(i32, i32)> {
    let mut diff = Vec::new();
    for y in 0..got.h {
        for x in 0..got.w {
            let (g, w) = (got.get(x, y), want.get(x, y));
            if g != w && !skip(g) {
                diff.push((x, y));
            }
        }
    }
    diff
}

use GaugeType::{Custom, FullCircle, Semicircle, ThreeQuarter};

const TYPES: [GaugeType; 7] = [
    Semicircle,
    ThreeQuarter,
    FullCircle,
    Custom {
        start_angle: 45.0,
        end_angle: 315.0,
    },
    Custom {
        start_angle: -200.0,
        end_angle: 20.0,
    },
    // Start above end: 0.4.0 drew the background backwards and no zone.
    Custom {
        start_angle: 90.0,
        end_angle: -90.0,
    },
    // Two turns: segments of 12 degrees.
    Custom {
        start_angle: 0.0,
        end_angle: 720.0,
    },
];

fn fixtures() -> Vec<Fixture> {
    let mut all = Vec::new();
    for gauge_type in TYPES {
        for radius in [20, 40, 80, 100] {
            for extra_zones in [0, 1, 3] {
                // Even and odd frame sizes: the centre lands on either side
                // of the middle.
                let side = 2 * radius + 40;
                for odd in [0, 1] {
                    all.push(Fixture {
                        gauge_type,
                        radius,
                        extra_zones,
                        frame: (side + odd, side + odd),
                        viewport: (0, 0, side + odd, side + odd),
                    });
                }
            }
        }
        // A viewport away from the origin, and frames that cut the gauge.
        all.push(Fixture {
            gauge_type,
            radius: 40,
            extra_zones: 1,
            frame: (200, 160),
            viewport: (37, 23, 141, 119),
        });
        all.push(Fixture {
            gauge_type,
            radius: 80,
            extra_zones: 3,
            frame: (128, 64),
            viewport: (0, 0, 128, 64),
        });
        all.push(Fixture {
            gauge_type,
            radius: 100,
            extra_zones: 3,
            frame: (97, 131),
            viewport: (-60, -40, 240, 260),
        });
    }
    all
}

/// Arcs and zones alone (needle of width 0): the whole frame equals the
/// 0.4.0 segments plus the hub.
#[test]
fn gauge_arcs_equal_the_line_segments() {
    let all = fixtures();
    assert!(all.len() >= 150);
    let mut lit = 0;
    for f in &all {
        let (got, want, _) = frames(f, 0);
        assert_eq!(got.draw_iter_pixels, 0, "{f:?}: draw_iter pixels");
        let diff = differences(&got, &want, |_| false);
        assert!(
            diff.is_empty(),
            "{f:?}: {} pixels differ, first at {:?}",
            diff.len(),
            &diff[..diff.len().min(8)]
        );
        lit += want.px.iter().filter(|&&c| c != UNTOUCHED).count();
    }
    // The comparison is of something: every fixture has arcs in its frame.
    assert!(lit > 1000 * all.len(), "{lit} lit pixels in all");
}

/// With the needle drawn: every pixel the needle does not cover equals the
/// 0.4.0 segments plus the hub.
#[test]
fn gauge_arcs_equal_the_line_segments_around_the_needle() {
    for f in &fixtures() {
        let (got, want, _) = frames(f, 2);
        assert_eq!(got.draw_iter_pixels, 0, "{f:?}: draw_iter pixels");
        let diff = differences(&got, &want, |c| c == NEEDLE);
        assert!(
            diff.is_empty(),
            "{f:?}: {} pixels differ, first at {:?}",
            diff.len(),
            &diff[..diff.len().min(8)]
        );
        // The needle covers few pixels of the arcs' colours.
        let covered = differences(&got, &want, |_| false).len();
        assert!(covered < 400, "{f:?}: needle covers {covered} pixels");
    }
}

/// The reference is the drawing 967579d pinned: one of its scenarios
/// (`semi_mid`, 128x96, radius 40, needle of width 2), arcs by the copy above
/// and needle and hub by the chart, hashes to the value pinned there.
#[cfg(feature = "floating-point")]
#[test]
fn reference_is_the_pinned_drawing() {
    use embedded_graphics::pixelcolor::raw::RawU16;
    let f = Fixture {
        gauge_type: Semicircle,
        radius: 40,
        extra_zones: 0,
        frame: (128, 96),
        viewport: (0, 0, 128, 96),
    };
    let chart = GaugeChart::<Rgb565>::builder()
        .gauge_type(f.gauge_type)
        .radius(f.radius)
        .needle_style(NeedleShape::Arrow, NEEDLE, 0.8, 2)
        .build()
        .unwrap();
    let mut data = StaticDataSeries::<Point2D, 1>::new();
    data.push(Point2D::new(0.0, 50.0)).unwrap();
    let config = ChartConfig::default();
    let viewport = Rectangle::new(Point::zero(), Size::new(128, 96));
    let mut got = Fb::new(128, 96);
    chart.draw(&data, &config, viewport, &mut got).unwrap();

    // The reference arcs, with the chart's needle and hub pixels on top.
    let mut frame = Fb::new(128, 96);
    reference_arcs(&chart, center_of(viewport, &config), &mut frame);
    for (to, from) in frame.px.iter_mut().zip(got.px.iter()) {
        if *from == NEEDLE || *from == chart.style().center_style.color {
            *to = *from;
        }
    }

    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |b: u8| {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    };
    for y in 0..96 {
        for x in 0..128 {
            let raw: u16 = RawU16::from(frame.get(x, y)).into_inner();
            eat(x as u8);
            eat(y as u8);
            eat(raw as u8);
            eat((raw >> 8) as u8);
        }
    }
    let lit = frame.px.iter().filter(|&&c| c != UNTOUCHED).count();
    // `("semi_mid", 1227, 0x8b2f8bb1bbe70906)` in 967579d.
    assert_eq!((lit, h), (1227, 0x8b2f_8bb1_bbe7_0906));
}
