//! Behaviour of `GaugeChartBuilder` and its threshold zones: the defaults, what
//! `needle_style` stores, what the `ChartBuilder` trait's `build` keeps, the
//! value of an empty series and reversed zones on a gauge beyond any display.
#![cfg(feature = "gauge")]

use embedded_charts::prelude::*;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const SIDE: usize = 100;

#[derive(PartialEq)]
struct Frame(Vec<Option<Rgb565>>);

impl Frame {
    fn count(&self, color: Rgb565) -> usize {
        self.0.iter().filter(|&&c| c == Some(color)).count()
    }
}

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        Size::new(SIDE as u32, SIDE as u32)
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(at, color) in pixels {
            if self.bounding_box().contains(at) {
                self.0[at.y as usize * SIDE + at.x as usize] = Some(color);
            }
        }
        Ok(())
    }
}

/// The frame of `builder`'s gauge showing `value`, or an empty series, in
/// `viewport` of a 100x100 target.
fn render(builder: GaugeChartBuilder<Rgb565>, value: Option<f32>, viewport: Rectangle) -> Frame {
    let chart = builder.build().unwrap();
    let mut data = StaticDataSeries::<Point2D, 1>::new();
    if let Some(value) = value {
        data.push(Point2D::new(0.0, value)).unwrap();
    }
    let mut frame = Frame(vec![None; SIDE * SIDE]);
    chart
        .draw(&data, chart.config(), viewport, &mut frame)
        .unwrap();
    frame
}

#[test]
fn default_radius_and_needle() {
    let chart = GaugeChart::<Rgb565>::builder().build().unwrap();
    let style = chart.style();
    assert_eq!(style.arc_style.radius, 80);
    assert_eq!(style.needle_style.shape, NeedleShape::Arrow);
    assert_eq!(style.needle_style.length, 0.8);
    assert_eq!(style.needle_style.width, 2);
}

#[test]
fn needle_style_stores_what_it_is_given() {
    let chart = GaugeChart::<Rgb565>::builder()
        .needle_style(NeedleShape::Pointer, Rgb565::CYAN, 0.5, 7)
        .build()
        .unwrap();
    let needle = chart.style().needle_style;
    assert_eq!(needle.shape, NeedleShape::Pointer);
    assert_eq!(needle.color, Rgb565::CYAN);
    assert_eq!(needle.length, 0.5);
    assert_eq!(needle.width, 7);
}

#[test]
fn the_trait_build_keeps_the_title() {
    let builder = GaugeChart::<Rgb565>::builder().with_title("Boiler");
    let chart = ChartBuilder::build(builder).unwrap();
    assert_eq!(chart.config().title.as_deref(), Some("Boiler"));
}

#[test]
fn an_empty_series_shows_the_value_zero() {
    // Zero is neither end of this range.
    let gauge = || GaugeChart::<Rgb565>::builder().value_range(-100.0, 100.0);
    let viewport = Rectangle::new(Point::zero(), Size::new(SIDE as u32, SIDE as u32));
    let frame = |value| render(gauge().radius(30), value, viewport);
    assert!(frame(Some(0.0)) != frame(Some(-100.0)));
    assert!(frame(None) == frame(Some(0.0)));
}

/// A radius too large for the arcs to be drawn as line segments.
const HUGE_RADIUS: u32 = 20_000;

/// The middle of the dial of a semicircle of [`HUGE_RADIUS`], where the value
/// 50 is, on the target. The centre of the gauge is far to the left of it.
fn huge_gauge(start: f32, end: f32) -> Frame {
    let builder = GaugeChart::<Rgb565>::builder()
        .radius(HUGE_RADIUS)
        .clear_threshold_zones()
        .add_threshold_zone(start, end, Rgb565::CYAN);
    let viewport = Rectangle::new(
        Point::new(-(HUGE_RADIUS as i32), 0),
        Size::new(SIDE as u32, SIDE as u32),
    );
    render(builder, Some(50.0), viewport)
}

#[test]
fn a_reversed_zone_draws_nothing_on_a_huge_gauge() {
    // The same zone the right way round is on the target.
    assert!(huge_gauge(40.0, 60.0).count(Rgb565::CYAN) > 0);

    let reversed = huge_gauge(60.0, 40.0);
    assert_eq!(reversed.count(Rgb565::CYAN), 0);
    assert!(reversed.count(Rgb565::CSS_GRAY) > 0);
}
