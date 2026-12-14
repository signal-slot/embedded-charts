# Embedded Charts Examples

Comprehensive examples demonstrating the capabilities of the embedded-charts crate. The `examples/` directory contains a curated set of examples demonstrating the capabilities of the embedded-charts library. The simulator examples use the common window system abstraction in `examples/common/` for consistent behavior and easy maintenance.

## Overview

This guide covers a selection of the examples. Every example, with the features it needs, is declared as an `[[example]]` entry (`name`, `path`, `required-features`) in `Cargo.toml`. Each example demonstrates complete functionality.

## Table of Contents

- [Categories](#categories)
- [Running Examples](#running-examples)
- [Visual Assets](#visual-assets)
- [Basic Examples](#basic-examples)
- [Chart Types](#chart-types)
- [Styling Examples](#styling-examples)
- [Real-time Examples](#real-time-examples)
- [Embedded Examples](#embedded-examples)
- [Advanced Examples](#advanced-examples)
- [Tips and Best Practices](#tips-and-best-practices)

## Categories

### 📊 Basic Examples (`basic/`)

Core chart types and fundamental features. These examples are perfect for learning and demonstrating chart capabilities.

**Requirements:** `std` feature, plus the chart's own feature where it is not a default one: `scatter` (scatter and bubble), `gauge`, `stacked-charts` (see [Running Examples](#running-examples))

#### Chart Types
- **`line_chart.rs`** - Basic line chart with temperature data and markers
- **`bar_chart.rs`** - Colorful bar chart with sales data and professional styling
- **`pie_chart.rs`** - Market share pie chart with segments and legends
- **`scatter_chart.rs`** - Point plotting with clustering and collision detection
- **`bubble_chart.rs`** - Multi-dimensional data visualization with size encoding
- **`gauge_chart.rs`** - Circular gauge for metrics and KPI display
- **`stacked_bar_chart.rs`** - Multi-segment revenue visualization (with animation support)
- **`stacked_line_chart.rs`** - Stacked area charts for composition analysis (with animation support)

#### System Components
- **`axis_demo.rs`** - Comprehensive axis system with grids and tick marks
- **`legend_demo.rs`** - Legend functionality and positioning options
- **`theme_showcase.rs`** - Professional themes and color palettes
- **`temperature_monitor.rs`** - Real-world monitoring dashboard

#### Animation & Data Management
- **`data_transition_demo.rs`** - Smooth data transitions with configurable easing
- **`streaming_animation_demo.rs`** - Real-time streaming with smooth updates
- **`time_provider_demo.rs`** - Time management for animations and real-time data
- **`production_ready_demo.rs`** - Auto-cycling showcase of all features

### 🎮 Interactive Examples (`interactive/`)

Advanced examples with real-time updates, animations, and complex interactions.

**Requirements:** `std` feature, plus `scatter` for `interactive_scatter_demo` and `gauge` for `real_time_dashboard`

- **`interactive_scatter_demo.rs`** - Interactive scatter plot with real-time updates
- **`multi_series_chart.rs`** - Multiple data series on single charts
- **`multi_series_dashboard.rs`** - Multi-chart dashboard layouts
- **`real_time_dashboard.rs`** - Real-time IoT sensor simulation with 2x2 grid
- **`unified_streaming_demo.rs`** - Unified streaming architecture with multiple animated charts

### 🔧 Common Utilities (`common/`)

Shared abstractions and utilities used by the simulator examples:

- **`window.rs`** - Window management, event handling and the `window::run` render loop
- **`mod.rs`** - Essential data generation, configurations, and utility functions
- **`capture.rs`** - Screenshot and GIF capture utilities for documentation

**Key utilities available:**
- Data generation: `sine_wave`, `cosine_wave`, `linear_data`, `exponential_data`, `temperature_data`, `system_metrics`
- Chart configurations: `professional_line_chart`, `standard_colors`, `professional_colors`
- Layout helpers: `draw_chart_with_auto_legend`
- Utilities: `print_series_info`, `format_point`, `print_feature_requirement`

## 🎨 Visual Assets

Examples that render through `window::run` save a screenshot (or a GIF for animated ones) when run with the `capture` feature:

```bash
# Generate screenshot while running example
cargo run --example line_chart --features std,capture

# Generate all documentation assets
./scripts/generate_assets.sh
```

Generated assets are saved to the `docs/assets/` directory, named after the window title:
- `theme_showcase_-_all_themes.png` - Complete theme collection
- `line_chart_example.png` - Line chart demonstration
- `bar_chart_example.png` - Bar chart demonstration
- `pie_chart_example.png` - Pie chart demonstration
- `scatter_chart_demo_*.gif` - Scatter plot with clustering
- `basic_gauge_chart.png` - Gauge chart demonstration
- `production_ready_demo_*.gif` - Production dashboard

## Running Examples

### Basic Chart Examples
```bash
# Core chart types
cargo run --example line_chart --features std
cargo run --example bar_chart --features std
cargo run --example pie_chart --features std
cargo run --example scatter_chart --features "std scatter"
cargo run --example bubble_chart --features std,scatter
cargo run --example gauge_chart --features std,gauge

# Stacked charts (animated: `std` enables `animations`)
cargo run --example stacked_bar_chart --features std,stacked-charts
cargo run --example stacked_line_chart --features std,stacked-charts
```

### System Components
```bash
# Axes and legends
cargo run --example axis_demo --features std
cargo run --example legend_demo --features std
cargo run --example theme_showcase --features std

# Monitoring and dashboards
cargo run --example temperature_monitor --features std
cargo run --example production_ready_demo --features std
```

### Animation Examples
```bash
# Animation system
cargo run --example data_transition_demo --features std,animations
cargo run --example streaming_animation_demo --features std,animations
cargo run --example time_provider_demo --features std,animations
```

### Interactive Examples
```bash
# Interactive and real-time
cargo run --example interactive_scatter_demo --features std,scatter
cargo run --example multi_series_chart --features std
cargo run --example multi_series_dashboard --features std
cargo run --example real_time_dashboard --features std,gauge
cargo run --example unified_streaming_demo --features std,animations
```

## Features Demonstrated

### Chart Types
- **Line Charts** - Basic lines, multi-series, markers, area filling
- **Bar Charts** - Single and stacked bars with automatic spacing
- **Pie Charts** - Segmented circles with professional colors
- **Scatter Plots** - Point plotting with clustering and collision detection
- **Bubble Charts** - Multi-dimensional data with size encoding
- **Gauge Charts** - Circular metrics and KPI displays
- **Stacked Charts** - Multi-layer data visualization

### Advanced Features
- **Animation System** - Smooth transitions, easing functions, real-time updates
- **Streaming Data** - Real-time data processing and visualization
- **Interactive Elements** - User interaction and dynamic updates
- **Professional Styling** - Themes, color palettes, typography
- **Legend System** - Multiple positioning and styling options
- **Grid & Axes** - Professional grids with automatic spacing and labeling

### Technical Capabilities
- **Memory Management** - Efficient static allocation patterns
- **Error Handling** - Comprehensive error management
- **Performance** - Optimized rendering and data processing

## Example Structure

Each example follows this consistent pattern:

```rust
use embedded_charts::prelude::*;

#[path = "../common/mod.rs"]
mod common;

use common::{window, WindowConfig};

#[cfg(feature = "std")]
fn main() -> ChartResult<()> {
    window::run(
        WindowConfig::new("Window Title"),
        move |display, viewport, _elapsed| {
            // Chart rendering code here
            Ok(())
        },
    )
}

#[cfg(not(feature = "std"))]
fn main() {
    common::utils::print_feature_requirement("std", "basic");
}
```

## Quality Standards

All examples in this curated set meet these standards:

✅ **Complete Functionality** - No placeholder code or TODO comments
✅ **Visual Output** - All examples produce actual visual results
✅ **Project Standards** - Follow consistent patterns and best practices
✅ **Build Successfully** - `cargo build --examples --all-features` builds every example (plain `cargo build --examples` skips those whose `required-features` are not enabled)
✅ **Educational Value** - Clear demonstration of specific features
✅ **Professional Quality** - Production-ready code and styling
✅ **Clean Code** - Unused imports and dead code removed
✅ **Consistent Patterns** - Standardized error handling and import structure

## Getting Started

1. **Start with basic chart types** - Learn fundamental concepts
2. **Explore system components** - Understand axes, legends, and themes
3. **Try animation examples** - See dynamic capabilities
4. **Examine interactive examples** - Learn real-time patterns
5. **Build your own** - Use the common system for consistency

## Animation Support

Several examples have both static and animated code paths, chosen by the `animations` feature. The simulator examples need `std`, and `std` enables `animations`, so they always run in the animated mode:

- **`stacked_bar_chart.rs`** - Smooth transitions between data sets
- **`stacked_line_chart.rs`** - Area morphing between data sets
- The animation examples list `animations` in their `required-features`; `std` already provides it

## Basic Examples

The snippets below take the display as a parameter: any embedded-graphics `DrawTarget` works (a `SimulatorDisplay` on the desktop, a display driver on hardware).

### Simple Line Chart

```rust
use embedded_charts::prelude::*;
use embedded_charts::chart_config;

fn simple_line_chart<D>(display: &mut D) -> ChartResult<()>
where
    D: DrawTarget<Color = Rgb565>,
{
    // Create sample data
    let data = data_points![
        (0.0, 10.0),
        (1.0, 20.0),
        (2.0, 15.0),
        (3.0, 25.0),
        (4.0, 18.0),
    ];

    // Build chart
    let chart = LineChart::builder()
        .line_color(Rgb565::BLUE)
        .line_width(2)
        .build()?;

    // Configure
    let config = chart_config! {
        title: "Simple Line Chart",
        background: Rgb565::WHITE,
        margins: Margins::all(10),
    };

    // Render to any embedded-graphics DrawTarget
    let viewport = Rectangle::new(Point::zero(), Size::new(320, 240));
    chart.draw(&data, &config, viewport, display)?;

    Ok(())
}
```

### Basic Bar Chart

```rust
use embedded_charts::prelude::*;
use embedded_charts::chart_config;

fn basic_bar_chart<D>(display: &mut D) -> ChartResult<()>
where
    D: DrawTarget<Color = Rgb565>,
{
    // Create data for monthly sales
    let sales_data = data_points![
        (1.0, 1200.0),  // January
        (2.0, 1500.0),  // February
        (3.0, 1100.0),  // March
        (4.0, 1800.0),  // April
        (5.0, 2100.0),  // May
        (6.0, 1900.0),  // June
    ];

    // Build bar chart
    let chart = BarChart::builder()
        .orientation(BarOrientation::Vertical)
        .bar_width(BarWidth::Fixed(30))
        .colors(&[Rgb565::GREEN])
        .spacing(10)
        .build()?;

    let config = chart_config! {
        title: "Monthly Sales",
        background: Rgb565::WHITE,
        margins: Margins::all(10),
        grid: true,
    };

    let viewport = Rectangle::new(Point::zero(), Size::new(400, 300));
    chart.draw(&sales_data, &config, viewport, display)?;

    Ok(())
}
```

### Simple Pie Chart

```rust
use embedded_charts::prelude::*;
use embedded_charts::chart_config;

fn simple_pie_chart<D>(display: &mut D) -> ChartResult<()>
where
    D: DrawTarget<Color = Rgb565>,
{
    // Market share data
    let market_data = data_points![
        (1.0, 35.0),  // Product A
        (2.0, 25.0),  // Product B
        (3.0, 20.0),  // Product C
        (4.0, 15.0),  // Product D
        (5.0, 5.0),   // Others
    ];

    let chart = PieChart::builder()
        .radius(120)
        .colors(&[
            Rgb565::BLUE,
            Rgb565::RED,
            Rgb565::GREEN,
            Rgb565::YELLOW,
            Rgb565::CYAN,
        ])
        .start_angle(0.0)
        .build()?;

    let config = chart_config! {
        title: "Market Share",
        background: Rgb565::WHITE,
        margins: Margins::all(10),
    };

    let viewport = Rectangle::new(Point::zero(), Size::new(300, 300));
    chart.draw(&market_data, &config, viewport, display)?;

    Ok(())
}
```

## Chart Types

### Multi-Series Line Chart

```rust
use embedded_charts::prelude::*;
use embedded_charts::chart_config;
use embedded_charts::axes::presets;
use embedded_charts::legend::{
    LegendBuilder, LegendOrientation, LegendPosition, LegendRenderer, StandardLegendBuilder,
    StandardLegendRenderer,
};

fn multi_series_chart<D>(display: &mut D) -> ChartResult<()>
where
    D: DrawTarget<Color = Rgb565>,
{
    // Temperature and humidity data
    let temp_data = data_points![
        (0.0, 22.5), (1.0, 23.1), (2.0, 24.2), (3.0, 23.8),
        (4.0, 25.1), (5.0, 24.7), (6.0, 23.9), (7.0, 22.8),
    ];

    let humidity_data = data_points![
        (0.0, 65.0), (1.0, 68.0), (2.0, 72.0), (3.0, 70.0),
        (4.0, 75.0), (5.0, 73.0), (6.0, 69.0), (7.0, 66.0),
    ];

    // One chart per series. Both share the same axis ranges, so they
    // overlay on the same scale in the same viewport.
    let series_chart = |color: Rgb565| -> ChartResult<LineChart<Rgb565>> {
        LineChart::builder()
            .line_color(color)
            .line_width(2)
            .with_x_axis(presets::x_axis_bottom(0.0, 7.0).build()?)
            .with_y_axis(presets::y_axis_left(0.0, 100.0).build()?)
            .build()
    };
    let temp_chart = series_chart(Rgb565::RED)?;
    let humidity_chart = series_chart(Rgb565::BLUE)?;

    // Legends live in `embedded_charts::legend`
    let legend = StandardLegendBuilder::new()
        .position(LegendPosition::TopRight)
        .orientation(LegendOrientation::Vertical)
        .add_line_entry("Temperature (°C)", Rgb565::RED)?
        .add_line_entry("Humidity (%)", Rgb565::BLUE)?
        .build()?;

    let config = chart_config! {
        title: "Environmental Monitoring",
        background: Rgb565::WHITE,
        margins: Margins::all(10),
        grid: true,
    };

    let viewport = Rectangle::new(Point::zero(), Size::new(480, 320));
    temp_chart.draw(&temp_data, &config, viewport, display)?;
    humidity_chart.draw(&humidity_data, &config, viewport, display)?;

    let legend_area = Rectangle::new(Point::new(360, 10), Size::new(110, 40));
    StandardLegendRenderer::new().render(&legend, legend_area, display)?;

    Ok(())
}
```

### Gauge Chart with Threshold Zones

```rust
use embedded_charts::prelude::*;
use embedded_charts::chart_config;

fn gauge_with_thresholds<D>(display: &mut D) -> ChartResult<()>
where
    D: DrawTarget<Color = Rgb565>,
{
    // Current temperature reading
    let current_temp = 75.0;

    let chart = GaugeChart::builder()
        .gauge_type(GaugeType::Semicircle)
        .value_range(0.0, 100.0)
        // Green zone (safe)
        .add_threshold_zone(0.0, 60.0, Rgb565::GREEN)
        // Yellow zone (warning)
        .add_threshold_zone(60.0, 80.0, Rgb565::YELLOW)
        // Red zone (critical)
        .add_threshold_zone(80.0, 100.0, Rgb565::RED)
        // shape, color, length (fraction of the radius), width
        .needle_style(NeedleShape::Arrow, Rgb565::BLACK, 0.8, 3)
        .build()?;

    // Single-point data for the current value (a gauge takes a series of capacity 1)
    let mut gauge_data = StaticDataSeries::<Point2D, 1>::new();
    gauge_data.push(Point2D::new(0.0, current_temp))?;

    let config = chart_config! {
        title: "Temperature Monitor",
        background: Rgb565::WHITE,
        margins: Margins::all(10),
    };

    let viewport = Rectangle::new(Point::zero(), Size::new(300, 200));
    chart.draw(&gauge_data, &config, viewport, display)?;

    Ok(())
}
```

### Scatter Plot with Clustering

```rust
use embedded_charts::prelude::*;
use embedded_charts::chart_config;
use embedded_charts::chart::scatter::{CollisionSettings, CollisionStrategy};

fn scatter_plot_clustering<D>(display: &mut D) -> ChartResult<()>
where
    D: DrawTarget<Color = Rgb565>,
{
    // Generate sample data with clusters
    let mut data = StaticDataSeries::<Point2D, 256>::new();

    // Cluster 1 (bottom-left)
    for i in 0..20 {
        let x = 10.0 + (i as f32) * 0.5 + random_offset(i);
        let y = 15.0 + (i as f32) * 0.3 + random_offset(i + 7);
        data.push(Point2D::new(x, y))?;
    }

    // Cluster 2 (top-right)
    for i in 0..20 {
        let x = 40.0 + (i as f32) * 0.4 + random_offset(i + 3);
        let y = 35.0 + (i as f32) * 0.2 + random_offset(i + 11);
        data.push(Point2D::new(x, y))?;
    }

    let chart = ScatterChart::builder()
        .point_shape(PointShape::Circle)
        .point_size(6)
        .point_color(Rgb565::BLUE)
        .with_collision_detection(CollisionSettings {
            enabled: true,
            min_distance: 4,
            strategy: CollisionStrategy::Offset,
        })
        .build()?;

    let config = chart_config! {
        title: "Data Clustering Analysis",
        background: Rgb565::WHITE,
        margins: Margins::all(10),
        grid: true,
    };

    let viewport = Rectangle::new(Point::zero(), Size::new(400, 300));
    chart.draw(&data, &config, viewport, display)?;

    Ok(())
}

fn random_offset(seed: u32) -> f32 {
    // Simple deterministic jitter for the demo
    ((seed * 37) % 100) as f32 / 100.0 - 0.5
}
```

## Styling Examples

### Professional Theme

```rust
use embedded_charts::prelude::*;
use embedded_charts::chart_config;
use embedded_charts::grid::GridSystem;

fn professional_styled_chart<D>(display: &mut D) -> ChartResult<()>
where
    D: DrawTarget<Color = Rgb565>,
{
    let data = data_points![
        (0.0, 100.0), (1.0, 120.0), (2.0, 115.0), (3.0, 135.0),
        (4.0, 140.0), (5.0, 125.0), (6.0, 150.0), (7.0, 145.0),
    ];

    // Use professional styling
    let chart = LineChart::builder()
        .line_color(Rgb565::CSS_STEEL_BLUE)
        .line_width(2)
        .with_markers(MarkerStyle {
            shape: MarkerShape::Circle,
            size: 8,
            color: Rgb565::WHITE,
            visible: true,
        })
        .fill_area(Rgb565::new(70 >> 3, 130 >> 2, 180 >> 3)) // Light steel blue fill
        .with_grid(GridSystem::builder()
            .horizontal_linear(GridSpacing::DataUnits(20.0))
            .vertical_linear(GridSpacing::DataUnits(1.0))
            .professional()
            .build())
        .build()?;

    let config = chart_config! {
        title: "Quarterly Revenue Growth",
        background: Rgb565::WHITE,
        margins: Margins::all(10),
        grid: true,
    };

    let viewport = Rectangle::new(Point::zero(), Size::new(500, 350));
    chart.draw(&data, &config, viewport, display)?;

    Ok(())
}
```

### Dark Theme for OLED

```rust
use embedded_charts::prelude::*;
use embedded_charts::chart_config;

fn dark_theme_chart<D>(display: &mut D) -> ChartResult<()>
where
    D: DrawTarget<Color = Rgb565>,
{
    let data = data_points![
        (0.0, 45.0), (1.0, 52.0), (2.0, 48.0), (3.0, 55.0),
        (4.0, 60.0), (5.0, 58.0), (6.0, 62.0), (7.0, 65.0),
    ];

    // Take the colors from the dark theme
    let theme = Theme::<Rgb565>::dark();

    let chart = LineChart::builder()
        .line_color(theme.primary)
        .line_width(3)
        .with_markers(MarkerStyle {
            shape: MarkerShape::Circle,
            size: 6,
            color: theme.accent,
            visible: true,
        })
        .fill_area(Rgb565::new(0, 15, 15)) // Dark cyan fill
        .build()?;

    let config = chart_config! {
        title: "OLED Optimized Chart",
        background: theme.background,
        margins: Margins::all(10),
        grid: true,
    };

    let viewport = Rectangle::new(Point::zero(), Size::new(320, 240));
    chart.draw(&data, &config, viewport, display)?;

    Ok(())
}
```

### Custom Color Palette

```rust
use embedded_charts::prelude::*;
use embedded_charts::chart_config;
use embedded_charts::legend::{
    LegendBuilder, LegendOrientation, LegendPosition, LegendRenderer, StandardLegendBuilder,
    StandardLegendRenderer,
};

fn custom_palette_chart<D>(display: &mut D) -> ChartResult<()>
where
    D: DrawTarget<Color = Rgb565>,
{
    // Create custom color palette (capacity 4)
    let mut custom_palette: ColorPalette<Rgb565, 4> = ColorPalette::new();
    custom_palette.add_color(Rgb565::new(31, 20, 0))?;  // Orange
    custom_palette.add_color(Rgb565::new(0, 31, 15))?;  // Green
    custom_palette.add_color(Rgb565::new(15, 0, 31))?;  // Purple
    custom_palette.add_color(Rgb565::new(31, 0, 15))?;  // Pink

    // Multi-series data
    let series = [
        ("Series A", data_points![(0.0, 10.0), (1.0, 15.0), (2.0, 12.0), (3.0, 18.0)]),
        ("Series B", data_points![(0.0, 8.0), (1.0, 12.0), (2.0, 14.0), (3.0, 16.0)]),
        ("Series C", data_points![(0.0, 5.0), (1.0, 8.0), (2.0, 10.0), (3.0, 12.0)]),
    ];

    let config = chart_config! {
        title: "Custom Color Scheme",
        background: Rgb565::WHITE,
        margins: Margins::all(10),
    };

    let viewport = Rectangle::new(Point::zero(), Size::new(400, 300));
    let mut legend = StandardLegendBuilder::new()
        .position(LegendPosition::Bottom)
        .orientation(LegendOrientation::Horizontal);

    // One chart per series, each taking the next palette color
    for (label, data) in series.iter() {
        let color = custom_palette.next_color().unwrap_or(Rgb565::BLACK);
        let chart = LineChart::builder()
            .line_width(2)
            .line_color(color)
            .with_x_axis(embedded_charts::axes::presets::x_axis_bottom(0.0, 3.0).build()?)
            .with_y_axis(embedded_charts::axes::presets::y_axis_left(0.0, 20.0).build()?)
            .build()?;
        chart.draw(data, &config, viewport, display)?;
        legend = legend.add_line_entry(label, color)?;
    }

    let legend_area = Rectangle::new(Point::new(10, 270), Size::new(380, 20));
    StandardLegendRenderer::new().render(&legend.build()?, legend_area, display)?;

    Ok(())
}
```

## Real-time Examples

### Streaming Data Chart

```rust
#[cfg(feature = "animations")]
use embedded_charts::prelude::*;
#[cfg(feature = "animations")]
use embedded_charts::chart_config;
#[cfg(feature = "animations")]
use embedded_charts::data::SlidingWindowSeries;

#[cfg(feature = "animations")]
fn streaming_chart_example<D>(display: &mut D) -> ChartResult<()>
where
    D: DrawTarget<Color = Rgb565>,
{
    // Create sliding window for real-time data (keeps the newest 50 points)
    let mut streaming_data: SlidingWindowSeries<Point2D, 50> =
        SlidingWindowSeries::new();

    let chart = LineChart::builder()
        .line_color(Rgb565::GREEN)
        .line_width(2)
        .fill_area(Rgb565::new(0, 15, 0))
        .build()?;

    let config = chart_config! {
        title: "Real-time Temperature",
        background: Rgb565::BLACK,
        margins: Margins::all(5),
    };
    let viewport = Rectangle::new(Point::zero(), Size::new(320, 240));

    // Simulate sensor readings
    for i in 0..100 {
        let timestamp = i as f32 * 0.1;
        let temperature = 20.0 + (timestamp * 0.5).sin() * 5.0 + random_noise(i);

        streaming_data.push(Point2D::new(timestamp, temperature));

        // LineChart draws a StaticDataSeries: copy the window into one
        let mut frame: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
        for point in streaming_data.iter() {
            frame.push(point)?;
        }

        // Render chart (in real application, this would be in update loop)
        chart.draw(&frame, &config, viewport, display)?;

        // In real application: delay or wait for next sensor reading
    }

    Ok(())
}

fn random_noise(seed: u32) -> f32 {
    // Simple deterministic noise for the demo
    ((seed * 53) % 200) as f32 / 100.0 - 1.0
}
```

### Animated Chart Transitions

```rust
#[cfg(feature = "animations")]
use embedded_charts::prelude::*;
#[cfg(feature = "animations")]
use embedded_charts::chart_config;
#[cfg(feature = "animations")]
use embedded_charts::animation::{ChartAnimator, EasingFunction};

#[cfg(feature = "animations")]
fn animated_transition_example<D>(display: &mut D) -> ChartResult<()>
where
    D: DrawTarget<Color = Rgb565>,
{
    // Initial data
    let initial_data = data_points![
        (0.0, 10.0), (1.0, 15.0), (2.0, 12.0), (3.0, 18.0), (4.0, 16.0)
    ];

    // Target data
    let target_data = data_points![
        (0.0, 20.0), (1.0, 25.0), (2.0, 22.0), (3.0, 28.0), (4.0, 26.0)
    ];

    let chart = LineChart::builder()
        .line_color(Rgb565::BLUE)
        .line_width(2)
        .build()?;

    // Create transition animator
    let animator = ChartAnimator::new(initial_data, target_data, EasingFunction::EaseInOut);

    let config = chart_config! {
        title: "Animated Transition",
        background: Rgb565::WHITE,
        margins: Margins::all(10),
    };
    let viewport = Rectangle::new(Point::zero(), Size::new(400, 300));

    // Animate transition (in real application, this would be in update loop)
    for progress in 0..=100u8 {
        // Progress is 0..=100
        if let Some(frame) = animator.value_at(progress) {
            chart.draw(&frame, &config, viewport, display)?;
        }

        // In real application: delay for frame rate control
    }

    Ok(())
}
```

## Embedded Examples

### no_std Temperature Monitor

```rust
#![no_std]

use embedded_charts::prelude::*;
use embedded_charts::chart_config;
use embedded_charts::math::Math;

fn embedded_temperature_monitor<D>(display: &mut D) -> ChartResult<()>
where
    D: DrawTarget<Color = Rgb565>,
{
    // Create data series with static allocation (charts draw a 256-point series)
    let mut sensor_data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();

    // Simulate sensor readings (in real application, read from actual sensor)
    for i in 0..20 {
        let time = i as f32;
        let temp = 22.0 + Math::sin(time * 0.1) * 2.0;
        sensor_data.push(Point2D::new(time, temp))?;
    }

    // Create minimal chart for small display
    let chart = LineChart::builder()
        .line_color(Rgb565::BLUE)
        .line_width(2)
        .margins(Margins::all(5))
        .build()?;

    let config = chart_config! {
        title: "Temp",
        background: Rgb565::WHITE,
        margins: Margins::all(5),
    };

    // Render to small embedded display (128x64 OLED)
    let viewport = Rectangle::new(Point::zero(), Size::new(128, 64));
    chart.draw(&sensor_data, &config, viewport, display)?;

    Ok(())
}
```

### IoT Sensor Dashboard

```rust
#![no_std]

use embedded_charts::prelude::*;
use embedded_charts::chart_config;
use embedded_charts::math::Math;

fn iot_dashboard<D>(display: &mut D) -> ChartResult<()>
where
    D: DrawTarget<Color = Rgb565>,
{
    // Multiple sensor readings
    let mut temp_data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    let mut humidity_data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    let mut pressure_data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();

    // Simulate sensor readings
    for i in 0..20 {
        let time = i as f32;
        temp_data.push(Point2D::new(time, 22.0 + Math::sin(time * 0.1) * 3.0))?;
        humidity_data.push(Point2D::new(time, 65.0 + Math::cos(time * 0.15) * 10.0))?;
        pressure_data.push(Point2D::new(time, 1013.0 + Math::sin(time * 0.05) * 5.0))?;
    }

    // Create dashboard layout with multiple charts

    // Temperature chart (top-left)
    let temp_chart = LineChart::builder()
        .line_color(Rgb565::RED)
        .line_width(1)
        .margins(Margins::all(5))
        .build()?;

    let temp_viewport = Rectangle::new(Point::new(0, 0), Size::new(160, 80));
    temp_chart.draw(&temp_data, &chart_config! { title: "Temp °C", }, temp_viewport, display)?;

    // Humidity chart (top-right)
    let humidity_chart = LineChart::builder()
        .line_color(Rgb565::BLUE)
        .line_width(1)
        .margins(Margins::all(5))
        .build()?;

    let humidity_viewport = Rectangle::new(Point::new(160, 0), Size::new(160, 80));
    humidity_chart.draw(&humidity_data, &chart_config! { title: "Humidity %", }, humidity_viewport, display)?;

    // Pressure gauge (bottom)
    let pressure_gauge = GaugeChart::builder()
        .gauge_type(GaugeType::Semicircle)
        .value_range(1000.0, 1030.0)
        .needle_style(NeedleShape::Arrow, Rgb565::BLACK, 0.8, 1)
        .build()?;

    let current_pressure = pressure_data.as_slice().last().map(|p| p.y()).unwrap_or(1013.0);
    let mut pressure_point: StaticDataSeries<Point2D, 1> = StaticDataSeries::new();
    pressure_point.push(Point2D::new(0.0, current_pressure))?;
    let pressure_viewport = Rectangle::new(Point::new(80, 80), Size::new(160, 80));
    pressure_gauge.draw(&pressure_point, &chart_config! { title: "Pressure hPa", }, pressure_viewport, display)?;

    Ok(())
}
```

## Advanced Examples

### Performance Monitoring Dashboard

```rust
use embedded_charts::prelude::*;
use embedded_charts::chart_config;
use embedded_charts::axes::presets;
use embedded_charts::grid::GridSystem;
use embedded_charts::legend::{
    LegendBuilder, LegendOrientation, LegendPosition, LegendRenderer, StandardLegendBuilder,
    StandardLegendRenderer,
};

fn performance_dashboard<D>(display: &mut D) -> ChartResult<()>
where
    D: DrawTarget<Color = Rgb565>,
{
    // System metrics data
    let cpu_data = data_points![
        (0.0, 25.0), (1.0, 30.0), (2.0, 45.0), (3.0, 60.0),
        (4.0, 55.0), (5.0, 40.0), (6.0, 35.0), (7.0, 30.0),
    ];

    let memory_data = data_points![
        (0.0, 40.0), (1.0, 42.0), (2.0, 45.0), (3.0, 48.0),
        (4.0, 50.0), (5.0, 52.0), (6.0, 55.0), (7.0, 58.0),
    ];

    let network_data = data_points![
        (0.0, 10.0), (1.0, 25.0), (2.0, 15.0), (3.0, 35.0),
        (4.0, 20.0), (5.0, 30.0), (6.0, 40.0), (7.0, 25.0),
    ];

    let series = [
        ("CPU Usage (%)", Rgb565::CSS_STEEL_BLUE, &cpu_data),
        ("Memory Usage (%)", Rgb565::CSS_ORANGE, &memory_data),
        ("Network I/O (MB/s)", Rgb565::CSS_SEA_GREEN, &network_data),
    ];

    let config = chart_config! {
        title: "System Performance Monitor",
        background: Rgb565::WHITE,
        margins: Margins::all(10),
        grid: true,
    };
    let viewport = Rectangle::new(Point::zero(), Size::new(600, 400));

    // Professional dashboard styling: shared axes, so every series uses the same scale
    let mut legend = StandardLegendBuilder::new()
        .position(LegendPosition::TopLeft)
        .orientation(LegendOrientation::Vertical);
    for (i, (label, color, data)) in series.iter().enumerate() {
        let mut builder = LineChart::builder()
            .line_color(*color)
            .line_width(2)
            .with_x_axis(presets::professional_x_axis(0.0, 7.0).build()?)
            .with_y_axis(presets::professional_y_axis(0.0, 100.0).build()?);
        if i == 0 {
            // Draw the grid once, with the first series
            builder = builder.with_grid(GridSystem::builder()
                .horizontal_linear(GridSpacing::DataUnits(10.0))
                .vertical_linear(GridSpacing::DataUnits(1.0))
                .build());
        }
        builder.build()?.draw(data, &config, viewport, display)?;
        legend = legend.add_line_entry(label, *color)?;
    }

    let legend_area = Rectangle::new(Point::new(20, 20), Size::new(160, 60));
    StandardLegendRenderer::new().render(&legend.build()?, legend_area, display)?;

    Ok(())
}
```

### Memory-Optimized Chart for Memory-Constrained Systems

```rust
#![no_std]

use embedded_charts::prelude::*;
use embedded_charts::chart_config;
use embedded_charts::data::IntPoint;

fn memory_optimized_chart<D>(display: &mut D) -> ChartResult<()>
where
    D: DrawTarget<Color = BinaryColor>,
{
    // Store raw readings as integer points in a small series
    let mut sensor_data: StaticDataSeries<IntPoint, 16> = StaticDataSeries::new();

    for i in 0..12 {
        let time = i;
        let value = 50 + (i * 3) % 20; // Simple pattern
        sensor_data.push(IntPoint::new(time, value))?;
    }

    // Charts draw a StaticDataSeries<Point2D, 256>: convert when rendering
    let mut plot_data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for p in sensor_data.iter() {
        plot_data.push(Point2D::new(p.x as f32, p.y as f32))?;
    }

    // Minimal chart configuration for monochrome display
    let chart = LineChart::builder()
        .line_color(BinaryColor::On)
        .line_width(1)
        .margins(Margins::all(2)) // Minimal margins
        .build()?;

    let config = chart_config! {
        background: BinaryColor::Off,
        margins: Margins::all(2),
    };

    // Small display viewport (64x32 OLED)
    let viewport = Rectangle::new(Point::zero(), Size::new(64, 32));
    chart.draw(&plot_data, &config, viewport, display)?;

    Ok(())
}
```

## Tips and Best Practices

### Memory Management

```rust
// Use appropriate data series sizes for your system
type SmallSeries = StaticDataSeries<Point2D, 32>;   // For memory-constrained systems
type MediumSeries = StaticDataSeries<Point2D, 128>; // For standard systems
type LargeSeries = StaticDataSeries<Point2D, 512>;  // For full-featured systems

// Monitor memory usage (memory managers are not in the prelude)
use embedded_charts::memory::ChartMemoryManager;
let memory_manager: ChartMemoryManager<2048> = ChartMemoryManager::new();
let stats = memory_manager.stats();
println!("Memory usage: {}/{} bytes", stats.used, stats.total_allocated);
```

### Performance Optimization

```rust
// Use minimal margins for small displays
let config: ChartConfig<Rgb565> = chart_config! {
    margins: Margins::all(5),
    grid: false, // Disable grid for better performance
};

// Use integer coordinates for memory efficiency
use embedded_charts::data::IntPoint;
let int_data: StaticDataSeries<IntPoint, 64> = StaticDataSeries::new();

// Optimize viewport size for your display
let small_viewport = Rectangle::new(Point::zero(), Size::new(128, 64));
let medium_viewport = Rectangle::new(Point::zero(), Size::new(320, 240));
```

### Error Handling Patterns

```rust
use embedded_charts::prelude::*;
use embedded_charts::chart_config;

fn robust_chart_rendering<D>(display: &mut D) -> ChartResult<()>
where
    D: DrawTarget<Color = Rgb565>,
{
    let data = data_points![(0.0, 10.0), (1.0, 20.0)];

    let chart = LineChart::builder()
        .line_color(Rgb565::BLUE)
        .build()
        .inspect_err(|e| println!("Failed to build chart: {}", e))?;

    let config = chart_config! {
        margins: Margins::all(10),
    };
    let viewport = Rectangle::new(Point::zero(), Size::new(320, 240));

    match chart.draw(&data, &config, viewport, display) {
        Ok(()) => println!("Chart rendered successfully"),
        Err(ChartError::InvalidData) => {
            println!("Data validation failed");
            // Handle data error - maybe use default data
        },
        Err(ChartError::RenderingError) => {
            println!("Rendering failed");
            // Handle render error - maybe retry or use simpler chart
        },
        Err(ChartError::MemoryFull) => {
            println!("Memory error");
            // Handle memory error - maybe reduce data size
        },
        // ChartError is #[non_exhaustive]: a wildcard arm is required
        Err(e) => println!("Other error: {}", e),
    }

    Ok(())
}
```

### Feature-Conditional Code

```rust
use embedded_charts::prelude::*;
// Conditional compilation for different features
#[cfg(feature = "animations")]
fn with_animations() {
    // Animation-specific code
    use embedded_charts::data::SlidingWindowSeries;
    let streaming_data: SlidingWindowSeries<Point2D, 100> = SlidingWindowSeries::new();
}

#[cfg(not(feature = "animations"))]
fn without_animations() {
    // Static chart code
    let static_data: StaticDataSeries<Point2D, 100> = StaticDataSeries::new();
}

#[cfg(feature = "color-support")]
fn with_colors() {
    let palette = embedded_charts::style::rgb565_palettes::professional_palette();
}

#[cfg(not(feature = "color-support"))]
fn monochrome_only() {
    use embedded_graphics::pixelcolor::BinaryColor;
    let chart_color = BinaryColor::On;
}
```

## Board examples

Standalone firmware crates under `examples/boards/` draw a line, bar and pie chart without a global allocator. Each has its own `Cargo.toml`, `Cargo.lock` and `.cargo/config.toml` naming its target.

| Crate | Board | Display | Target |
|-------|-------|---------|--------|
| `examples/boards/stm32f4-ssd1306` | STM32F4 | SSD1306 | `thumbv7em-none-eabihf` |
| `examples/boards/rp2040-st7789` | RP2040 | ST7789 | `thumbv6m-none-eabi` |

Build one with `rustup target add <target>`, then `cd` into the crate and run `cargo build --release`.

These crates build in CI (the `Board Examples` job, which loops over `examples/boards/*/`), but this project's CI does not run them on a board.

This comprehensive examples documentation demonstrates the full capabilities of the embedded-charts crate, from basic usage to advanced real-time applications and embedded system optimization.