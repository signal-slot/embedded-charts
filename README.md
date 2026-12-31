# Embedded Charts

[![Crates.io](https://img.shields.io/crates/v/embedded-charts.svg)](https://crates.io/crates/embedded-charts)
[![Documentation](https://docs.rs/embedded-charts/badge.svg)](https://docs.rs/embedded-charts)
[![Gate](https://github.com/signal-slot/embedded-charts/actions/workflows/gate.yml/badge.svg)](https://github.com/signal-slot/embedded-charts/actions/workflows/gate.yml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](https://github.com/signal-slot/embedded-charts#license)
[![MSRV](https://img.shields.io/badge/MSRV-1.88.0-blue.svg)](https://blog.rust-lang.org/2025/06/26/Rust-1.88.0/)

A production-ready, high-performance chart library for embedded systems and resource-constrained environments. Built on [embedded-graphics](https://github.com/embedded-graphics/embedded-graphics), it provides comprehensive charting capabilities with full `no_std` support.

## ✨ Key Features

- 🎯 **Production Ready**: Memory-efficient, optimized for resource-constrained systems
- 📊 **Complete Chart Suite**: Line, bar, pie, donut, gauge, scatter, and smooth curve charts
- 🌊 **Advanced Interpolation**: Cubic spline, Catmull-Rom, and Bezier curve smoothing
- 🚀 **Real-time Streaming**: Live data updates with smooth animations and transitions
- 🎨 **Professional Styling**: Themes, customizable appearance, and gradient and pattern fills for shapes drawn with `ChartRenderer` (no chart style takes one)
- 📈 **Smart Data Handling**: Scale transforms (logarithmic, custom) you apply to your data, data aggregation, LTTB downsampling
- 🏗️ **Dashboard Layouts**: Grid-based composition for multi-chart displays
- 💾 **Memory Efficient**: Static allocation, configurable capacity, zero heap usage (without the optional `alloc` feature)
- 🔧 **Fully Configurable**: Modular features, extensive customization options
- 🌐 **Universal Compatibility**: Works with any display supporting embedded-graphics

## 🎨 Visual Showcase

### Professional Theme Collection
![Theme Showcase - All Themes](https://raw.githubusercontent.com/signal-slot/embedded-charts/main/docs/assets/theme_showcase_-_all_themes.png)
*Complete collection of professional color themes optimized for different display types and use cases*

### Chart Type Gallery
<div align="center">
  <table>
    <tr>
      <td align="center">
        <img src="https://raw.githubusercontent.com/signal-slot/embedded-charts/main/docs/assets/line_chart_example.png" width="280" alt="Line Chart"/>
        <br><b>Line Charts</b><br><sub>One series per draw, markers, area filling</sub>
      </td>
      <td align="center">
        <img src="https://raw.githubusercontent.com/signal-slot/embedded-charts/main/docs/assets/temperature_over_time_-_smooth_curve.png" width="280" alt="Smooth Curve Chart"/>
        <br><b>Smooth Curve Charts</b><br><sub>Cubic spline, Catmull-Rom, Bezier interpolation</sub>
      </td>
      <td align="center">
        <img src="https://raw.githubusercontent.com/signal-slot/embedded-charts/main/docs/assets/bar_chart_example.png" width="280" alt="Bar Chart"/>
        <br><b>Bar Charts</b><br><sub>Vertical/horizontal, stacked support</sub>
      </td>
    </tr>
    <tr>
      <td align="center">
        <img src="https://raw.githubusercontent.com/signal-slot/embedded-charts/main/docs/assets/pie_chart_example.png" width="280" alt="Pie Chart"/>
        <br><b>Pie Charts</b><br><sub>Full circles, custom colors, professional styling</sub>
      </td>
      <td align="center">
        <img src="https://raw.githubusercontent.com/signal-slot/embedded-charts/main/docs/assets/donut_chart_examples_-_storage_usage.png" width="280" alt="Donut Chart"/>
        <br><b>Donut Charts</b><br><sub>Hollow centers, percentage-based sizing, embedded-optimized</sub>
      </td>
      <td align="center">
        <img src="https://raw.githubusercontent.com/signal-slot/embedded-charts/main/docs/assets/basic_gauge_chart.png" width="280" alt="Gauge Chart"/>
        <br><b>Gauge Charts</b><br><sub>Semicircle/full circle, threshold zones, line or arrow needle</sub>
      </td>
      <td align="center">
        <img src="https://raw.githubusercontent.com/signal-slot/embedded-charts/main/docs/assets/scatter_chart_demo_-_auto-cycling_between_basic_and_clustered_modes.gif" width="280" alt="Scatter Chart"/>
        <br><b>Scatter Charts</b><br><sub>Bubble charts, collision handling</sub>
      </td>
    </tr>
  </table>
</div>

### Advanced Styling & Layouts
<div align="center">
  <table>
    <tr>
      <td align="center">
        <img src="https://raw.githubusercontent.com/signal-slot/embedded-charts/main/docs/assets/v0.3.0/gradient_showcase.png" width="380" alt="Gradient Fills"/>
        <br><b>Gradient Fills & Patterns</b><br><sub>Linear/radial gradients and pattern fills for <code>ChartRenderer</code> shapes, not a chart option</sub>
      </td>
      <td align="center">
        <img src="https://raw.githubusercontent.com/signal-slot/embedded-charts/main/docs/assets/v0.3.0/dashboard_layouts.gif" width="380" alt="Dashboard Layouts"/>
        <br><b>Dashboard Composition</b><br><sub>Grid layouts, flexible positioning, responsive design</sub>
      </td>
    </tr>
  </table>
</div>


### Real-time Animation Demonstrations
<div align="center">
  <table>
    <tr>
      <td align="center">
        <img src="https://raw.githubusercontent.com/signal-slot/embedded-charts/main/docs/assets/streaming_animation_demo.gif" width="300" alt="Streaming Animation"/>
        <br><b>Real-time Streaming</b><br><sub>Live data updates with smooth animations</sub>
      </td>
      <td align="center">
        <img src="https://raw.githubusercontent.com/signal-slot/embedded-charts/main/docs/assets/iot_sensor_dashboard.gif" width="300" alt="IoT Dashboard"/>
        <br><b>IoT Sensor Dashboard</b><br><sub>Multi-sensor real-time monitoring</sub>
      </td>
    </tr>
    <tr>
      <td align="center">
        <img src="https://raw.githubusercontent.com/signal-slot/embedded-charts/main/docs/assets/production_ready_demo_-_auto_redraw.gif" width="300" alt="Production Demo Animation"/>
        <br><b>Production Auto-Redraw</b><br><sub>Real-time production monitoring with automatic updates</sub>
      </td>
      <td align="center">
        <img src="https://raw.githubusercontent.com/signal-slot/embedded-charts/main/docs/assets/system_dashboard.gif" width="300" alt="System Dashboard"/>
        <br><b>System Monitoring</b><br><sub>Comprehensive system metrics visualization</sub>
      </td>
    </tr>
  </table>
</div>

### 🔄 Real-time Data Streaming with Ring Buffers

<div align="center">
  <img src="https://raw.githubusercontent.com/signal-slot/embedded-charts/main/docs/assets/ring_buffer_demo.gif" width="600" alt="Ring Buffer Real-time Demo"/>
  <br><b>High-Performance Ring Buffer</b><br>
  <sub>Real-time data streaming with chronological ordering, moving averages, and buffer visualization</sub>
</div>

The library includes a high-performance ring buffer implementation for efficient real-time data streaming:

```rust,no_run
use embedded_charts::prelude::*;
use embedded_charts::data::{OverflowMode, RingBuffer, RingBufferConfig, RingBufferEvent};

// Stand-ins for your sensor driver and your display code
fn read_sensor() -> f32 {
    21.5
}
fn display_average(_average: Point2D) {}

fn stream_sensor_data() -> ChartResult<()> {
    // Configure for real-time streaming
    let mut config = RingBufferConfig::default();
    config.overflow_mode = OverflowMode::Overwrite;  // Overwrite oldest data
    config.enable_events = true;                      // Event notifications
    config.track_bounds = true;                       // Auto bounds tracking

    // Ring buffer with 100-point capacity
    let mut streaming_buffer: RingBuffer<Point2D, 100> = RingBuffer::with_config(config);

    // Set up event handler
    streaming_buffer.set_event_handler(|event| match event {
        RingBufferEvent::BufferFull => println!("Buffer is now full!"),
        RingBufferEvent::BoundsChanged => println!("Data bounds have changed"),
        _ => {}
    });

    // Stream data through the buffer
    let mut timestamp = 0.0;
    loop {
        streaming_buffer.push_point(Point2D::new(timestamp, read_sensor()))?;
        timestamp += 1.0;

        // Use chronological iterator for proper time ordering
        let mut chart_data = StaticDataSeries::<Point2D, 256>::new();
        for point in streaming_buffer.iter_chronological() {
            chart_data.push(*point)?;
        }

        // Calculate moving average
        if let Some(average) = streaming_buffer.moving_average(20) {
            display_average(average);
        }
    }
}
```

**Key Features:**
- 🚀 **Zero allocation** after initialization
- 📊 **Chronological iteration** even with wrap-around
- 📈 **Built-in statistics**: moving average, rate of change, downsampling
- 🎯 **Event-driven architecture** with configurable overflow behavior
- 📍 **Automatic bounds tracking** for dynamic axis scaling
- 🔧 **No unsafe code** - memory safe by design

## 🚀 Quick Start

### Installation

Add to your `Cargo.toml`:

```toml
[dependencies]
embedded-charts = "0.4.0"
embedded-graphics = "0.8"
```

This README describes the unreleased version in this repository. The following does not hold for 0.4.0 from crates.io:

- The `heatmap`, `box-plot`, `error-bars` and `interaction` features do not exist.
- The data aggregation, theme and error handling examples do not compile.
- Bare-metal builds need the `no_std` feature, which always selects `floating-point`. So the `line,integer-math` and `basic-charts,fixed-point` feature sets shown under [Math backend selection](https://github.com/signal-slot/embedded-charts#math-backend-selection) do not build for a microcontroller.

For the released version, see [docs.rs/embedded-charts/0.4.0](https://docs.rs/embedded-charts/0.4.0).

Line, curve, bar, pie and scatter charts draw one `StaticDataSeries<Point2D, 256>` per draw call, and the gauge draws a `StaticDataSeries<Point2D, 1>`. Stacked charts, heatmaps, box plots and error bars have their own data types.

### Simple Line Chart (30 seconds to working chart)

```rust,no_run
use embedded_charts::prelude::*;
use embedded_graphics::pixelcolor::Rgb565;

// Call this with any embedded-graphics display
fn draw_line_chart<D: DrawTarget<Color = Rgb565>>(display: &mut D) -> ChartResult<()> {
    // Create sample data
    let data = data_points![(0.0, 10.0), (1.0, 20.0), (2.0, 15.0), (3.0, 25.0)];

    // Build chart with fluent API
    let chart = LineChart::builder()
        .line_color(Rgb565::BLUE)
        .line_width(2)
        .background_color(Rgb565::WHITE)
        .build()?;

    let viewport = Rectangle::new(Point::zero(), Size::new(320, 240));
    chart.draw(&data, chart.config(), viewport, display)
}
```

Only pie charts draw a title; on other charts `with_title` stores it without drawing it.

### Smooth Curve Chart (Advanced Interpolation)

```rust,no_run
use embedded_charts::prelude::*;
use embedded_charts::chart::CurveChart;
use embedded_charts::math::interpolation::InterpolationType;
use embedded_graphics::pixelcolor::Rgb565;

fn draw_temperature_curve<D: DrawTarget<Color = Rgb565>>(display: &mut D) -> ChartResult<()> {
    // Temperature data over 24 hours
    let data = data_points![
        (0.0, 20.0), (3.0, 15.0), (6.0, 25.0), (9.0, 35.0),
        (12.0, 40.0), (15.0, 30.0), (18.0, 22.0), (21.0, 18.0), (24.0, 20.0)
    ];

    // Build smooth curve chart with Catmull-Rom interpolation
    let chart = CurveChart::builder()
        .line_color(Rgb565::BLUE)
        .line_width(3)
        .interpolation_type(InterpolationType::CatmullRom)
        .subdivisions(4)
        .tension(0.5)
        .fill_area(Rgb565::CSS_LIGHT_BLUE)
        .with_markers(MarkerStyle {
            shape: MarkerShape::Circle,
            size: 12,
            color: Rgb565::RED,
            visible: true,
        })
        .build()?;

    // Render smooth interpolated curve
    let viewport = Rectangle::new(Point::zero(), Size::new(800, 600));
    chart.draw(&data, chart.config(), viewport, display)
}
```

### Line Chart with a Separately Drawn Legend

```rust,no_run
use embedded_charts::prelude::*;
use embedded_charts::legend::{
    LegendBuilder, LegendPosition, LegendRenderer, StandardLegendBuilder, StandardLegendRenderer,
};
use embedded_graphics::pixelcolor::Rgb565;

fn create_dashboard<D: DrawTarget<Color = Rgb565>>(
    display: &mut D,
    viewport: Rectangle,
    legend_area: Rectangle,
) -> ChartResult<()> {
    let temp_data = data_points![(0.0, 22.5), (1.0, 23.1), (2.0, 24.2), (3.0, 23.8)];

    // Build a line chart for one series
    let chart = LineChart::builder()
        .line_color(Rgb565::CSS_STEEL_BLUE)
        .line_width(2)
        .with_markers(MarkerStyle { shape: MarkerShape::Circle, size: 4, color: Rgb565::CSS_CRIMSON, visible: true })
        .background_color(Rgb565::WHITE)
        .build()?;

    // Create legend
    let legend = StandardLegendBuilder::new()
        .position(LegendPosition::TopRight)
        .add_line_entry("Temperature", Rgb565::CSS_STEEL_BLUE)?
        .professional_style()
        .build()?;

    // Render both chart and legend
    chart.draw(&temp_data, chart.config(), viewport, display)?;
    let legend_renderer = StandardLegendRenderer::new();
    legend_renderer.render(&legend, legend_area, display)?;

    Ok(())
}
```

### Heatmap (opt-in `heatmap` feature)

```rust,no_run
use embedded_charts::prelude::*;
use embedded_graphics::pixelcolor::Rgb565;

fn draw_heatmap<D: DrawTarget<Color = Rgb565>>(display: &mut D) -> ChartResult<()> {
    // 3 columns x 2 rows, row-major
    let data = HeatmapData::<3, 2>::from_rows([[0.0, 5.0, 10.0], [10.0, 5.0, 0.0]]);

    // Blue -> green -> red ramp
    let ramp = ColorRamp::<Rgb565, 8>::from_colors(&[Rgb565::BLUE, Rgb565::GREEN, Rgb565::RED])?;
    let chart = HeatmapChart::<Rgb565, 8>::builder()
        .ramp(ramp)
        .value_range(0.0, 10.0)
        .cell_gap(1)
        .build()?;

    let viewport = Rectangle::new(Point::zero(), Size::new(120, 80));
    chart.draw(&data, viewport, display)
}
```

### Zoom, Pan and Hit Testing (opt-in `interaction` feature)

```rust,no_run
use embedded_charts::prelude::*;
use embedded_charts::data::FloatBounds;
use embedded_charts::interaction::{find_nearest_point, DataViewport};

fn handle_touch() {
    let full = FloatBounds::new(0.0, 10.0, 0.0, 10.0).unwrap();
    let mut viewport = DataViewport::new(full);
    let plot = Rectangle::new(Point::zero(), Size::new(101, 101));

    // Translate your own input events into viewport calls
    viewport.zoom_at_screen(2.0, Point::new(50, 50), plot);
    viewport.pan_screen(-10, 0, plot);

    // Which data point is under the finger (within 8 px)?
    let data = [Point2D::new(5.0, 5.0), Point2D::new(6.0, 6.0)];
    if let Some(hit) = find_nearest_point(&[&data[..]], &viewport, plot, Point::new(38, 50), 8) {
        let _ = (hit.series_index, hit.point_index);
    }
}
```

### Gradient Fills Example

`ChartRenderer` (`embedded_charts::render`) fills shapes with a gradient or a pattern. No chart style takes one; this example samples their colours and passes plain colours to a bar chart.

```rust,no_run
use embedded_charts::prelude::*;
use embedded_charts::style::{GradientDirection, LinearGradient, PatternFill, PatternType};

fn gradient_chart() -> ChartResult<()> {
    // Create a beautiful gradient
    let gradient: LinearGradient<Rgb565, 2> = LinearGradient::simple(
        Rgb565::new(0, 8, 16),   // Dark blue
        Rgb565::new(0, 32, 31),  // Bright blue
        GradientDirection::Vertical,
    )?;

    // Create pattern fill for bars
    let pattern = PatternFill::new(
        Rgb565::YELLOW,
        Rgb565::new(31, 50, 0), // Orange
        PatternType::Checkerboard { size: 4 },
    );

    // Sample the gradient to colour the chart background
    let background = gradient.color_at(0.5).unwrap_or(Rgb565::BLACK);

    // Per-pixel pattern lookup: pick the colour to draw at (x, y)
    let _bar_pixel = if pattern.is_foreground(2, 2) {
        pattern.foreground
    } else {
        pattern.background
    };

    let _chart: BarChart<Rgb565> = BarChart::builder()
        .bar_width(BarWidth::Fixed(40))
        .colors(&[pattern.foreground])
        .background_color(background)
        .build()?;

    Ok(())
}
```

### Chart Animations Example

```rust,no_run
use embedded_charts::prelude::*;
use embedded_charts::animation::{ChartAnimator, EasingFunction};

fn animated_transitions<D: DrawTarget<Color = Rgb565>>(display: &mut D) -> ChartResult<()> {
    let chart: LineChart<Rgb565> = LineChart::builder().build()?;
    let viewport = Rectangle::new(Point::zero(), Size::new(240, 160));

    // Animate between data states with easing
    let initial_data = data_points![(0.0, 10.0), (1.0, 20.0), (2.0, 15.0)];
    let target_data = data_points![(0.0, 25.0), (1.0, 15.0), (2.0, 30.0)];
    let animator = ChartAnimator::new(initial_data, target_data, EasingFunction::EaseInOut);

    // Render animation frames; progress runs from 0 to 100
    for progress in (0..=100u8).step_by(5) {
        if let Some(frame) = animator.value_at(progress) {
            display
                .clear(Rgb565::BLACK)
                .map_err(|_| ChartError::RenderingError)?;
            chart.draw(&frame, chart.config(), viewport, display)?;
        }
        // wait for your frame timer here (about 16 ms for 60 FPS)
    }

    Ok(())
}
```

### Dashboard Layout Example

```rust,no_run
use embedded_charts::prelude::*;
use embedded_charts::dashboard::SimpleDashboard;

fn create_dashboard_layout<D: DrawTarget<Color = Rgb565>>(display: &mut D) -> ChartResult<()> {
    // 2x2 grid with 4 px spacing, filling a 240x160 display
    let dashboard = SimpleDashboard::new(2, 2, 4);
    let area = Rectangle::new(Point::zero(), Size::new(240, 160));
    let viewports = dashboard.get_all_viewports::<4>(area, 3)?;

    let temperature: LineChart<Rgb565> = LineChart::builder().build()?;
    let humidity: BarChart<Rgb565> = BarChart::builder().build()?;
    let temp_data = data_points![(0.0, 21.0), (1.0, 22.5), (2.0, 22.0)];
    let humidity_data = data_points![(0.0, 40.0), (1.0, 45.0), (2.0, 43.0)];

    // Draw one chart per grid cell
    temperature.draw(&temp_data, temperature.config(), viewports[0], display)?;
    humidity.draw(&humidity_data, humidity.config(), viewports[1], display)?;

    Ok(())
}
```

### Data Aggregation Example

```rust,no_run
use embedded_charts::prelude::*;
use embedded_charts::data::{
    AggregationConfig, AggregationStrategy, DataAggregation, DownsamplingConfig,
};

fn aggregate_large_dataset<D: DrawTarget<Color = Rgb565>>(display: &mut D) -> ChartResult<()> {
    // Large dataset with 1,000 points
    let mut large_data = StaticDataSeries::<Point2D, 1024>::new();
    for i in 0..1000 {
        large_data.push(Point2D::new(i as f32, (i % 50) as f32))?;
    }

    // Downsample to 200 points using LTTB
    let lttb = DownsamplingConfig::new().with_max_points(200);
    let downsampled: StaticDataSeries<Point2D, 256> = large_data.downsample_lttb(&lttb)?;

    // Alternative: statistical aggregation, averaging groups of points
    let stats = AggregationConfig::new()
        .with_strategy(AggregationStrategy::Mean)
        .with_target_points(200);
    let _averaged: StaticDataSeries<Point2D, 256> = large_data.aggregate(&stats)?;

    // Render efficiently with the downsampled data
    let chart: LineChart<Rgb565> = LineChart::builder().build()?;
    let viewport = Rectangle::new(Point::zero(), Size::new(240, 160));
    chart.draw(&downsampled, chart.config(), viewport, display)?;

    Ok(())
}
```

### Embedded System Usage (no_std)

The crate is `no_std` whenever the `std` feature is off, so you do not need the `no_std` feature to build for bare metal. `no_std` is only an alias that enables the `floating-point` (micromath) backend. The error types implement `core::error::Error` without any feature; only `AxisScale::Custom` needs `alloc` (or `std`).

No global allocator is required. With `default-features = false` and the `no_std` feature the crate never references the `alloc` crate, so a bare-metal binary links without `#[global_allocator]` (this was broken in 0.3.0, see [#50](https://github.com/signal-slot/embedded-charts/issues/50)). CI links an allocator-free binary for `thumbv6m-none-eabi` to guard this (see [`tests/no-alloc-link`](https://github.com/signal-slot/embedded-charts/tree/main/tests/no-alloc-link)).

```toml
[dependencies]
embedded-charts = { version = "0.4", default-features = false, features = ["no_std", "line"] }
embedded-graphics = "0.8"
```

```rust,no_run
use embedded_charts::prelude::*;

// Call this from your `#![no_std]` / `#![no_main]` firmware with your own
// display driver (any `DrawTarget<Color = Rgb565>`).
fn draw_sensor_chart<D: DrawTarget<Color = Rgb565>>(
    display: &mut D,
    mut read_temperature_sensor: impl FnMut() -> f32,
) -> ChartResult<()> {
    // Create data series with static allocation
    let mut sensor_data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();

    // Collect sensor readings
    for i in 0..32 {
        let reading = read_temperature_sensor();
        let _ = sensor_data.push(Point2D::new(i as f32, reading));
    }

    // Create minimal chart optimized for small displays
    let chart: LineChart<Rgb565> = LineChart::builder()
        .line_color(Rgb565::GREEN)
        .line_width(1)
        .build()?;

    // Render to 128x64 OLED display
    let viewport = Rectangle::new(Point::zero(), Size::new(128, 64));
    chart.draw(&sensor_data, chart.config(), viewport, display)
}
```

## 📊 Complete Feature Matrix

| Chart Type | Status | Key Features |
|------------|--------|--------------|
| **Line Charts** | ✅ | One series per draw, markers, area filling, smooth animations |
| **Smooth Curve Charts** | ✅ | Cubic spline, Catmull-Rom, Bezier interpolation, configurable tension |
| **Bar Charts** | ✅ | Vertical/horizontal, stacked |
| **Pie Charts** | ✅ | Full circles, custom colors, professional styling |
| **Donut Charts** | ✅ | Percentage-based sizing, helper methods, hollow centre you can draw into |
| **Gauge Charts** | ✅ | Semicircle/full, threshold zones, line or arrow needle |
| **Scatter Charts** | ✅ | Bubble charts, collision handling |
| **Heatmaps** | ✅ | Opt-in `heatmap` feature: grid of cells coloured through a value-to-colour ramp |
| **Box Plots** | ✅ | Opt-in `box-plot` feature: min/quartiles/median/max per category |
| **Error Bars** | ✅ | Opt-in `error-bars` feature: value ± error whiskers to overlay on line/scatter charts |

| System Feature | Status | Description |
|----------------|--------|-------------|
| **Real-time Animation** | ✅ | Smooth transitions, easing functions, streaming data |
| **Ring Buffer Streaming** | ✅ | High-performance circular buffers with chronological ordering |
| **Gradient Fills** | ✅ | Linear/radial gradients, pattern fills, multi-stop support, for shapes drawn with `ChartRenderer` (not a chart option) |
| **Dashboard Layouts** | ✅ | Grid-based composition, flexible positioning, presets |
| **Advanced Scales** | ✅ | Logarithmic and custom transforms you apply to your data (no chart accepts a scale), auto-tick generation |
| **Data Aggregation** | ✅ | LTTB downsampling, statistical aggregation, memory-efficient |
| **Professional Styling** | ✅ | Themes, gradients, patterns |
| **Memory Management** | ✅ | Static allocation, configurable capacity, zero heap (no allocator needed without the `alloc` feature) |
| **no_std Support** | ✅ | Full embedded compatibility, no global allocator required, minimal dependencies |
| **Math Backends** | ✅ | Float (micromath/libm), fixed-point, integer-only, CORDIC; one is active, chosen by precedence |
| **Zoom/Pan & Hit Testing** | ✅ | Opt-in `interaction` feature: input-device-independent viewport zoom/pan and nearest-point lookup |
| **Display Compatibility** | ✅ | OLED, TFT, E-Paper, custom displays |

## 🛠️ Configuration Guide

### Feature Flags

Configure the library precisely for your needs:

```toml
[dependencies.embedded-charts]
version = "0.4"
default-features = false
features = [
    # Target environment
    "std",                    # or "no_std" for embedded (no allocator needed)
    
    # Chart types (pick what you need)
    "line",                   # Line charts
    "bar",                    # Bar charts  
    "pie",                    # Pie and donut charts
    "scatter",                # Scatter and bubble charts
    "gauge",                  # Gauge and dial charts
    # "heatmap",              # Heatmap: grid of cells coloured through a value-to-colour ramp
    # "box-plot",             # Box plot: min/quartiles/median/max per category
    # "error-bars",           # Error bars: value +/- error whiskers, overlay on line/scatter
    # "interaction",          # Viewport zoom/pan and nearest-point hit testing
    
    # Math backend (see "Math backend selection" below)
    "floating-point",         # Full floating-point via micromath (recommended)
    # "libm-math",            # Floating-point via libm
    # "fixed-point",          # Fixed-point arithmetic
    # "cordic-math",          # CORDIC trigonometry
    # "integer-math",         # Integer-only (most constrained)
    
    # Enhanced features
    "animations",             # Real-time animations
    "color-support",          # Professional color palettes
    "smooth-curves",          # Only turns on "floating-point" (overrides other backends); curve charts come with "line"
]
```

#### Math backend selection

Several backend features may be enabled at once (Cargo unifies features), but exactly one is active, chosen by precedence:

`floating-point` > `libm-math` > `fixed-point` > `cordic-math` > `integer-math`

The default features are `std` and `basic-charts`. `std` and `no_std` both enable `floating-point`, so they win over every other backend. `anti-aliasing`, `smooth-curves` and `capture` (through `std`) enable it too. To use another backend, set `default-features = false`, enable the chart features you need, and do not enable `std`, `no_std`, `anti-aliasing`, `smooth-curves` or `capture`:

```toml
embedded-charts = { version = "0.4", default-features = false, features = ["line", "integer-math"] }
```

For an FPU-less MCU (for example Cortex-M0+ or M33 without FPU), use a non-float backend and leave out every feature that enables `floating-point` (listed above). The crate is `no_std` whenever `std` is off, and every backend builds for bare-metal targets such as `thumbv6m-none-eabi`:

```toml
[dependencies]
embedded-charts = { version = "0.4", default-features = false, features = ["basic-charts", "fixed-point"] }
```

#### The `alloc` feature

`alloc` is optional and is enabled by `std`. It is needed only for heap-only APIs, namely custom scale transforms (`AxisScale::Custom` with a boxed `ScaleTransform`). Without it the crate never touches the `alloc` crate, so no global allocator is needed.

#### All features

| Group | Features |
|-------|----------|
| Defaults | `default = ["std", "basic-charts"]` |
| Environment | `std` (implies `alloc`, `floating-point`, `animations`), `no_std` (alias for `floating-point`), `alloc` (optional, heap-only APIs) |
| Chart types | `line`, `bar`, `pie` (implies `donut`), `donut` (needs `pie`; enables no chart alone), `scatter`, `gauge`, `custom` (placeholder, draws nothing), `heatmap`, `box-plot`, `error-bars`, `interaction`, `stacked-bars`, `stacked-lines` |
| Chart bundles | `basic-charts` = `line`, `bar`, `pie`; `advanced-charts` = `scatter`, `gauge`, `custom`, `stacked-charts`, `line`; `stacked-charts` = `stacked-bars`, `stacked-lines` |
| Math backends | `floating-point` (micromath), `libm-math`, `fixed-point`, `cordic-math`, `integer-math` |
| Rendering | `color-support` (enables `basic-charts`), `animations`, `anti-aliasing` (implies `floating-point`), `smooth-curves` (implies `floating-point`, which takes precedence over the other math backends; adds no curve code, curve charts come with `line`), `capture` (implies `std`; used by the examples only) |
| Memory | `static-only`, `minimal-memory` (implies `static-only`); no effect on the library |

`heatmap`, `box-plot`, `error-bars`, `interaction`, `custom`, `scatter` and `gauge` are opt-in and not part of the default features. `stacked-bars` and `stacked-lines` can each be used on their own, without `stacked-charts`.

### Memory Configuration Examples

```rust
use embedded_charts::prelude::*;

// Ultra-constrained: 32 data points, minimal features
type SmallSeries = StaticDataSeries<Point2D, 32>;

// Standard embedded: 256 data points
type StandardSeries = StaticDataSeries<Point2D, 256>;

// High-capacity: 1024 data points for data logging
type LargeSeries = StaticDataSeries<Point2D, 1024>;
```

Of these, charts take only the 256-point series (the gauge takes a 1-point series). The 32- and 1024-point series are for data processing only.

## 🎯 Use Cases & Examples

### 📊 IoT Sensor Monitoring
Perfect for displaying sensor data on embedded displays:
- Temperature/humidity tracking
- Environmental monitoring stations  
- Industrial sensor networks
- Smart home dashboards

### 🏭 Industrial HMI
Human-Machine Interface applications:
- Real-time process monitoring
- Equipment status dashboards
- Production line analytics
- Quality control charts

### 🏥 Medical Devices
Medical and health monitoring:
- Vital sign displays
- Patient monitoring systems
- Diagnostic equipment interfaces
- Portable health devices

### 🚗 Automotive Displays
Vehicle dashboard and infotainment:
- Vehicle dashboards
- Performance monitoring
- Navigation route display
- Vehicle diagnostics


## 🔬 Advanced Examples

### Real-time Data Streaming

```rust,no_run
use embedded_charts::prelude::*;
use embedded_charts::data::SlidingWindowSeries;

fn streaming_dashboard<D: DrawTarget<Color = Rgb565>>(display: &mut D) -> ChartResult<()> {
    // Sliding window for continuous data: old points drop out automatically
    let mut stream = SlidingWindowSeries::<Point2D, 100>::new();

    let chart: LineChart<Rgb565> = LineChart::builder()
        .line_color(Rgb565::CSS_LIME_GREEN)
        .line_width(2)
        .fill_area(Rgb565::new(0, 8, 0))
        .build()?;
    let viewport = Rectangle::new(Point::zero(), Size::new(240, 160));

    // Simulation loop
    for i in 0..1000 {
        // Add new data point
        let timestamp = i as f32 * 0.1;
        let value = 50.0 + (i % 40) as f32;
        stream.push(Point2D::new(timestamp, value));

        // Copy the window (oldest first) into a series the chart can draw
        let mut frame = StaticDataSeries::<Point2D, 256>::new();
        for point in stream.iter_chronological() {
            frame.push(point)?;
        }
        display
            .clear(Rgb565::BLACK)
            .map_err(|_| ChartError::RenderingError)?;
        chart.draw(&frame, chart.config(), viewport, display)?;

        // Wait for your timer here, e.g. 100 ms between samples
    }

    Ok(())
}
```

### Multi-Chart Dashboard

```rust,no_run
use embedded_charts::prelude::*;

fn create_multi_chart_dashboard<D: DrawTarget<Color = Rgb565>>(display: &mut D) -> ChartResult<()> {
    // Divide a 480x320 display into quadrants
    let chart_size = Size::new(240, 160);
    let viewports = [
        Rectangle::new(Point::new(0, 0), chart_size),     // Top-left
        Rectangle::new(Point::new(240, 0), chart_size),   // Top-right
        Rectangle::new(Point::new(0, 160), chart_size),   // Bottom-left
    ];

    // Create different chart types
    let line_chart: LineChart<Rgb565> = LineChart::builder().build()?;
    let bar_chart: BarChart<Rgb565> = BarChart::builder().build()?;
    let pie_chart: PieChart<Rgb565> = PieChart::builder().radius(60).build()?;

    let temp_data = data_points![(0.0, 21.0), (1.0, 22.5), (2.0, 22.0)];
    let usage_data = data_points![(0.0, 40.0), (1.0, 65.0), (2.0, 30.0)];
    let dist_data = data_points![(0.0, 50.0), (1.0, 30.0), (2.0, 20.0)];

    line_chart.draw(&temp_data, line_chart.config(), viewports[0], display)?;
    bar_chart.draw(&usage_data, bar_chart.config(), viewports[1], display)?;
    pie_chart.draw(&dist_data, pie_chart.config(), viewports[2], display)?;

    Ok(())
}
```

### Custom Styling and Themes

```rust,no_run
use embedded_charts::prelude::*;

fn themed_charts() -> ChartResult<()> {
    // Built-in dark theme for OLED displays
    let dark_theme = Theme::<Rgb565>::dark();

    // Or build your own, e.g. a professional theme for TFT displays
    let professional_theme = Theme::new(
        Rgb565::WHITE,
        Rgb565::CSS_STEEL_BLUE,
        Rgb565::CSS_CRIMSON,
        Rgb565::BLACK,
        Rgb565::new(20, 20, 20),
    );

    // Apply a theme to a chart
    let _dark_chart: LineChart<Rgb565> = LineChart::builder()
        .line_color(dark_theme.primary)
        .background_color(dark_theme.background)
        .line_width(2)
        .build()?;
    let _light_chart: LineChart<Rgb565> = LineChart::builder()
        .line_color(professional_theme.primary)
        .background_color(professional_theme.background)
        .build()?;

    Ok(())
}
```

## 🛡️ Error Handling & Debugging

The library provides comprehensive error handling:

```rust
use embedded_charts::error::DataError;
use embedded_charts::prelude::*;
use embedded_graphics::pixelcolor::Rgb565;

fn create_chart() -> ChartResult<LineChart<Rgb565>> {
    LineChart::builder().build()
}

fn robust_chart_creation() {
    match create_chart() {
        Ok(_) => {
            // Chart created successfully
            println!("Chart ready for rendering");
        }
        Err(ChartError::InsufficientData) => {
            println!("Need more data points to render chart");
        }
        Err(ChartError::DataError(DataError::BufferFull)) => {
            println!("Data series capacity exceeded");
        }
        Err(ChartError::InvalidConfiguration) => {
            println!("Chart configuration invalid");
        }
        Err(ChartError::RenderingError) => {
            println!("Display rendering failed");
        }
        Err(e) => {
            println!("Unexpected error: {:?}", e);
        }
    }
}
```

## 🚀 Performance & Optimization

### Memory Usage Guidelines

| Data series | Size on `thumbv6m-none-eabi` | Use |
|--------------|--------------:|----------|
| `StaticDataSeries<Point2D, 32>` | 300 bytes | Data processing |
| `StaticDataSeries<Point2D, 256>` | 2092 bytes | Charts and data processing |
| `StaticDataSeries<Point2D, 1024>` | 8236 bytes | Data processing |

These are `size_of` values of the series alone. They do not include the chart, the stack, a framebuffer or your program. For the stack, see the [stack guide](https://github.com/signal-slot/embedded-charts/blob/main/docs/STACK_GUIDE.md).

### Link-time size on bare-metal targets

These are **link-time sizes** per target, opt-level and feature set, read from the linked ELF of each `examples/boards/*/` crate (no allocator, `default-features = false`). They are **not on-board measurements**: nothing here was flashed or run on a device.

- flash = `.text` + `.rodata`; static RAM = `.data` + `.bss`. `.vector_table` and `.boot2` are listed separately and not counted in flash.
- Static RAM does not include stack or heap use at runtime.
- On-board runtime RAM, stack depth and frame timings for the `examples/boards` crates are still open: no board was available to this project's automation.
- The maintainer's separate on-board measurements on other boards are in [hardware/README.md](https://github.com/signal-slot/embedded-charts/blob/main/hardware/README.md).
- Regenerate the table with `scripts/board_sizes.sh`. It needs `jq` and a size tool, for example `llvm-size` from `rustup component add llvm-tools`. Run at commit `98d5b42` with `rustc 1.101.0 (4fe83d837 2026-12-22)`.

| example | target | opt-level | lto | embedded-charts features | flash (.text+.rodata) bytes | static RAM (.data+.bss) bytes | excluded (.vector_table+.boot2) bytes |
|---|---|---|---|---|---:|---:|---:|
| rp2040-st7789 | thumbv6m-none-eabi | s | true | no_std,line,bar,pie | 15776 | 4 | 448 |
| stm32f4-ssd1306 | thumbv7em-none-eabihf | s | true | no_std,line,bar,pie | 22824 | 4 | 408 |

### Performance Optimization Tips

1. **Choose appropriate math backend**:
   - `floating-point` (default, micromath) or `libm-math`: `f32` maths
   - `fixed-point`: `I16F16` numbers, limited range
   - `integer-math`: `i32` scaled by 1000, limited range; chart data stays `f32`
   - `cordic-math`: CORDIC trigonometry
   - If several are enabled, the highest-precedence one wins (see "Math backend selection")

2. **Optimize data series size**:
   - Charts always take a 256-point series (the gauge a 1-point one); size other series to your data
   - Consider sliding windows for continuous data

3. **Minimize feature flags**:
   - Only enable chart types you actually use
   - Disable animations on slow displays

## 📚 Documentation & Resources

- 📖 [API Documentation](https://docs.rs/embedded-charts) - Complete API reference
- 🎯 [Examples Collection](https://github.com/signal-slot/embedded-charts/tree/main/examples) - 20+ working examples
- 🔄 [Changelog](https://github.com/signal-slot/embedded-charts/blob/main/docs/CHANGELOG.md) - Version history and updates
- 🤝 [Contributing Guide](https://github.com/signal-slot/embedded-charts/blob/main/docs/CONTRIBUTING.md) - How to contribute
- 🛡️ [Robustness inventory](https://github.com/signal-slot/embedded-charts/blob/main/docs/ROBUSTNESS.md) - Entry points, adversarial inputs and how they are tested

### Example Categories
- **Basic Charts**: Simple chart creation and styling
- **Multi-series**: Several series drawn one at a time, with legends and animations
- **Real-time**: Streaming data and live updates
- **Embedded**: no_std examples for constrained systems

## 🤝 Contributing

We welcome contributions! The library is actively maintained with:

- ✅ **Test suite**: 87.6 % line coverage (`cargo llvm-cov --all-features`, doctests not counted; measured 2026-12-22 at commit `d47c9e2`)
- ✅ **CI/CD pipeline**: the `Gate` workflow runs fmt, clippy, tests, MSRV, bare-metal builds and the sweeps below on every pull request and push to `main`; the `Nightly` workflow runs the examples, the math backends with `basic-charts` and `advanced-charts` and the other longer checks (see [docs/CI.md](https://github.com/signal-slot/embedded-charts/blob/main/docs/CI.md)). CI does not test each chart with each math backend: `scripts/feature_sweep.sh --quick` (run by `Nightly`, not on pull requests) takes each feature alone, and each chart feature except `pie` with only one of `libm-math`, `fixed-point`, `integer-math` or `cordic-math`, in turn; it runs clippy and tests on the host and clippy for two thumb targets. The `Gate` workflow also runs `feature_pairs.sh --quick`, `no_alloc_check.sh`, `msrv_sweep.sh --quick`, `rustdoc_sweep.sh --quick`, `target_sweep.sh --quick` (no backend beside the chart features) and `hardware_check.sh`. `scripts/check_sweep_coverage.sh` fails the run when a feature or a math backend in `Cargo.toml` is missing from the sweep. `backend_combos.sh` runs weekly. See the [Contributing Guide](https://github.com/signal-slot/embedded-charts/blob/main/docs/CONTRIBUTING.md#feature-combinations) to run them locally
- ✅ **Documentation examples** with visual verification
- ✅ **Performance benchmarks** for embedded targets

To contribute:
1. Check existing [issues](https://github.com/signal-slot/embedded-charts/issues)
2. Read the [Contributing Guide](https://github.com/signal-slot/embedded-charts/blob/main/docs/CONTRIBUTING.md)
3. Submit a pull request with tests and documentation

## 🏆 Project Status

This library is **production-ready** and actively used in:
- Industrial IoT devices
- Medical monitoring equipment  
- Automotive dashboard systems
- Smart home controllers

### Stability Guarantees
- **API Stability**: Semantic versioning with clear upgrade paths
- **Memory Safety**: No unsafe code, comprehensive testing
- **Performance**: Optimized for resource-constrained environments
- **Compatibility**: Maintained compatibility with embedded-graphics ecosystem
- **Policies**: MSRV and public-dependency policy in [docs/POLICY.md](https://github.com/signal-slot/embedded-charts/blob/main/docs/POLICY.md)

## 📄 License

This project is dual-licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](https://github.com/signal-slot/embedded-charts/blob/main/LICENSE-APACHE) or [apache.org/licenses/LICENSE-2.0](http://www.apache.org/licenses/LICENSE-2.0))
- MIT License ([LICENSE-MIT](https://github.com/signal-slot/embedded-charts/blob/main/LICENSE-MIT) or [opensource.org/licenses/MIT](http://opensource.org/licenses/MIT))

at your option.

## 🙏 Acknowledgments

- Built on the excellent [embedded-graphics](https://github.com/embedded-graphics/embedded-graphics) foundation
- Inspired by the embedded Rust community's needs for high-quality visualization
- Special thanks to all contributors, testers, and early adopters

---

<div align="center">
  <b>Ready to create beautiful charts in your embedded project?</b><br>
  <a href="https://docs.rs/embedded-charts">📖 Read the Docs</a> |
  <a href="https://github.com/signal-slot/embedded-charts/tree/main/examples">🎯 Try Examples</a> |
  <a href="https://github.com/signal-slot/embedded-charts/issues">💬 Get Help</a>
</div>