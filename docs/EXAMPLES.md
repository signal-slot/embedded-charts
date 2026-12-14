# Embedded Charts Examples

Examples demonstrating the capabilities of the embedded-charts crate. The runnable examples live in `examples/basic/`, `examples/interactive/` and `examples/*.rs`, and share a small window abstraction in `examples/common/`. The standalone firmware crates are under `examples/boards/`.

## Overview

Cargo.toml declares each example as an `[[example]]` target with its `required-features`. Cargo refuses to build an example whose features are off, so the commands below name them. The default features (`std` and `basic-charts`) are on unless you pass `--no-default-features`, and `std` already enables `animations`.

The SDL2 simulator is a dev-dependency: building an example links SDL2, and running one opens a window. The `simple_*` examples and `memory_report` use `MockDisplay` and open no window.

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

**Requirements:** `std`, plus the chart feature each example names in Cargo.toml (`scatter`, `gauge`, `stacked-charts`; `line`, `bar` and `pie` are in the default `basic-charts`).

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

**Requirements:** `std`, plus `line`, `bar`, `scatter`, `gauge` or `animations` as each example names in Cargo.toml.

- **`interactive_scatter_demo.rs`** - Interactive scatter plot with real-time updates
- **`multi_series_chart.rs`** - Multiple data series on single charts
- **`multi_series_dashboard.rs`** - Multi-chart dashboard layouts
- **`real_time_dashboard.rs`** - Real-time IoT sensor simulation with 2x2 grid
- **`unified_streaming_demo.rs`** - Unified streaming architecture with multiple animated charts

### 🔧 Common Utilities (`common/`)

Shared helpers used by the window-based examples:

- **`window.rs`** - Window configuration (`WindowConfig`, `WindowTheme`), the SDL2 event loop (`run`, `run_static`) and capture hooks
- **`mod.rs`** - Data generation (`data`), colour sets (`configs`), legend layout (`layout`) and printing helpers (`utils`)
- **`capture.rs`** - Screenshot and GIF capture utilities (built with the `capture` feature)

**Key utilities available:**
- Data generation (`common::data`): `sine_wave`, `cosine_wave`, `linear_data`, `exponential_data`, `temperature_data`, `system_metrics`
- Chart configurations (`common::configs`): `professional_line_chart`, `standard_colors`, `professional_colors`
- Layout helpers (`common::layout`): `draw_chart_with_auto_legend`
- Utilities (`common::utils`): `print_series_info`, `format_point`, `print_feature_requirement`

### More examples

Further targets in Cargo.toml: `donut_chart`, `smooth_curve_demo`, `logarithmic_scale_demo`, `data_aggregation_demo`, `ring_buffer_demo`, `chart_animation_demo`, `simple_animation_demo`, `dashboard_layouts_showcase`, `gradient_showcase`, `heatmap_chart`, `box_plot_chart`, `error_bar_chart`, `zoom_pan_hit_test`, `memory_report`, and the window-free `simple_line_chart`, `simple_bar_chart` and `simple_pie_chart`. Each target's `required-features` are in Cargo.toml. `examples/platform_optimized_chart.rs` has no `[[example]]` entry and is not built by `cargo build --examples`.

## 🎨 Visual Assets

The window examples save a PNG screenshot (or a GIF for animated ones) when run with the `capture` feature:

```bash
# Generate screenshot while running example
cargo run --example line_chart --features std,capture

# Generate all documentation assets
./scripts/generate_assets.sh
```

Generated assets are saved to the `docs/assets/` directory, for example:
- `theme_showcase_-_all_themes.png` - Complete theme collection
- `line_chart_example.png` - Line chart demonstration
- `bar_chart_example.png` - Bar chart demonstration
- `pie_chart_example.png` - Pie chart demonstration
- `scatter_chart_demo_-_auto-cycling_between_basic_and_clustered_modes.gif` - Scatter plot with clustering
- `basic_gauge_chart.png` - Gauge chart demonstration
- `production_ready_demo_-_auto_redraw.gif` - Production dashboard

## Running Examples

### Basic Chart Examples
```bash
# Core chart types
cargo run --example line_chart --features std
cargo run --example bar_chart --features std
cargo run --example pie_chart --features std
cargo run --example scatter_chart --features std,scatter
cargo run --example bubble_chart --features std,scatter
cargo run --example gauge_chart --features std,gauge

# Stacked charts (animated too, because `std` enables `animations`)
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
cargo run --example real_time_dashboard --features std,gauge,animations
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

Window examples follow this pattern (see `examples/basic/line_chart.rs`):

```rust
use embedded_charts::prelude::*;

#[path = "../common/mod.rs"]
mod common;

use common::{window, WindowConfig};

#[cfg(feature = "std")]
fn main() -> ChartResult<()> {
    let chart = LineChart::builder()
        .line_color(Rgb565::BLUE)
        .with_title("Window Title")
        .build()?;
    let series = StaticDataSeries::<Point2D, 256>::new();

    window::run(
        WindowConfig::new("Window Title").background(Rgb565::WHITE),
        move |display, viewport, _elapsed| chart.draw(&series, chart.config(), viewport, display),
    )
}

#[cfg(not(feature = "std"))]
fn main() {
    common::utils::print_feature_requirement("std", "visual");
}
```

## Quality Standards

All examples in this curated set meet these standards:

✅ **Complete Functionality** - No placeholder code or TODO comments
✅ **Visual Output** - All examples produce actual visual results
✅ **Project Standards** - Follow consistent patterns and best practices
✅ **Build Successfully** - Each example builds with the `required-features` in Cargo.toml (CI builds them)
✅ **Educational Value** - Clear demonstration of specific features
✅ **Professional Quality** - Production-ready code and styling
✅ **Clean Code** - `cargo clippy --all-targets --all-features -- -D warnings` passes
✅ **Consistent Patterns** - Standardized error handling and import structure

## Getting Started

1. **Start with basic chart types** - Learn fundamental concepts
2. **Explore system components** - Understand axes, legends, and themes
3. **Try animation examples** - See dynamic capabilities
4. **Examine interactive examples** - Learn real-time patterns
5. **Build your own** - Use the common system for consistency

## Animation Support

Several examples support both static and animated modes:

- **`stacked_bar_chart.rs`** - Animated transitions need the `animations` feature, which `std` enables
- **`stacked_line_chart.rs`** - Area morphing needs the `animations` feature, which `std` enables
- Other animation examples name `animations` in their `required-features`

## Basic Examples

### Simple Line Chart

```rust
use embedded_charts::prelude::*;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

fn simple_line_chart<D: DrawTarget<Color = Rgb565>>(display: &mut D) -> ChartResult<()> {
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
        .with_title("Simple Line Chart")
        .background_color(Rgb565::WHITE)
        .margins(Margins::all(10))
        .build()?;

    // Render into the display
    let viewport = Rectangle::new(Point::zero(), Size::new(320, 240));
    chart.draw(&data, chart.config(), viewport, display)?;

    Ok(())
}
```

### Basic Bar Chart

```rust
use embedded_charts::prelude::*;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

fn basic_bar_chart<D: DrawTarget<Color = Rgb565>>(display: &mut D) -> ChartResult<()> {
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
        .with_title("Monthly Sales")
        .background_color(Rgb565::WHITE)
        .build()?;

    let viewport = Rectangle::new(Point::zero(), Size::new(400, 300));
    chart.draw(&sales_data, chart.config(), viewport, display)?;

    Ok(())
}
```

### Simple Pie Chart

```rust
use embedded_charts::prelude::*;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

fn simple_pie_chart<D: DrawTarget<Color = Rgb565>>(display: &mut D) -> ChartResult<()> {
    // Market share data (the Y value of each point is the slice size)
    let market_data = data_points![
        (1.0, 35.0),  // Product A
        (2.0, 25.0),  // Product B
        (3.0, 20.0),  // Product C
        (4.0, 15.0),  // Product D
        (5.0, 5.0),   // Others
    ];

    let chart = PieChart::builder()
        .radius(100)
        .start_angle(0.0)
        .with_title("Market Share")
        .background_color(Rgb565::WHITE)
        .build()?;

    let viewport = Rectangle::new(Point::zero(), Size::new(300, 300));
    chart.draw(&market_data, chart.config(), viewport, display)?;

    Ok(())
}
```

## Chart Types

### Multi-Series Line Chart

```rust
use embedded_charts::prelude::*;
use embedded_charts::legend::{
    LegendBuilder, LegendPosition, LegendRenderer, StandardLegendBuilder,
    StandardLegendRenderer,
};
use embedded_charts::axes::LinearAxis;
use embedded_charts::legend::{Legend, LegendOrientation};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

fn multi_series_chart<D: DrawTarget<Color = Rgb565>>(display: &mut D) -> ChartResult<()> {
    // Temperature and humidity data
    let temp_data = data_points![
        (0.0, 22.5), (1.0, 23.1), (2.0, 24.2), (3.0, 23.8),
        (4.0, 25.1), (5.0, 24.7), (6.0, 23.9), (7.0, 22.8),
    ];

    let humidity_data = data_points![
        (0.0, 65.0), (1.0, 68.0), (2.0, 72.0), (3.0, 70.0),
        (4.0, 75.0), (5.0, 73.0), (6.0, 69.0), (7.0, 66.0),
    ];

    // One LineChart per series, drawn into the same area
    let temp_chart = LineChart::builder()
        .line_color(Rgb565::RED)
        .line_width(2)
        .with_title("Environmental Monitoring")
        .background_color(Rgb565::WHITE)
        .build()?;
    let humidity_chart = LineChart::builder()
        .line_color(Rgb565::BLUE)
        .line_width(2)
        .build()?;

    // A legend maps each colour to a label
    let legend = StandardLegendBuilder::new()
        .position(LegendPosition::Right)
        .orientation(LegendOrientation::Vertical)
        .add_line_entry("Temperature (°C)", Rgb565::RED)?
        .add_line_entry("Humidity (%)", Rgb565::BLUE)?
        .professional_style()
        .build()?;

    let chart_area = Rectangle::new(Point::zero(), Size::new(360, 320));
    temp_chart.draw(&temp_data, temp_chart.config(), chart_area, display)?;
    humidity_chart.draw(&humidity_data, humidity_chart.config(), chart_area, display)?;

    let legend_rect = Rectangle::new(Point::new(370, 10), legend.calculate_size());
    StandardLegendRenderer::new().render(&legend, legend_rect, display)?;

    Ok(())
}
```

### Gauge Chart with Threshold Zones

```rust
use embedded_charts::prelude::*;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

fn gauge_with_thresholds<D: DrawTarget<Color = Rgb565>>(display: &mut D) -> ChartResult<()> {
    // Current temperature reading
    let current_temp = 75.0;

    let chart = GaugeChart::builder()
        .gauge_type(GaugeType::Semicircle)
        .value_range(0.0, 100.0)
        .radius(90)
        .add_threshold_zone(0.0, 60.0, Rgb565::GREEN)   // safe
        .add_threshold_zone(60.0, 80.0, Rgb565::YELLOW) // warning
        .add_threshold_zone(80.0, 100.0, Rgb565::RED)   // critical
        .needle_style(NeedleShape::Arrow, Rgb565::BLACK, 0.8, 3)
        .with_title("Temperature Monitor")
        .build()?;

    // A gauge reads the Y value of its data
    let mut gauge_data = StaticDataSeries::<Point2D, 1>::new();
    gauge_data.push(Point2D::new(0.0, current_temp))?;

    let viewport = Rectangle::new(Point::zero(), Size::new(300, 200));
    chart.draw(&gauge_data, chart.config(), viewport, display)?;

    Ok(())
}
```

### Scatter Plot with Clustering

```rust
use embedded_charts::prelude::*;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

fn scatter_plot_clustering<D: DrawTarget<Color = Rgb565>>(display: &mut D) -> ChartResult<()> {
    // Two clusters of points
    let mut data = StaticDataSeries::<Point2D, 256>::new();
    for i in 0..20 {
        // Cluster 1 (bottom-left)
        data.push(Point2D::new(10.0 + i as f32 * 0.5, 15.0 + i as f32 * 0.3))?;
        // Cluster 2 (top-right)
        data.push(Point2D::new(40.0 + i as f32 * 0.4, 35.0 + i as f32 * 0.2))?;
    }

    let chart = ScatterChart::builder()
        .point_shape(PointShape::Circle)
        .point_size(6)
        .point_color(Rgb565::BLUE)
        .with_collision_detection(CollisionSettings {
            enabled: true,
            min_distance: 4,
            strategy: CollisionStrategy::Hide,
        })
        .with_title("Data Clustering Analysis")
        .background_color(Rgb565::WHITE)
        .build()?;

    let viewport = Rectangle::new(Point::zero(), Size::new(400, 300));
    chart.draw(&data, chart.config(), viewport, display)?;

    Ok(())
}
```

## Styling Examples

### Professional Theme

```rust
use embedded_charts::prelude::*;
use embedded_charts::grid::{GridStyle, GridSystem};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

fn professional_styled_chart<D: DrawTarget<Color = Rgb565>>(display: &mut D) -> ChartResult<()> {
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
        .fill_area(Rgb565::new(70 >> 3, 130 >> 2, 180 >> 3)) // steel blue
        .with_grid(
            GridSystem::builder()
                .horizontal_linear(GridSpacing::Pixels(20))
                .vertical_linear(GridSpacing::Pixels(40))
                .build(),
        )
        .with_title("Quarterly Revenue Growth")
        .background_color(Rgb565::WHITE)
        .margins(Margins::all(10))
        .build()?;

    let viewport = Rectangle::new(Point::zero(), Size::new(500, 350));
    chart.draw(&data, chart.config(), viewport, display)?;

    Ok(())
}
```

### Dark Theme for OLED

```rust
use embedded_charts::prelude::*;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

fn dark_theme_chart<D: DrawTarget<Color = Rgb565>>(display: &mut D) -> ChartResult<()> {
    let data = data_points![
        (0.0, 45.0), (1.0, 52.0), (2.0, 48.0), (3.0, 55.0),
        (4.0, 60.0), (5.0, 58.0), (6.0, 62.0), (7.0, 65.0),
    ];

    // A theme is a plain struct of colours; pick the ones you need
    let theme: Theme<Rgb565> = Theme::dark();

    let chart = LineChart::builder()
        .line_color(theme.primary)
        .line_width(3)
        .with_markers(MarkerStyle {
            shape: MarkerShape::Circle,
            size: 6,
            color: theme.text,
            visible: true,
        })
        .with_title("OLED Optimized Chart")
        .background_color(theme.background)
        .margins(Margins::all(10))
        .build()?;

    let viewport = Rectangle::new(Point::zero(), Size::new(320, 240));
    chart.draw(&data, chart.config(), viewport, display)?;

    Ok(())
}
```

### Custom Color Palette

```rust
use embedded_charts::prelude::*;
use embedded_charts::legend::{Legend, LegendOrientation};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

fn custom_palette_chart<D: DrawTarget<Color = Rgb565>>(display: &mut D) -> ChartResult<()> {
    // Custom colours, one per series
    let palette = [
        Rgb565::new(31, 20, 0),  // Orange
        Rgb565::new(0, 31, 15),  // Green
        Rgb565::new(15, 0, 31),  // Purple
    ];

    let series = [
        data_points![(0.0, 10.0), (1.0, 15.0), (2.0, 12.0), (3.0, 18.0)],
        data_points![(0.0, 8.0), (1.0, 12.0), (2.0, 14.0), (3.0, 16.0)],
        data_points![(0.0, 5.0), (1.0, 8.0), (2.0, 10.0), (3.0, 12.0)],
    ];

    let viewport = Rectangle::new(Point::zero(), Size::new(400, 300));
    for (data, color) in series.iter().zip(palette) {
        let chart = LineChart::builder()
            .line_color(color)
            .line_width(2)
            .background_color(Rgb565::WHITE)
            .build()?;
        chart.draw(data, chart.config(), viewport, display)?;
    }

    // Bar and pie charts take a palette directly
    let _bars = BarChart::builder().colors(&palette).build()?;
    let _pie = PieChart::builder().colors(&palette).build()?;

    Ok(())
}
```

## Real-time Examples

### Streaming Data Chart

```rust
use embedded_charts::prelude::*;
use embedded_charts::data::SlidingWindowSeries;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

#[cfg(feature = "animations")]
fn streaming_chart_example<D: DrawTarget<Color = Rgb565>>(display: &mut D) -> ChartResult<()> {
    // Sliding window that keeps the newest 50 readings
    let mut streaming_data: SlidingWindowSeries<Point2D, 50> = SlidingWindowSeries::new();

    let chart = LineChart::builder()
        .line_color(Rgb565::GREEN)
        .line_width(2)
        .fill_area(Rgb565::new(0, 15, 0))
        .with_title("Real-time Temperature")
        .background_color(Rgb565::BLACK)
        .margins(Margins::all(2))
        .build()?;
    let viewport = Rectangle::new(Point::zero(), Size::new(320, 240));

    for i in 0..100 {
        let timestamp = i as f32 * 0.1;
        // Simulated sensor reading
        let temperature = 20.0 + (timestamp * 0.5).sin() * 5.0;
        streaming_data.push(Point2D::new(timestamp, temperature));

        // Copy the window into a series the chart can draw
        let mut frame = StaticDataSeries::<Point2D, 256>::new();
        for point in streaming_data.iter_chronological() {
            frame.push(point)?;
        }
        chart.draw(&frame, chart.config(), viewport, display)?;

        // In a real application: wait for the next sensor reading
    }

    Ok(())
}
```

### Animated Chart Transitions

```rust
use embedded_charts::prelude::*;
use embedded_charts::animation::{ChartAnimator, EasingFunction};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

#[cfg(feature = "animations")]
fn animated_transition_example<D: DrawTarget<Color = Rgb565>>(display: &mut D) -> ChartResult<()> {
    let initial_data = data_points![
        (0.0, 10.0), (1.0, 15.0), (2.0, 12.0), (3.0, 18.0), (4.0, 16.0)
    ];
    let target_data = data_points![
        (0.0, 20.0), (1.0, 25.0), (2.0, 22.0), (3.0, 28.0), (4.0, 26.0)
    ];

    let chart = LineChart::builder()
        .line_color(Rgb565::BLUE)
        .line_width(2)
        .with_title("Animated Transition")
        .background_color(Rgb565::WHITE)
        .build()?;

    // The animator interpolates between two data series
    let animator = ChartAnimator::new(initial_data, target_data, EasingFunction::EaseInOut);
    let viewport = Rectangle::new(Point::zero(), Size::new(400, 300));

    // Progress runs from 0 to 100 (in a real application, from a timer)
    for progress in 0..=100u8 {
        if let Some(frame) = animator.value_at(progress) {
            chart.draw(&frame, chart.config(), viewport, display)?;
        }
    }

    Ok(())
}
```

## Embedded Examples

### no_std Temperature Monitor

```rust
#![no_std]

use embedded_charts::prelude::*;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

fn embedded_temperature_monitor<D: DrawTarget<Color = Rgb565>>(display: &mut D) -> ChartResult<()> {
    // Create data series with static allocation
    let mut sensor_data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();

    // Simulated sensor readings (in a real application, read the sensor)
    for i in 0..20 {
        let temp = 22.0 + (i as f32 * 0.1) * 2.0;
        sensor_data.push(Point2D::new(i as f32, temp))?;
    }

    // Minimal chart for a small display
    let chart = LineChart::builder()
        .line_color(Rgb565::BLUE)
        .line_width(2)
        .with_title("Temp")
        .background_color(Rgb565::WHITE)
        .margins(Margins::all(2))
        .build()?;

    // Render to a small embedded display (128x64 OLED)
    let viewport = Rectangle::new(Point::zero(), Size::new(128, 64));
    chart.draw(&sensor_data, chart.config(), viewport, display)?;

    Ok(())
}
```

### IoT Sensor Dashboard

```rust
#![no_std]

use embedded_charts::prelude::*;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

fn iot_dashboard<D: DrawTarget<Color = Rgb565>>(display: &mut D) -> ChartResult<()> {
    // Multiple sensor readings
    let mut temp_data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    let mut humidity_data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    let mut pressure = 1013.0;

    for i in 0..20 {
        let time = i as f32;
        temp_data.push(Point2D::new(time, 22.0 + time * 0.1))?;
        humidity_data.push(Point2D::new(time, 65.0 + time * 0.2))?;
        pressure = 1013.0 + time * 0.1;
    }

    // Temperature chart (top-left)
    let temp_chart = LineChart::builder()
        .line_color(Rgb565::RED)
        .line_width(1)
        .with_title("Temp °C")
        .margins(Margins::all(2))
        .build()?;
    let temp_viewport = Rectangle::new(Point::new(0, 0), Size::new(160, 80));
    temp_chart.draw(&temp_data, temp_chart.config(), temp_viewport, display)?;

    // Humidity chart (top-right)
    let humidity_chart = LineChart::builder()
        .line_color(Rgb565::BLUE)
        .line_width(1)
        .with_title("Humidity %")
        .margins(Margins::all(2))
        .build()?;
    let humidity_viewport = Rectangle::new(Point::new(160, 0), Size::new(160, 80));
    humidity_chart.draw(&humidity_data, humidity_chart.config(), humidity_viewport, display)?;

    // Pressure gauge (bottom); a gauge reads one point
    let pressure_gauge = GaugeChart::builder()
        .gauge_type(GaugeType::Semicircle)
        .value_range(1000.0, 1030.0)
        .radius(60)
        .needle_style(NeedleShape::Arrow, Rgb565::BLACK, 0.8, 1)
        .with_title("Pressure hPa")
        .build()?;
    let mut pressure_point = StaticDataSeries::<Point2D, 1>::new();
    pressure_point.push(Point2D::new(0.0, pressure))?;
    let pressure_viewport = Rectangle::new(Point::new(80, 80), Size::new(160, 80));
    pressure_gauge.draw(&pressure_point, pressure_gauge.config(), pressure_viewport, display)?;

    Ok(())
}
```

## Advanced Examples

### Performance Monitoring Dashboard

```rust
use embedded_charts::prelude::*;
use embedded_charts::axes::LinearAxis;
use embedded_charts::grid::GridSystem;
use embedded_charts::legend::{Legend, LegendOrientation};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

fn performance_dashboard<D: DrawTarget<Color = Rgb565>>(display: &mut D) -> ChartResult<()> {
    let cpu_data = data_points![
        (0.0, 25.0), (1.0, 30.0), (2.0, 45.0), (3.0, 60.0),
        (4.0, 55.0), (5.0, 40.0), (6.0, 35.0), (7.0, 30.0),
    ];
    let memory_data = data_points![
        (0.0, 40.0), (1.0, 42.0), (2.0, 45.0), (3.0, 48.0),
        (4.0, 50.0), (5.0, 52.0), (6.0, 55.0), (7.0, 58.0),
    ];

    // Axes with a fixed range and a grid, shared by both series
    let x_axis = embedded_charts::axes::presets::professional_x_axis(0.0, 7.0).build()?;
    let y_axis = embedded_charts::axes::presets::professional_y_axis(0.0, 100.0).build()?;

    let cpu_chart = LineChart::builder()
        .line_color(Rgb565::CSS_STEEL_BLUE)
        .line_width(2)
        .with_x_axis(x_axis.clone())
        .with_y_axis(y_axis.clone())
        .with_title("System Performance Monitor")
        .background_color(Rgb565::WHITE)
        .margins(Margins::all(10))
        .build()?;
    let memory_chart = LineChart::builder()
        .line_color(Rgb565::RED)
        .line_width(2)
        .margins(Margins::all(10))
        .build()?;

    let viewport = Rectangle::new(Point::zero(), Size::new(600, 400));
    cpu_chart.draw(&cpu_data, cpu_chart.config(), viewport, display)?;
    memory_chart.draw(&memory_data, memory_chart.config(), viewport, display)?;

    Ok(())
}
```

### Memory-Optimized Chart for Memory-Constrained Systems

```rust
#![no_std]

use embedded_charts::prelude::*;
use embedded_charts::data::IntPoint;
use embedded_graphics::{pixelcolor::BinaryColor, prelude::*};

fn memory_optimized_chart<D: DrawTarget<Color = BinaryColor>>(display: &mut D) -> ChartResult<()> {
    // A small static series for memory-constrained systems
    let mut sensor_data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for i in 0..12 {
        sensor_data.push(Point2D::new(i as f32, (50 + (i * 3) % 20) as f32))?;
    }

    // Minimal chart for a monochrome display
    let chart = LineChart::<BinaryColor>::builder()
        .line_color(BinaryColor::On)
        .line_width(1)
        .background_color(BinaryColor::Off)
        .margins(Margins::all(2))
        .build()?;

    // Small display viewport (64x32 OLED)
    let viewport = Rectangle::new(Point::zero(), Size::new(64, 32));
    chart.draw(&sensor_data, chart.config(), viewport, display)?;

    Ok(())
}
```

## Tips and Best Practices

### Memory Management

```rust
use embedded_charts::prelude::*;

// Chart types draw a `StaticDataSeries<Point2D, 256>`; smaller series are
// useful for buffering before you copy points into a chart
type SmallSeries = StaticDataSeries<Point2D, 32>;
type LargeSeries = StaticDataSeries<Point2D, 256>;

// Monitor memory usage (memory managers are not in the prelude)
use embedded_charts::memory::ChartMemoryManager;
let memory_manager: ChartMemoryManager<2048> = ChartMemoryManager::new();
let stats = memory_manager.stats();
println!("Memory usage: {}/{} bytes", stats.used, stats.total_allocated);
```

### Performance Optimization

```rust
use embedded_charts::chart_config;
use embedded_charts::prelude::*;
use embedded_graphics::pixelcolor::Rgb565;

// Use minimal margins for small displays
let config: ChartConfig<Rgb565> = chart_config! {
    margins: Margins::all(2),
    grid: false, // Disable grid for better performance
};

// Optimize viewport size for your display
let small_viewport = Rectangle::new(Point::zero(), Size::new(128, 64));
let medium_viewport = Rectangle::new(Point::zero(), Size::new(320, 240));
```

### Error Handling Patterns

`ChartError` is a plain `Copy` enum. Match the variants you care about and fall back to a catch-all arm:

```rust
use embedded_charts::prelude::*;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

fn robust_chart_rendering<D: DrawTarget<Color = Rgb565>>(display: &mut D) -> ChartResult<()> {
    let data = data_points![(0.0, 10.0), (1.0, 20.0)];
    let viewport = Rectangle::new(Point::zero(), Size::new(320, 240));

    let chart = LineChart::builder().line_color(Rgb565::BLUE).build()?;

    match chart.draw(&data, chart.config(), viewport, display) {
        Ok(()) => {}
        Err(ChartError::InsufficientData) => {
            // Handle missing data - maybe draw a placeholder
        }
        Err(ChartError::InvalidData) => {
            // Handle bad data - maybe use default data
        }
        Err(ChartError::RenderingError) => {
            // Handle render error - maybe retry or use a simpler chart
        }
        Err(ChartError::MemoryFull) => {
            // Handle memory error - maybe reduce data size
        }
        // ChartError is #[non_exhaustive]: a wildcard arm is required
        Err(other) => return Err(other),
    }

    Ok(())
}
```

### Feature-Conditional Code

```rust
use embedded_charts::prelude::*;
use embedded_charts::data::SlidingWindowSeries;

// Conditional compilation for different features
#[cfg(feature = "animations")]
fn with_animations() {
    let streaming_data: SlidingWindowSeries<Point2D, 100> = SlidingWindowSeries::new();
}

#[cfg(not(feature = "animations"))]
fn without_animations() {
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
