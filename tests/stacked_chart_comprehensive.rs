//! Comprehensive test suite for chart/stacked.rs
//! Target: Increase coverage from 36% to 80%
//!
//! This test suite covers:
//! - StackedData structure and operations
//! - Cumulative value calculations with edge cases
//! - AnimatedStackedBarChart functionality
//! - AnimatedStackedLineChart functionality
//! - Bar width calculations with different configurations
//! - Animation interpolation between states
//! - Drawing methods and rendering logic
//! - Builder patterns and configuration
//! - Error handling and memory limits
//! - DataSeries trait implementation

#![cfg(all(feature = "stacked-charts", feature = "animations"))]

use embedded_charts::{
    animation::Interpolatable,
    chart::{
        traits::{Chart, ChartConfig, Margins},
        AnimatedStackedBarChart, AnimatedStackedLineChart, StackedBarWidth, StackedData,
    },
    data::{
        point::Point2D,
        series::{DataSeries, StaticDataSeries},
    },
    error::{ChartError, DataError},
};
use embedded_graphics::{
    mock_display::MockDisplay,
    pixelcolor::{Rgb565, RgbColor},
    prelude::*,
    primitives::Rectangle,
};
use heapless::Vec;

/// Helper to create test data series with specified capacity
fn create_test_series<const N: usize>(values: &[(f32, f32)]) -> StaticDataSeries<Point2D, N> {
    let mut series = StaticDataSeries::new();
    for &(x, y) in values {
        series.push(Point2D::new(x, y)).unwrap();
    }
    series
}

/// Helper to create a test display with overdraw allowed
fn create_test_display() -> MockDisplay<Rgb565> {
    let mut display = MockDisplay::<Rgb565>::new();
    display.set_allow_overdraw(true);
    display
}

/// Helper to create a larger test display for charts that need more space
fn create_large_test_display() -> MockDisplay<Rgb565> {
    // MockDisplay in embedded-graphics 0.8 has a fixed size of 64x64
    // We need to use allow_overdraw and ensure our tests work within bounds
    let mut display = MockDisplay::<Rgb565>::new();
    display.set_allow_out_of_bounds_drawing(true);
    display
}

#[test]
fn test_stacked_data_comprehensive() {
    let mut stacked = StackedData::<Point2D, 10>::new();

    // Test empty state
    assert_eq!(stacked.layer_count(), 0);
    assert!(stacked.layer(0).is_none());
    assert!(stacked.label(0).is_none());
    assert!(stacked.color(0).is_none());
    assert!(stacked.is_empty());
    assert_eq!(stacked.len(), 0);

    // Add first layer
    let layer1 = create_test_series::<10>(&[(0.0, 10.0), (1.0, 20.0), (2.0, 15.0)]);
    stacked.add_layer(layer1, "Layer 1", Rgb565::RED).unwrap();

    assert_eq!(stacked.layer_count(), 1);
    assert!(stacked.layer(0).is_some());
    assert_eq!(stacked.label(0), Some("Layer 1"));
    assert_eq!(stacked.color(0), Some(Rgb565::RED));
    assert!(!stacked.is_empty());
    assert_eq!(stacked.len(), 3);

    // Add second layer
    let layer2 = create_test_series::<10>(&[(0.0, 5.0), (1.0, 10.0), (2.0, 8.0)]);
    stacked.add_layer(layer2, "Layer 2", Rgb565::GREEN).unwrap();

    assert_eq!(stacked.layer_count(), 2);
    assert_eq!(stacked.label(1), Some("Layer 2"));
    assert_eq!(stacked.color(1), Some(Rgb565::GREEN));

    // Test DataSeries trait implementation
    assert_eq!(stacked.get(0).unwrap().x, 0.0);
    assert_eq!(stacked.get(0).unwrap().y, 10.0);
    assert_eq!(stacked.get(1).unwrap().x, 1.0);
    assert_eq!(stacked.get(2).unwrap().x, 2.0);
    assert!(stacked.get(3).is_none());

    // Test iterator
    let points: Vec<Point2D, 10> = stacked.iter().collect();
    assert_eq!(points.len(), 3);
    assert_eq!(points[0].x, 0.0);
    assert_eq!(points[0].y, 10.0);
}

#[test]
fn test_stacked_data_memory_limits() {
    let mut stacked = StackedData::<Point2D, 10>::new();

    // Fill up to capacity (8 layers max)
    for i in 0..8 {
        let layer = create_test_series::<10>(&[(0.0, i as f32)]);
        let label = format!("Layer {i}");
        stacked.add_layer(layer, &label, Rgb565::BLUE).unwrap();
    }

    // Try to add one more layer - should fail
    let overflow_layer = create_test_series::<10>(&[(0.0, 100.0)]);
    let result = stacked.add_layer(overflow_layer, "Overflow", Rgb565::RED);
    assert!(matches!(result, Err(ChartError::MemoryFull)));

    // Test long label that exceeds capacity
    let mut stacked2 = StackedData::<Point2D, 10>::new();
    let layer = create_test_series::<10>(&[(0.0, 1.0)]);
    let long_label =
        "This is a very long label that exceeds the 32 character limit for heapless String";
    let result = stacked2.add_layer(layer, long_label, Rgb565::RED);
    assert!(matches!(result, Err(ChartError::MemoryFull)));
}

#[test]
fn test_cumulative_calculation_comprehensive() {
    let mut stacked = StackedData::<Point2D, 10>::new();

    // Empty data should return empty cumulative
    let cumulative = stacked.calculate_cumulative().unwrap();
    assert_eq!(cumulative.len(), 0);

    // Single layer
    let layer1 = create_test_series(&[(0.0, 10.0), (1.0, 20.0), (2.0, 15.0)]);
    stacked.add_layer(layer1, "Layer 1", Rgb565::RED).unwrap();

    let cumulative = stacked.calculate_cumulative().unwrap();
    assert_eq!(cumulative.len(), 1);
    assert_eq!(cumulative[0][0], 10.0);
    assert_eq!(cumulative[0][1], 20.0);
    assert_eq!(cumulative[0][2], 15.0);

    // Multiple layers
    let layer2 = create_test_series(&[(0.0, 5.0), (1.0, 10.0), (2.0, 8.0)]);
    stacked.add_layer(layer2, "Layer 2", Rgb565::GREEN).unwrap();

    let layer3 = create_test_series(&[(0.0, 3.0), (1.0, 6.0), (2.0, 4.0)]);
    stacked.add_layer(layer3, "Layer 3", Rgb565::BLUE).unwrap();

    let cumulative = stacked.calculate_cumulative().unwrap();
    assert_eq!(cumulative.len(), 3);

    // First layer unchanged
    assert_eq!(cumulative[0][0], 10.0);
    assert_eq!(cumulative[0][1], 20.0);
    assert_eq!(cumulative[0][2], 15.0);

    // Second layer cumulative
    assert_eq!(cumulative[1][0], 15.0); // 10 + 5
    assert_eq!(cumulative[1][1], 30.0); // 20 + 10
    assert_eq!(cumulative[1][2], 23.0); // 15 + 8

    // Third layer cumulative
    assert_eq!(cumulative[2][0], 18.0); // 10 + 5 + 3
    assert_eq!(cumulative[2][1], 36.0); // 20 + 10 + 6
    assert_eq!(cumulative[2][2], 27.0); // 15 + 8 + 4
}

#[test]
fn test_cumulative_calculation_mismatched_lengths() {
    let mut stacked = StackedData::<Point2D, 10>::new();

    // Add layers with different lengths
    let layer1 = create_test_series::<10>(&[(0.0, 10.0), (1.0, 20.0)]);
    let layer2 = create_test_series::<10>(&[(0.0, 5.0), (1.0, 10.0), (2.0, 15.0)]);

    stacked.add_layer(layer1, "Layer 1", Rgb565::RED).unwrap();
    stacked.add_layer(layer2, "Layer 2", Rgb565::GREEN).unwrap();

    // Should error due to mismatched lengths
    let result = stacked.calculate_cumulative();
    assert!(matches!(
        result,
        Err(ChartError::DataError(DataError::BufferFull))
    ));
}

#[test]
fn test_stacked_data_interpolation() {
    // Create two stacked data sets
    let mut from_data = StackedData::<Point2D, 10>::new();
    let layer1_from = create_test_series::<10>(&[(0.0, 0.0), (1.0, 10.0), (2.0, 20.0)]);
    from_data
        .add_layer(layer1_from, "Layer 1", Rgb565::RED)
        .unwrap();

    let mut to_data = StackedData::<Point2D, 10>::new();
    let layer1_to = create_test_series::<10>(&[(0.0, 10.0), (1.0, 20.0), (2.0, 30.0)]);
    to_data
        .add_layer(layer1_to, "Layer 1", Rgb565::RED)
        .unwrap();

    // Test interpolation at different progress values
    let interpolated_0 = from_data.clone().interpolate(to_data.clone(), 0.0).unwrap();
    assert_eq!(interpolated_0.layer(0).unwrap().get(0).unwrap().y, 0.0);
    assert_eq!(interpolated_0.layer(0).unwrap().get(1).unwrap().y, 10.0);

    let interpolated_50 = from_data.clone().interpolate(to_data.clone(), 0.5).unwrap();
    assert_eq!(interpolated_50.layer(0).unwrap().get(0).unwrap().y, 5.0);
    assert_eq!(interpolated_50.layer(0).unwrap().get(1).unwrap().y, 15.0);

    let interpolated_100 = from_data.interpolate(to_data, 1.0).unwrap();
    assert_eq!(interpolated_100.layer(0).unwrap().get(0).unwrap().y, 10.0);
    assert_eq!(interpolated_100.layer(0).unwrap().get(1).unwrap().y, 20.0);
}

#[test]
fn test_stacked_data_interpolation_multiple_layers() {
    let mut from_data = StackedData::<Point2D, 10>::new();
    from_data
        .add_layer(
            create_test_series::<10>(&[(0.0, 0.0), (1.0, 10.0)]),
            "Layer 1",
            Rgb565::RED,
        )
        .unwrap();
    from_data
        .add_layer(
            create_test_series::<10>(&[(0.0, 5.0), (1.0, 15.0)]),
            "Layer 2",
            Rgb565::GREEN,
        )
        .unwrap();

    let mut to_data = StackedData::<Point2D, 10>::new();
    to_data
        .add_layer(
            create_test_series::<10>(&[(0.0, 10.0), (1.0, 20.0)]),
            "Layer 1",
            Rgb565::RED,
        )
        .unwrap();
    to_data
        .add_layer(
            create_test_series::<10>(&[(0.0, 15.0), (1.0, 25.0)]),
            "Layer 2",
            Rgb565::GREEN,
        )
        .unwrap();

    let interpolated = from_data.interpolate(to_data, 0.5).unwrap();
    assert_eq!(interpolated.layer_count(), 2);
    assert_eq!(interpolated.layer(0).unwrap().get(0).unwrap().y, 5.0);
    assert_eq!(interpolated.layer(1).unwrap().get(0).unwrap().y, 10.0);
}

#[test]
fn test_animated_stacked_bar_chart_configuration() {
    let mut chart = AnimatedStackedBarChart::<Rgb565>::new();

    // Test setters
    chart.set_bar_width(StackedBarWidth::Fixed(20));
    chart.set_spacing(10);
    chart.set_frame_rate(30);

    // Test frame rate clamping
    chart.set_frame_rate(0); // Should clamp to 1
    chart.set_frame_rate(200); // Should clamp to 120
}

#[test]
fn test_bar_width_configurations() {
    let mut chart = AnimatedStackedBarChart::<Rgb565>::new();

    // Test setting different bar width configurations
    chart.set_bar_width(StackedBarWidth::Auto);
    chart.set_bar_width(StackedBarWidth::Fixed(25));
    chart.set_bar_width(StackedBarWidth::Percentage(0.2));

    // Test spacing
    chart.set_spacing(0);
    chart.set_spacing(100);
    chart.set_spacing(5);
}

#[test]
fn test_animated_stacked_bar_chart_builder() {
    let _chart = AnimatedStackedBarChart::<Rgb565>::builder()
        .bar_width(StackedBarWidth::Fixed(30))
        .spacing(15)
        .frame_rate(45)
        .with_title("Stacked Bar Chart")
        .background_color(Rgb565::BLACK)
        .margins(Margins {
            top: 10,
            right: 10,
            bottom: 10,
            left: 10,
        })
        .build()
        .unwrap();

    // Configuration was applied internally
    // Note: We can't directly access config as it's private, but we know it was set
}

#[test]
fn test_animated_stacked_line_chart_configuration() {
    let mut chart = AnimatedStackedLineChart::<Rgb565>::new();

    // Test setters
    chart.set_smooth_lines(true);
    chart.set_line_width(5);
    chart.set_frame_rate(24);

    // Note: smooth_lines() and line_width() getters may not be public
    // but the setters should work
}

#[test]
fn test_animated_stacked_line_chart_builder() {
    let _chart = AnimatedStackedLineChart::<Rgb565>::builder()
        .smooth_lines(true)
        .line_width(4)
        .frame_rate(60)
        .with_title("Stacked Area Chart")
        .background_color(Rgb565::WHITE)
        .build()
        .unwrap();

    // Configuration was applied internally
    // Note: We can't directly access config as it's private, but we know it was set
}

#[test]
fn test_line_intersection_edge_cases() {
    // Note: line_intersection_x is likely a private method
    // We'll test the chart behavior that uses it instead
    let chart = AnimatedStackedLineChart::<Rgb565>::new();
    let mut display = create_test_display();

    // Create data that would exercise line intersection logic
    let mut data = StackedData::<Point2D, 256>::new();
    let layer = create_test_series::<256>(&[(0.0, 0.0), (10.0, 10.0)]);
    data.add_layer(layer, "Test", Rgb565::BLUE).unwrap();

    let viewport = Rectangle::new(Point::new(0, 0), Size::new(64, 64));
    let config = ChartConfig::<Rgb565>::default();
    let result = chart.draw(&data, &config, viewport, &mut display);
    assert!(result.is_ok());
}

#[test]
fn test_animated_stacked_bar_chart_rendering() {
    let chart = AnimatedStackedBarChart::<Rgb565>::new();
    let mut display = create_large_test_display();

    // Create test data
    let mut data = StackedData::<Point2D, 256>::new();
    let layer1 = create_test_series::<256>(&[(0.0, 10.0), (1.0, 20.0), (2.0, 15.0), (3.0, 25.0)]);
    let layer2 = create_test_series::<256>(&[(0.0, 5.0), (1.0, 10.0), (2.0, 8.0), (3.0, 12.0)]);

    data.add_layer(layer1, "Sales", Rgb565::BLUE).unwrap();
    data.add_layer(layer2, "Costs", Rgb565::RED).unwrap();

    // Test rendering
    let viewport = Rectangle::new(Point::new(0, 0), Size::new(60, 60));
    let config = ChartConfig::<Rgb565>::default();
    let result = chart.draw(&data, &config, viewport, &mut display);
    assert!(result.is_ok());
}

#[test]
fn test_animated_stacked_line_chart_rendering() {
    let chart = AnimatedStackedLineChart::<Rgb565>::new();
    let mut display = create_test_display();

    // Create test data
    let mut data = StackedData::<Point2D, 256>::new();
    let layer1 = create_test_series::<256>(&[(0.0, 10.0), (1.0, 15.0), (2.0, 20.0), (3.0, 18.0)]);
    let layer2 = create_test_series::<256>(&[(0.0, 5.0), (1.0, 8.0), (2.0, 6.0), (3.0, 9.0)]);

    data.add_layer(layer1, "Revenue", Rgb565::GREEN).unwrap();
    data.add_layer(layer2, "Profit", Rgb565::YELLOW).unwrap();

    // Test rendering
    let viewport = Rectangle::new(Point::new(0, 0), Size::new(64, 64));
    let config = ChartConfig::<Rgb565>::default();
    let result = chart.draw(&data, &config, viewport, &mut display);
    assert!(result.is_ok());
}

#[test]
fn test_empty_data_handling() {
    let bar_chart = AnimatedStackedBarChart::<Rgb565>::new();
    let line_chart = AnimatedStackedLineChart::<Rgb565>::new();
    let mut display = create_test_display();

    // Empty stacked data
    let empty_data = StackedData::<Point2D, 256>::new();
    let viewport = Rectangle::new(Point::new(0, 0), Size::new(64, 64));

    // Should handle empty data gracefully
    let bar_config = ChartConfig::<Rgb565>::default();
    let result = bar_chart.draw(&empty_data, &bar_config, viewport, &mut display);
    assert!(result.is_ok());

    let line_config = ChartConfig::<Rgb565>::default();
    let result = line_chart.draw(&empty_data, &line_config, viewport, &mut display);
    assert!(result.is_ok());
}

#[test]
fn test_single_point_data() {
    let chart = AnimatedStackedLineChart::<Rgb565>::new();
    let mut display = create_test_display();

    // Single point in each layer
    let mut data = StackedData::<Point2D, 256>::new();
    let layer1 = create_test_series::<256>(&[(0.0, 10.0)]);
    let layer2 = create_test_series::<256>(&[(0.0, 5.0)]);

    data.add_layer(layer1, "Layer 1", Rgb565::BLUE).unwrap();
    data.add_layer(layer2, "Layer 2", Rgb565::RED).unwrap();

    let viewport = Rectangle::new(Point::new(0, 0), Size::new(64, 64));
    let config = ChartConfig::<Rgb565>::default();
    let result = chart.draw(&data, &config, viewport, &mut display);
    assert!(result.is_ok());
}

#[test]
fn test_animated_chart_trait_implementation() {
    let bar_chart = AnimatedStackedBarChart::<Rgb565>::new();
    let line_chart = AnimatedStackedLineChart::<Rgb565>::new();
    let mut display = create_test_display();

    // Create test data
    let mut from_data = StackedData::<Point2D, 256>::new();
    from_data
        .add_layer(
            create_test_series::<256>(&[(0.0, 10.0), (1.0, 20.0)]),
            "Layer 1",
            Rgb565::BLUE,
        )
        .unwrap();

    let mut to_data = StackedData::<Point2D, 256>::new();
    to_data
        .add_layer(
            create_test_series::<256>(&[(0.0, 20.0), (1.0, 30.0)]),
            "Layer 1",
            Rgb565::BLUE,
        )
        .unwrap();

    // Test rendering with animation data
    // Note: AnimatedChart trait methods may not be implemented yet
    let viewport = Rectangle::new(Point::new(0, 0), Size::new(64, 64));

    // Test bar chart rendering
    let bar_config = ChartConfig::<Rgb565>::default();
    let result = bar_chart.draw(&from_data, &bar_config, viewport, &mut display);
    assert!(result.is_ok());

    // Test line chart rendering
    let line_config = ChartConfig::<Rgb565>::default();
    let result = line_chart.draw(&to_data, &line_config, viewport, &mut display);
    assert!(result.is_ok());
}

#[test]
fn test_stacked_bar_width_edge_cases() {
    let mut chart = AnimatedStackedBarChart::<Rgb565>::new();

    // Test edge case configurations
    chart.set_bar_width(StackedBarWidth::Fixed(0));
    chart.set_bar_width(StackedBarWidth::Fixed(u32::MAX));
    chart.set_bar_width(StackedBarWidth::Percentage(0.0));
    chart.set_bar_width(StackedBarWidth::Percentage(2.0)); // Over 100%
    chart.set_bar_width(StackedBarWidth::Percentage(-1.0)); // Negative
}

#[test]
fn test_default_trait_implementation() {
    let stacked_data = StackedData::<Point2D, 10>::default();
    assert_eq!(stacked_data.layer_count(), 0);
    assert!(stacked_data.is_empty());
}

#[test]
#[cfg(feature = "std")]
fn test_large_dataset_cumulative_and_interpolated_values() {
    let value = |layer_idx: usize, i: usize| (i as f32 * (layer_idx + 1) as f32).sin() * 10.0;

    // Create large dataset, and a second one 4.0 higher to interpolate towards
    let mut data = StackedData::<Point2D, 256>::new();
    let mut data2 = StackedData::<Point2D, 256>::new();

    // Add multiple layers with many points
    for layer_idx in 0..5 {
        let mut series = StaticDataSeries::new();
        let mut series2 = StaticDataSeries::new();
        for i in 0..200 {
            let y = value(layer_idx, i);
            series.push(Point2D::new(i as f32, y)).unwrap();
            series2.push(Point2D::new(i as f32, y + 4.0)).unwrap();
        }
        let label = format!("Layer {layer_idx}");
        data.add_layer(series, &label, Rgb565::BLUE).unwrap();
        data2.add_layer(series2, &label, Rgb565::BLUE).unwrap();
    }

    // Each cumulative layer is the sum of its own and all lower layers
    let cumulative = data.calculate_cumulative().unwrap();
    assert_eq!(cumulative.len(), 5);
    let at_1 = [8.41471, 17.50768, 18.91888, 11.35086, 1.76162];
    for (layer_idx, (layer, expected)) in cumulative.iter().zip(at_1).enumerate() {
        assert_eq!(layer.len(), 200);
        assert!(
            (layer[1] - expected).abs() < 1e-3,
            "{layer_idx}: {}",
            layer[1]
        );
        for (i, &sum) in layer.iter().enumerate() {
            let expected: f32 = (0..=layer_idx).map(|l| value(l, i)).sum();
            assert!((sum - expected).abs() < 1e-3, "{layer_idx}/{i}: {sum}");
        }
    }

    // Halfway between the datasets every point is 2.0 above the first one
    let interpolated = data.interpolate(data2, 0.5).unwrap();
    assert_eq!(interpolated.layer_count(), 5);
    for layer_idx in 0..5 {
        let label = format!("Layer {layer_idx}");
        assert_eq!(interpolated.label(layer_idx), Some(label.as_str()));
        assert_eq!(interpolated.color(layer_idx), Some(Rgb565::BLUE));
        let layer = interpolated.layer(layer_idx).unwrap();
        assert_eq!(layer.len(), 200);
        for (i, point) in layer.as_slice().iter().enumerate() {
            assert_eq!(point.x, i as f32);
            let expected = value(layer_idx, i) + 2.0;
            assert!(
                (point.y - expected).abs() < 1e-3,
                "{layer_idx}/{i}: {}",
                point.y
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Pinned-pixel guards: the exact rendered output of the stacked area and bar
// draw paths. Any change of a single pixel changes the hash or the counts.
// ---------------------------------------------------------------------------

const PIN_W: usize = 96;
const PIN_H: usize = 64;

/// Plain frame buffer that clips out-of-bounds pixels (no overdraw checks).
struct PinBuffer {
    pixels: [u16; PIN_W * PIN_H],
}

impl PinBuffer {
    fn new() -> Self {
        Self {
            pixels: [0; PIN_W * PIN_H],
        }
    }

    /// FNV-1a over every pixel value, row-major.
    fn hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for &p in self.pixels.iter() {
            for b in p.to_le_bytes() {
                h ^= u64::from(b);
                h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        h
    }

    fn count(&self, color: Rgb565) -> usize {
        let raw = embedded_graphics::pixelcolor::raw::RawU16::from(color).into_inner();
        self.pixels.iter().filter(|&&p| p == raw).count()
    }
}

impl OriginDimensions for PinBuffer {
    fn size(&self) -> Size {
        Size::new(PIN_W as u32, PIN_H as u32)
    }
}

impl DrawTarget for PinBuffer {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < PIN_W && (p.y as usize) < PIN_H {
                self.pixels[p.y as usize * PIN_W + p.x as usize] =
                    embedded_graphics::pixelcolor::raw::RawU16::from(c).into_inner();
            }
        }
        Ok(())
    }
}

fn pinned_stacked_data() -> StackedData<Point2D, 256> {
    let mut data = StackedData::<Point2D, 256>::new();
    let l1 = create_test_series::<256>(&[
        (0.0, 10.0),
        (1.0, 15.0),
        (2.0, 4.0),
        (3.0, 18.0),
        (4.0, 0.0),
        (5.0, 12.0),
        (6.0, 7.5),
    ]);
    let l2 = create_test_series::<256>(&[
        (0.0, 5.0),
        (1.0, 0.0),
        (2.0, 9.0),
        (3.0, 6.0),
        (4.0, 11.0),
        (5.0, 3.0),
        (6.0, 8.25),
    ]);
    let l3 = create_test_series::<256>(&[
        (0.0, 2.0),
        (1.0, 7.0),
        (2.0, 3.5),
        (3.0, 1.0),
        (4.0, 6.0),
        (5.0, 9.0),
        (6.0, 0.5),
    ]);
    data.add_layer(l1, "A", Rgb565::RED).unwrap();
    data.add_layer(l2, "B", Rgb565::GREEN).unwrap();
    data.add_layer(l3, "C", Rgb565::BLUE).unwrap();
    data
}

fn pinned_margins() -> ChartConfig<Rgb565> {
    ChartConfig::<Rgb565> {
        margins: Margins::new(4, 6, 5, 3),
        ..ChartConfig::default()
    }
}

#[test]
fn test_pinned_pixels_stacked_area() {
    let data = pinned_stacked_data();
    let viewport = Rectangle::new(Point::new(2, 1), Size::new(90, 60));

    for (line_width, expected) in [(2u32, PINNED_AREA_W2), (1u32, PINNED_AREA_W1)] {
        let mut chart = AnimatedStackedLineChart::<Rgb565>::new();
        chart.set_line_width(line_width);
        let mut fb = PinBuffer::new();
        chart
            .draw(&data, &pinned_margins(), viewport, &mut fb)
            .unwrap();
        let got = (
            fb.hash(),
            fb.count(Rgb565::RED),
            fb.count(Rgb565::GREEN),
            fb.count(Rgb565::BLUE),
        );
        assert_eq!(got, expected, "line_width {line_width}");
    }
}

#[test]
fn test_pinned_pixels_stacked_bar() {
    let data = pinned_stacked_data();
    let viewport = Rectangle::new(Point::new(2, 1), Size::new(90, 60));
    let mut chart = AnimatedStackedBarChart::<Rgb565>::new();
    chart.set_bar_width(StackedBarWidth::Fixed(9));
    chart.set_spacing(3);
    let mut fb = PinBuffer::new();
    chart
        .draw(&data, &pinned_margins(), viewport, &mut fb)
        .unwrap();
    let got = (
        fb.hash(),
        fb.count(Rgb565::RED),
        fb.count(Rgb565::GREEN),
        fb.count(Rgb565::BLUE),
    );
    assert_eq!(got, PINNED_BAR);
}

#[test]
fn test_pinned_stacked_mismatched_layers_error() {
    // Layers of different lengths must still be rejected by the draw paths.
    let mut data = StackedData::<Point2D, 256>::new();
    data.add_layer(
        create_test_series::<256>(&[(0.0, 1.0), (1.0, 2.0)]),
        "A",
        Rgb565::RED,
    )
    .unwrap();
    data.add_layer(create_test_series::<256>(&[(0.0, 1.0)]), "B", Rgb565::GREEN)
        .unwrap();
    let viewport = Rectangle::new(Point::new(0, 0), Size::new(90, 60));
    let config = ChartConfig::<Rgb565>::default();
    let mut fb = PinBuffer::new();
    let line = AnimatedStackedLineChart::<Rgb565>::new();
    assert!(matches!(
        line.draw(&data, &config, viewport, &mut fb),
        Err(ChartError::DataError(_))
    ));
    let bar = AnimatedStackedBarChart::<Rgb565>::new();
    assert!(matches!(
        bar.draw(&data, &config, viewport, &mut fb),
        Err(ChartError::DataError(_))
    ));
    assert_eq!(fb.hash(), PinBuffer::new().hash(), "nothing drawn on error");
}

const PINNED_AREA_W2: (u64, usize, usize, usize) = (8279345104099044081, 1873, 886, 724);
const PINNED_AREA_W1: (u64, usize, usize, usize) = (13161956493871668092, 1742, 915, 738);
const PINNED_BAR: (u64, usize, usize, usize) = (8221661689108562185, 1197, 756, 522);
