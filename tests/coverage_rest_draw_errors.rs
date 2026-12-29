//! A display that fails must be reported: rows of anti-aliased polylines and
//! filled coverage, gauges without data, and pies without colours.
//! `draw_error_propagation.rs` did not fail the calls made for the shapes
//! below.

#![cfg(any(feature = "anti-aliasing", feature = "gauge", feature = "pie"))]

use core::fmt::Debug;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Call {
    Iter,
    Contiguous,
    Solid,
    Clear,
}

/// Records the kind of every drawing call; call number `fail_at` (from 1)
/// fails.
struct Recorder {
    size: Size,
    calls: Vec<Call>,
    fail_at: usize,
}

impl Recorder {
    fn new(size: Size, fail_at: usize) -> Self {
        Self {
            size,
            calls: Vec::new(),
            fail_at,
        }
    }

    fn call(&mut self, call: Call) -> Result<(), ()> {
        self.calls.push(call);
        if self.calls.len() == self.fail_at {
            Err(())
        } else {
            Ok(())
        }
    }
}

impl OriginDimensions for Recorder {
    fn size(&self) -> Size {
        self.size
    }
}

impl DrawTarget for Recorder {
    type Color = Rgb565;
    type Error = ();

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), ()>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        pixels.into_iter().for_each(drop);
        self.call(Call::Iter)
    }

    fn fill_contiguous<I>(&mut self, _: &Rectangle, colors: I) -> Result<(), ()>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        colors.into_iter().for_each(drop);
        self.call(Call::Contiguous)
    }

    fn fill_solid(&mut self, _: &Rectangle, _: Rgb565) -> Result<(), ()> {
        self.call(Call::Solid)
    }

    fn clear(&mut self, _: Rgb565) -> Result<(), ()> {
        self.call(Call::Clear)
    }
}

/// Fail each drawing call of `draw` in turn; every time `draw` must fail.
/// Returns the calls of the fault-free run.
#[cfg(any(feature = "anti-aliasing", feature = "gauge"))]
#[track_caller]
fn every_fault_is_reported<E: Debug>(
    size: Size,
    draw: impl Fn(&mut Recorder) -> Result<(), E>,
) -> Vec<Call> {
    let mut display = Recorder::new(size, 0);
    draw(&mut display).unwrap();
    let calls = display.calls;
    assert!(!calls.is_empty(), "nothing was drawn");
    for fail_at in 1..=calls.len() {
        let mut display = Recorder::new(size, fail_at);
        let result = draw(&mut display);
        assert!(
            result.is_err(),
            "failure of call {fail_at} of {} was not reported",
            calls.len()
        );
    }
    calls
}

#[cfg(feature = "anti-aliasing")]
mod anti_aliased {
    use super::*;
    use embedded_charts::render::aa::{
        draw_aa_polyline, draw_aa_ring, fill_aa_circle, fill_aa_sector, AntiAlias,
    };

    const SIZE: Size = Size::new(48, 48);

    fn aa() -> AntiAlias<Rgb565> {
        AntiAlias::over(Rgb565::BLACK)
    }

    /// A sharp V: near its tip a row has more stretches than the two strokes
    /// need calls, so it is written as full runs (`fill_solid`) and batches of
    /// blended pixels (`draw_iter`, which only that row writer sends).
    #[test]
    fn polyline_rows_written_as_runs() {
        let v = [(33.0, 13.0), (4.0, 15.0), (33.0, 17.0)];
        let calls =
            every_fault_is_reported(SIZE, |d| draw_aa_polyline(&v, 2.0, Rgb565::RED, &aa(), d));
        assert!(calls.contains(&Call::Iter), "{calls:?}");
        assert!(calls.contains(&Call::Solid), "{calls:?}");
    }

    /// A disc that covers the whole display is one solid rectangle.
    #[test]
    fn fully_covered_area() {
        let calls = every_fault_is_reported(SIZE, |d| {
            fill_aa_circle((24.0, 24.0), 100.0, Rgb565::RED, &aa(), d)
        });
        assert_eq!(calls, [Call::Solid]);
    }

    #[test]
    fn discs_rings_and_sectors() {
        for radius in [1.5, 4.0, 17.3] {
            every_fault_is_reported(SIZE, |d| {
                fill_aa_circle((23.5, 24.0), radius, Rgb565::RED, &aa(), d)
            });
            every_fault_is_reported(SIZE, |d| {
                draw_aa_ring((24.0, 24.0), radius, radius - 1.0, Rgb565::RED, &aa(), d)
            });
            every_fault_is_reported(SIZE, |d| {
                fill_aa_sector((24.0, 24.0), radius, 0.0, 0.3, 4.0, Rgb565::RED, &aa(), d)
            });
        }
    }

    /// The same V as a line chart: the data goes right, left and right again.
    #[cfg(feature = "line")]
    #[test]
    fn line_chart_through_a_sharp_turn() {
        use embedded_charts::chart::traits::{Chart, ChartBuilder, ChartConfig, Margins};
        use embedded_charts::chart::LineChart;
        use embedded_charts::data::{point::Point2D, series::StaticDataSeries};

        let mut data = StaticDataSeries::<Point2D, 256>::new();
        for (x, y) in [(29.0, 4.0), (0.0, 2.0), (29.0, 0.0)] {
            data.push(Point2D::new(x, y)).unwrap();
        }
        let chart: LineChart<Rgb565> = LineChart::builder()
            .line_color(Rgb565::RED)
            .line_width(2)
            .anti_alias(Rgb565::BLACK)
            .build()
            .unwrap();
        let config = ChartConfig {
            margins: Margins::new(0, 0, 0, 0),
            ..ChartConfig::default()
        };
        let viewport = Rectangle::new(Point::new(4, 13), Size::new(30, 5));
        let calls = every_fault_is_reported(SIZE, |d| chart.draw(&data, &config, viewport, d));
        assert!(calls.contains(&Call::Iter), "{calls:?}");
    }
}

#[cfg(feature = "gauge")]
mod gauge {
    use super::*;
    use embedded_charts::chart::traits::{Chart, ChartConfig};
    use embedded_charts::chart::{GaugeChart, NeedleShape};
    use embedded_charts::data::{point::Point2D, series::StaticDataSeries};

    const SIZE: Size = Size::new(200, 200);

    fn data(value: Option<f32>) -> StaticDataSeries<Point2D, 1> {
        let mut data = StaticDataSeries::new();
        if let Some(value) = value {
            data.push(Point2D::new(0.0, value)).unwrap();
        }
        data
    }

    /// Zero is the middle of the range, away from where the needle starts.
    fn chart(radius: u32) -> GaugeChart<Rgb565> {
        GaugeChart::builder()
            .value_range(-50.0, 50.0)
            .radius(radius)
            .needle_style(NeedleShape::Arrow, Rgb565::WHITE, 0.8, 3)
            .build()
            .unwrap()
    }

    fn draw(
        chart: &GaugeChart<Rgb565>,
        value: Option<f32>,
        d: &mut impl DrawTarget<Color = Rgb565, Error = ()>,
    ) -> Result<(), embedded_charts::error::ChartError> {
        let viewport = Rectangle::new(Point::zero(), SIZE);
        chart.draw(&data(value), &ChartConfig::default(), viewport, d)
    }

    struct Screen(Vec<Option<Rgb565>>);

    impl OriginDimensions for Screen {
        fn size(&self) -> Size {
            SIZE
        }
    }

    impl DrawTarget for Screen {
        type Color = Rgb565;
        type Error = ();

        fn draw_iter<I>(&mut self, pixels: I) -> Result<(), ()>
        where
            I: IntoIterator<Item = Pixel<Rgb565>>,
        {
            for Pixel(p, c) in pixels {
                if self.bounding_box().contains(p) {
                    self.0[(p.y * 200 + p.x) as usize] = Some(c);
                }
            }
            Ok(())
        }
    }

    fn picture(value: Option<f32>) -> Vec<Option<Rgb565>> {
        let mut screen = Screen(vec![None; 200 * 200]);
        draw(&chart(80), value, &mut screen).unwrap();
        screen.0
    }

    /// "It shows the `y` of the first point of its data, or 0 if there is
    /// none."
    #[test]
    fn a_gauge_without_data_shows_zero() {
        assert!(picture(None) == picture(Some(0.0)));
        // Without a math backend every angle has the same sine and cosine.
        #[cfg(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point",
            feature = "cordic-math",
            feature = "integer-math"
        ))]
        assert!(picture(None) != picture(Some(25.0)));
    }

    #[test]
    fn a_gauge_without_data_reports_a_failing_display() {
        every_fault_is_reported(SIZE, |d| draw(&chart(80), None, d));
    }

    /// An arc and a needle many rows high, so that they are drawn band by band.
    #[test]
    fn arcs_and_needle_over_many_bands() {
        for value in [-50.0, -17.0, 0.0, 33.0, 50.0] {
            every_fault_is_reported(SIZE, |d| draw(&chart(95), Some(value), d));
        }
    }
}

#[cfg(feature = "pie")]
mod pie {
    use super::*;
    use embedded_charts::chart::traits::{Chart, ChartBuilder, ChartConfig};
    use embedded_charts::chart::PieChart;
    use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
    use embedded_charts::error::ChartError;

    /// A pie without colours cannot be drawn, whatever room it has: in a
    /// viewport with no room for a pie as well.
    #[test]
    fn an_empty_colour_list_is_an_invalid_configuration() {
        let mut data = StaticDataSeries::<Point2D, 256>::new();
        data.push(Point2D::new(0.0, 1.0)).unwrap();
        let plain = PieChart::<Rgb565>::builder().colors(&[]).build().unwrap();
        #[cfg(feature = "anti-aliasing")]
        let smooth = PieChart::<Rgb565>::builder()
            .colors(&[])
            .anti_alias(Rgb565::BLACK)
            .build()
            .unwrap();
        let charts = [
            plain,
            #[cfg(feature = "anti-aliasing")]
            smooth,
        ];
        for chart in &charts {
            for side in [0, 1, 2, 100] {
                let viewport = Rectangle::new(Point::zero(), Size::new(side, side));
                let mut display = Recorder::new(Size::new(100, 100), 0);
                let result = chart.draw(&data, &ChartConfig::default(), viewport, &mut display);
                assert_eq!(result, Err(ChartError::InvalidConfiguration), "side {side}");
                assert!(display.calls.is_empty(), "{:?}", display.calls);
            }
        }
    }
}
