//! Inputs of `GaugeChartBuilder`: titles longer than the title buffer and
//! value ranges.
#![cfg(feature = "gauge")]

use embedded_charts::prelude::*;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

/// The title the builder stores after each of `titles` is set in turn.
fn title_after(titles: &[&str]) -> Option<String> {
    let mut builder = GaugeChart::<Rgb565>::builder();
    for title in titles {
        builder = builder.with_title(title);
    }
    let chart = builder.build().unwrap();
    chart.config().title.as_deref().map(str::to_owned)
}

#[test]
fn title_of_64_bytes_is_kept_whole() {
    let title = "a".repeat(64);
    assert_eq!(title_after(&[&title]), Some(title));
}

#[test]
fn title_of_65_bytes_is_cut_to_64() {
    let title = format!("{}b", "a".repeat(64));
    assert_eq!(title_after(&[&title]), Some("a".repeat(64)));
}

#[test]
fn title_is_cut_before_a_character_that_crosses_the_limit() {
    // A 2, 3 and 4 byte character starting at every offset that crosses
    // byte 64.
    for c in ['é', '€', '🚀'] {
        for before in (65 - c.len_utf8())..64 {
            let head = "a".repeat(before);
            let title = format!("{head}{c}tail");
            assert_eq!(title_after(&[&title]), Some(head), "{c} at {before}");
        }
    }
}

#[test]
fn character_ending_on_the_limit_is_kept() {
    for c in ['é', '€', '🚀'] {
        let kept = format!("{}{c}", "a".repeat(64 - c.len_utf8()));
        let title = format!("{kept}tail");
        assert_eq!(title_after(&[&title]), Some(kept), "{c}");
    }
}

#[test]
fn empty_title_is_stored() {
    assert_eq!(title_after(&[""]), Some(String::new()));
}

#[test]
fn a_later_title_replaces_the_earlier_one() {
    let long = "n".repeat(100);
    assert_eq!(title_after(&["old", &long]), Some("n".repeat(64)));
    assert_eq!(title_after(&["old", ""]), Some(String::new()));
    assert_eq!(title_after(&[&long, "new"]), Some("new".to_owned()));
}

/// Both ways to build: the inherent method and the `ChartBuilder` trait's.
fn build_both_ways(min: f32, max: f32) -> [ChartResult<GaugeChart<Rgb565>>; 2] {
    let builder = || GaugeChart::<Rgb565>::builder().value_range(min, max);
    [builder().build(), ChartBuilder::build(builder())]
}

#[test]
fn range_that_is_empty_or_has_no_finite_span_is_rejected() {
    let ranges = [
        (f32::NAN, 100.0),
        (0.0, f32::NAN),
        (f32::NAN, f32::NAN),
        (f32::INFINITY, 100.0),
        (f32::NEG_INFINITY, 100.0),
        (0.0, f32::INFINITY),
        (0.0, f32::NEG_INFINITY),
        (f32::NEG_INFINITY, f32::INFINITY),
        (0.0, 0.0),
        (0.0, -0.0),
        (42.0, 42.0),
        (f32::MAX, f32::MAX),
        (f32::MIN, f32::MAX),
        (f32::MAX, f32::MIN),
    ];
    for (min, max) in ranges {
        for result in build_both_ways(min, max) {
            assert!(
                matches!(result, Err(ChartError::InvalidConfiguration)),
                "{min}..{max}"
            );
        }
    }
}

#[test]
fn any_other_range_is_accepted() {
    let ranges = [
        (0.0, 100.0),
        (100.0, 0.0),
        (-50.0, -10.0),
        (1.0, 1.0 + f32::EPSILON),
        (0.0, f32::MIN_POSITIVE),
        (0.0, f32::MAX),
    ];
    for (min, max) in ranges {
        for result in build_both_ways(min, max) {
            let range = result.unwrap().value_range();
            assert_eq!((range.min, range.max), (min, max));
        }
    }
}

#[test]
fn a_later_range_replaces_an_invalid_one() {
    let chart = GaugeChart::<Rgb565>::builder()
        .value_range(1.0, 1.0)
        .value_range(0.0, 1.0)
        .build();
    assert!(chart.is_ok());
}

const SIDE: usize = 100;

#[derive(PartialEq)]
struct Frame(Vec<Option<Rgb565>>);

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

fn render(builder: GaugeChartBuilder<Rgb565>, value: f32) -> Frame {
    let chart = builder.radius(30).build().unwrap();
    let mut data = StaticDataSeries::<Point2D, 1>::new();
    data.push(Point2D::new(0.0, value)).unwrap();
    let mut frame = Frame(vec![None; SIDE * SIDE]);
    let viewport = frame.bounding_box();
    chart
        .draw(&data, chart.config(), viewport, &mut frame)
        .unwrap();
    frame
}

fn gauge(min: f32, max: f32) -> GaugeChartBuilder<Rgb565> {
    GaugeChart::<Rgb565>::builder().value_range(min, max)
}

#[test]
fn values_outside_the_range_are_drawn_at_the_nearer_end() {
    for (min, max) in [(0.0, 100.0), (100.0, 0.0)] {
        let at_min = render(gauge(min, max), min);
        let at_max = render(gauge(min, max), max);
        assert!(at_min != at_max);
        let beyond = max - min;
        assert!(render(gauge(min, max), min - beyond) == at_min);
        assert!(render(gauge(min, max), max + beyond) == at_max);
    }
}

#[test]
fn reversed_range_runs_the_dial_backwards() {
    // The default zones, given from their larger end, land where they are on
    // the forward dial.
    let reversed = || {
        gauge(100.0, 0.0)
            .add_threshold_zone(100.0, 70.0, Rgb565::GREEN)
            .add_threshold_zone(70.0, 30.0, Rgb565::YELLOW)
            .add_threshold_zone(30.0, 0.0, Rgb565::RED)
    };
    for value in [0.0, 25.0, 50.0, 75.0, 100.0] {
        assert!(
            render(reversed(), 100.0 - value) == render(gauge(0.0, 100.0), value),
            "{value}"
        );
    }
}

#[test]
fn reversed_range_draws_no_zone_that_ascends() {
    let frame = render(gauge(100.0, 0.0), 50.0);
    for color in [Rgb565::GREEN, Rgb565::YELLOW, Rgb565::RED] {
        assert!(!frame.0.contains(&Some(color)));
    }
}
