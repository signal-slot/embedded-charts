//! Robustness (no-panic) tests for the animated and the anti-aliased line chart.
//!
//! "Nothing outside the viewport" is asserted only where it holds: finite data,
//! margins of 10, strokes of at most 8 px, no markers and no fixed axes. The
//! line chart does not clip, so markers and wide strokes may cross the edge.
#![cfg(feature = "line")]

mod robustness_support;

/// Viewports of ordinary size that reach past `i32::MAX`.
#[cfg(any(feature = "animations", feature = "anti-aliasing"))]
const PAST_LIMIT_VIEWPORTS: &[(i32, i32, u32, u32)] = &[
    (i32::MAX - 239, 0, 240, 240),
    (0, i32::MAX - 239, 240, 240),
    (i32::MAX - 100, i32::MAX - 100, 240, 240),
];

#[cfg(any(feature = "animations", feature = "anti-aliasing"))]
mod common {
    use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
    use proptest::prelude::*;

    pub type Series = StaticDataSeries<Point2D, 256>;

    pub fn series(pts: &[Point2D]) -> Series {
        let mut data = Series::new();
        for p in pts {
            let _ = data.push(*p);
        }
        data
    }

    /// Ordinary finite points.
    pub fn finite_points(len: core::ops::Range<usize>) -> impl Strategy<Value = Vec<Point2D>> {
        proptest::collection::vec((-1.0e6f32..1.0e6, -1.0e6f32..1.0e6), len)
            .prop_map(|v| v.into_iter().map(|(x, y)| Point2D::new(x, y)).collect())
    }
}

/// `AnimatedLineChart`: interpolation, the transition animator and drawing.
#[cfg(feature = "animations")]
mod animated {
    use super::common::*;
    use super::robustness_support::*;
    use embedded_charts::{
        animation::EasingFunction,
        chart::{
            traits::{AnimatedChart, Chart},
            AnimatedLineChart, MarkerShape, MarkerStyle,
        },
        data::{point::Point2D, DataSeries},
    };
    use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
    use proptest::prelude::*;

    fn chart(kind: u8, width: u32) -> AnimatedLineChart<Rgb565> {
        let marker = MarkerStyle {
            shape: MarkerShape::Circle,
            size: 6,
            color: Rgb565::RED,
            visible: true,
        };
        let b = AnimatedLineChart::builder()
            .line_color(Rgb565::BLUE)
            .line_width(width)
            .frame_rate(width);
        match kind % 5 {
            0 => b,
            1 => b.fill_area(Rgb565::GREEN),
            2 => b.with_markers(marker),
            3 => b.smooth(true).smooth_subdivisions(4),
            _ => b
                .smooth(true)
                .fill_area(Rgb565::GREEN)
                .background_color(Rgb565::WHITE)
                .with_title("t"),
        }
        .build()
        .unwrap()
    }

    fn easing() -> impl Strategy<Value = EasingFunction> {
        prop_oneof![
            Just(EasingFunction::Linear),
            Just(EasingFunction::EaseIn),
            Just(EasingFunction::EaseOut),
            Just(EasingFunction::EaseInOut),
        ]
    }

    /// Coordinates as bits, so that NaN compares equal to itself.
    fn bits(s: &Series) -> Vec<(u32, u32)> {
        s.as_slice()
            .iter()
            .map(|p| (p.x.to_bits(), p.y.to_bits()))
            .collect()
    }

    /// Interpolates at `progress`, draws the frame both ways and checks the
    /// stored animated data is what gets drawn.
    fn draw_frame(
        chart: &mut AnimatedLineChart<Rgb565>,
        from: &Series,
        to: &Series,
        easing: EasingFunction,
        progress: u8,
        viewport: Rectangle,
    ) {
        let animator = chart.create_transition_animator(from.clone(), to.clone(), easing);
        let frame = AnimatedLineChart::<Rgb565>::interpolate_with_animator(&animator, progress)
            .expect("equal capacities always interpolate");
        assert_eq!(frame.len(), from.len().min(to.len()));

        let config = chart.config().clone();
        let mut t = RecordingTarget::<Rgb565>::new();
        chart.set_animated_data(None);
        let _ = chart.draw_animated(&frame, &config, viewport, &mut t, progress);
        chart.set_animated_data(Some(frame));
        assert!(chart.animated_data().is_some());
        let _ = chart.draw(from, &config, viewport, &mut t);
    }

    proptest! {
        #[test]
        fn adversarial_transition(
            from in series_of(0..12usize),
            to in series_of(0..12usize),
            easing in easing(),
            progress in any::<u8>(),
            viewport in adversarial_viewport(),
            kind in 0u8..5,
            width in any::<u32>(),
        ) {
            let mut c = chart(kind, width);
            draw_frame(&mut c, &series(&from), &series(&to), easing, progress, viewport);
        }

        #[test]
        fn every_progress_value_interpolates(
            from in series_of(0..12usize),
            to in series_of(0..12usize),
            easing in easing(),
        ) {
            let (from, to) = (series(&from), series(&to));
            let c = chart(0, 1);
            let animator = c.create_transition_animator(from.clone(), to.clone(), easing);
            let at = |p| {
                AnimatedLineChart::<Rgb565>::interpolate_with_animator(&animator, p).unwrap()
            };
            let end = bits(&at(100));
            for progress in 0..=u8::MAX {
                let frame = at(progress);
                prop_assert_eq!(frame.len(), from.len().min(to.len()));
                if progress > 100 {
                    prop_assert_eq!(bits(&frame), end.clone());
                }
            }
            prop_assert_eq!(bits(&c.extract_animated_data(&from).unwrap()), bits(&from));
        }

        #[test]
        fn full_capacity_transition(
            from in series_of(256..=256usize),
            to in prop_oneof![series_of(256..=256usize), series_of(0..3usize)],
            progress in any::<u8>(),
            viewport in normal_viewport(),
            kind in 0u8..3,
        ) {
            let mut c = chart(kind, 1);
            let (from, to) = (series(&from), series(&to));
            draw_frame(&mut c, &from, &to, EasingFunction::EaseInOut, progress, viewport);
        }

        #[test]
        fn finite_transition_stays_inside_viewport(
            from in finite_points(0..30),
            to in finite_points(0..30),
            easing in easing(),
            progress in any::<u8>(),
            viewport in normal_viewport(),
            kind in 0u8..2,
            width in 1u32..=8,
        ) {
            let c = chart(kind, width);
            let animator = c.create_transition_animator(series(&from), series(&to), easing);
            let frame =
                AnimatedLineChart::<Rgb565>::interpolate_with_animator(&animator, progress).unwrap();
            let mut t = RecordingTarget::<Rgb565>::with_allowed(viewport);
            let _ = c.draw(&frame, c.config(), viewport, &mut t);
            t.assert_inside();
        }
    }

    #[test]
    fn every_progress_value_draws() {
        let from = series(&[
            Point2D::new(0.0, f32::MIN),
            Point2D::new(f32::NAN, 1.0),
            Point2D::new(2.0, f32::INFINITY),
            Point2D::new(f32::MAX, f32::NEG_INFINITY),
        ]);
        let to = series(&[
            Point2D::new(f32::MIN, f32::MAX),
            Point2D::new(1.0, 1.0),
            Point2D::new(3.0, 2.0),
        ]);
        let viewport = Rectangle::new(Point::zero(), Size::new(120, 80));
        for kind in 0..5 {
            let mut c = chart(kind, 2);
            for progress in 0..=u8::MAX {
                draw_frame(
                    &mut c,
                    &from,
                    &to,
                    EasingFunction::Linear,
                    progress,
                    viewport,
                );
            }
        }
    }

    #[test]
    fn empty_and_single_point_frames() {
        let one = series(&[Point2D::new(1.0, 1.0)]);
        let empty = series(&[]);
        let viewport = Rectangle::new(Point::zero(), Size::new(120, 80));
        for kind in 0..5 {
            let mut c = chart(kind, 1);
            for (from, to) in [(&empty, &empty), (&one, &empty), (&one, &one)] {
                draw_frame(&mut c, from, to, EasingFunction::Linear, 50, viewport);
            }
        }
    }

    #[test]
    fn clipping_target_animated_line() {
        let mut c = chart(4, 1);
        c.set_animated_data(Some(clipping_series()));
        assert_draws_clipped::<Rgb565>(CLIPPING_VIEWPORTS, |viewport, target| {
            let _ = c.draw(&clipping_series(), c.config(), viewport, target);
        });
    }

    #[test]
    fn clipping_target_animated_line_past_limit() {
        use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
        use embedded_charts::grid::{GridBuilder, GridSpacing};
        for background in [false, true] {
            let builder = || {
                let b = AnimatedLineChart::builder().with_title("t");
                if background {
                    b.background_color(Rgb565::BLACK)
                } else {
                    b
                }
            };
            let marker = MarkerStyle {
                shape: MarkerShape::Circle,
                size: 6,
                color: Rgb565::RED,
                visible: true,
            };
            let grid = GridBuilder::new()
                .horizontal_linear(GridSpacing::Auto)
                .vertical_linear(GridSpacing::Pixels(20));
            let x_axis =
                LinearAxis::new(0.0, 2.0, AxisOrientation::Horizontal, AxisPosition::Bottom);
            let y_axis = LinearAxis::new(0.0, 3.0, AxisOrientation::Vertical, AxisPosition::Left);
            let charts = [
                builder(),
                builder().with_markers(marker),
                builder().fill_area(Rgb565::GREEN),
                builder().fill_area(Rgb565::GREEN).smooth(true),
                builder()
                    .with_grid(grid.build())
                    .with_x_axis(x_axis)
                    .with_y_axis(y_axis),
            ];
            for chart in charts {
                let mut c = chart.build().unwrap();
                for animated in [None, Some(clipping_series())] {
                    c.set_animated_data(animated);
                    let data = clipping_series();
                    assert_draws_clipped::<Rgb565>(
                        super::PAST_LIMIT_VIEWPORTS,
                        |viewport, target| {
                            let _ = c.draw(&data, c.config(), viewport, target);
                            let _ = c.draw_animated(&data, c.config(), viewport, target, 50);
                        },
                    );
                }
            }
        }
    }
}

/// `LineChart` with anti-aliasing on.
#[cfg(feature = "anti-aliasing")]
mod anti_aliased {
    use super::common::*;
    use super::robustness_support::*;
    use embedded_charts::{
        axes::{AxisOrientation, AxisPosition, LinearAxis},
        chart::{
            traits::{Chart, ChartBuilder},
            LineChart, MarkerShape, MarkerStyle,
        },
        data::point::Point2D,
    };
    use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle, Pixel};
    use proptest::prelude::*;

    /// A display of a bounded size, which the anti-aliased renderer clips to.
    /// (`RecordingTarget` reports a huge one, so far-away data would make it
    /// record billions of pixels.) Counts the pixels outside `viewport`.
    pub struct Screen {
        area: Rectangle,
        viewport: Rectangle,
        pixels: u64,
        outside: u64,
    }

    impl Screen {
        /// Pixels one draw may produce before it counts as runaway.
        const MAX_PIXELS: u64 = 100_000_000;

        /// The viewport grown by 50 px each way, for ordinary viewports.
        pub fn around(viewport: Rectangle) -> Self {
            Self {
                area: Rectangle::new(
                    viewport.top_left - Point::new(50, 50),
                    viewport.size + Size::new(100, 100),
                ),
                viewport,
                pixels: 0,
                outside: 0,
            }
        }

        /// A `side` x `side` display at the corner of any viewport.
        pub fn at_corner(viewport: Rectangle, side: u32) -> Self {
            let near = |v: i32| v.min(i32::MAX - side as i32);
            let corner = viewport.top_left;
            Self {
                area: Rectangle::new(
                    Point::new(near(corner.x), near(corner.y)),
                    Size::new_equal(side),
                ),
                viewport,
                pixels: 0,
                outside: 0,
            }
        }

        fn record(&mut self, count: u64, outside: u64) {
            self.pixels += count;
            self.outside += outside;
            assert!(self.pixels <= Self::MAX_PIXELS, "runaway draw");
        }

        pub fn assert_inside(&self) {
            assert_eq!(self.outside, 0, "pixels drawn outside {:?}", self.viewport);
        }
    }

    impl Dimensions for Screen {
        fn bounding_box(&self) -> Rectangle {
            self.area
        }
    }

    impl DrawTarget for Screen {
        type Color = Rgb565;
        type Error = core::convert::Infallible;

        fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = Pixel<Rgb565>>,
        {
            for Pixel(p, _) in pixels {
                let outside = !self.viewport.contains(p);
                self.record(1, u64::from(outside));
            }
            Ok(())
        }

        // A large background fill is not walked pixel by pixel.
        fn fill_solid(&mut self, area: &Rectangle, _color: Rgb565) -> Result<(), Self::Error> {
            let size = |r: Rectangle| u64::from(r.size.width) * u64::from(r.size.height);
            let outside = size(*area) - size(area.intersection(&self.viewport));
            self.record(size(area.intersection(&self.area)), outside);
            Ok(())
        }
    }

    /// `flags`: 1 smoothing, 2 area fill, 4 markers, 8 background.
    /// `axes`: upper ends of fixed axes starting at 0, for x and y.
    fn chart(flags: u8, width: u32, axes: (Option<f32>, Option<f32>)) -> LineChart<Rgb565> {
        let mut b = LineChart::builder()
            .line_color(Rgb565::BLUE)
            .anti_alias(Rgb565::BLACK);
        if flags & 1 != 0 {
            b = b.smooth(true).smooth_subdivisions(4);
        }
        if flags & 2 != 0 {
            b = b.fill_area(Rgb565::GREEN);
        }
        if flags & 4 != 0 {
            b = b.with_markers(MarkerStyle {
                shape: MarkerShape::Circle,
                size: 6,
                color: Rgb565::RED,
                visible: true,
            });
        }
        if flags & 8 != 0 {
            b = b.background_color(Rgb565::BLACK);
        }
        if let Some(max) = axes.0 {
            b = b.with_x_axis(LinearAxis::new(
                0.0,
                max,
                AxisOrientation::Horizontal,
                AxisPosition::Bottom,
            ));
        }
        if let Some(max) = axes.1 {
            b = b.with_y_axis(LinearAxis::new(
                0.0,
                max,
                AxisOrientation::Vertical,
                AxisPosition::Left,
            ));
        }
        let mut c = b.build().unwrap();
        // The builder limits the width; the public style field does not.
        let mut style = c.style().clone();
        style.line_width = width;
        c.set_style(style);
        c
    }

    fn draw(c: &LineChart<Rgb565>, pts: &[Point2D], viewport: Rectangle, screen: &mut Screen) {
        let _ = c.draw(&series(pts), c.config(), viewport, screen);
    }

    fn width() -> impl Strategy<Value = u32> {
        prop_oneof![Just(0u32), Just(1), 2u32..12, Just(u32::MAX), any::<u32>()]
    }

    /// No axis, or one that ends far below most data.
    fn small_axis() -> impl Strategy<Value = Option<f32>> {
        prop_oneof![
            Just(None),
            Just(Some(1.0)),
            Just(Some(1e-3)),
            Just(Some(f32::MIN_POSITIVE)),
        ]
    }

    fn large_points() -> impl Strategy<Value = Vec<Point2D>> {
        proptest::collection::vec((-1.0e12f32..1.0e12, -1.0e12f32..1.0e12), 2..10)
            .prop_map(|v| v.into_iter().map(|(x, y)| Point2D::new(x, y)).collect())
    }

    proptest! {
        #[test]
        fn adversarial_data_and_viewport(
            pts in series_of(0..10usize),
            viewport in adversarial_viewport(),
            flags in 0u8..16,
            width in width(),
        ) {
            let mut screen = Screen::at_corner(viewport, 96);
            draw(&chart(flags, width, (None, None)), &pts, viewport, &mut screen);
        }

        #[test]
        fn all_equal_values(
            pts in all_equal_series(1..10usize),
            viewport in normal_viewport(),
            flags in 0u8..16,
        ) {
            let mut screen = Screen::around(viewport);
            draw(&chart(flags, 1, (None, None)), &pts, viewport, &mut screen);
        }

        #[test]
        fn fixed_axes_far_smaller_than_data(
            pts in prop_oneof![large_points(), series_of(0..10usize)],
            x in small_axis(),
            y in small_axis(),
            viewport in normal_viewport(),
            flags in 0u8..16,
            width in width(),
        ) {
            let mut screen = Screen::at_corner(viewport, 128);
            draw(&chart(flags, width, (x, y)), &pts, viewport, &mut screen);
        }

        // Small viewports: each of the 255 segments may cover the whole plot.
        #[test]
        fn full_capacity_series(
            pts in series_of(256..=256usize),
            x in -10i32..10, y in -10i32..10, w in 0u32..48, h in 0u32..48,
            flags in 0u8..16,
        ) {
            let viewport = Rectangle::new(Point::new(x, y), Size::new(w, h));
            let mut screen = Screen::around(viewport);
            draw(&chart(flags, 1, (None, None)), &pts, viewport, &mut screen);
        }

        #[test]
        fn finite_data_stays_inside_viewport(
            pts in finite_points(0..20),
            viewport in normal_viewport(),
            // Smoothing and area fill, without markers.
            flags in 0u8..4,
            width in 1u32..=8,
        ) {
            let mut screen = Screen::around(viewport);
            draw(&chart(flags, width, (None, None)), &pts, viewport, &mut screen);
            screen.assert_inside();
        }
    }

    /// Fixed axes far smaller than the data put the anti-aliased line's end
    /// far off the display, which once panicked.
    #[test]
    fn regression_far_point_with_small_x_axis() {
        let pts = [Point2D::new(0.0, 0.0), Point2D::new(1e9, 1e9)];
        let viewport = Rectangle::new(Point::zero(), Size::new(64, 64));
        for flags in 0..16 {
            for y in [None, Some(1.0)] {
                let mut screen = Screen::at_corner(viewport, 64);
                draw(
                    &chart(flags, 1, (Some(1.0), y)),
                    &pts,
                    viewport,
                    &mut screen,
                );
            }
        }
    }

    #[test]
    fn clipping_target_anti_aliased_line() {
        for flags in [0, 15] {
            let c = chart(flags, 2, (None, None));
            assert_draws_clipped::<Rgb565>(CLIPPING_VIEWPORTS, |viewport, target| {
                let _ = c.draw(&clipping_series(), c.config(), viewport, target);
            });
        }
    }

    #[test]
    fn clipping_target_anti_aliased_line_past_limit() {
        use embedded_charts::grid::{GridBuilder, GridSpacing};
        // Every combination of smoothing, fill, markers and background.
        for flags in 0..16 {
            for (axes, grid) in [((None, None), false), ((Some(2.0), Some(3.0)), true)] {
                let mut c = chart(flags, 2, axes);
                if grid {
                    let grid = GridBuilder::new()
                        .horizontal_linear(GridSpacing::Auto)
                        .vertical_linear(GridSpacing::Pixels(20));
                    c.set_grid(Some(grid.build()));
                }
                assert_draws_clipped::<Rgb565>(super::PAST_LIMIT_VIEWPORTS, |viewport, target| {
                    let _ = c.draw(&clipping_series(), c.config(), viewport, target);
                });
            }
        }
    }
}
