//! Zoom, Pan and Hit Testing - `embedded_charts::interaction` in the simulator
//!
//! The interaction module is input-device independent: it only knows about
//! zoom factors, pixel offsets and screen points. This example maps the
//! simulator's mouse events onto it:
//!
//! - Mouse wheel: zoom in/out around the pointer (`DataViewport::zoom_at_screen`)
//! - Left-button drag: pan, the content follows the pointer (`DataViewport::pan_screen`)
//! - Hover: the nearest data point within 12 px is highlighted (`find_nearest_point`)
//! - Right click: reset to the full data bounds (`DataViewport::reset`)
//!
//! The line chart is redrawn every frame from the points of the visible x range
//! and one neighbour on each side, with its axes pinned to
//! `DataViewport::visible()`, so the chart and the hit testing share one
//! data-to-screen mapping. The line is cut at the edges of the plot area.
//!
//! Run with: cargo run --example zoom_pan_hit_test --features interaction

use embedded_charts::axes::presets;
use embedded_charts::interaction::{
    draw_highlight, find_nearest_point, DataViewport, HighlightStyle, HitResult,
};
use embedded_charts::prelude::*;
use embedded_graphics::{
    draw_target::DrawTargetExt,
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::Rgb565,
    text::Text,
};
use embedded_graphics_simulator::{
    sdl2::{MouseButton, MouseWheelDirection},
    OutputSettingsBuilder, SimulatorDisplay, SimulatorEvent, Window,
};

#[path = "../common/mod.rs"]
mod common;

use common::{WindowConfig, WindowTheme, CHART_MARGINS};

/// Zoom factor applied per wheel notch.
const ZOOM_STEP: f32 = 1.25;
/// Hover radius for hit testing, in pixels.
const HIT_RADIUS_PX: u32 = 12;

fn main() -> ChartResult<()> {
    let config = WindowConfig::new("Zoom, Pan and Hit Testing")
        .theme(WindowTheme::Default)
        .background(Rgb565::WHITE);

    // A damped sine wave with 200 samples.
    let mut data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    for i in 0..200 {
        let x = i as f32 * 0.1;
        let y = 10.0 * (x * 1.3).sin() * (-x * 0.08).exp();
        data.push(Point2D::new(x, y)).map_err(ChartError::from)?;
    }
    let full = data.bounds()?.with_padding(5.0);
    let mut viewport = DataViewport::new(full).with_zoom_limits(1.0, 50.0);

    let chart_viewport = config.viewport();
    // The plot area the chart maps data into: the viewport minus margins.
    let plot_area = CHART_MARGINS.apply_to(chart_viewport);

    let mut display: SimulatorDisplay<Rgb565> = SimulatorDisplay::new(config.size);
    let output_settings = OutputSettingsBuilder::new()
        .scale(config.theme.scale())
        .pixel_spacing(config.theme.pixel_spacing())
        .build();
    let mut window = Window::new(config.title, &output_settings);

    let mut pointer = plot_area.center();
    let mut drag_from: Option<Point> = None;
    let mut hit: Option<HitResult> = None;

    println!("Wheel: zoom | Left drag: pan | Hover: nearest point | Right click: reset");

    loop {
        // Draw the current state.
        display
            .clear(config.background_color)
            .map_err(|_| ChartError::RenderingError)?;
        draw_frame(&mut display, &data, &viewport, chart_viewport, hit.as_ref())?;
        window.update(&display);

        // Map simulator events onto the device-independent interaction API.
        for event in window.events() {
            match event {
                SimulatorEvent::Quit => return Ok(()),
                SimulatorEvent::MouseWheel {
                    scroll_delta,
                    direction,
                } => {
                    let mut notches = scroll_delta.y;
                    if direction == MouseWheelDirection::Flipped {
                        notches = -notches;
                    }
                    let mut factor = 1.0;
                    for _ in 0..notches.unsigned_abs() {
                        factor *= ZOOM_STEP;
                    }
                    if notches < 0 {
                        factor = 1.0 / factor;
                    }
                    viewport.zoom_at_screen(factor, pointer, plot_area);
                }
                SimulatorEvent::MouseButtonDown {
                    mouse_btn: MouseButton::Left,
                    point,
                } => drag_from = Some(point),
                SimulatorEvent::MouseButtonUp {
                    mouse_btn: MouseButton::Left,
                    ..
                } => drag_from = None,
                SimulatorEvent::MouseButtonDown {
                    mouse_btn: MouseButton::Right,
                    ..
                } => viewport.reset(),
                SimulatorEvent::MouseMove { point } => {
                    if let Some(from) = drag_from {
                        let delta = point - from;
                        viewport.pan_screen(delta.x, delta.y, plot_area);
                        drag_from = Some(point);
                    }
                    pointer = point;
                }
                _ => {}
            }
        }

        hit = find_nearest_point(&data, &viewport, plot_area, pointer, HIT_RADIUS_PX);

        std::thread::sleep(std::time::Duration::from_millis(config.frame_delay_ms()));
    }
}

/// Draw the chart over the visible window plus the highlight and a status line.
fn draw_frame(
    display: &mut SimulatorDisplay<Rgb565>,
    data: &StaticDataSeries<Point2D, 256>,
    viewport: &DataViewport,
    chart_viewport: Rectangle,
    hit: Option<&HitResult>,
) -> ChartResult<()> {
    let visible = viewport.visible();

    let text_style = MonoTextStyle::new(&FONT_6X10, Rgb565::BLACK);

    // The points in the visible x range and one neighbour on each side, so that
    // the line runs on to the edges. Filtering by y as well would join points
    // that are not neighbours.
    let mut window_points: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    let samples = data.as_slice();
    let first = samples.partition_point(|p| p.x < visible.min_x);
    let end = samples.partition_point(|p| p.x <= visible.max_x);
    for point in &samples[first.saturating_sub(1)..(end + 1).min(samples.len())] {
        window_points.push(*point).map_err(ChartError::from)?;
    }

    if !data.iter_ref().any(|p| viewport.contains(*p)) {
        Text::new(
            "No data in this window - right click to reset",
            Point::new(70, 120),
            text_style,
        )
        .draw(display)
        .map_err(|_| ChartError::RenderingError)?;
    } else {
        // Axes pinned to the visible window make the chart use the same
        // data-to-screen mapping as `DataViewport::data_to_screen`.
        let x_axis = presets::professional_x_axis(visible.min_x, visible.max_x)
            .tick_count(6)
            .show_grid(true)
            .build()?;
        let y_axis = presets::professional_y_axis(visible.min_y, visible.max_y)
            .tick_count(5)
            .show_grid(true)
            .build()?;

        // First the axes and the grid: a chart of one point draws no line.
        let mut one_point: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
        one_point.push(samples[0]).map_err(ChartError::from)?;
        let frame = LineChart::builder()
            .background_color(Rgb565::WHITE)
            .margins(CHART_MARGINS)
            .with_x_axis(x_axis.clone())
            .with_y_axis(y_axis.clone())
            .build()?;
        frame.draw(&one_point, frame.config(), chart_viewport, display)?;

        // Then the line, cut at the plot area: the chart itself does not cut it.
        let line = LineChart::builder()
            .line_color(Rgb565::BLUE)
            .line_width(2)
            .margins(CHART_MARGINS)
            .with_x_axis(
                x_axis
                    .show_line(false)
                    .show_ticks(false)
                    .show_labels(false)
                    .show_grid(false),
            )
            .with_y_axis(
                y_axis
                    .show_line(false)
                    .show_ticks(false)
                    .show_labels(false)
                    .show_grid(false),
            )
            .build()?;
        let mut plot = display.clipped(&CHART_MARGINS.apply_to(chart_viewport));
        line.draw(&window_points, line.config(), chart_viewport, &mut plot)?;
    }

    if let Some(hit) = hit {
        draw_highlight(hit, &HighlightStyle::square(Rgb565::RED, 4), display)?;
        draw_highlight(hit, &HighlightStyle::crosshair(Rgb565::RED, 2), display)?;
    }

    let status = match hit {
        Some(h) => format!(
            "zoom {:.1}x  point #{} ({:.2}, {:.2})  d={:.1}px",
            viewport.zoom_level(),
            h.point_index,
            h.point.x,
            h.point.y,
            (h.distance_sq as f32).sqrt()
        ),
        None => format!(
            "zoom {:.1}x  x {:.2}..{:.2}  y {:.2}..{:.2}",
            viewport.zoom_level(),
            visible.min_x,
            visible.max_x,
            visible.min_y,
            visible.max_y
        ),
    };
    Text::new(&status, Point::new(4, 10), text_style)
        .draw(display)
        .map_err(|_| ChartError::RenderingError)?;

    Ok(())
}
