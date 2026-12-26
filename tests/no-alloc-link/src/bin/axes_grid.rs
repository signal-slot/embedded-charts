//! No-alloc link guard (issue #50): axis builders and presets, range
//! calculation, tick generators, axis and grid styles, grid builders and
//! presets, and the grid system drawn on the Rgb565 null target.
//!
//! The axis scales (`axes::scale`) are not covered here.
#![no_std]
#![no_main]

#[path = "../common.rs"]
mod common;

use common::{NullTarget, H, W};
use core::hint::black_box;
use embedded_charts::axes::{
    presets as axis_presets,
    range::{
        calculate_nice_range, calculate_nice_ranges_from_bounds,
        calculate_nice_ranges_separate_config, presets as range_presets, RangeCalculationConfig,
    },
    Axis, AxisOrientation, AxisPosition, AxisStyle, AxisValue, CustomAxisBuilder,
    CustomTickGenerator, LabelStyle, LinearAxis, LinearAxisBuilder, LinearTickGenerator,
    LogTickGenerator, TextAlignment, Tick, TickGenerator, TickStyle,
};
use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
use embedded_charts::grid::{
    builder::presets as grid_presets, CustomGrid, CustomGridBuilder, DefaultGridRenderer, Grid,
    GridBuilder, GridContainer, GridLineStyle, GridOrientation, GridRenderer, GridSpacing,
    GridStyle, GridSystem, GridVisibility, LinearGrid, LinearGridBuilder, MajorGridStyle,
    MinorGridStyle, TickAlignedGrid, TickBasedGrid, TickBasedGridBuilder,
};
use embedded_charts::style::{LinePattern, LineStyle};
use embedded_graphics::{
    geometry::Size,
    pixelcolor::{Rgb565, RgbColor},
    prelude::Point,
    primitives::Rectangle,
};

/// Folds a non-drawing result into the checksum.
fn mix(sum: &mut u32, value: u32) {
    *sum = sum.rotate_left(5).wrapping_add(value);
}

fn mix_f32(sum: &mut u32, value: f32) {
    mix(sum, value.to_bits());
}

fn mix_ticks<T: AxisValue, G: TickGenerator<T>>(sum: &mut u32, generator: &G, min: T, max: T) {
    mix(sum, generator.preferred_tick_count() as u32);
    for tick in &generator.generate_ticks(black_box(min), black_box(max), black_box(16)) {
        mix_f32(sum, tick.value.to_f32());
        mix(sum, u32::from(tick.is_major));
        mix(sum, tick.label.as_ref().map_or(0, |l| l.len() as u32));
    }
}

/// Every drawing and query path of a built axis.
fn use_axis<T: AxisValue>(
    sum: &mut u32,
    axis: &LinearAxis<T, Rgb565>,
    viewport: Rectangle,
    target: &mut NullTarget,
) {
    let _ = axis.draw(viewport, target);
    let _ = axis.draw_axis_only(viewport, target);
    let _ = axis.draw_grid_lines(viewport, viewport, target);
    mix(sum, axis.required_space());
    mix_f32(sum, axis.min().to_f32());
    mix_f32(sum, axis.max().to_f32());
    mix(sum, axis.orientation() as u32);
    mix(sum, axis.position() as u32);
    mix(sum, axis.style().label_offset);
    let pixel = axis.transform_value(black_box(axis.max()), viewport);
    mix(sum, pixel as u32);
    mix_f32(sum, axis.inverse_transform(pixel, viewport).to_f32());
    mix_ticks(sum, axis.tick_generator(), axis.min(), axis.max());
}

fn custom_style() -> AxisStyle<Rgb565> {
    let major = TickStyle::new(Rgb565::WHITE, black_box(4))
        .with_line(LineStyle::solid(Rgb565::WHITE))
        .with_color(black_box(Rgb565::CYAN))
        .with_width(black_box(2))
        .with_length(black_box(5))
        .visible();
    let minor = TickStyle::new(Rgb565::BLUE, black_box(2)).hidden();
    let labels = LabelStyle::new(Rgb565::WHITE)
        .with_color(black_box(Rgb565::YELLOW))
        .with_font_size(black_box(6))
        .with_alignment(black_box(TextAlignment::End))
        .with_rotation(black_box(90))
        .visible();
    let hidden = LabelStyle::new(Rgb565::WHITE).hidden();
    let style = AxisStyle::new()
        .with_axis_line(LineStyle::solid(Rgb565::GREEN))
        .with_major_ticks(major)
        .with_minor_ticks(minor)
        .with_labels(hidden)
        .without_grid_lines()
        .with_grid_lines(LineStyle::solid(Rgb565::MAGENTA))
        .with_labels(labels)
        .with_label_offset(black_box(3));
    black_box(style)
}

/// Both axis builders and every preset, for one value type.
fn axes<T: AxisValue>(sum: &mut u32, lo: T, mid: T, hi: T, target: &mut NullTarget) {
    let viewport = Rectangle::new(Point::zero(), Size::new(W, H));

    // Every setter of the linear builder.
    if let Ok(axis) = LinearAxisBuilder::<T, Rgb565>::new(
        black_box(AxisOrientation::Horizontal),
        black_box(AxisPosition::Top),
    )
    .range(lo, mid)
    .min(black_box(lo))
    .max(black_box(hi))
    .tick_count(black_box(4))
    .with_minor_ticks(black_box(3))
    .without_minor_ticks()
    .with_minor_ticks(black_box(2))
    .minimal_style()
    .professional_style()
    .style(custom_style())
    .show_line(black_box(true))
    .show_ticks(black_box(true))
    .show_labels(black_box(true))
    .show_grid(black_box(true))
    .build()
    {
        use_axis(sum, &axis, viewport, target);
    }

    // The custom builder.
    if let Ok(axis) = CustomAxisBuilder::<T, Rgb565>::new(
        black_box(AxisOrientation::Vertical),
        black_box(AxisPosition::Right),
    )
    .range(black_box(lo), black_box(hi))
    .add_major_tick(lo, black_box("lo"))
    .add_minor_tick(mid)
    .add_major_tick(hi, black_box("hi"))
    .style(custom_style())
    .show_line(black_box(true))
    .show_ticks(black_box(true))
    .show_labels(black_box(true))
    .show_grid(black_box(false))
    .build()
    {
        use_axis(sum, &axis, viewport, target);
    }

    let presets = [
        axis_presets::x_axis_bottom(black_box(lo), black_box(hi)),
        axis_presets::y_axis_left(black_box(lo), black_box(hi)),
        axis_presets::minimal_x_axis(black_box(lo), black_box(hi)),
        axis_presets::minimal_y_axis(black_box(lo), black_box(hi)),
        axis_presets::professional_x_axis(black_box(lo), black_box(hi)),
        axis_presets::professional_y_axis(black_box(lo), black_box(hi)),
        axis_presets::time_axis(black_box(lo), black_box(hi)),
    ];
    for builder in presets {
        if let Ok(axis) = builder.build() {
            use_axis(sum, &axis, viewport, target);
        }
    }
}

fn ranges(sum: &mut u32) {
    let configs = [
        range_presets::standard(),
        range_presets::tight(),
        range_presets::loose(),
        range_presets::time_series(),
        range_presets::percentage(),
        RangeCalculationConfig::new()
            .with_target_tick_count(black_box(7))
            .with_zero_threshold(black_box(0.2))
            .with_negative_margin(black_box(1.3))
            .with_far_from_zero_margin(black_box(0.7)),
    ];
    // Zero-based, far from zero, negative, swapped and the three empty ranges.
    let inputs: [(f32, f32); 7] = [
        (8.0, 35.0),
        (100.0, 150.0),
        (-20.0, 40.0),
        (10.0, 2.0),
        (0.0, 0.0),
        (5.0, 5.0),
        (-5.0, -5.0),
    ];
    for config in configs {
        for (min, max) in black_box(inputs) {
            let (lo, hi) = calculate_nice_range(min, max, black_box(config));
            mix_f32(sum, lo);
            mix_f32(sum, hi);
        }
    }

    let mut series: StaticDataSeries<Point2D, 4> = StaticDataSeries::new();
    let _ = series.push(Point2D::new(black_box(1.0), black_box(8.0)));
    let _ = series.push(Point2D::new(black_box(9.0), black_box(35.0)));
    if let Ok(bounds) = series.bounds() {
        let [standard, tight, ..] = configs;
        for (x, y) in [
            calculate_nice_ranges_from_bounds(&bounds, black_box(standard)),
            calculate_nice_ranges_separate_config(&bounds, black_box(tight), black_box(standard)),
        ] {
            for value in [x.0, x.1, y.0, y.1] {
                mix_f32(sum, value);
            }
        }
    }

    if let Ok(axis) = axis_presets::percentage_axis().build() {
        mix(sum, axis.required_space());
    }
}

fn ticks(sum: &mut u32) {
    let mut linear = LinearTickGenerator::new(black_box(5)).with_minor_ticks(black_box(4));
    mix_ticks(sum, &linear, 0.0f32, 10.0);
    mix_ticks(sum, &linear, -50i32, 50);
    TickGenerator::<f32>::set_preferred_tick_count(&mut linear, black_box(3));
    let linear = linear.without_minor_ticks();
    mix_ticks(sum, &linear, -0.5f32, 0.5);
    mix_ticks(sum, &linear, 0i32, 1000);

    let mut custom = CustomTickGenerator::<f32>::new()
        .add_major_tick(black_box(1.0), black_box("one"))
        .add_minor_tick(black_box(2.0));
    mix_ticks(sum, &custom, 0.0, 10.0);
    custom.set_preferred_tick_count(black_box(9));
    custom.clear();
    mix_ticks(sum, &custom, 0.0, 10.0);
    let custom_i32 = CustomTickGenerator::<i32>::new()
        .add_major_tick(black_box(1), black_box("one"))
        .add_minor_tick(black_box(2));
    mix_ticks(sum, &custom_i32, 0, 10);

    mix_ticks(sum, &LogTickGenerator::new(), 1.0, 10_000.0);
    mix_ticks(
        sum,
        &LogTickGenerator::with_base(black_box(2.0)).with_minor_ticks(),
        0.5,
        64.0,
    );

    let unlabeled = black_box(Tick::major_unlabeled(black_box(3i32)));
    mix(sum, unlabeled.value as u32);
}

fn grid_style(pattern: LinePattern) -> GridStyle<Rgb565> {
    let line = GridLineStyle::new(LineStyle::solid(Rgb565::WHITE))
        .with_line_style(LineStyle::solid(Rgb565::GREEN))
        .with_anti_alias(false)
        .with_opacity(black_box(0.8));
    let major = MajorGridStyle::new(LineStyle::solid(Rgb565::WHITE))
        .with_line(line.clone())
        .with_color(black_box(Rgb565::CYAN))
        .with_width(black_box(1))
        .with_pattern(black_box(pattern))
        .with_opacity(black_box(0.9))
        .with_spacing(black_box(8.0))
        .with_enabled(black_box(true));
    let minor = MinorGridStyle::new(LineStyle::solid(Rgb565::BLUE))
        .with_line(line)
        .with_color(black_box(Rgb565::BLUE))
        .with_width(black_box(1))
        .with_pattern(black_box(pattern))
        .with_opacity(black_box(0.5))
        .with_spacing(black_box(4.0))
        .with_enabled(black_box(true))
        .with_subdivisions(black_box(2));
    let style = GridStyle::from_parts(major.clone(), minor.clone())
        .with_major(major)
        .with_minor(minor)
        .with_opacity(black_box(0.7))
        .with_visibility(black_box(GridVisibility::all()))
        .with_major_enabled(black_box(true))
        .with_minor_enabled(black_box(true))
        .with_major_spacing(black_box(10.0))
        .with_minor_spacing(black_box(5.0));
    black_box(style)
}

fn visibilities(sum: &mut u32) {
    for v in black_box([
        GridVisibility::new(true, false, true, false),
        GridVisibility::none()
            .with_horizontal(black_box(true))
            .with_vertical(black_box(true))
            .with_major(black_box(true))
            .with_minor(black_box(false)),
        GridVisibility::major_only(),
        GridVisibility::horizontal_only(),
        GridVisibility::vertical_only(),
    ]) {
        mix(sum, u32::from(v.any_visible()));
        mix(sum, u32::from(v.major_visible()));
        mix(sum, u32::from(v.minor_visible()));
    }
}

/// Every method of the [`Grid`] trait.
fn use_grid<G: Grid<Rgb565> + 'static>(
    sum: &mut u32,
    grid: &mut G,
    viewport: Rectangle,
    target: &mut NullTarget,
) {
    grid.set_visible(black_box(true));
    grid.set_spacing(black_box(6.0));
    let style = grid.style().clone();
    grid.set_style(style);
    let _ = grid.draw(viewport, target);
    for position in grid.calculate_positions(viewport) {
        mix(sum, position as u32);
    }
    mix_f32(sum, grid.spacing());
    mix(sum, grid.orientation() as u32);
    mix(sum, u32::from(grid.is_visible()));
    mix(sum, u32::from(black_box(grid.as_any()).is::<G>()));
}

/// The standalone grid types and their builders.
fn grids(sum: &mut u32, target: &mut NullTarget) {
    let viewport = Rectangle::new(Point::zero(), Size::new(W, H));

    for spacing in black_box([
        GridSpacing::Pixels(8),
        GridSpacing::DataUnits(2.0),
        GridSpacing::Auto,
    ]) {
        let mut grid: LinearGrid<Rgb565> = LinearGridBuilder::new(GridOrientation::Horizontal)
            .spacing(spacing)
            .build();
        let _ = grid.draw(viewport, target);
        use_grid(sum, &mut grid, viewport, target);
    }
    let mut linear = LinearGridBuilder::<Rgb565>::horizontal()
        .spacing_pixels(black_box(10))
        .spacing_data_units(black_box(3.0))
        .spacing_auto()
        .style(grid_style(LinePattern::Dashed))
        .visible(black_box(true))
        .build();
    use_grid(sum, &mut linear, viewport, target);
    let mut linear = LinearGridBuilder::<Rgb565>::vertical()
        .spacing_pixels(black_box(12))
        .build()
        .with_style(grid_style(LinePattern::Dotted))
        .with_visibility(black_box(true));
    use_grid(sum, &mut linear, viewport, target);

    // Tick-based grids, f32 and i32, aligned with axes.
    let mut ticked: TickBasedGrid<f32, Rgb565> =
        TickBasedGridBuilder::new(GridOrientation::Horizontal)
            .style(grid_style(LinePattern::DashDot))
            .visible(black_box(true))
            .major_ticks_only(black_box(false))
            .build();
    use_grid(sum, &mut ticked, viewport, target);
    if let Ok(axis) = axis_presets::professional_y_axis(black_box(0.0f32), 100.0).build() {
        let _ = ticked.draw_with_axis(viewport, &axis, target);
        ticked.set_major_ticks_only(black_box(true));
        mix(sum, u32::from(ticked.is_major_ticks_only()));
        for position in ticked.calculate_tick_positions(viewport, &axis) {
            mix(sum, position as u32);
        }
    }
    let mut ticked: TickBasedGrid<i32, Rgb565> = TickBasedGridBuilder::vertical()
        .major_ticks_only(black_box(true))
        .build();
    use_grid(sum, &mut ticked, viewport, target);
    if let Ok(axis) = axis_presets::x_axis_bottom(black_box(0i32), 100).build() {
        let _ = ticked.draw_with_axis(viewport, &axis, target);
        for position in ticked.calculate_tick_positions(viewport, &axis) {
            mix(sum, position as u32);
        }
    }
    let horizontal: TickBasedGrid<i32, Rgb565> = TickBasedGridBuilder::horizontal().build();
    let vertical: TickBasedGrid<f32, Rgb565> = TickBasedGridBuilder::vertical().build();
    let _ = black_box(horizontal).draw(viewport, target);
    let _ = black_box(vertical).draw(viewport, target);

    // Custom grids.
    let mut custom = CustomGridBuilder::<Rgb565>::horizontal()
        .add_line(black_box(5))
        .add_lines(&black_box([11, 17]))
        .evenly_spaced(black_box(20), black_box(44), black_box(4))
        .style(grid_style(LinePattern::Solid))
        .visible(black_box(true))
        .build();
    use_grid(sum, &mut custom, viewport, target);
    custom.clear_lines();
    let _ = custom.add_line(black_box(9));
    custom.add_lines(&black_box([13, 21]));
    use_grid(sum, &mut custom, viewport, target);
    for builder in [
        CustomGridBuilder::<Rgb565>::vertical(),
        CustomGridBuilder::new(GridOrientation::Vertical),
    ] {
        let mut grid = builder.add_line(black_box(30)).build();
        use_grid(sum, &mut grid, viewport, target);
    }
    let mut custom: CustomGrid<Rgb565> = CustomGrid::vertical()
        .with_lines(&black_box([7, 19]))
        .with_style(grid_style(LinePattern::Custom));
    use_grid(sum, &mut custom, viewport, target);

    // The renderer on its own, sloped lines included.
    for pattern in black_box([
        LinePattern::Solid,
        LinePattern::Dashed,
        LinePattern::Dotted,
        LinePattern::DashDot,
        LinePattern::Custom,
    ]) {
        let style = LineStyle::solid(Rgb565::WHITE).pattern(pattern);
        let start = black_box(Point::new(1, 2));
        let end = black_box(Point::new(60, 40));
        let renderer = DefaultGridRenderer;
        let _ = renderer.draw_major_line(start, end, &style, target);
        let _ = renderer.draw_minor_line(start, end, &style, target);
        let _ = renderer.draw_grid_line(start, end, &style, target);
    }
}

/// `GridBuilder`, the grid presets and the grid system.
fn grid_systems(sum: &mut u32, target: &mut NullTarget) {
    let viewport = Rectangle::new(Point::new(4, 4), Size::new(W - 8, H - 8));
    let style = grid_style(LinePattern::Dashed);

    let built = [
        GridBuilder::<Rgb565>::new()
            .horizontal_linear(black_box(GridSpacing::Pixels(8)))
            .vertical_linear(black_box(GridSpacing::Auto))
            .style(style.clone())
            .major_grid(style.major.clone())
            .minor_grid(style.minor.clone())
            .visibility(black_box(GridVisibility::all()))
            .opacity(black_box(0.6))
            .enabled(black_box(true))
            .build(),
        GridSystem::<Rgb565>::builder()
            .horizontal_tick_based_f32()
            .vertical_tick_based_f32()
            .professional()
            .dashed()
            .build(),
        GridBuilder::<Rgb565>::new()
            .horizontal_tick_based_i32()
            .vertical_tick_based_i32()
            .minimal()
            .build(),
        GridBuilder::<Rgb565>::new()
            .horizontal_custom(&black_box([6, 12]))
            .vertical_custom(&black_box([10, 30]))
            .build(),
        grid_presets::professional_grid(),
        grid_presets::minimal_grid(),
        grid_presets::dashed_grid(),
        grid_presets::tick_aligned_grid_f32(),
        grid_presets::tick_aligned_grid_i32(),
        grid_presets::horizontal_only_grid(),
        grid_presets::vertical_only_grid(),
    ];
    for grid in &built {
        let _ = grid.draw(viewport, target);
        mix(sum, u32::from(grid.is_enabled()));
    }

    // A system assembled by hand, with every ready-made style.
    let mut system: GridSystem<Rgb565> = GridSystem::new();
    system.set_horizontal_grid(GridContainer::Linear(LinearGrid::horizontal(black_box(
        GridSpacing::Auto,
    ))));
    system.set_vertical_grid(GridContainer::Linear(LinearGrid::vertical(black_box(
        GridSpacing::Auto,
    ))));
    for style in [
        GridStyle::new(),
        GridStyle::professional(),
        GridStyle::minimal(),
        GridStyle::dashed(),
    ] {
        system.set_style(black_box(style));
        system.set_enabled(black_box(true));
        let _ = system.draw(viewport, target);
        mix(sum, u32::from(system.style().visibility.any_visible()));

        // Grid lines at the ticks of f32 and of i32 axes.
        let x = axis_presets::x_axis_bottom(black_box(0.0f32), 10.0).build();
        let y = axis_presets::y_axis_left(black_box(0.0f32), 100.0).build();
        if let (Ok(x), Ok(y)) = (x, y) {
            let _ = system.draw_with_axes(viewport, Some(&x), Some(&y), target);
        }
        let x = axis_presets::x_axis_bottom(black_box(0i32), 10).build();
        let y = axis_presets::y_axis_left(black_box(0i32), 100).build();
        if let (Ok(x), Ok(y)) = (x, y) {
            let _ = system.draw_with_axes(viewport, Some(&x), Some(&y), target);
        }
    }
    for container in [system.horizontal_grid(), system.vertical_grid()]
        .into_iter()
        .flatten()
    {
        let _ = container.draw(viewport, target);
        mix(sum, u32::from(container.is_visible()));
    }
}

#[cfg_attr(target_arch = "arm", cortex_m_rt::entry)]
#[cfg_attr(target_arch = "riscv32", riscv_rt::entry)]
fn main() -> ! {
    let mut target = NullTarget::new();
    let mut sum = 0u32;

    axes(
        &mut sum,
        black_box(0.0f32),
        black_box(50.0),
        black_box(100.0),
        &mut target,
    );
    axes(
        &mut sum,
        black_box(-20i32),
        black_box(10),
        black_box(40),
        &mut target,
    );
    ranges(&mut sum);
    ticks(&mut sum);
    visibilities(&mut sum);
    grids(&mut sum, &mut target);
    grid_systems(&mut sum, &mut target);

    black_box((sum, target.checksum()));
    loop {
        core::hint::spin_loop();
    }
}
