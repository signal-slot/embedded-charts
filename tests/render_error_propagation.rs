//! A failing display must be reported by the drawing functions a user can call
//! directly: the render helpers, axes, grids and legends. Charts are covered by
//! `draw_error_propagation.rs`.
//!
//! [`FailingDisplay`] counts the drawing calls it receives (`draw_iter`,
//! `fill_contiguous`, `fill_solid` and `clear`) and returns an error from
//! exactly one of them; every later call succeeds again, so a swallowed error
//! cannot be masked by a following one. Each case first draws without a fault,
//! requires `Ok` and at least one call, then draws once per counted call,
//! failing that call, and requires `Err` every time. No call position is
//! skipped, so the scenes are kept small.

use embedded_charts::style::{FillStyle, LinePattern, LineStyle, StrokeStyle};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// The error of [`FailingDisplay`].
#[derive(Debug, PartialEq, Eq)]
struct DisplayFailed;

/// Draws nothing; fails the drawing call number `fail_at` (from 1).
struct FailingDisplay {
    calls: usize,
    fail_at: Option<usize>,
}

impl FailingDisplay {
    fn new(fail_at: Option<usize>) -> Self {
        Self { calls: 0, fail_at }
    }

    fn call(&mut self) -> Result<(), DisplayFailed> {
        self.calls += 1;
        if self.fail_at == Some(self.calls) {
            Err(DisplayFailed)
        } else {
            Ok(())
        }
    }
}

impl OriginDimensions for FailingDisplay {
    fn size(&self) -> Size {
        Size::new(160, 120)
    }
}

impl DrawTarget for FailingDisplay {
    type Color = Rgb565;
    type Error = DisplayFailed;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), DisplayFailed>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        pixels.into_iter().for_each(drop);
        self.call()
    }

    fn fill_contiguous<I>(&mut self, _area: &Rectangle, colors: I) -> Result<(), DisplayFailed>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        colors.into_iter().for_each(drop);
        self.call()
    }

    fn fill_solid(&mut self, _area: &Rectangle, _color: Rgb565) -> Result<(), DisplayFailed> {
        self.call()
    }

    fn clear(&mut self, _color: Rgb565) -> Result<(), DisplayFailed> {
        self.call()
    }
}

/// Fail each drawing call of `draw` in turn.
#[track_caller]
fn check<E: core::fmt::Debug>(name: &str, draw: impl Fn(&mut FailingDisplay) -> Result<(), E>) {
    let mut display = FailingDisplay::new(None);
    if let Err(e) = draw(&mut display) {
        panic!("{name}: draw without a fault failed: {e:?}");
    }
    let n = display.calls;
    assert!(n > 0, "{name}: nothing was drawn");
    eprintln!("{name}: N={n}");

    let mut swallowed = Vec::new();
    for fail_at in 1..=n {
        let mut display = FailingDisplay::new(Some(fail_at));
        let result = draw(&mut display);
        assert!(
            display.calls >= fail_at,
            "{name}: call {fail_at} of {n} was never made"
        );
        if result.is_ok() {
            swallowed.push(fail_at);
        }
    }
    assert!(
        swallowed.is_empty(),
        "{name}: Ok although the display failed, at calls {swallowed:?} of {n}"
    );
}

// The harness itself: it has to reject a dropped error and an empty scene.

#[test]
#[should_panic(expected = "Ok although the display failed")]
fn harness_reports_a_swallowed_error() {
    check("swallowing", |d| {
        d.clear(Rgb565::BLACK)?;
        let _ = d.clear(Rgb565::BLACK);
        d.clear(Rgb565::BLACK)
    });
}

#[test]
#[should_panic(expected = "nothing was drawn")]
fn harness_reports_an_empty_scene() {
    check("empty", |_| Ok::<(), DisplayFailed>(()));
}

const PATTERNS: [LinePattern; 5] = [
    LinePattern::Solid,
    LinePattern::Dashed,
    LinePattern::Dotted,
    LinePattern::DashDot,
    LinePattern::Custom,
];

fn line_style(width: u32) -> LineStyle<Rgb565> {
    LineStyle::solid(Rgb565::WHITE).width(width)
}

fn plot() -> Rectangle {
    Rectangle::new(Point::new(30, 20), Size::new(100, 70))
}

/// `src/render/base.rs`: `ChartRenderer`, `PrimitiveRenderer` and
/// `TextRenderer`.
mod render_helpers {
    use super::*;
    use embedded_charts::render::{text::TextRenderer, ChartRenderer, PrimitiveRenderer};
    use embedded_charts::style::{
        GradientDirection, LinearGradient, PatternFill, PatternType, RadialGradient,
    };
    use embedded_graphics::mono_font::{ascii::FONT_6X10, MonoTextStyle};

    const DIRECTIONS: [GradientDirection; 4] = [
        GradientDirection::Horizontal,
        GradientDirection::Vertical,
        GradientDirection::Diagonal,
        GradientDirection::ReverseDiagonal,
    ];

    /// Small, because the diagonal gradient draws it pixel by pixel.
    fn small() -> Rectangle {
        Rectangle::new(Point::new(5, 5), Size::new(12, 9))
    }

    fn linear(direction: GradientDirection) -> LinearGradient<Rgb565> {
        LinearGradient::simple(Rgb565::RED, Rgb565::BLUE, direction).unwrap()
    }

    fn radial() -> RadialGradient<Rgb565> {
        RadialGradient::simple(Rgb565::RED, Rgb565::BLUE, Point::new(50, 50)).unwrap()
    }

    fn fills() -> Vec<(String, FillStyle<Rgb565>)> {
        let mut fills = vec![
            ("solid".to_string(), FillStyle::solid(Rgb565::GREEN)),
            ("radial".to_string(), FillStyle::radial_gradient(radial())),
            (
                "pattern".to_string(),
                FillStyle::pattern(PatternFill::new(
                    Rgb565::RED,
                    Rgb565::BLUE,
                    PatternType::Checkerboard { size: 2 },
                )),
            ),
        ];
        for direction in DIRECTIONS {
            fills.push((
                format!("linear {direction:?}"),
                FillStyle::linear_gradient(linear(direction)),
            ));
        }
        fills
    }

    /// Stroke only, fill only and both.
    #[allow(clippy::type_complexity)]
    fn stroke_and_fill() -> [(
        &'static str,
        Option<StrokeStyle<Rgb565>>,
        Option<FillStyle<Rgb565>>,
    ); 3] {
        let stroke = StrokeStyle::new(Rgb565::WHITE, 2);
        let fill = FillStyle::solid(Rgb565::GREEN);
        [
            ("stroke", Some(stroke), None),
            ("fill", None, Some(fill.clone())),
            ("stroke and fill", Some(stroke), Some(fill)),
        ]
    }

    #[test]
    fn lines() {
        let points = [
            Point::new(5, 5),
            Point::new(60, 40),
            Point::new(90, 40),
            Point::new(90, 80),
        ];
        for width in [1, 3] {
            let style = line_style(width);
            check(&format!("draw_line {width}"), |d| {
                ChartRenderer::draw_line(points[0], points[1], &style, d)
            });
            check(&format!("draw_polyline {width}"), |d| {
                ChartRenderer::draw_polyline(&points, &style, d)
            });
            check(&format!("draw_grid {width}"), |d| {
                ChartRenderer::draw_grid(plot(), Size::new(25, 20), &style, d)
            });
        }
    }

    #[test]
    fn filled_rectangles_and_areas() {
        for (name, fill) in fills() {
            check(&format!("draw_filled_rectangle {name}"), |d| {
                ChartRenderer::draw_filled_rectangle(small(), &fill, d)
            });
        }
        check("clear_area", |d| {
            ChartRenderer::clear_area(small(), Rgb565::BLACK, d)
        });
    }

    #[test]
    fn rectangles_and_circles() {
        for (name, stroke, fill) in stroke_and_fill() {
            check(&format!("draw_rectangle {name}"), |d| {
                ChartRenderer::draw_rectangle(plot(), stroke.as_ref(), fill.as_ref(), d)
            });
            check(&format!("draw_circle {name}"), |d| {
                ChartRenderer::draw_circle(
                    Point::new(60, 60),
                    20,
                    stroke.as_ref(),
                    fill.as_ref(),
                    d,
                )
            });
        }
    }

    #[cfg(feature = "color-support")]
    #[test]
    fn rgb565_gradients() {
        for direction in DIRECTIONS {
            let gradient = linear(direction);
            check(
                &format!("draw_linear_gradient_rect_rgb565 {direction:?}"),
                |d| ChartRenderer::draw_linear_gradient_rect_rgb565(small(), &gradient, d),
            );
        }
        let gradient = radial();
        check("draw_radial_gradient_rect_rgb565", |d| {
            ChartRenderer::draw_radial_gradient_rect_rgb565(small(), &gradient, d)
        });
    }

    #[test]
    fn triangles_and_diamonds() {
        // A flat top, a flat bottom, a general triangle and a degenerate one.
        let triangles = [
            [(10, 10), (40, 10), (25, 30)],
            [(25, 10), (10, 30), (40, 30)],
            [(10, 10), (50, 20), (20, 35)],
            [(10, 10), (30, 10), (50, 10)],
        ];
        for (name, stroke, fill) in stroke_and_fill() {
            for (i, t) in triangles.iter().enumerate() {
                let [a, b, c] = t.map(|(x, y)| Point::new(x, y));
                check(&format!("draw_triangle {i} {name}"), |d| {
                    PrimitiveRenderer::draw_triangle(a, b, c, stroke.as_ref(), fill.as_ref(), d)
                });
            }
            check(&format!("draw_diamond {name}"), |d| {
                PrimitiveRenderer::draw_diamond(
                    Point::new(60, 60),
                    16,
                    stroke.as_ref(),
                    fill.as_ref(),
                    d,
                )
            });
        }
    }

    #[test]
    fn text() {
        let style = MonoTextStyle::new(&FONT_6X10, Rgb565::WHITE);
        check("draw_text", |d| {
            TextRenderer::draw_text("ab\ncd", Point::new(5, 5), &style, d)
        });
        check("draw_centered_text", |d| {
            TextRenderer::draw_centered_text("abc", plot(), &style, &FONT_6X10, d)
        });
    }
}

/// `src/render/base.rs`: `EnhancedChartRenderer` and `AnimationFrameRenderer`.
/// They draw through a chart the caller passes in; [`Probe`] is such a chart,
/// so the cases need no chart feature.
mod chart_renderers {
    use super::*;
    use embedded_charts::chart::traits::Chart;
    use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
    use embedded_charts::error::{ChartError, ChartResult};
    use embedded_charts::render::EnhancedChartRenderer;

    /// Makes two drawing calls and reports either one failing.
    struct Probe;

    type Data = StaticDataSeries<Point2D, 4>;

    fn draw_probe<D: DrawTarget<Color = Rgb565>>(target: &mut D) -> ChartResult<()> {
        for x in [0, 4] {
            target
                .fill_solid(
                    &Rectangle::new(Point::new(x, 0), Size::new(2, 2)),
                    Rgb565::WHITE,
                )
                .map_err(|_| ChartError::RenderingError)?;
        }
        Ok(())
    }

    impl Chart<Rgb565> for Probe {
        type Data = Data;
        type Config = ();

        fn draw<D>(&self, _: &Data, _: &(), _: Rectangle, target: &mut D) -> ChartResult<()>
        where
            D: DrawTarget<Color = Rgb565>,
        {
            draw_probe(target)
        }
    }

    #[test]
    fn render_chart_and_clear_viewport() {
        let data = Data::new();
        check("EnhancedChartRenderer::render_chart", |d| {
            EnhancedChartRenderer::render_chart(&Probe, &data, &(), plot(), d)
        });
        check("EnhancedChartRenderer::clear_viewport", |d| {
            EnhancedChartRenderer::clear_viewport(plot(), Rgb565::BLACK, d)
        });
    }

    #[cfg(feature = "animations")]
    mod animated {
        use super::*;
        use embedded_charts::animation::{ChartAnimator, EasingFunction, Progress};
        use embedded_charts::chart::traits::{AnimatedChart, AnimationRenderer};
        use embedded_charts::render::AnimationFrameRenderer;

        impl AnimatedChart<Rgb565> for Probe {
            type AnimatedData = f32;

            fn draw_animated<D>(
                &self,
                _: &Data,
                _: &(),
                _: Rectangle,
                target: &mut D,
                _: Progress,
            ) -> ChartResult<()>
            where
                D: DrawTarget<Color = Rgb565>,
            {
                draw_probe(target)
            }

            fn create_transition_animator(
                &self,
                from: f32,
                to: f32,
                easing: EasingFunction,
            ) -> ChartAnimator<f32> {
                ChartAnimator::new(from, to, easing)
            }

            fn extract_animated_data(&self, _: &Data) -> ChartResult<f32> {
                Ok(0.0)
            }
        }

        impl AnimationRenderer<Rgb565> for Probe {
            fn needs_frame_update(&self) -> bool {
                true
            }

            fn frame_rate(&self) -> u32 {
                60
            }

            fn set_frame_rate(&mut self, _: u32) {}
        }

        #[test]
        fn animated_renderers() {
            let data = Data::new();
            let frames = AnimationFrameRenderer::new(60);
            check("AnimationFrameRenderer::render_animated_chart", |d| {
                frames.render_animated_chart(&Probe, &data, &(), plot(), d)
            });
            check("EnhancedChartRenderer::render_animated_chart", |d| {
                EnhancedChartRenderer::render_animated_chart(&Probe, &data, &(), plot(), d)
            });
            check("EnhancedChartRenderer::update_and_render", |d| {
                EnhancedChartRenderer::update_and_render(&mut Probe, &data, 16, &(), plot(), d)
            });
        }
    }
}

/// `LinearAxis` and the public methods of its renderer.
mod axes {
    use super::*;
    use embedded_charts::axes::{
        Axis, AxisOrientation, AxisPosition, AxisRenderer, AxisStyle, DefaultAxisRenderer,
        LinearAxis,
    };

    #[test]
    fn linear_axes() {
        use AxisOrientation::{Horizontal, Vertical};
        for (orientation, position) in [
            (Horizontal, AxisPosition::Bottom),
            (Horizontal, AxisPosition::Top),
            (Vertical, AxisPosition::Left),
            (Vertical, AxisPosition::Right),
        ] {
            for width in [1, 3] {
                let axis: LinearAxis<f32, Rgb565> =
                    LinearAxis::new(0.0, 100.0, orientation, position)
                        .with_style(
                            AxisStyle::new()
                                .with_axis_line(line_style(width))
                                .with_grid_lines(line_style(width)),
                        )
                        .show_line(true)
                        .show_ticks(true)
                        .show_labels(true)
                        .show_grid(true);
                let name = format!("{position:?} axis {width}");
                check(&format!("{name}: draw"), |d| axis.draw(plot(), d));
                check(&format!("{name}: draw_axis_only"), |d| {
                    axis.draw_axis_only(plot(), d)
                });
                check(&format!("{name}: draw_grid_lines"), |d| {
                    axis.draw_grid_lines(plot(), plot(), d)
                });
            }
        }
    }

    #[test]
    fn axis_renderer() {
        let renderer = DefaultAxisRenderer::<Rgb565>::new();
        let start = Point::new(30, 40);
        for width in [1, 3] {
            let style = line_style(width);
            // A straight and a slanted line take different paths.
            for end in [Point::new(90, 40), Point::new(90, 70)] {
                check(&format!("draw_axis_line {end:?} {width}"), |d| {
                    renderer.draw_axis_line(start, end, &style, d)
                });
                check(&format!("renderer draw_grid_line {end:?} {width}"), |d| {
                    renderer.draw_grid_line(start, end, &style, d)
                });
            }
            for orientation in [AxisOrientation::Horizontal, AxisOrientation::Vertical] {
                check(&format!("draw_tick {orientation:?} {width}"), |d| {
                    renderer.draw_tick(start, 5, orientation, &style, d)
                });
            }
        }
        check("draw_label", |d| renderer.draw_label("12.5", start, d));
    }
}

/// Every public grid type, drawn directly.
mod grids {
    use super::*;
    use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
    use embedded_charts::grid::{
        CustomGrid, DefaultGridRenderer, Grid, GridContainer, GridOrientation, GridRenderer,
        GridSpacing, GridStyle, GridSystem, LinearGrid, MajorGridStyle, TickAlignedGrid,
        TickBasedGrid,
    };

    const ORIENTATIONS: [GridOrientation; 2] =
        [GridOrientation::Horizontal, GridOrientation::Vertical];

    fn grid_style(pattern: LinePattern, width: u32) -> GridStyle<Rgb565> {
        GridStyle::new().with_major(MajorGridStyle::new(line_style(width).pattern(pattern)))
    }

    fn linear(o: GridOrientation, p: LinePattern, width: u32) -> LinearGrid<Rgb565> {
        LinearGrid::new(o, GridSpacing::Pixels(30)).with_style(grid_style(p, width))
    }

    fn custom(o: GridOrientation, p: LinePattern, width: u32) -> CustomGrid<Rgb565> {
        CustomGrid::new(o)
            .with_lines(&[40, 70])
            .with_style(grid_style(p, width))
    }

    fn ticks<T>(o: GridOrientation, p: LinePattern) -> TickBasedGrid<T, Rgb565>
    where
        T: Copy + PartialOrd + core::fmt::Display,
    {
        TickBasedGrid::new(o).with_style(grid_style(p, 1))
    }

    fn x_axis() -> LinearAxis<f32, Rgb565> {
        LinearAxis::new(0.0, 10.0, AxisOrientation::Horizontal, AxisPosition::Bottom)
    }

    fn y_axis() -> LinearAxis<f32, Rgb565> {
        LinearAxis::new(0.0, 100.0, AxisOrientation::Vertical, AxisPosition::Left)
    }

    #[test]
    fn linear_and_custom_grids() {
        for orientation in ORIENTATIONS {
            for pattern in PATTERNS {
                for width in [1, 3] {
                    let grid = linear(orientation, pattern, width);
                    check(
                        &format!("LinearGrid {orientation:?} {pattern:?} {width}"),
                        |d| grid.draw(plot(), d),
                    );
                    let grid = custom(orientation, pattern, width);
                    check(
                        &format!("CustomGrid {orientation:?} {pattern:?} {width}"),
                        |d| grid.draw(plot(), d),
                    );
                }
            }
        }
    }

    #[test]
    fn tick_based_grids() {
        for (orientation, axis) in [
            (GridOrientation::Horizontal, y_axis()),
            (GridOrientation::Vertical, x_axis()),
        ] {
            for pattern in PATTERNS {
                for major_only in [false, true] {
                    let grid = ticks::<f32>(orientation, pattern).with_major_ticks_only(major_only);
                    let name = format!("TickBasedGrid {orientation:?} {pattern:?} {major_only}");
                    check(&format!("{name}: draw"), |d| grid.draw(plot(), d));
                    check(&format!("{name}: draw_with_axis"), |d| {
                        grid.draw_with_axis(plot(), &axis, d)
                    });
                }
            }
        }
    }

    #[test]
    fn grid_containers() {
        for orientation in ORIENTATIONS {
            for pattern in PATTERNS {
                for (name, container) in [
                    (
                        "Linear",
                        GridContainer::Linear(linear(orientation, pattern, 1)),
                    ),
                    (
                        "TickBasedF32",
                        GridContainer::TickBasedF32(ticks(orientation, pattern)),
                    ),
                    (
                        "TickBasedI32",
                        GridContainer::TickBasedI32(ticks(orientation, pattern)),
                    ),
                    (
                        "Custom",
                        GridContainer::Custom(custom(orientation, pattern, 1)),
                    ),
                ] {
                    check(
                        &format!("GridContainer::{name} {orientation:?} {pattern:?}"),
                        |d| container.draw(plot(), d),
                    );
                }
            }
        }
    }

    #[test]
    fn grid_systems() {
        let (x, y) = (x_axis(), y_axis());
        for pattern in PATTERNS {
            let mut system = GridSystem::<Rgb565>::new();
            system.set_horizontal_grid(GridContainer::Linear(linear(
                GridOrientation::Horizontal,
                pattern,
                1,
            )));
            system.set_vertical_grid(GridContainer::Custom(custom(
                GridOrientation::Vertical,
                pattern,
                1,
            )));
            system.set_style(grid_style(pattern, 1));
            check(&format!("GridSystem {pattern:?}: draw"), |d| {
                system.draw(plot(), d)
            });
            // Both axes and each alone, so both loops can be the failing one.
            for (name, x, y) in [
                ("both axes", Some(&x), Some(&y)),
                ("x axis", Some(&x), None),
                ("y axis", None, Some(&y)),
            ] {
                check(&format!("GridSystem {pattern:?}: {name}"), |d| {
                    system.draw_with_axes(plot(), x, y, d)
                });
            }
        }
    }

    #[test]
    fn default_grid_renderer() {
        let renderer = DefaultGridRenderer;
        let start = Point::new(10, 10);
        for pattern in PATTERNS {
            for width in [1, 3] {
                let style = line_style(width).pattern(pattern);
                // Straight and slanted lines take different paths.
                for end in [Point::new(70, 10), Point::new(70, 50)] {
                    let name = format!("{pattern:?} {width} to {end:?}");
                    check(&format!("draw_major_line {name}"), |d| {
                        GridRenderer::<Rgb565>::draw_major_line(&renderer, start, end, &style, d)
                    });
                    check(&format!("draw_minor_line {name}"), |d| {
                        GridRenderer::<Rgb565>::draw_minor_line(&renderer, start, end, &style, d)
                    });
                    check(&format!("draw_grid_line {name}"), |d| {
                        GridRenderer::<Rgb565>::draw_grid_line(&renderer, start, end, &style, d)
                    });
                }
            }
        }
    }
}

/// The public legend renderers, and `render_symbol` of every entry type.
mod legends {
    use super::*;
    use embedded_charts::legend::{
        types::{CompactLegendEntry, CustomLegendEntry, StandardLegendEntry, SymbolShape},
        BackgroundStyle, DefaultLegend, DefaultLegendEntry, DefaultLegendRenderer, Legend,
        LegendEntry, LegendEntryType, LegendOrientation, LegendPosition, LegendRenderer,
        LegendStyle, StandardLegend, StandardLegendRenderer, SymbolStyle,
    };

    fn entry_types() -> Vec<LegendEntryType<Rgb565>> {
        let mut types = vec![
            LegendEntryType::Line {
                color: Rgb565::RED,
                width: 2,
                pattern: LinePattern::Solid,
                marker: None,
            },
            LegendEntryType::Bar {
                color: Rgb565::GREEN,
                border_color: Some(Rgb565::WHITE),
                border_width: 1,
            },
            LegendEntryType::Pie {
                color: Rgb565::BLUE,
                border_color: Some(Rgb565::WHITE),
                border_width: 1,
            },
        ];
        types.extend(
            [
                SymbolShape::Circle,
                SymbolShape::Square,
                SymbolShape::Triangle,
                SymbolShape::Diamond,
                SymbolShape::Star,
                SymbolShape::Cross,
            ]
            .map(|shape| LegendEntryType::Custom {
                color: Rgb565::YELLOW,
                shape,
                size: 9,
            }),
        );
        types
    }

    /// Entries of different symbol kinds for one legend: few enough to fit
    /// the smallest capacity (8), and all nine types between the two sets.
    fn entry_sets() -> [Vec<LegendEntryType<Rgb565>>; 2] {
        let mut first = entry_types();
        let second = first.split_off(5);
        [first, second]
    }

    fn style() -> LegendStyle<Rgb565> {
        LegendStyle::new().with_background(
            BackgroundStyle::new()
                .with_color(Some(Rgb565::CSS_GRAY))
                .with_border_color(Some(Rgb565::WHITE))
                .with_border_width(1),
        )
    }

    const ORIENTATIONS: [LegendOrientation; 2] =
        [LegendOrientation::Vertical, LegendOrientation::Horizontal];

    fn entry_bounds() -> Rectangle {
        Rectangle::new(Point::new(10, 10), Size::new(80, 14))
    }

    #[test]
    fn standard_legend_renderer() {
        let renderer = StandardLegendRenderer::new();
        for orientation in ORIENTATIONS {
            for (set, types) in entry_sets().into_iter().enumerate() {
                let mut legend = StandardLegend::new(LegendPosition::TopRight);
                for entry_type in types {
                    legend
                        .add_entry(StandardLegendEntry::new("ab", entry_type).unwrap())
                        .unwrap();
                }
                legend.set_orientation(orientation);
                legend.set_style(style());
                check(
                    &format!("StandardLegendRenderer::render {orientation:?} {set}"),
                    |d| renderer.render(&legend, plot(), d),
                );
                for (i, entry) in legend.entries().iter().enumerate() {
                    check(
                        &format!("StandardLegendRenderer::render_entry {set}/{i}"),
                        |d| renderer.render_entry(entry, entry_bounds(), d),
                    );
                }
            }
        }
    }

    #[test]
    fn default_legend_renderer() {
        let renderer = DefaultLegendRenderer::new();
        for orientation in ORIENTATIONS {
            for (set, types) in entry_sets().into_iter().enumerate() {
                let mut legend = DefaultLegend::new(LegendPosition::TopRight);
                for entry_type in types {
                    legend.add_entry("ab", entry_type).unwrap();
                }
                legend.set_orientation(orientation);
                legend.set_style(style());
                check(
                    &format!("DefaultLegendRenderer::render {orientation:?} {set}"),
                    |d| renderer.render(&legend, plot(), d),
                );
                for (i, entry) in legend.entries().iter().enumerate() {
                    check(
                        &format!("DefaultLegendRenderer::render_entry {set}/{i}"),
                        |d| renderer.render_entry(entry, entry_bounds(), d),
                    );
                }
            }
        }
    }

    fn check_symbol<E: LegendEntry<Rgb565>>(name: &str, entry: &E) {
        let symbol = SymbolStyle::new();
        check(name, |d| entry.render_symbol(entry_bounds(), &symbol, d));
    }

    #[test]
    fn legend_entry_symbols() {
        for (i, t) in entry_types().into_iter().enumerate() {
            check_symbol(
                &format!("StandardLegendEntry::render_symbol {i}"),
                &StandardLegendEntry::new("ab", t.clone()).unwrap(),
            );
            check_symbol(
                &format!("DefaultLegendEntry::render_symbol {i}"),
                &DefaultLegendEntry::new("ab", t.clone()).unwrap(),
            );
            check_symbol(
                &format!("CompactLegendEntry::render_symbol {i}"),
                &CompactLegendEntry::new("ab", t.clone()).unwrap(),
            );
            check_symbol(
                &format!("CustomLegendEntry::render_symbol {i}"),
                &CustomLegendEntry::new("ab", t).unwrap(),
            );
        }
    }
}
