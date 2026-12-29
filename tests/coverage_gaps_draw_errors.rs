//! A display that fails must be reported, on drawing paths that
//! `draw_error_propagation.rs` did not reach: dashed scatter connections with
//! both axes, and dashed legend line symbols.

use core::fmt::Debug;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Draws nothing; the drawing call number `fail_at` (from 1) fails.
struct Failing {
    calls: usize,
    fail_at: usize,
}

impl Failing {
    fn call(&mut self) -> Result<(), ()> {
        self.calls += 1;
        if self.calls == self.fail_at {
            Err(())
        } else {
            Ok(())
        }
    }
}

impl OriginDimensions for Failing {
    fn size(&self) -> Size {
        Size::new(200, 120)
    }
}

impl DrawTarget for Failing {
    type Color = Rgb565;
    type Error = ();

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), ()>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        pixels.into_iter().for_each(drop);
        self.call()
    }

    fn fill_contiguous<I>(&mut self, _: &Rectangle, colors: I) -> Result<(), ()>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        colors.into_iter().for_each(drop);
        self.call()
    }

    fn fill_solid(&mut self, _: &Rectangle, _: Rgb565) -> Result<(), ()> {
        self.call()
    }

    fn clear(&mut self, _: Rgb565) -> Result<(), ()> {
        self.call()
    }
}

/// Fail each drawing call of `draw` in turn; every time the draw must fail.
fn every_fault_is_reported<E: Debug>(draw: impl Fn(&mut Failing) -> Result<(), E>) {
    let mut display = Failing {
        calls: 0,
        fail_at: 0,
    };
    draw(&mut display).unwrap();
    let calls = display.calls;
    assert!(calls > 0, "nothing was drawn");
    for fail_at in 1..=calls {
        let mut display = Failing { calls: 0, fail_at };
        assert!(
            draw(&mut display).is_err(),
            "failure of call {fail_at} of {calls} was not reported"
        );
    }
}

#[cfg(feature = "scatter")]
#[test]
fn dashed_scatter_connections_with_axes() {
    use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxisBuilder};
    use embedded_charts::chart::{
        traits::{Chart, ChartConfig},
        ConnectionStyle, LinePattern, ScatterChart,
    };
    let data = embedded_charts::data_points![(0.0, 0.0), (1.0, 9.0), (2.0, 9.5), (10.0, 1.0)];
    let viewport = Rectangle::new(Point::zero(), Size::new(200, 120));
    let axis = |orientation, position| {
        LinearAxisBuilder::<f32, Rgb565>::new(orientation, position)
            .range(0.0, 10.0)
            .build()
            .unwrap()
    };
    for (pattern, width) in [(LinePattern::Dashed, 1), (LinePattern::Dotted, 3)] {
        let chart = ScatterChart::builder()
            .with_connections(ConnectionStyle {
                color: Rgb565::RED,
                width,
                pattern,
            })
            .with_x_axis(axis(AxisOrientation::Horizontal, AxisPosition::Bottom))
            .with_y_axis(axis(AxisOrientation::Vertical, AxisPosition::Left))
            .build()
            .unwrap();
        every_fault_is_reported(|display| {
            chart.draw(&data, &ChartConfig::default(), viewport, display)
        });
    }
}

#[test]
fn dashed_legend_line_symbols() {
    use embedded_charts::legend::{
        DefaultLegendEntry, DefaultLegendRenderer, LegendEntryType, LegendRenderer,
    };
    use embedded_charts::style::LinePattern;
    let renderer = DefaultLegendRenderer::<Rgb565>::new();
    let bounds = Rectangle::new(Point::new(4, 4), Size::new(96, 16));
    for pattern in [LinePattern::Dashed, LinePattern::Dotted] {
        let entry = DefaultLegendEntry::new(
            "ab",
            LegendEntryType::Line {
                color: Rgb565::RED,
                pattern,
                width: 1,
                marker: None,
            },
        )
        .unwrap();
        every_fault_is_reported(|display| renderer.render_entry(&entry, bounds, display));
    }
}
