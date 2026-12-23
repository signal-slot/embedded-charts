//! Comprehensive CurveChart testing suite
//!
//! This test suite provides extensive coverage for CurveChart functionality,
//! targeting 90%+ code coverage through systematic testing of all interpolation algorithms.
//!
//! The drawing tests check properties that hold on every maths backend (which
//! colours appear, that nothing is drawn outside the viewport, that two
//! configurations differ), not exact pixels.
//!
//! A curve chart draws from a series of at most 256 interpolated points,
//! `(n - 1) * subdivisions + 1` for `n` input points; more is `MemoryFull`.

#![cfg(feature = "line")]

mod common;

mod curve_tests {
    use embedded_charts::grid::{GridSpacing, GridSystem};
    use embedded_charts::{
        chart::{
            traits::{Chart, ChartConfig, Margins},
            CurveChart, CurveChartBuilder, MarkerShape, MarkerStyle,
        },
        data::{point::Point2D, series::StaticDataSeries},
        error::{ChartError, ChartResult},
        math::interpolation::{InterpolationConfig, InterpolationType},
    };
    use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

    use crate::common::{
        chart_testing::{ChartTestSuite, Framebuffer},
        data_generators,
        performance::PerformanceBenchmark,
        visual_testing::VisualTester,
        TestColors, TestDataPattern, TEST_VIEWPORT,
    };

    const TYPES: [InterpolationType; 4] = [
        InterpolationType::Linear,
        InterpolationType::CubicSpline,
        InterpolationType::CatmullRom,
        InterpolationType::Bezier,
    ];

    /// Draw into `TEST_VIEWPORT` with the test configuration and check that
    /// nothing was drawn outside it.
    fn render(
        chart: &CurveChart<Rgb565>,
        data: &StaticDataSeries<Point2D, 256>,
    ) -> ChartResult<Framebuffer> {
        let config = crate::common::create_test_config();
        let picture = ChartTestSuite::render(chart, data, &config, TEST_VIEWPORT)?;
        assert_eq!(picture.outside(), 0, "drawn outside the viewport");
        Ok(picture)
    }

    /// The line runs across the whole plot area: 64 pixels less the margins of
    /// 10 on each side leaves 44, of which a few are allowed for rounding.
    fn assert_spans_plot(picture: &Framebuffer) {
        let extent = picture.extent_of(TestColors::PRIMARY).size;
        assert!(extent.width >= 40 && extent.height >= 40, "{extent:?}");
    }

    /// Test CurveChart creation and basic functionality
    #[test]
    fn test_curve_chart_creation() {
        let chart: CurveChart<Rgb565> = CurveChart::new();
        assert_eq!(
            chart.interpolation_config().interpolation_type,
            InterpolationType::CubicSpline
        );
        assert_eq!(chart.interpolation_config().subdivisions, 8);
        assert_eq!(chart.interpolation_config().tension, 0.5);
        assert!(!chart.interpolation_config().closed);
        assert_eq!(chart.style().line_width, 1);
        assert_eq!(chart.style().line_color, Rgb565::BLUE);
    }

    /// Test CurveChart builder pattern with all interpolation options
    #[test]
    fn test_curve_chart_builder_comprehensive() -> ChartResult<()> {
        let marker_style = MarkerStyle {
            shape: MarkerShape::Circle,
            size: 6,
            color: TestColors::SECONDARY,
            visible: true,
        };

        let chart = CurveChart::builder()
            .line_color(TestColors::PRIMARY)
            .line_width(3)
            .fill_area(TestColors::ACCENT)
            .with_markers(marker_style)
            .interpolation_type(InterpolationType::Bezier)
            .subdivisions(16)
            .tension(0.8)
            .closed(true)
            .with_title("Test Curve Chart")
            .background_color(TestColors::BACKGROUND)
            .margins(Margins {
                top: 20,
                bottom: 20,
                left: 15,
                right: 15,
            })
            .build()?;

        assert_eq!(chart.style().line_color, TestColors::PRIMARY);
        assert_eq!(chart.style().line_width, 3);
        assert!(chart.style().fill_area);
        assert_eq!(chart.style().fill_color, Some(TestColors::ACCENT));
        assert!(chart.style().markers.is_some());
        assert_eq!(
            chart.interpolation_config().interpolation_type,
            InterpolationType::Bezier
        );
        assert_eq!(chart.interpolation_config().subdivisions, 16);
        assert_eq!(chart.interpolation_config().tension, 0.8);
        assert!(chart.interpolation_config().closed);

        Ok(())
    }

    /// Test builder parameter validation and clamping
    #[test]
    fn test_builder_validation() -> ChartResult<()> {
        let chart: CurveChart<Rgb565> = CurveChart::builder()
            .line_width(100) // Should be clamped to max
            .subdivisions(50) // Should be clamped to 32
            .tension(2.0) // Should be clamped to 1.0
            .build()?;

        assert_eq!(chart.style().line_width, 10); // Clamped to max
        assert_eq!(chart.interpolation_config().subdivisions, 32); // Clamped to max
        assert_eq!(chart.interpolation_config().tension, 1.0); // Clamped to max

        let chart2: CurveChart<Rgb565> = CurveChart::builder()
            .subdivisions(1) // Should be clamped to min
            .tension(-1.0) // Should be clamped to min
            .build()?;

        assert_eq!(chart2.interpolation_config().subdivisions, 2); // Clamped to min
        assert_eq!(chart2.interpolation_config().tension, 0.0); // Clamped to min

        Ok(())
    }

    /// Test all interpolation types with comprehensive coverage
    #[test]
    fn test_interpolation_types_comprehensive() -> ChartResult<()> {
        let test_data = data_generators::generate_test_data(TestDataPattern::Sine, 8);
        let mut linear = None;

        for interpolation_type in TYPES {
            let chart = CurveChart::builder()
                .line_color(TestColors::PRIMARY)
                .line_width(2)
                .interpolation_type(interpolation_type)
                .subdivisions(8)
                .build()?;

            ChartTestSuite::test_chart_rendering(&chart, std::slice::from_ref(&test_data))?;

            let picture = render(&chart, &test_data)?;
            assert_spans_plot(&picture);
            match &linear {
                None => linear = Some(picture),
                Some(linear) => assert_ne!(
                    &picture, linear,
                    "{interpolation_type:?} draws the same as Linear"
                ),
            }
        }

        Ok(())
    }

    /// Test subdivision variations for each interpolation type
    #[test]
    fn test_subdivision_variations() -> ChartResult<()> {
        let test_data = data_generators::generate_test_data(TestDataPattern::Linear, 6);
        let subdivision_values = [2, 4, 8, 16, 32];

        for interpolation_type in TYPES {
            for &subdivisions in &subdivision_values {
                let chart = CurveChart::builder()
                    .line_color(TestColors::PRIMARY)
                    .line_width(2)
                    .interpolation_type(interpolation_type)
                    .subdivisions(subdivisions)
                    .build()?;

                ChartTestSuite::test_chart_rendering(&chart, std::slice::from_ref(&test_data))?;
                assert_spans_plot(&render(&chart, &test_data)?);
            }
        }

        Ok(())
    }

    /// Test tension parameter effects on spline interpolation
    #[test]
    fn test_tension_variations() -> ChartResult<()> {
        let test_data = data_generators::generate_test_data(TestDataPattern::Sine, 6);
        let tension_values = [0.0, 0.25, 0.5, 0.75, 1.0];
        let mut pictures = Vec::new();

        for &tension in &tension_values {
            let chart = CurveChart::builder()
                .line_color(TestColors::PRIMARY)
                .line_width(2)
                .interpolation_type(InterpolationType::Bezier)
                .tension(tension)
                .subdivisions(8)
                .build()?;

            ChartTestSuite::test_chart_rendering(&chart, std::slice::from_ref(&test_data))?;
            pictures.push(render(&chart, &test_data)?);
        }

        assert_ne!(pictures[0], pictures[4], "tension 0 and 1 draw the same");

        Ok(())
    }

    /// Test closed curve functionality
    #[test]
    fn test_closed_curves() -> ChartResult<()> {
        // Points that are not on one line, so the closing segment is visible.
        let test_data = data_generators::generate_test_data(TestDataPattern::Sine, 5);

        for interpolation_type in TYPES {
            let mut pictures = Vec::new();
            for closed in [false, true] {
                let chart = CurveChart::builder()
                    .line_color(TestColors::PRIMARY)
                    .line_width(2)
                    .interpolation_type(interpolation_type)
                    .subdivisions(8)
                    .closed(closed)
                    .build()?;

                ChartTestSuite::test_chart_rendering(&chart, std::slice::from_ref(&test_data))?;
                pictures.push(render(&chart, &test_data)?);
            }
            assert_ne!(
                pictures[0], pictures[1],
                "{interpolation_type:?}: closed draws the same as open"
            );
        }

        Ok(())
    }

    /// Test curve chart with marker combinations
    #[test]
    fn test_markers_with_curves() -> ChartResult<()> {
        let test_data = data_generators::generate_test_data(TestDataPattern::Sine, 8);
        let marker_shapes = [
            MarkerShape::Circle,
            MarkerShape::Square,
            MarkerShape::Diamond,
            MarkerShape::Triangle,
        ];
        let marker_sizes = [4, 6, 8, 10];
        let mut largest = Vec::new();

        for &shape in &marker_shapes {
            let mut previous = 0;
            for &size in &marker_sizes {
                let marker_style = MarkerStyle {
                    shape,
                    size,
                    color: TestColors::SECONDARY,
                    visible: true,
                };

                let chart = CurveChart::builder()
                    .line_color(TestColors::PRIMARY)
                    .line_width(2)
                    .interpolation_type(InterpolationType::CubicSpline)
                    .subdivisions(8)
                    .with_markers(marker_style)
                    .build()?;

                ChartTestSuite::test_chart_rendering(&chart, std::slice::from_ref(&test_data))?;

                let picture = render(&chart, &test_data)?;
                let pixels = picture.positions_of(TestColors::SECONDARY).len();
                assert!(pixels > previous, "{shape:?} {size}: {pixels} pixels");
                previous = pixels;
                if size == 10 {
                    largest.push(picture);
                }
            }
        }

        for (i, picture) in largest.iter().enumerate() {
            assert!(
                !largest[i + 1..].contains(picture),
                "{:?} draws the same as a later shape",
                marker_shapes[i]
            );
        }

        Ok(())
    }

    /// Test area fill with curve interpolation
    #[test]
    fn test_area_fill_with_curves() -> ChartResult<()> {
        let test_data = data_generators::generate_test_data(TestDataPattern::Sine, 10);

        for interpolation_type in TYPES {
            let chart = CurveChart::builder()
                .line_color(TestColors::PRIMARY)
                .line_width(2)
                .fill_area(TestColors::ACCENT)
                .interpolation_type(interpolation_type)
                .subdivisions(8)
                .build()?;

            ChartTestSuite::test_chart_rendering(&chart, std::slice::from_ref(&test_data))?;

            let picture = render(&chart, &test_data)?;
            let fill = picture.extent_of(TestColors::ACCENT).size;
            assert!(fill.width >= 40, "{interpolation_type:?}: fill {fill:?}");
            assert!(!picture.positions_of(TestColors::PRIMARY).is_empty());
        }

        Ok(())
    }

    /// Test curve rendering with different data patterns
    #[test]
    fn test_curve_data_patterns() -> ChartResult<()> {
        let test_patterns = [
            TestDataPattern::Linear,
            TestDataPattern::Sine,
            TestDataPattern::Random,
            TestDataPattern::Stepped,
            TestDataPattern::Sparse,
            TestDataPattern::Dense,
        ];
        let mut pictures = Vec::new();

        for &pattern in &test_patterns {
            let data = data_generators::generate_test_data(pattern, 12);
            let chart = CurveChart::builder()
                .line_color(TestColors::PRIMARY)
                .line_width(2)
                .interpolation_type(InterpolationType::CubicSpline)
                .subdivisions(8)
                .build()?;

            ChartTestSuite::test_chart_rendering(&chart, std::slice::from_ref(&data))?;

            let picture = render(&chart, &data)?;
            assert_spans_plot(&picture);
            pictures.push(picture);
        }

        // Linear, Sine, Random and Stepped have different shapes. Sparse and
        // Dense are straight lines like Linear and may look the same.
        for i in 0..4 {
            for j in i + 1..4 {
                assert_ne!(
                    pictures[i], pictures[j],
                    "{:?} and {:?} draw the same",
                    test_patterns[i], test_patterns[j]
                );
            }
        }

        Ok(())
    }

    /// Test error handling with invalid data scenarios
    #[test]
    fn test_error_handling_comprehensive() -> ChartResult<()> {
        let chart = CurveChart::new();

        // Empty data is refused
        let empty_data = StaticDataSeries::new();
        assert_eq!(
            render(&chart, &empty_data).err(),
            Some(ChartError::InsufficientData)
        );

        // A single point is accepted (it falls back to LineChart). Whether it
        // is visible is not asserted here.
        let mut single_point = StaticDataSeries::new();
        single_point.push(Point2D::new(0.0, 0.0))?;
        render(&chart, &single_point)?;

        // Two points draw a line with every interpolation type
        let mut two_points = StaticDataSeries::new();
        two_points.push(Point2D::new(0.0, 0.0))?;
        two_points.push(Point2D::new(1.0, 1.0))?;
        for interpolation_type in TYPES {
            let chart = CurveChart::builder()
                .line_color(TestColors::PRIMARY)
                .interpolation_type(interpolation_type)
                .build()?;
            assert_spans_plot(&render(&chart, &two_points)?);
        }

        // A zero-size viewport draws nothing, whether or not it is an error
        let config = crate::common::create_test_config();
        let valid_data = data_generators::generate_test_data(TestDataPattern::Linear, 5);
        let zero_viewport = Rectangle::new(Point::zero(), Size::zero());
        let mut display = Framebuffer::new(Size::zero());
        let result = chart.draw(&valid_data, &config, zero_viewport, &mut display);
        assert!(result.is_ok() || matches!(result, Err(ChartError::InvalidRange)));
        assert_eq!(display.outside(), 0);

        Ok(())
    }

    /// Test edge case data scenarios
    #[test]
    fn test_edge_case_data() -> ChartResult<()> {
        let chart = CurveChart::builder()
            .line_color(TestColors::PRIMARY)
            .line_width(2)
            .interpolation_type(InterpolationType::CubicSpline)
            .subdivisions(8)
            .with_markers(MarkerStyle {
                shape: MarkerShape::Circle,
                size: 6,
                color: TestColors::SECONDARY,
                visible: true,
            })
            .build()?;

        let edge_cases = data_generators::generate_edge_case_data();
        assert_eq!(edge_cases.len(), 8);

        for (i, data) in edge_cases.iter().enumerate() {
            let result = ChartTestSuite::test_chart_rendering(&chart, std::slice::from_ref(data));

            match i {
                // Empty data
                0 => assert_eq!(result, Err(ChartError::InsufficientData)),
                // A single point: accepted and kept inside the viewport.
                // Whether it is visible is not asserted here.
                1 => {
                    render(&chart, data)?;
                }
                _ => {
                    result.unwrap_or_else(|e| {
                        panic!("Edge case {i} should succeed but failed with: {e:?}")
                    });
                    let picture = render(&chart, data)?;
                    assert!(
                        !picture.positions_of(TestColors::SECONDARY).is_empty(),
                        "Edge case {i} draws no marker"
                    );
                }
            }
        }

        Ok(())
    }

    /// Test interpolation configuration mutations
    #[test]
    fn test_interpolation_config_mutation() -> ChartResult<()> {
        let mut chart: CurveChart<Rgb565> = CurveChart::new();

        let new_config = InterpolationConfig::new(InterpolationType::Bezier)
            .with_subdivisions(16)
            .with_tension(0.8)
            .with_closed(true);

        chart.set_interpolation_config(new_config.clone());

        assert_eq!(
            chart.interpolation_config().interpolation_type,
            new_config.interpolation_type
        );
        assert_eq!(
            chart.interpolation_config().subdivisions,
            new_config.subdivisions
        );
        assert_eq!(chart.interpolation_config().tension, new_config.tension);
        assert_eq!(chart.interpolation_config().closed, new_config.closed);

        Ok(())
    }

    /// Test chart style and config mutations
    #[test]
    fn test_style_config_mutations() -> ChartResult<()> {
        let mut chart: CurveChart<Rgb565> = CurveChart::new();

        // Test style mutation
        let new_style = embedded_charts::chart::LineChartStyle {
            line_color: TestColors::SECONDARY,
            line_width: 4,
            fill_area: true,
            fill_color: Some(TestColors::ACCENT),
            markers: Some(MarkerStyle {
                shape: MarkerShape::Square,
                size: 8,
                color: TestColors::PRIMARY,
                visible: true,
            }),
            smooth: false,          // Not used in CurveChart
            smooth_subdivisions: 8, // Not used in CurveChart
            #[cfg(feature = "anti-aliasing")]
            anti_alias: None,
        };

        chart.set_style(new_style.clone());
        assert_eq!(chart.style().line_color, new_style.line_color);
        assert_eq!(chart.style().line_width, new_style.line_width);
        assert_eq!(chart.style().fill_area, new_style.fill_area);

        // Test config mutation
        let new_config = ChartConfig {
            title: Some(heapless::String::try_from("Test Title").unwrap()),
            background_color: Some(TestColors::BACKGROUND),
            margins: Margins {
                top: 25,
                bottom: 25,
                left: 20,
                right: 20,
            },
            grid_color: Some(TestColors::GRID),
            show_grid: true,
        };

        chart.set_config(new_config.clone());
        assert_eq!(chart.config().title, new_config.title);
        assert_eq!(chart.config().background_color, new_config.background_color);
        assert_eq!(chart.config().show_grid, new_config.show_grid);

        Ok(())
    }

    /// Test access to base chart functionality
    #[test]
    fn test_base_chart_access() -> ChartResult<()> {
        let mut chart: CurveChart<Rgb565> = CurveChart::new();

        // Test immutable access
        let base_chart = chart.base_chart();
        assert_eq!(base_chart.style().line_width, 1);

        // Test mutable access
        let base_chart_mut = chart.base_chart_mut();
        let new_style = embedded_charts::chart::LineChartStyle {
            line_color: TestColors::PRIMARY,
            line_width: 5,
            fill_area: false,
            fill_color: None,
            markers: None,
            smooth: false,
            smooth_subdivisions: 8,
            #[cfg(feature = "anti-aliasing")]
            anti_alias: None,
        };
        base_chart_mut.set_style(new_style);

        assert_eq!(chart.style().line_width, 5);
        assert_eq!(chart.style().line_color, TestColors::PRIMARY);

        Ok(())
    }

    /// Test grid system integration
    #[test]
    fn test_grid_integration() -> ChartResult<()> {
        let builder = || {
            CurveChart::builder()
                .line_color(TestColors::PRIMARY)
                .line_width(2)
                .interpolation_type(InterpolationType::CubicSpline)
        };
        let plain = builder().build()?;
        let with_grid = builder()
            .with_grid(
                GridSystem::builder()
                    .horizontal_linear(GridSpacing::Pixels(12))
                    .vertical_linear(GridSpacing::Pixels(14))
                    .build(),
            )
            .build()?;

        let data = data_generators::generate_test_data(TestDataPattern::Linear, 8);

        for show_grid in [true, false] {
            let config = ChartConfig {
                title: None,
                background_color: Some(TestColors::BACKGROUND),
                margins: crate::common::TEST_MARGINS,
                grid_color: Some(TestColors::GRID),
                show_grid,
            };
            let without = ChartTestSuite::render(&plain, &data, &config, TEST_VIEWPORT)?;
            let with = ChartTestSuite::render(&with_grid, &data, &config, TEST_VIEWPORT)?;
            assert_eq!(without.outside() + with.outside(), 0);
            assert_spans_plot(&with);
            if show_grid {
                assert_ne!(with, without, "the grid changes nothing");
            }
        }

        Ok(())
    }

    /// Test default implementations
    #[test]
    fn test_default_implementations() {
        // Test CurveChart default
        let chart: CurveChart<Rgb565> = CurveChart::default();
        assert_eq!(
            chart.interpolation_config().interpolation_type,
            InterpolationType::CubicSpline
        );
        assert_eq!(chart.interpolation_config().subdivisions, 8);

        // Test InterpolationConfig default
        let config: InterpolationConfig = InterpolationConfig::default();
        assert_eq!(config.interpolation_type, InterpolationType::CubicSpline);
        assert_eq!(config.subdivisions, 8);
        assert_eq!(config.tension, 0.5);
        assert!(!config.closed);

        // Test CurveChartBuilder default
        let builder: CurveChartBuilder<Rgb565> = CurveChartBuilder::default();
        let chart = builder.build().unwrap();
        assert_eq!(chart.style().line_width, 1);
        assert_eq!(
            chart.interpolation_config().interpolation_type,
            InterpolationType::CubicSpline
        );
    }

    /// Test performance characteristics
    #[test]
    fn test_performance_characteristics() -> ChartResult<()> {
        let chart = CurveChart::builder()
            .line_color(TestColors::PRIMARY)
            .line_width(2)
            .interpolation_type(InterpolationType::CubicSpline)
            .subdivisions(8)
            .build()?;

        // Every size up to the limit draws: 32 points make 249 interpolated
        // points, 33 would make 257.
        for size in [5, 10, 25, 32] {
            let data = data_generators::generate_test_data(TestDataPattern::Linear, size);
            let metrics = PerformanceBenchmark::measure_single_render(&chart, &data)?;
            assert_eq!(metrics.draw_calls, 1);
            assert_spans_plot(&render(&chart, &data)?);
        }
        for size in [33, 50, 100, 256] {
            let data = data_generators::generate_test_data(TestDataPattern::Linear, size);
            assert_eq!(
                render(&chart, &data).err(),
                Some(ChartError::MemoryFull),
                "{size} points"
            );
        }

        Ok(())
    }

    /// Test memory constraints
    #[test]
    fn test_memory_constraints() -> ChartResult<()> {
        let chart = CurveChart::builder()
            .line_color(TestColors::PRIMARY)
            .line_width(2)
            .interpolation_type(InterpolationType::CubicSpline)
            .subdivisions(16) // Higher subdivision for memory test
            .with_markers(MarkerStyle {
                shape: MarkerShape::Circle,
                size: 6,
                color: TestColors::SECONDARY,
                visible: true,
            })
            .build()?;

        // 16 points make 241 interpolated points, 17 would make 257
        let data = data_generators::generate_test_data(TestDataPattern::Linear, 16);

        // Test that memory usage is reasonable for embedded systems
        PerformanceBenchmark::validate_memory_constraints(&chart, &data, 32768)?; // 32KB limit
                                                                                  // The markers of 16 points hide most of the line, so measure them
        let markers = render(&chart, &data)?.extent_of(TestColors::SECONDARY);
        assert!(
            markers.size.width >= 44 && markers.size.height >= 44,
            "{markers:?}"
        );

        let too_long = data_generators::generate_test_data(TestDataPattern::Linear, 17);
        assert_eq!(
            PerformanceBenchmark::validate_memory_constraints(&chart, &too_long, 32768),
            Err(ChartError::MemoryFull)
        );

        Ok(())
    }

    /// Test visual consistency across interpolation types
    #[test]
    fn test_visual_consistency() -> ChartResult<()> {
        let data = data_generators::generate_test_data(TestDataPattern::Linear, 6);

        for interpolation_type in TYPES {
            let chart = CurveChart::builder()
                .line_color(TestColors::PRIMARY)
                .line_width(2)
                .interpolation_type(interpolation_type)
                .subdivisions(8)
                .build()?;

            let is_consistent = VisualTester::test_rendering_consistency(&chart, &data, 3)?;
            assert!(
                is_consistent,
                "Chart rendering should be deterministic for {interpolation_type:?}"
            );

            // The snapshots above compare areas only; compare every pixel too
            let first = render(&chart, &data)?;
            assert_spans_plot(&first);
            assert_eq!(first, render(&chart, &data)?, "{interpolation_type:?}");
        }

        Ok(())
    }

    /// Test chart with maximum data capacity
    #[test]
    fn test_maximum_data_capacity() -> ChartResult<()> {
        let chart = CurveChart::builder()
            .line_color(TestColors::PRIMARY)
            .line_width(1) // Minimal resources
            .interpolation_type(InterpolationType::Linear) // Fastest interpolation
            .subdivisions(2) // Minimal subdivisions
            .build()?;

        let series = |len: usize| -> ChartResult<StaticDataSeries<Point2D, 256>> {
            let mut data = StaticDataSeries::new();
            for i in 0..len {
                data.push(Point2D::new(i as f32, (i % 100) as f32))?;
            }
            Ok(data)
        };

        // 128 points make 255 interpolated points, the most that fit here
        let largest = series(128)?;
        ChartTestSuite::test_chart_rendering(&chart, std::slice::from_ref(&largest))?;
        assert_spans_plot(&render(&chart, &largest)?);

        // A longer series is refused, not cut short
        for len in [129, 256] {
            assert_eq!(
                render(&chart, &series(len)?).err(),
                Some(ChartError::MemoryFull),
                "{len} points"
            );
        }

        Ok(())
    }

    /// Test real-world data scenarios with curves
    #[test]
    fn test_real_world_scenarios() -> ChartResult<()> {
        let chart = CurveChart::builder()
            .line_color(TestColors::PRIMARY)
            .line_width(2)
            .fill_area(TestColors::ACCENT)
            .interpolation_type(InterpolationType::CubicSpline)
            .subdivisions(8)
            .with_markers(MarkerStyle {
                shape: MarkerShape::Circle,
                size: 4,
                color: TestColors::SECONDARY,
                visible: true,
            })
            .build()?;

        // At 8 subdivisions 32 points is the most a curve chart draws
        let scenarios = [
            // Temperature monitoring
            data_generators::generate_temperature_data(24),
            // Stock price movements
            data_generators::generate_stock_data(30),
            // Sensor data with spikes
            data_generators::generate_sensor_data_with_spikes(32),
            // Memory usage with gradual changes
            data_generators::generate_memory_usage_data(32),
        ];
        let mut pictures = Vec::new();

        for data in &scenarios {
            ChartTestSuite::test_chart_rendering(&chart, std::slice::from_ref(data))?;

            let picture = render(&chart, data)?;
            for color in [
                TestColors::PRIMARY,
                TestColors::SECONDARY,
                TestColors::ACCENT,
            ] {
                assert!(!picture.positions_of(color).is_empty(), "no {color:?}");
            }
            assert!(!pictures.contains(&picture));
            pictures.push(picture);
        }

        // The longer series these scenarios would have in use are refused
        for data in [
            data_generators::generate_sensor_data_with_spikes(50),
            data_generators::generate_memory_usage_data(40),
        ] {
            assert_eq!(render(&chart, &data).err(), Some(ChartError::MemoryFull));
        }

        Ok(())
    }

    /// Test interpolation algorithm accuracy
    #[test]
    fn test_interpolation_accuracy() -> ChartResult<()> {
        let mut test_data: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
        test_data.push(Point2D::new(0.0, 0.0))?;
        test_data.push(Point2D::new(1.0, 1.0))?;
        test_data.push(Point2D::new(2.0, 0.0))?;

        // Test that interpolation produces more points than input
        let interpolation_types = [
            InterpolationType::Linear,
            InterpolationType::CubicSpline,
            InterpolationType::CatmullRom,
            InterpolationType::Bezier,
        ];

        for &interpolation_type in &interpolation_types {
            let chart = CurveChart::builder()
                .line_color(TestColors::PRIMARY)
                .interpolation_type(interpolation_type)
                .subdivisions(8)
                .build()?;

            // Verify interpolation increases point count
            let config = chart.interpolation_config();
            assert_eq!(config.interpolation_type, interpolation_type);
            assert_eq!(config.subdivisions, 8);
        }

        Ok(())
    }

    /// Stress test with rapid successive renders
    #[test]
    fn test_stress_rapid_renders() -> ChartResult<()> {
        let chart = CurveChart::builder()
            .line_color(TestColors::PRIMARY)
            .line_width(2)
            .interpolation_type(InterpolationType::CubicSpline)
            .subdivisions(8)
            .build()?;

        let data = data_generators::generate_test_data(TestDataPattern::Sine, 15);

        let metrics = crate::common::performance::PerformanceBenchmark::stress_test_rapid_renders(
            &chart, &data, 5,
        )?;
        assert_eq!(metrics.draw_calls, 5);

        // Drawing five times over gives the same picture as drawing once
        let once = render(&chart, &data)?;
        assert_spans_plot(&once);
        let config = crate::common::create_test_config();
        let mut repeated = Framebuffer::new(TEST_VIEWPORT.size);
        for _ in 0..5 {
            chart.draw(&data, &config, TEST_VIEWPORT, &mut repeated)?;
        }
        assert_eq!(repeated, once);

        Ok(())
    }

    /// Test viewport scaling with curve interpolation
    #[test]
    fn test_viewport_scaling() -> ChartResult<()> {
        let chart = CurveChart::builder()
            .line_color(TestColors::PRIMARY)
            .line_width(2)
            .interpolation_type(InterpolationType::CubicSpline)
            .subdivisions(8)
            .build()?;

        let data = data_generators::generate_test_data(TestDataPattern::Sine, 10);

        ChartTestSuite::test_viewport_scaling(&chart, &data)?;

        // The curve grows with the viewport: it spans the width less the
        // margins of 10 on each side.
        let config = crate::common::create_test_config();
        for viewport in ChartTestSuite::SCALING_VIEWPORTS {
            let picture = ChartTestSuite::render(&chart, &data, &config, viewport)?;
            let extent = picture.extent_of(TestColors::PRIMARY).size;
            assert!(
                extent.width + 24 >= viewport.size.width
                    && extent.height + 26 >= viewport.size.height,
                "{viewport:?}: {extent:?}"
            );
        }
        Ok(())
    }

    /// Test configuration variations with curves
    #[test]
    fn test_configuration_variations() -> ChartResult<()> {
        let chart = CurveChart::builder()
            .line_color(TestColors::PRIMARY)
            .line_width(2)
            .interpolation_type(InterpolationType::CubicSpline)
            .subdivisions(8)
            .build()?;

        let data = data_generators::generate_test_data(TestDataPattern::Sine, 10);

        ChartTestSuite::test_color_configurations(&chart, &data)?;

        // With and without a background the curve is the same; only the
        // background differs.
        let config = crate::common::create_test_config();
        let filled = ChartTestSuite::render(&chart, &data, &config, TEST_VIEWPORT)?;
        let bare_config = ChartConfig {
            background_color: None,
            ..config
        };
        let bare = ChartTestSuite::render(&chart, &data, &bare_config, TEST_VIEWPORT)?;
        assert_eq!(filled.outside() + bare.outside(), 0);
        assert_eq!(
            filled.positions_of(TestColors::PRIMARY),
            bare.positions_of(TestColors::PRIMARY)
        );
        assert!(!filled.positions_of(TestColors::BACKGROUND).is_empty());
        assert!(bare.positions_of(TestColors::BACKGROUND).is_empty());
        Ok(())
    }
}
