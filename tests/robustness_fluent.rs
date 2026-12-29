//! Robustness (no-panic) tests for the fluent builders and presets
//! (`embedded_charts::fluent`).
//!
//! Nothing outside the viewport is asserted where `robustness_bar.rs` and
//! `robustness_line.rs` assert it: for bars with any input, for lines with
//! finite data, an ordinary viewport and a slack of `MAX_STROKE` pixels.

#[cfg(any(feature = "line", feature = "bar", feature = "custom"))]
mod robustness_support;

/// `CustomChart` has no draw method, so building it is all there is to test.
#[cfg(feature = "custom")]
#[test]
fn custom_chart_builds() {
    use embedded_charts::chart::CustomChart;
    use embedded_graphics::pixelcolor::Rgb565;

    assert!(CustomChart::<Rgb565>::builder().build().is_ok());
}

#[cfg(any(feature = "line", feature = "bar"))]
mod common {
    pub use super::robustness_support::*;
    use embedded_charts::{
        data::{point::Point2D, series::StaticDataSeries},
        fluent::ChartPreset,
    };
    use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle, Pixel};
    use proptest::prelude::*;

    pub type Series = StaticDataSeries<Point2D, 256>;

    pub const PRESETS: [Option<ChartPreset>; 6] = [
        None,
        Some(ChartPreset::Professional),
        Some(ChartPreset::Embedded),
        Some(ChartPreset::Vibrant),
        Some(ChartPreset::Pastel),
        Some(ChartPreset::Dark),
    ];

    /// Widths and sizes at the limits, and ordinary ones.
    pub const SIZES: [u32; 5] = [0, 1, 6, 20, u32::MAX];

    pub fn series(pts: &[Point2D]) -> Series {
        let mut data = Series::new();
        for p in pts {
            data.push(*p).unwrap();
        }
        data
    }

    /// Empty, single-point, all-equal, NaN, infinite and `f32` limit data.
    pub fn data_sets() -> Vec<Series> {
        const MAX: f32 = f32::MAX;
        const MIN: f32 = f32::MIN;
        const NAN: f32 = f32::NAN;
        const INF: f32 = f32::INFINITY;
        let sets: [&[(f32, f32)]; 11] = [
            &[],
            &[(1.0, 2.0)],
            &[(3.0, 3.0), (3.0, 3.0), (3.0, 3.0)],
            &[(0.0, 0.0), (0.0, 0.0)],
            &[(NAN, NAN)],
            &[(0.0, 1.0), (NAN, 2.0), (2.0, NAN), (3.0, 4.0)],
            &[(INF, INF)],
            &[(-INF, 1.0), (0.0, INF), (1.0, -INF), (INF, 2.0)],
            &[(MAX, MAX)],
            &[(MIN, MAX), (0.0, 0.0), (MAX, MIN)],
            &[(0.0, -1.0), (1.0, 3.0), (2.0, 2.0)],
        ];
        sets.iter()
            .map(|set| {
                series(
                    &set.iter()
                        .map(|&(x, y)| Point2D::new(x, y))
                        .collect::<Vec<_>>(),
                )
            })
            .collect()
    }

    /// Zero-size, one-pixel, ordinary and extreme-coordinate viewports.
    pub fn viewports() -> Vec<Rectangle> {
        CLIPPING_VIEWPORTS
            .iter()
            .copied()
            .chain([
                (0, 0, 0, 0),
                (0, 0, 0, 40),
                (0, 0, 40, 0),
                (0, 0, 1, 1),
                (-1, -1, 1, 1),
                (i32::MIN, i32::MIN, 0, 0),
                (i32::MAX, i32::MAX, 1, 1),
                (i32::MIN, i32::MAX, 1, 1),
                (0, 0, 21, 21),
            ])
            .map(|(x, y, w, h)| Rectangle::new(Point::new(x, y), Size::new(w, h)))
            .collect()
    }

    /// Counts the pixels outside `allowed` like [`RecordingTarget`], but takes
    /// a filled rectangle in one step: a bar chart fills its whole viewport,
    /// which may be `u32::MAX` wide.
    pub struct RectTarget {
        allowed: Rectangle,
        pub pixels: u64,
        outside: u64,
    }

    impl RectTarget {
        pub fn new(allowed: Rectangle) -> Self {
            Self {
                allowed,
                pixels: 0,
                outside: 0,
            }
        }

        fn add(&mut self, top_left: Point, size: Size) {
            let overlap = |start: i32, len: u32, lo: i32, span: u32| {
                let end = (start as i64 + len as i64).min(lo as i64 + span as i64);
                (end - (start as i64).max(lo as i64)).max(0) as u64
            };
            let a = self.allowed;
            let area = u64::from(size.width) * u64::from(size.height);
            let inside = overlap(top_left.x, size.width, a.top_left.x, a.size.width)
                * overlap(top_left.y, size.height, a.top_left.y, a.size.height);
            self.pixels = self.pixels.saturating_add(area);
            self.outside = self.outside.saturating_add(area - inside);
        }

        pub fn assert_inside(&self) {
            assert_eq!(self.outside, 0, "pixels outside {:?}", self.allowed);
        }
    }

    impl OriginDimensions for RectTarget {
        fn size(&self) -> Size {
            Size::new(TARGET_SIZE, TARGET_SIZE)
        }
    }

    impl DrawTarget for RectTarget {
        type Color = Rgb565;
        type Error = core::convert::Infallible;

        fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = Pixel<Rgb565>>,
        {
            for Pixel(p, _) in pixels {
                self.add(p, Size::new(1, 1));
            }
            Ok(())
        }

        fn fill_solid(&mut self, area: &Rectangle, _color: Rgb565) -> Result<(), Self::Error> {
            self.add(area.top_left, area.size);
            Ok(())
        }
    }

    pub fn preset() -> impl Strategy<Value = Option<ChartPreset>> {
        prop::sample::select(PRESETS.to_vec())
    }

    /// `None` leaves the setter uncalled.
    pub fn size_setting() -> impl Strategy<Value = Option<u32>> {
        prop::option::of(prop_oneof![
            Just(0u32),
            Just(1),
            2u32..40,
            Just(u32::MAX),
            any::<u32>(),
        ])
    }

    /// Empty, adversarial and all-equal series. Kept short: a marker of the
    /// largest size the chart draws costs 4096 rows.
    #[cfg(feature = "line")]
    pub fn points() -> impl Strategy<Value = Vec<Point2D>> {
        prop_oneof![
            3 => series_of(0..8usize),
            1 => all_equal_series(1..8usize),
        ]
    }
}

#[cfg(feature = "line")]
mod line {
    use super::common::*;
    use embedded_charts::{
        chart::{traits::Chart as _, LineChart},
        data::point::Point2D,
        fluent::{quick, Chart, ChartPreset},
    };
    use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
    use proptest::prelude::*;

    const MAX_STROKE: u32 = 40;

    /// The settings of one fluent line chart.
    #[derive(Debug, Clone, Copy)]
    struct Settings {
        preset: Option<ChartPreset>,
        width: Option<u32>,
        marker_size: Option<u32>,
        markers: bool,
        color: bool,
        preset_first: bool,
    }

    fn build(s: Settings) -> LineChart<Rgb565> {
        let mut b = Chart::line::<Rgb565>();
        if let (true, Some(p)) = (s.preset_first, s.preset) {
            b = b.preset(p);
        }
        if s.color {
            b = b.color(Rgb565::RED);
        }
        if let Some(w) = s.width {
            b = b.line_width(w);
        }
        if let Some(m) = s.marker_size {
            b = b.marker_size(m);
        }
        if s.markers {
            b = b.with_markers();
        }
        if let (false, Some(p)) = (s.preset_first, s.preset) {
            b = b.preset(p);
        }
        b.build().unwrap()
    }

    fn draw(chart: &LineChart<Rgb565>, data: &Series, viewport: Rectangle) {
        let mut t = RectTarget::new(viewport);
        let _ = chart.draw(data, chart.config(), viewport, &mut t);
    }

    /// The width is limited to 1 to 10, the marker size is kept, and both win
    /// over the preset whether they are set before or after it.
    #[test]
    fn settings_reach_the_style_in_either_order() {
        for preset in PRESETS {
            for size in SIZES {
                let style = |preset_first| {
                    let chart = build(Settings {
                        preset,
                        width: Some(size),
                        marker_size: Some(size),
                        markers: false,
                        color: true,
                        preset_first,
                    });
                    chart.style().clone()
                };
                for style in [style(true), style(false)] {
                    assert_eq!(style.line_width, size.clamp(1, 10));
                    assert_eq!(style.markers.unwrap().size, size);
                    assert_eq!(style.line_color, Rgb565::RED);
                }
            }
        }
    }

    #[test]
    fn every_setting_draws_every_data_set_and_viewport() {
        let data_sets = data_sets();
        let viewports = viewports();
        // `None` leaves the setter uncalled.
        let sizes: Vec<Option<u32>> = SIZES.into_iter().map(Some).chain([None]).collect();
        for preset in PRESETS {
            for &width in &sizes {
                for &marker_size in &sizes {
                    // `marker_size` turns markers on by itself.
                    let markers = marker_size.is_none() && width.is_some();
                    let chart = build(Settings {
                        preset,
                        width,
                        marker_size,
                        markers,
                        color: false,
                        preset_first: true,
                    });
                    // The largest marker is slow to rasterise: one data set
                    // per viewport is enough for it, the rest get them all.
                    let huge = marker_size == Some(u32::MAX);
                    for (i, &viewport) in viewports.iter().enumerate() {
                        for (j, data) in data_sets.iter().enumerate() {
                            if !huge || i % data_sets.len() == j {
                                draw(&chart, data, viewport);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn full_capacity_series_draws() {
        let pts: Vec<Point2D> = (0..256)
            .map(|i| Point2D::new(i as f32, (i % 7) as f32))
            .collect();
        let data = series(&pts);
        for preset in PRESETS {
            let chart = build(Settings {
                preset,
                width: Some(u32::MAX),
                marker_size: None,
                markers: true,
                color: false,
                preset_first: false,
            });
            for viewport in viewports() {
                draw(&chart, &data, viewport);
            }
        }
    }

    #[test]
    fn ready_made_charts_draw() {
        let charts = [
            quick::line_chart::<Rgb565>().unwrap(),
            quick::professional_line_chart().unwrap(),
            quick::embedded_line_chart().unwrap(),
        ];
        for chart in &charts {
            for data in &data_sets() {
                for viewport in viewports() {
                    draw(chart, data, viewport);
                }
            }
            assert_draws_clipped::<Rgb565>(CLIPPING_VIEWPORTS, |viewport, target| {
                let _ = chart.draw(&clipping_series(), chart.config(), viewport, target);
            });
        }
    }

    /// A display that intersects rectangles in `i32`, with every limit size.
    #[test]
    fn limit_sizes_draw_on_a_clipping_target() {
        for preset in PRESETS {
            for size in SIZES {
                let chart = build(Settings {
                    preset,
                    width: Some(size),
                    marker_size: Some(size),
                    markers: true,
                    color: false,
                    preset_first: false,
                });
                assert_draws_clipped::<Rgb565>(CLIPPING_VIEWPORTS, |viewport, target| {
                    let _ = chart.draw(&clipping_series(), chart.config(), viewport, target);
                });
            }
        }
    }

    fn settings() -> impl Strategy<Value = Settings> {
        (
            preset(),
            size_setting(),
            size_setting(),
            any::<bool>(),
            any::<bool>(),
            any::<bool>(),
        )
            .prop_map(
                |(preset, width, marker_size, markers, color, preset_first)| Settings {
                    preset,
                    width,
                    marker_size,
                    markers,
                    color,
                    preset_first,
                },
            )
    }

    proptest! {
        #[test]
        fn adversarial_everything_does_not_panic(
            pts in points(),
            viewport in adversarial_viewport(),
            s in settings(),
        ) {
            draw(&build(s), &series(&pts), viewport);
        }

        #[test]
        fn adversarial_data_normal_viewport(
            pts in points(),
            viewport in normal_viewport(),
            s in settings(),
        ) {
            draw(&build(s), &series(&pts), viewport);
        }

        /// The line chart does not clip, so a stroke or marker centred on the
        /// plot-area edge extends past it: hence the slack and the bounded
        /// marker size.
        #[test]
        fn finite_data_stays_inside_viewport(
            pts in prop::collection::vec((-1.0e6f32..1.0e6, -1.0e6f32..1.0e6), 0..30usize),
            viewport in normal_viewport(),
            s in settings(),
        ) {
            let s = Settings {
                marker_size: s.marker_size.map(|m| m.min(MAX_STROKE)),
                ..s
            };
            let pts: Vec<Point2D> = pts.into_iter().map(|(x, y)| Point2D::new(x, y)).collect();
            let mut grown = viewport;
            grown.top_left -= Point::new(MAX_STROKE as i32, MAX_STROKE as i32);
            grown.size += Size::new(2 * MAX_STROKE, 2 * MAX_STROKE);
            let chart = build(s);
            let mut t = RectTarget::new(grown);
            let _ = chart.draw(&series(&pts), chart.config(), viewport, &mut t);
            t.assert_inside();
        }
    }
}

#[cfg(feature = "bar")]
mod bar {
    use super::common::*;
    use embedded_charts::{
        chart::{traits::Chart as _, BarChart, BarWidth},
        data::point::Point2D,
        fluent::{quick, Chart, ChartPreset},
    };
    use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
    use proptest::prelude::*;

    fn build(
        preset: Option<ChartPreset>,
        width: Option<u32>,
        color: bool,
        preset_first: bool,
    ) -> BarChart<Rgb565> {
        let mut b = Chart::bar::<Rgb565>();
        if let (true, Some(p)) = (preset_first, preset) {
            b = b.preset(p);
        }
        if color {
            b = b.color(Rgb565::RED);
        }
        if let Some(w) = width {
            b = b.bar_width(w);
        }
        if let (false, Some(p)) = (preset_first, preset) {
            b = b.preset(p);
        }
        b.build().unwrap()
    }

    fn draw_inside(chart: &BarChart<Rgb565>, data: &Series, viewport: Rectangle) {
        let mut t = RectTarget::new(viewport);
        let _ = chart.draw(data, chart.config(), viewport, &mut t);
        t.assert_inside();
    }

    #[test]
    fn settings_reach_the_style_in_either_order() {
        for preset in PRESETS {
            for width in SIZES {
                for preset_first in [true, false] {
                    let chart = build(preset, Some(width), true, preset_first);
                    assert_eq!(chart.style().bar_width, BarWidth::Fixed(width));
                    assert_eq!(chart.style().bar_colors.as_slice(), [Rgb565::RED]);
                }
            }
        }
    }

    #[test]
    fn every_setting_draws_every_data_set_and_viewport() {
        let data_sets = data_sets();
        for preset in PRESETS {
            for width in SIZES.into_iter().map(Some).chain([None]) {
                let chart = build(preset, width, false, true);
                for data in &data_sets {
                    for viewport in viewports() {
                        draw_inside(&chart, data, viewport);
                    }
                }
                assert_draws_clipped::<Rgb565>(CLIPPING_VIEWPORTS, |viewport, target| {
                    let _ = chart.draw(&clipping_series(), chart.config(), viewport, target);
                });
            }
        }
    }

    #[test]
    fn full_capacity_series_draws() {
        let pts: Vec<Point2D> = (0..256)
            .map(|i| Point2D::new(i as f32, (i % 7) as f32 - 3.0))
            .collect();
        let data = series(&pts);
        for width in SIZES {
            let chart = build(None, Some(width), false, true);
            for viewport in viewports() {
                draw_inside(&chart, &data, viewport);
            }
        }
    }

    /// The containment checks above would pass for a chart that draws nothing.
    #[test]
    fn ready_made_chart_draws() {
        let chart = quick::bar_chart::<Rgb565>().unwrap();
        for data in &data_sets() {
            for viewport in viewports() {
                draw_inside(&chart, data, viewport);
            }
        }
        let viewport = Rectangle::new(Point::zero(), Size::new(100, 100));
        let mut t = RectTarget::new(viewport);
        chart
            .draw(&clipping_series(), chart.config(), viewport, &mut t)
            .unwrap();
        assert!(t.pixels > 0);
    }

    proptest! {
        #[test]
        fn adversarial_everything_stays_inside_viewport(
            pts in series_of(0..20usize),
            viewport in adversarial_viewport(),
            preset in preset(),
            width in size_setting(),
            color in any::<bool>(),
            preset_first in any::<bool>(),
        ) {
            draw_inside(&build(preset, width, color, preset_first), &series(&pts), viewport);
        }

        #[test]
        fn all_equal_values_stay_inside_viewport(
            pts in all_equal_series(1..20usize),
            viewport in normal_viewport(),
            preset in preset(),
            width in size_setting(),
        ) {
            draw_inside(&build(preset, width, false, true), &series(&pts), viewport);
        }
    }
}
