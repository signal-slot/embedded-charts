//! Smoke tests for the opt-in heatmap, box plot and error bar charts.
//!
//! Each chart draws a small, ordinary data set (in-range values only) into a
//! counting display and must return `Ok` with at least one pixel drawn. The
//! file builds under every math backend alone, e.g.
//! `cargo test --no-default-features --features heatmap,box-plot,error-bars,integer-math --test optin_charts_backends`.
//! Bad-input and extreme-value cases are out of scope here.

#![cfg(any(feature = "heatmap", feature = "box-plot", feature = "error-bars"))]
#![cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "integer-math",
    feature = "cordic-math"
))]

use embedded_graphics::{pixelcolor::BinaryColor, prelude::*, primitives::Rectangle};

/// Display that counts the pixels written inside its bounds.
struct Counter {
    drawn: usize,
}

impl OriginDimensions for Counter {
    fn size(&self) -> Size {
        Size::new(128, 64)
    }
}

impl DrawTarget for Counter {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<BinaryColor>>,
    {
        for Pixel(p, _) in pixels {
            if p.x >= 0 && p.y >= 0 && p.x < 128 && p.y < 64 {
                self.drawn += 1;
            }
        }
        Ok(())
    }
}

fn viewport() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(128, 64))
}

#[cfg(feature = "heatmap")]
#[test]
fn heatmap_draws() {
    use embedded_charts::chart::heatmap::{ColorRamp, HeatmapChart, HeatmapData};

    let mut data = HeatmapData::<4, 3>::new();
    for r in 0..3 {
        for c in 0..4 {
            data.set(c, r, (r * 4 + c) as f32).unwrap();
        }
    }
    let ramp =
        ColorRamp::<BinaryColor, 8>::from_colors(&[BinaryColor::Off, BinaryColor::On]).unwrap();
    let chart = HeatmapChart::<BinaryColor, 8>::builder()
        .ramp(ramp)
        .value_range(0.0, 11.0)
        .cell_gap(1)
        .build()
        .unwrap();
    let mut d = Counter { drawn: 0 };
    assert!(chart.draw(&data, viewport(), &mut d).is_ok());
    assert!(d.drawn > 0, "heatmap drew no pixels");
}

#[cfg(feature = "box-plot")]
#[test]
fn box_plot_draws() {
    use embedded_charts::chart::boxplot::{BoxPlotChart, BoxPlotData, BoxPlotStats};

    let mut data = BoxPlotData::<4>::new();
    for (a, b, c, e, f) in [
        (2.0, 4.0, 5.0, 7.0, 9.0),
        (1.0, 3.5, 6.0, 8.0, 10.0),
        (4.0, 5.0, 5.5, 6.5, 8.0),
    ] {
        data.push(BoxPlotStats::new(a, b, c, e, f).unwrap())
            .unwrap();
    }
    let chart = BoxPlotChart::<BinaryColor>::builder()
        .box_color(BinaryColor::On)
        .median_color(BinaryColor::Off)
        .whisker_color(BinaryColor::On)
        .build()
        .unwrap();
    let mut d = Counter { drawn: 0 };
    assert!(chart.draw(&data, viewport(), &mut d).is_ok());
    assert!(d.drawn > 0, "box plot drew no pixels");
}

#[cfg(feature = "error-bars")]
#[test]
fn error_bars_draw() {
    use embedded_charts::chart::error_bar::{
        ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue,
    };
    use embedded_charts::data::point::Point2D;

    let mut data = ErrorBarData::<4>::new();
    for i in 0..4 {
        let y = 5.0 + i as f32;
        data.push(ErrorPoint::new(
            Point2D::new(i as f32, y),
            ErrorValue::symmetric(1.0),
        ))
        .unwrap();
    }
    let renderer = ErrorBarRenderer::<BinaryColor>::builder()
        .color(BinaryColor::On)
        .build();
    let mut d = Counter { drawn: 0 };
    assert!(renderer.draw(&data, viewport(), &mut d).is_ok());
    assert!(d.drawn > 0, "error bars drew no pixels");
}
