//! A chart configured through its builder and one configured through `new()`
//! and the setters are the same chart.
//!
//! Three things are checked:
//!
//! 1. Both ways, with every option both offer, give equal getters, equal
//!    `Debug` output (which covers the fields without a getter) and the same
//!    pixel writes, in the same order, on a recording target.
//! 2. Every public builder method leaves a trace in the built value.
//! 3. Every pair of builder methods that set different options commutes
//!    (`check_methods`).
//!
//! Differences found are separate `#[ignore = "known: ..."]` tests that
//! assert the documented behaviour; run them with `--ignored` to see them fail.

#![allow(unused_imports, dead_code, clippy::type_complexity)]

use core::fmt::Debug;
use embedded_charts::chart::traits::{Chart, ChartBuilder, ChartConfig, Margins};
use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

// ---------------------------------------------------------------- helpers

const WIDTH: u32 = 160;
const HEIGHT: u32 = 120;

/// Records every pixel written inside the screen, in order.
#[derive(Default)]
struct Recorder {
    writes: Vec<(i32, i32, Rgb565)>,
}

impl OriginDimensions for Recorder {
    fn size(&self) -> Size {
        Size::new(WIDTH, HEIGHT)
    }
}

impl DrawTarget for Recorder {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        let screen = self.bounding_box();
        self.writes.extend(
            pixels
                .into_iter()
                .filter(|p| screen.contains(p.0))
                .map(|p| (p.0.x, p.0.y, p.1)),
        );
        Ok(())
    }
}

type Picture = Vec<(i32, i32, Rgb565)>;

fn record(draw: impl FnOnce(&mut Recorder)) -> Picture {
    let mut target = Recorder::default();
    draw(&mut target);
    target.writes
}

fn viewport() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(WIDTH, HEIGHT))
}

fn series() -> StaticDataSeries<Point2D, 256> {
    let mut s = StaticDataSeries::new();
    for (x, y) in [(0.0, 2.0), (1.0, 8.0), (2.0, 4.0), (3.0, 9.0), (4.0, 5.0)] {
        s.push(Point2D::new(x, y)).unwrap();
    }
    s
}

/// The picture of a chart drawn with its own stored configuration.
fn picture<T>(chart: &T, config: &ChartConfig<Rgb565>) -> Picture
where
    T: Chart<Rgb565, Data = StaticDataSeries<Point2D, 256>, Config = ChartConfig<Rgb565>>,
{
    let writes = record(|t| chart.draw(&series(), config, viewport(), t).unwrap());
    assert!(!writes.is_empty(), "nothing drawn");
    writes
}

fn assert_same_debug<T: Debug>(a: &T, b: &T) {
    assert_eq!(format!("{a:?}"), format!("{b:?}"));
}

/// A builder method: its name, the option it sets, and a call with a value
/// that is not the default.
type Method<B> = (&'static str, &'static str, fn(B) -> B);

/// Every method must change the built value, and two methods that set
/// different options must give the same value in either order. Methods that
/// share an option name replace each other, so their order is not checked.
/// `lost` and `order_known` list the differences that have their own tests.
fn check_methods<B, T: Debug>(
    fresh: impl Fn() -> B,
    build: impl Fn(B) -> T,
    methods: &[Method<B>],
    lost: &[&str],
    order_known: &[(&str, &str)],
) {
    let shown = |b: B| format!("{:?}", build(b));
    let untouched = shown(fresh());
    for &(name, _, set) in methods {
        if !lost.contains(&name) {
            assert_ne!(shown(set(fresh())), untouched, "{name} is lost by build()");
        }
    }
    for (i, &(a, option_a, set_a)) in methods.iter().enumerate() {
        for &(b, option_b, set_b) in &methods[i + 1..] {
            if option_a == option_b
                || order_known.contains(&(a, b))
                || order_known.contains(&(b, a))
            {
                continue;
            }
            assert_eq!(
                shown(set_b(set_a(fresh()))),
                shown(set_a(set_b(fresh()))),
                "{a} and {b} depend on their order"
            );
        }
    }
}

/// 65 bytes: one more than `ChartConfig::title` holds.
const LONG_TITLE: &str = "01234567890123456789012345678901234567890123456789012345678901234";

/// The documented result of `with_title`: the chart has that title, at most
/// shortened to what fits.
fn assert_title_kept(title: Option<&str>) {
    let title = title.expect("title dropped");
    assert!(!title.is_empty(), "title emptied");
    assert!(LONG_TITLE.starts_with(title));
}

fn title(text: &str) -> Option<heapless::String<64>> {
    Some(heapless::String::try_from(text).unwrap())
}

fn assert_same_config(a: &ChartConfig<Rgb565>, b: &ChartConfig<Rgb565>) {
    assert_eq!(a.title, b.title);
    assert_eq!(a.background_color, b.background_color);
    assert_eq!(a.margins, b.margins);
    assert_eq!(a.show_grid, b.show_grid);
    assert_eq!(a.grid_color, b.grid_color);
}

fn margins() -> Margins {
    Margins::new(12, 14, 16, 18)
}

fn x_axis() -> embedded_charts::axes::LinearAxis<f32, Rgb565> {
    use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
    LinearAxis::new(0.0, 5.0, AxisOrientation::Horizontal, AxisPosition::Bottom)
}

fn y_axis() -> embedded_charts::axes::LinearAxis<f32, Rgb565> {
    use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
    LinearAxis::new(0.0, 12.0, AxisOrientation::Vertical, AxisPosition::Left)
}

fn grid() -> embedded_charts::grid::GridSystem<Rgb565> {
    use embedded_charts::grid::{GridBuilder, GridSpacing};
    GridBuilder::new()
        .horizontal_linear(GridSpacing::Pixels(11))
        .vertical_linear(GridSpacing::Pixels(13))
        .build()
}

// ---------------------------------------------------------------- line

#[cfg(feature = "line")]
mod line {
    use super::*;
    use embedded_charts::chart::{
        AxisChart, LineChart, LineChartBuilder, LineChartStyle, MarkerShape, MarkerStyle,
    };

    fn marker() -> MarkerStyle<Rgb565> {
        MarkerStyle {
            shape: MarkerShape::Diamond,
            size: 7,
            color: Rgb565::YELLOW,
            visible: true,
        }
    }

    pub fn style(smooth: bool) -> LineChartStyle<Rgb565> {
        LineChartStyle {
            line_color: Rgb565::GREEN,
            line_width: 3,
            fill_area: true,
            fill_color: Some(Rgb565::CSS_GRAY),
            markers: Some(marker()),
            smooth,
            smooth_subdivisions: 5,
            ..Default::default()
        }
    }

    pub fn config() -> ChartConfig<Rgb565> {
        ChartConfig {
            title: title("line"),
            background_color: Some(Rgb565::WHITE),
            margins: margins(),
            ..Default::default()
        }
    }

    fn build_both(smooth: bool) -> (LineChart<Rgb565>, LineChart<Rgb565>) {
        let built = LineChart::builder()
            .line_color(Rgb565::GREEN)
            .line_width(3)
            .fill_area(Rgb565::CSS_GRAY)
            .with_markers(marker())
            .smooth(smooth)
            .smooth_subdivisions(5)
            .with_title("line")
            .background_color(Rgb565::WHITE)
            .margins(margins())
            .with_grid(grid())
            .with_x_axis(x_axis())
            .with_y_axis(y_axis())
            .build()
            .unwrap();
        let mut set = LineChart::new();
        set.set_style(style(smooth));
        set.set_config(config());
        set.set_grid(Some(grid()));
        set.set_x_axis(x_axis());
        set.set_y_axis(y_axis());
        (built, set)
    }

    #[test]
    fn builder_and_setters_agree() {
        for smooth in [false, true] {
            let (built, set) = build_both(smooth);
            assert_same_debug(&built, &set);
            assert_same_config(built.config(), set.config());
            let (a, b) = (built.style(), set.style());
            assert_eq!(a.line_color, b.line_color);
            assert_eq!(a.line_width, b.line_width);
            assert_eq!(a.fill_area, b.fill_area);
            assert_eq!(a.fill_color, b.fill_color);
            assert_same_debug(&a.markers, &b.markers);
            assert_eq!(a.smooth, b.smooth);
            assert_eq!(a.smooth_subdivisions, b.smooth_subdivisions);
            assert!(built.grid().is_some() && set.grid().is_some());
            assert!(built.x_axis().is_ok() && set.x_axis().is_ok());
            assert!(built.y_axis().is_ok() && set.y_axis().is_ok());
            assert_eq!(picture(&built, built.config()), picture(&set, set.config()));
        }
    }

    #[test]
    fn defaults_agree() {
        let built = LineChart::<Rgb565>::builder().build().unwrap();
        let set = LineChart::<Rgb565>::new();
        assert_same_debug(&built, &set);
        assert_eq!(picture(&built, built.config()), picture(&set, set.config()));
    }

    #[cfg(feature = "anti-aliasing")]
    #[test]
    fn anti_alias_agrees() {
        use embedded_charts::render::aa::AntiAlias;
        let built = LineChart::builder()
            .anti_alias(Rgb565::WHITE)
            .build()
            .unwrap();
        let mut set = LineChart::new();
        set.set_style(LineChartStyle {
            anti_alias: Some(AntiAlias::over(Rgb565::WHITE)),
            ..Default::default()
        });
        assert!(built.style().anti_alias.is_some());
        assert_same_debug(&built, &set);
        assert_eq!(picture(&built, built.config()), picture(&set, set.config()));
    }

    pub const METHODS: &[Method<LineChartBuilder<Rgb565>>] = &[
        ("line_color", "color", |b| b.line_color(Rgb565::GREEN)),
        ("line_width", "width", |b| b.line_width(3)),
        ("fill_area", "fill", |b| b.fill_area(Rgb565::CSS_GRAY)),
        ("with_markers", "markers", |b| b.with_markers(marker())),
        ("with_title", "title", |b| b.with_title("line")),
        ("background_color", "background", |b| {
            b.background_color(Rgb565::WHITE)
        }),
        ("margins", "margins", |b| b.margins(margins())),
        ("smooth", "smooth", |b| b.smooth(true)),
        ("smooth_subdivisions", "subdivisions", |b| {
            b.smooth_subdivisions(5)
        }),
        ("with_grid", "grid", |b| b.with_grid(grid())),
        ("with_x_axis", "x", |b| b.with_x_axis(x_axis())),
        ("with_y_axis", "y", |b| b.with_y_axis(y_axis())),
        #[cfg(feature = "anti-aliasing")]
        ("anti_alias", "anti_alias", |b| b.anti_alias(Rgb565::WHITE)),
    ];

    #[test]
    fn builder_methods_are_kept_and_commute() {
        check_methods(
            LineChartBuilder::new,
            |b| b.build().unwrap(),
            METHODS,
            &[],
            &[],
        );
    }

    #[test]
    #[ignore = "known: LineChartBuilder::line_width clamps to 1..=10, set_style does not"]
    fn line_width_is_the_value_set() {
        for width in [0, 20] {
            let built = LineChart::<Rgb565>::builder()
                .line_width(width)
                .build()
                .unwrap();
            assert_eq!(built.style().line_width, width);
        }
    }

    #[test]
    #[ignore = "known: LineChartBuilder::smooth_subdivisions clamps to 2..=16, set_style does not"]
    fn smooth_subdivisions_is_the_value_set() {
        let built = LineChart::<Rgb565>::builder()
            .smooth_subdivisions(20)
            .build()
            .unwrap();
        assert_eq!(built.style().smooth_subdivisions, 20);
    }

    #[test]
    #[ignore = "known: LineChartBuilder::with_title drops a title over 64 bytes"]
    fn long_title_is_kept() {
        let built = LineChart::<Rgb565>::builder()
            .with_title(LONG_TITLE)
            .build()
            .unwrap();
        assert_title_kept(built.config().title.as_deref());
    }
}

#[cfg(all(feature = "line", feature = "animations"))]
mod animated_line {
    use super::*;
    use embedded_charts::chart::{
        AnimatedLineChart, AnimatedLineChartBuilder, AxisChart, MarkerStyle,
    };

    #[test]
    fn builder_and_setters_agree() {
        let style = line::style(false);
        let built = AnimatedLineChart::builder()
            .line_color(style.line_color)
            .line_width(style.line_width)
            .fill_area(style.fill_color.unwrap())
            .with_markers(style.markers.unwrap())
            .smooth(style.smooth)
            .smooth_subdivisions(style.smooth_subdivisions)
            .with_title("line")
            .background_color(Rgb565::WHITE)
            .margins(margins())
            .with_grid(grid())
            .with_x_axis(x_axis())
            .with_y_axis(y_axis())
            .build()
            .unwrap();
        let mut set = AnimatedLineChart::new();
        set.set_style(style);
        set.set_config(line::config());
        set.set_grid(Some(grid()));
        set.base_chart_mut().set_x_axis(x_axis());
        set.base_chart_mut().set_y_axis(y_axis());

        assert_same_debug(&built, &set);
        assert_same_debug(built.style(), set.style());
        assert_same_config(built.config(), set.config());
        assert!(built.grid().is_some() && set.grid().is_some());
        assert_eq!(picture(&built, built.config()), picture(&set, set.config()));
    }

    const METHODS: &[Method<AnimatedLineChartBuilder<Rgb565>>] = &[
        ("frame_rate", "rate", |b| b.frame_rate(30)),
        ("line_color", "color", |b| b.line_color(Rgb565::GREEN)),
        ("line_width", "width", |b| b.line_width(3)),
        ("fill_area", "fill", |b| b.fill_area(Rgb565::CSS_GRAY)),
        ("with_markers", "markers", |b| {
            b.with_markers(MarkerStyle::default())
        }),
        ("with_title", "title", |b| b.with_title("line")),
        ("background_color", "background", |b| {
            b.background_color(Rgb565::WHITE)
        }),
        ("margins", "margins", |b| b.margins(margins())),
        ("smooth", "smooth", |b| b.smooth(true)),
        ("smooth_subdivisions", "subdivisions", |b| {
            b.smooth_subdivisions(5)
        }),
        ("with_grid", "grid", |b| b.with_grid(grid())),
        ("with_x_axis", "x", |b| b.with_x_axis(x_axis())),
        ("with_y_axis", "y", |b| b.with_y_axis(y_axis())),
        #[cfg(feature = "anti-aliasing")]
        ("anti_alias", "anti_alias", |b| b.anti_alias(Rgb565::WHITE)),
    ];

    #[test]
    fn builder_methods_are_kept_and_commute() {
        check_methods(
            AnimatedLineChartBuilder::new,
            |b| b.build().unwrap(),
            METHODS,
            &["frame_rate"],
            &[],
        );
    }

    #[test]
    #[ignore = "known: AnimatedLineChartBuilder::frame_rate is discarded by build()"]
    fn frame_rate_is_kept() {
        let at = |fps| {
            let chart = AnimatedLineChart::<Rgb565>::builder()
                .frame_rate(fps)
                .build()
                .unwrap();
            format!("{chart:?}")
        };
        assert_ne!(at(30), at(60));
    }
}

// ---------------------------------------------------------------- bar

#[cfg(feature = "bar")]
mod bar {
    use super::*;
    use embedded_charts::chart::{
        BarChart, BarChartBuilder, BarChartStyle, BarOrientation, BarWidth,
    };
    use embedded_charts::style::{BorderStyle, LineStyle};

    const COLORS: [Rgb565; 2] = [Rgb565::GREEN, Rgb565::MAGENTA];

    fn border() -> BorderStyle<Rgb565> {
        BorderStyle::new(LineStyle::solid(Rgb565::BLACK).width(2))
    }

    fn style() -> BarChartStyle<Rgb565> {
        BarChartStyle {
            bar_colors: COLORS.iter().copied().collect(),
            bar_width: BarWidth::Fixed(14),
            spacing: 7,
            border: Some(border()),
            stacked: true,
        }
    }

    // The bar builders have no `margins`.
    fn config() -> ChartConfig<Rgb565> {
        ChartConfig {
            title: title("bar"),
            background_color: Some(Rgb565::WHITE),
            ..Default::default()
        }
    }

    fn builder(orientation: BarOrientation) -> BarChartBuilder<Rgb565> {
        BarChart::builder()
            .orientation(orientation)
            .colors(&COLORS)
            .bar_width(BarWidth::Fixed(14))
            .spacing(7)
            .with_border(border())
            .stacked(true)
            .with_title("bar")
            .background_color(Rgb565::WHITE)
    }

    #[test]
    fn builder_and_setters_agree() {
        for orientation in [BarOrientation::Vertical, BarOrientation::Horizontal] {
            let built = builder(orientation).build().unwrap();
            let mut set = BarChart::new();
            set.set_style(style());
            set.set_config(config());
            set.set_orientation(orientation);

            assert_same_debug(&built, &set);
            assert_same_config(built.config(), set.config());
            assert_same_debug(built.style(), set.style());
            assert_eq!(built.orientation(), set.orientation());
            assert_eq!(picture(&built, built.config()), picture(&set, set.config()));
        }
    }

    #[test]
    fn defaults_agree() {
        let built = BarChart::<Rgb565>::builder().build().unwrap();
        let set = BarChart::<Rgb565>::new();
        assert_same_debug(&built, &set);
        assert_eq!(picture(&built, built.config()), picture(&set, set.config()));
    }

    const METHODS: &[Method<BarChartBuilder<Rgb565>>] = &[
        ("orientation", "orientation", |b| {
            b.orientation(BarOrientation::Horizontal)
        }),
        ("colors", "colors", |b| b.colors(&COLORS)),
        ("bar_width", "width", |b| b.bar_width(BarWidth::Fixed(14))),
        ("spacing", "spacing", |b| b.spacing(7)),
        ("with_border", "border", |b| b.with_border(border())),
        ("stacked", "stacked", |b| b.stacked(true)),
        ("with_title", "title", |b| b.with_title("bar")),
        ("background_color", "background", |b| {
            b.background_color(Rgb565::WHITE)
        }),
    ];

    #[test]
    fn builder_methods_are_kept_and_commute() {
        check_methods(
            BarChartBuilder::new,
            |b| b.build().unwrap(),
            METHODS,
            &[],
            &[],
        );
    }

    #[test]
    #[ignore = "known: BarChartBuilder::with_title drops a title over 64 bytes"]
    fn long_title_is_kept() {
        let built = BarChart::<Rgb565>::builder()
            .with_title(LONG_TITLE)
            .build()
            .unwrap();
        assert_title_kept(built.config().title.as_deref());
    }

    #[cfg(feature = "animations")]
    mod animated {
        use super::*;
        use embedded_charts::chart::{AnimatedBarChart, AnimatedBarChartBuilder};

        #[test]
        fn builder_and_setters_agree() {
            let built = AnimatedBarChart::builder()
                .orientation(BarOrientation::Horizontal)
                .colors(&COLORS)
                .bar_width(BarWidth::Fixed(14))
                .spacing(7)
                .with_border(border())
                .stacked(true)
                .with_title("bar")
                .background_color(Rgb565::WHITE)
                .build()
                .unwrap();
            let mut set = AnimatedBarChart::new();
            set.set_style(style());
            set.set_config(config());
            set.set_orientation(BarOrientation::Horizontal);

            assert_same_debug(&built, &set);
            assert_same_debug(built.style(), set.style());
            assert_same_config(built.config(), set.config());
            assert_eq!(built.orientation(), set.orientation());
            assert_eq!(picture(&built, built.config()), picture(&set, set.config()));
        }

        const METHODS: &[Method<AnimatedBarChartBuilder<Rgb565>>] = &[
            ("frame_rate", "rate", |b| b.frame_rate(30)),
            ("orientation", "orientation", |b| {
                b.orientation(BarOrientation::Horizontal)
            }),
            ("colors", "colors", |b| b.colors(&COLORS)),
            ("bar_width", "width", |b| b.bar_width(BarWidth::Fixed(14))),
            ("spacing", "spacing", |b| b.spacing(7)),
            ("with_border", "border", |b| b.with_border(border())),
            ("stacked", "stacked", |b| b.stacked(true)),
            ("with_title", "title", |b| b.with_title("bar")),
            ("background_color", "background", |b| {
                b.background_color(Rgb565::WHITE)
            }),
        ];

        #[test]
        fn builder_methods_are_kept_and_commute() {
            check_methods(
                AnimatedBarChartBuilder::new,
                |b| b.build().unwrap(),
                METHODS,
                &["frame_rate"],
                &[],
            );
        }

        #[test]
        #[ignore = "known: AnimatedBarChartBuilder::frame_rate is discarded by build()"]
        fn frame_rate_is_kept() {
            let at = |fps| {
                let chart = AnimatedBarChart::<Rgb565>::builder()
                    .frame_rate(fps)
                    .build()
                    .unwrap();
                format!("{chart:?}")
            };
            assert_ne!(at(30), at(60));
        }
    }
}

// ---------------------------------------------------------------- pie

#[cfg(feature = "pie")]
mod pie {
    use super::*;
    use embedded_charts::chart::{LabelStyle, PieChart, PieChartBuilder, PieChartStyle};
    use embedded_charts::style::{BorderStyle, LineStyle};

    const COLORS: [Rgb565; 3] = [Rgb565::GREEN, Rgb565::MAGENTA, Rgb565::CYAN];
    const CENTER: Point = Point::new(70, 55);

    fn border() -> BorderStyle<Rgb565> {
        BorderStyle::new(LineStyle::solid(Rgb565::BLACK).width(2))
    }

    fn labels() -> LabelStyle {
        LabelStyle {
            visible: true,
            show_percentage: false,
            show_values: true,
            offset: 4,
        }
    }

    // The pie builder has no `margins`.
    fn config() -> ChartConfig<Rgb565> {
        ChartConfig {
            title: title("pie"),
            background_color: Some(Rgb565::WHITE),
            ..Default::default()
        }
    }

    #[test]
    fn builder_and_setters_agree() {
        let built = PieChart::builder()
            .center(CENTER)
            .radius(35)
            .colors(&COLORS)
            .start_angle(30.0)
            .donut(12)
            .with_border(border())
            .labels(labels())
            .with_title("pie")
            .background_color(Rgb565::WHITE)
            .build()
            .unwrap();
        let mut set = PieChart::new(Point::zero(), 1);
        set.set_style(PieChartStyle {
            colors: COLORS.iter().copied().collect(),
            start_angle: 30.0,
            donut_inner_radius: Some(12),
            border: Some(border()),
            labels: labels(),
            ..Default::default()
        });
        set.set_config(config());
        set.set_center(CENTER);
        set.set_radius(35);

        assert_same_debug(&built, &set);
        assert_same_config(built.config(), set.config());
        assert_same_debug(built.style(), set.style());
        assert_eq!(built.center(), set.center());
        assert_eq!(built.radius(), set.radius());
        assert_eq!(picture(&built, built.config()), picture(&set, set.config()));
    }

    #[test]
    fn defaults_agree() {
        // The builder's default centre and radius, which `new` takes.
        let built = PieChart::<Rgb565>::builder().build().unwrap();
        let set = PieChart::<Rgb565>::new(Point::new(50, 50), 40);
        assert_same_debug(&built, &set);
        assert_eq!(picture(&built, built.config()), picture(&set, set.config()));
    }

    #[cfg(feature = "anti-aliasing")]
    #[test]
    fn anti_alias_agrees() {
        use embedded_charts::render::aa::AntiAlias;
        let built = PieChart::builder()
            .anti_alias(Rgb565::WHITE)
            .build()
            .unwrap();
        let mut set = PieChart::new(Point::new(50, 50), 40);
        set.set_style(PieChartStyle {
            anti_alias: Some(AntiAlias::over(Rgb565::WHITE)),
            ..Default::default()
        });
        assert!(built.style().anti_alias.is_some());
        assert_same_debug(&built, &set);
        assert_eq!(picture(&built, built.config()), picture(&set, set.config()));
    }

    const METHODS: &[Method<PieChartBuilder<Rgb565>>] = &[
        ("center", "center", |b| b.center(CENTER)),
        ("radius", "radius", |b| b.radius(35)),
        ("colors", "colors", |b| b.colors(&COLORS)),
        ("start_angle", "angle", |b| b.start_angle(30.0)),
        ("donut", "donut", |b| b.donut(12)),
        ("donut_percentage", "donut", |b| b.donut_percentage(40)),
        ("balanced_donut", "donut", |b| b.balanced_donut()),
        ("thin_donut", "donut", |b| b.thin_donut()),
        ("thick_donut", "donut", |b| b.thick_donut()),
        ("with_border", "border", |b| b.with_border(border())),
        ("labels", "labels", |b| b.labels(labels())),
        ("with_title", "title", |b| b.with_title("pie")),
        ("background_color", "background", |b| {
            b.background_color(Rgb565::WHITE)
        }),
        #[cfg(feature = "anti-aliasing")]
        ("anti_alias", "anti_alias", |b| b.anti_alias(Rgb565::WHITE)),
    ];

    #[test]
    fn builder_methods_are_kept_and_commute() {
        check_methods(
            PieChartBuilder::new,
            |b| b.build().unwrap(),
            METHODS,
            &[],
            &[
                ("radius", "donut_percentage"),
                ("radius", "balanced_donut"),
                ("radius", "thin_donut"),
                ("radius", "thick_donut"),
            ],
        );
    }

    fn donut_and_radius_commute(donut: fn(PieChartBuilder<Rgb565>) -> PieChartBuilder<Rgb565>) {
        let first = donut(PieChart::builder()).radius(100).build().unwrap();
        let last = donut(PieChart::builder().radius(100)).build().unwrap();
        assert_eq!(
            first.style().donut_inner_radius,
            last.style().donut_inner_radius
        );
    }

    #[test]
    #[ignore = "known: donut_percentage uses the radius set before it"]
    fn donut_percentage_commutes_with_radius() {
        donut_and_radius_commute(|b| b.donut_percentage(40));
    }

    #[test]
    #[ignore = "known: balanced_donut uses the radius set before it"]
    fn balanced_donut_commutes_with_radius() {
        donut_and_radius_commute(|b| b.balanced_donut());
    }

    #[test]
    #[ignore = "known: thin_donut uses the radius set before it"]
    fn thin_donut_commutes_with_radius() {
        donut_and_radius_commute(|b| b.thin_donut());
    }

    #[test]
    #[ignore = "known: thick_donut uses the radius set before it"]
    fn thick_donut_commutes_with_radius() {
        donut_and_radius_commute(|b| b.thick_donut());
    }

    #[test]
    #[ignore = "known: PieChartBuilder::with_title drops a title over 64 bytes"]
    fn long_title_is_kept() {
        let built = PieChart::<Rgb565>::builder()
            .with_title(LONG_TITLE)
            .build()
            .unwrap();
        assert_title_kept(built.config().title.as_deref());
    }
}

// ---------------------------------------------------------------- scatter

#[cfg(feature = "scatter")]
mod scatter {
    use super::*;
    use embedded_charts::chart::{
        AxisChart, BorderStyle, CollisionSettings, CollisionStrategy, ColorMapping,
        ColorMappingStrategy, ConnectionStyle, LinePattern, PointShape, PointStyle, ScatterChart,
        ScatterChartBuilder, ScatterChartStyle, SizeMapping, SizeScaling,
    };

    fn border() -> BorderStyle<Rgb565> {
        BorderStyle {
            color: Rgb565::BLACK,
            width: 2,
        }
    }

    fn size_mapping() -> SizeMapping {
        SizeMapping {
            min_size: 5,
            max_size: 13,
            scaling: SizeScaling::SquareRoot,
        }
    }

    fn color_mapping() -> ColorMapping<Rgb565> {
        ColorMapping {
            colors: [Rgb565::GREEN, Rgb565::MAGENTA].into_iter().collect(),
            strategy: ColorMappingStrategy::IndexBased,
        }
    }

    fn collisions() -> CollisionSettings {
        CollisionSettings {
            enabled: true,
            min_distance: 3,
            strategy: CollisionStrategy::Offset,
        }
    }

    fn connections() -> ConnectionStyle<Rgb565> {
        ConnectionStyle {
            color: Rgb565::CYAN,
            width: 2,
            pattern: LinePattern::Dashed,
        }
    }

    #[test]
    fn builder_and_setters_agree() {
        let built = ScatterChart::builder()
            .point_shape(PointShape::Square)
            .point_size(9)
            .point_color(Rgb565::YELLOW)
            .point_border(border())
            .with_size_mapping(size_mapping())
            .with_color_mapping(color_mapping())
            .with_collision_detection(collisions())
            .with_connections(connections())
            .with_title("scatter")
            .background_color(Rgb565::WHITE)
            .margins(margins())
            .with_grid(grid())
            .with_x_axis(x_axis())
            .with_y_axis(y_axis())
            .build()
            .unwrap();
        let mut set = ScatterChart::new();
        set.set_style(ScatterChartStyle {
            point_style: PointStyle {
                shape: PointShape::Square,
                size: 9,
                color: Rgb565::YELLOW,
                border: Some(border()),
                ..Default::default()
            },
            size_mapping: Some(size_mapping()),
            color_mapping: Some(color_mapping()),
            collision_detection: collisions(),
            show_connections: true,
            connection_style: Some(connections()),
            ..Default::default()
        });
        set.set_config(ChartConfig {
            title: title("scatter"),
            background_color: Some(Rgb565::WHITE),
            margins: margins(),
            ..Default::default()
        });
        set.set_grid(Some(grid()));
        set.set_x_axis(x_axis());
        set.set_y_axis(y_axis());

        assert_same_debug(&built, &set);
        assert_same_config(built.config(), set.config());
        assert_same_debug(built.style(), set.style());
        assert!(built.grid().is_some() && set.grid().is_some());
        assert!(built.x_axis().is_ok() && set.x_axis().is_ok());
        assert!(built.y_axis().is_ok() && set.y_axis().is_ok());
        assert_eq!(picture(&built, built.config()), picture(&set, set.config()));
    }

    #[test]
    fn defaults_agree() {
        let built = ScatterChart::<Rgb565>::builder().build().unwrap();
        let set = ScatterChart::<Rgb565>::new();
        assert_same_debug(&built, &set);
        assert_eq!(picture(&built, built.config()), picture(&set, set.config()));
    }

    #[cfg(feature = "anti-aliasing")]
    #[test]
    fn anti_alias_agrees() {
        use embedded_charts::render::aa::AntiAlias;
        let built = ScatterChart::builder()
            .anti_alias(Rgb565::WHITE)
            .build()
            .unwrap();
        let mut set = ScatterChart::new();
        set.set_style(ScatterChartStyle {
            anti_alias: Some(AntiAlias::over(Rgb565::WHITE)),
            ..Default::default()
        });
        assert!(built.style().anti_alias.is_some());
        assert_same_debug(&built, &set);
        assert_eq!(picture(&built, built.config()), picture(&set, set.config()));
    }

    const METHODS: &[Method<ScatterChartBuilder<Rgb565>>] = &[
        ("point_shape", "shape", |b| {
            b.point_shape(PointShape::Square)
        }),
        ("point_size", "size", |b| b.point_size(9)),
        ("point_color", "color", |b| b.point_color(Rgb565::YELLOW)),
        ("point_border", "border", |b| b.point_border(border())),
        ("with_size_mapping", "size_mapping", |b| {
            b.with_size_mapping(size_mapping())
        }),
        ("with_color_mapping", "color_mapping", |b| {
            b.with_color_mapping(color_mapping())
        }),
        ("with_collision_detection", "collisions", |b| {
            b.with_collision_detection(collisions())
        }),
        ("with_connections", "connections", |b| {
            b.with_connections(connections())
        }),
        ("with_title", "title", |b| b.with_title("scatter")),
        ("background_color", "background", |b| {
            b.background_color(Rgb565::WHITE)
        }),
        ("margins", "margins", |b| b.margins(margins())),
        ("with_grid", "grid", |b| b.with_grid(grid())),
        ("with_x_axis", "x", |b| b.with_x_axis(x_axis())),
        ("with_y_axis", "y", |b| b.with_y_axis(y_axis())),
        #[cfg(feature = "anti-aliasing")]
        ("anti_alias", "anti_alias", |b| b.anti_alias(Rgb565::WHITE)),
    ];

    #[test]
    fn builder_methods_are_kept_and_commute() {
        check_methods(
            ScatterChartBuilder::new,
            |b| b.build().unwrap(),
            METHODS,
            &[],
            &[],
        );
    }

    #[test]
    #[ignore = "known: ScatterChartBuilder::with_title stores an empty title for one over 64 bytes"]
    fn long_title_is_kept() {
        let built = ScatterChart::<Rgb565>::builder()
            .with_title(LONG_TITLE)
            .build()
            .unwrap();
        assert_title_kept(built.config().title.as_deref());
    }
}

// ---------------------------------------------------------------- curve

#[cfg(feature = "line")]
mod curve {
    use super::*;
    use embedded_charts::chart::{
        AxisChart, CurveChart, CurveChartBuilder, LineChartStyle, MarkerStyle,
    };
    use embedded_charts::math::interpolation::{InterpolationConfig, InterpolationType};

    fn interpolation() -> InterpolationConfig {
        InterpolationConfig::new(InterpolationType::CatmullRom)
            .with_subdivisions(6)
            .with_tension(0.25)
            .with_closed(true)
    }

    #[test]
    fn builder_and_setters_agree() {
        // The curve builder has no `smooth` or `smooth_subdivisions`.
        let style = LineChartStyle {
            smooth_subdivisions: 8,
            ..line::style(false)
        };
        let built = CurveChart::builder()
            .interpolation_type(InterpolationType::CatmullRom)
            .subdivisions(6)
            .tension(0.25)
            .closed(true)
            .line_color(style.line_color)
            .line_width(style.line_width)
            .fill_area(style.fill_color.unwrap())
            .with_markers(style.markers.unwrap())
            .with_title("line")
            .background_color(Rgb565::WHITE)
            .margins(margins())
            .with_grid(grid())
            .with_x_axis(x_axis())
            .with_y_axis(y_axis())
            .build()
            .unwrap();
        let mut set = CurveChart::new();
        set.set_interpolation_config(interpolation());
        set.set_style(style);
        set.set_config(line::config());
        set.set_grid(Some(grid()));
        set.base_chart_mut().set_x_axis(x_axis());
        set.base_chart_mut().set_y_axis(y_axis());

        assert_same_debug(&built, &set);
        assert_same_debug(built.interpolation_config(), set.interpolation_config());
        assert_same_debug(built.style(), set.style());
        assert_same_config(built.config(), set.config());
        assert!(built.grid().is_some() && set.grid().is_some());
        assert!(built.base_chart().x_axis().is_ok());
        assert!(built.base_chart().y_axis().is_ok());
        assert_eq!(picture(&built, built.config()), picture(&set, set.config()));
    }

    #[test]
    fn defaults_agree() {
        let built = CurveChart::<Rgb565>::builder().build().unwrap();
        let set = CurveChart::<Rgb565>::new();
        assert_same_debug(&built, &set);
        assert_eq!(picture(&built, built.config()), picture(&set, set.config()));
    }

    const METHODS: &[Method<CurveChartBuilder<Rgb565>>] = &[
        ("interpolation_type", "type", |b| {
            b.interpolation_type(InterpolationType::Linear)
        }),
        ("subdivisions", "subdivisions", |b| b.subdivisions(6)),
        ("tension", "tension", |b| b.tension(0.25)),
        ("closed", "closed", |b| b.closed(true)),
        ("line_color", "color", |b| b.line_color(Rgb565::GREEN)),
        ("line_width", "width", |b| b.line_width(3)),
        ("fill_area", "fill", |b| b.fill_area(Rgb565::CSS_GRAY)),
        ("with_markers", "markers", |b| {
            b.with_markers(MarkerStyle::default())
        }),
        ("with_title", "title", |b| b.with_title("curve")),
        ("background_color", "background", |b| {
            b.background_color(Rgb565::WHITE)
        }),
        ("margins", "margins", |b| b.margins(margins())),
        ("with_grid", "grid", |b| b.with_grid(grid())),
        ("with_x_axis", "x", |b| b.with_x_axis(x_axis())),
        ("with_y_axis", "y", |b| b.with_y_axis(y_axis())),
    ];

    #[test]
    fn builder_methods_are_kept_and_commute() {
        check_methods(
            CurveChartBuilder::new,
            |b| b.build().unwrap(),
            METHODS,
            &[],
            &[],
        );
    }

    #[test]
    #[ignore = "known: CurveChartBuilder::subdivisions clamps to 2..=32, the setter does not"]
    fn subdivisions_is_the_value_set() {
        let built = CurveChart::<Rgb565>::builder()
            .subdivisions(40)
            .build()
            .unwrap();
        assert_eq!(built.interpolation_config().subdivisions, 40);
    }

    #[test]
    #[ignore = "known: CurveChartBuilder::line_width clamps to 1..=10, set_style does not"]
    fn line_width_is_the_value_set() {
        let built = CurveChart::<Rgb565>::builder()
            .line_width(20)
            .build()
            .unwrap();
        assert_eq!(built.style().line_width, 20);
    }

    #[test]
    #[ignore = "known: CurveChartBuilder::with_title drops a title over 64 bytes"]
    fn long_title_is_kept() {
        let built = CurveChart::<Rgb565>::builder()
            .with_title(LONG_TITLE)
            .build()
            .unwrap();
        assert_title_kept(built.config().title.as_deref());
    }
}

// ---------------------------------------------------------------- stacked

#[cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]
mod stacked {
    use super::*;
    use embedded_charts::chart::{
        AnimatedStackedBarChart, AnimatedStackedBarChartBuilder, AnimatedStackedLineChart,
        AnimatedStackedLineChartBuilder, StackedBarWidth, StackedData,
    };

    fn data() -> StackedData<Point2D, 256> {
        let mut data = StackedData::new();
        data.add_layer(series(), "a", Rgb565::GREEN).unwrap();
        data.add_layer(series(), "b", Rgb565::MAGENTA).unwrap();
        data
    }

    fn stacked_picture<T>(chart: &T) -> Picture
    where
        T: Chart<Rgb565, Data = StackedData<Point2D, 256>, Config = ChartConfig<Rgb565>>,
    {
        let data = data();
        let writes = record(|t| {
            chart
                .draw(&data, &ChartConfig::default(), viewport(), t)
                .unwrap()
        });
        assert!(!writes.is_empty(), "nothing drawn");
        writes
    }

    // The stacked charts have no `set_config`, so title, background and
    // margins exist only on the builder.

    #[test]
    fn bar_builder_and_setters_agree() {
        for width in [StackedBarWidth::Fixed(11), StackedBarWidth::Percentage(0.1)] {
            let built = AnimatedStackedBarChart::<Rgb565>::builder()
                .bar_width(width)
                .spacing(9)
                .frame_rate(30)
                .build()
                .unwrap();
            let mut set = AnimatedStackedBarChart::<Rgb565>::new();
            set.set_bar_width(width);
            set.set_spacing(9);
            set.set_frame_rate(30);
            assert_same_debug(&built, &set);
            assert_eq!(stacked_picture(&built), stacked_picture(&set));
        }
    }

    #[test]
    fn line_builder_and_setters_agree() {
        let built = AnimatedStackedLineChart::<Rgb565>::builder()
            .smooth_lines(true)
            .line_width(4)
            .frame_rate(30)
            .build()
            .unwrap();
        let mut set = AnimatedStackedLineChart::<Rgb565>::new();
        set.set_smooth_lines(true);
        set.set_line_width(4);
        set.set_frame_rate(30);
        assert_same_debug(&built, &set);
        assert_eq!(built.frame_rate(), set.frame_rate());
        assert_eq!(stacked_picture(&built), stacked_picture(&set));
    }

    #[test]
    fn defaults_agree() {
        let built = AnimatedStackedBarChart::<Rgb565>::builder()
            .build()
            .unwrap();
        let set = AnimatedStackedBarChart::<Rgb565>::new();
        assert_same_debug(&built, &set);
        assert_eq!(stacked_picture(&built), stacked_picture(&set));

        let built = AnimatedStackedLineChart::<Rgb565>::builder()
            .build()
            .unwrap();
        let set = AnimatedStackedLineChart::<Rgb565>::new();
        assert_same_debug(&built, &set);
        assert_eq!(stacked_picture(&built), stacked_picture(&set));
    }

    const BAR_METHODS: &[Method<AnimatedStackedBarChartBuilder<Rgb565>>] = &[
        ("bar_width", "width", |b| {
            b.bar_width(StackedBarWidth::Fixed(11))
        }),
        ("spacing", "spacing", |b| b.spacing(9)),
        ("frame_rate", "rate", |b| b.frame_rate(30)),
        ("with_title", "title", |b| b.with_title("stacked")),
        ("background_color", "background", |b| {
            b.background_color(Rgb565::WHITE)
        }),
        ("margins", "margins", |b| b.margins(margins())),
    ];

    const LINE_METHODS: &[Method<AnimatedStackedLineChartBuilder<Rgb565>>] = &[
        ("smooth_lines", "smooth", |b| b.smooth_lines(true)),
        ("line_width", "width", |b| b.line_width(4)),
        ("frame_rate", "rate", |b| b.frame_rate(30)),
        ("with_title", "title", |b| b.with_title("stacked")),
        ("background_color", "background", |b| {
            b.background_color(Rgb565::WHITE)
        }),
        ("margins", "margins", |b| b.margins(margins())),
    ];

    #[test]
    fn builder_methods_are_stored_and_commute() {
        check_methods(
            AnimatedStackedBarChartBuilder::new,
            |b| b.build().unwrap(),
            BAR_METHODS,
            &[],
            &[],
        );
        check_methods(
            AnimatedStackedLineChartBuilder::new,
            |b| b.build().unwrap(),
            LINE_METHODS,
            &[],
            &[],
        );
    }

    // Title, background and margins are stored, but there is no getter and
    // `draw` uses only the configuration passed to it.

    fn bar_method_is_visible(method: &str) {
        let (_, _, set) = BAR_METHODS.iter().find(|m| m.0 == method).unwrap();
        let built = set(AnimatedStackedBarChart::builder()).build().unwrap();
        assert_ne!(
            stacked_picture(&built),
            stacked_picture(&AnimatedStackedBarChart::new())
        );
    }

    fn line_method_is_visible(method: &str) {
        let (_, _, set) = LINE_METHODS.iter().find(|m| m.0 == method).unwrap();
        let built = set(AnimatedStackedLineChart::builder()).build().unwrap();
        assert_ne!(
            stacked_picture(&built),
            stacked_picture(&AnimatedStackedLineChart::new())
        );
    }

    #[test]
    #[ignore = "known: AnimatedStackedBarChartBuilder::background_color is never drawn or readable"]
    fn bar_background_is_visible() {
        bar_method_is_visible("background_color");
    }

    #[test]
    #[ignore = "known: AnimatedStackedBarChartBuilder::margins is never used or readable"]
    fn bar_margins_are_visible() {
        bar_method_is_visible("margins");
    }

    #[test]
    #[ignore = "known: AnimatedStackedBarChartBuilder::with_title is never used or readable"]
    fn bar_title_is_visible() {
        bar_method_is_visible("with_title");
    }

    #[test]
    #[ignore = "known: AnimatedStackedLineChartBuilder::background_color is never drawn or readable"]
    fn line_background_is_visible() {
        line_method_is_visible("background_color");
    }

    #[test]
    #[ignore = "known: AnimatedStackedLineChartBuilder::margins is never used or readable"]
    fn line_margins_are_visible() {
        line_method_is_visible("margins");
    }

    #[test]
    #[ignore = "known: AnimatedStackedLineChartBuilder::with_title is never used or readable"]
    fn line_title_is_visible() {
        line_method_is_visible("with_title");
    }
}

// ---------------------------------------------------------------- gauge

#[cfg(feature = "gauge")]
mod gauge {
    use super::*;
    use embedded_charts::chart::{GaugeChart, GaugeChartBuilder, GaugeType, NeedleShape};

    // `GaugeChart` has no setters: only `new()` can be compared.

    fn gauge_picture(chart: &GaugeChart<Rgb565>) -> Picture {
        let mut value = StaticDataSeries::<Point2D, 1>::new();
        value.push(Point2D::new(0.0, 65.0)).unwrap();
        let writes = record(|t| chart.draw(&value, chart.config(), viewport(), t).unwrap());
        assert!(!writes.is_empty(), "nothing drawn");
        writes
    }

    #[test]
    fn defaults_agree() {
        let built = GaugeChart::<Rgb565>::builder().build().unwrap();
        let set = GaugeChart::<Rgb565>::new();
        assert_same_debug(&built, &set);
        assert_eq!(gauge_picture(&built), gauge_picture(&set));
    }

    #[test]
    fn builder_values_are_readable() {
        let chart = GaugeChart::<Rgb565>::builder()
            .gauge_type(GaugeType::ThreeQuarter)
            .value_range(10.0, 90.0)
            .radius(50)
            .needle_style(NeedleShape::Line, Rgb565::CYAN, 0.5, 3)
            .add_threshold_zone(20.0, 40.0, Rgb565::MAGENTA)
            .with_title("gauge")
            .build()
            .unwrap();
        assert_eq!(chart.gauge_type(), GaugeType::ThreeQuarter);
        assert_eq!(chart.value_range().min, 10.0);
        assert_eq!(chart.value_range().max, 90.0);
        assert_eq!(chart.style().arc_style.radius, 50);
        let needle = chart.style().needle_style;
        assert_eq!(needle.shape, NeedleShape::Line);
        assert_eq!(needle.color, Rgb565::CYAN);
        assert_eq!(needle.length, 0.5);
        assert_eq!(needle.width, 3);
        let zone = chart.style().threshold_zones.last().unwrap();
        assert_eq!(
            (zone.start, zone.end, zone.color),
            (20.0, 40.0, Rgb565::MAGENTA)
        );
        assert_eq!(chart.config().title.as_deref(), Some("gauge"));
    }

    const METHODS: &[Method<GaugeChartBuilder<Rgb565>>] = &[
        ("gauge_type", "type", |b| {
            b.gauge_type(GaugeType::ThreeQuarter)
        }),
        ("value_range", "range", |b| b.value_range(10.0, 90.0)),
        ("radius", "radius", |b| b.radius(50)),
        ("needle_style", "needle", |b| {
            b.needle_style(NeedleShape::Line, Rgb565::CYAN, 0.5, 3)
        }),
        ("add_threshold_zone", "zones", |b| {
            b.add_threshold_zone(20.0, 40.0, Rgb565::MAGENTA)
        }),
        ("with_title", "title", |b| b.with_title("gauge")),
    ];

    #[test]
    fn builder_methods_are_kept_and_commute() {
        // `build` exists as an inherent method and as `ChartBuilder::build`.
        check_methods(
            GaugeChartBuilder::new,
            |b| b.build().unwrap(),
            METHODS,
            &[],
            &[],
        );
        check_methods(
            GaugeChartBuilder::new,
            |b| ChartBuilder::build(b).unwrap(),
            METHODS,
            &[],
            &[],
        );
    }

    #[test]
    #[ignore = "known: add_threshold_zone drops zones after the fifth (three default zones fill the eight)"]
    fn sixth_threshold_zone_is_kept() {
        let mut builder = GaugeChart::<Rgb565>::builder();
        for i in 0..6 {
            let start = 10.0 * i as f32;
            builder = builder.add_threshold_zone(start, start + 5.0, Rgb565::CYAN);
        }
        let chart = builder.build().unwrap();
        assert_eq!(chart.style().threshold_zones.last().unwrap().start, 50.0);
    }

    #[test]
    #[ignore = "known: GaugeChartBuilder::with_title drops a title over 64 bytes"]
    fn long_title_is_kept() {
        let built = GaugeChart::<Rgb565>::builder()
            .with_title(LONG_TITLE)
            .build()
            .unwrap();
        assert_title_kept(built.config().title.as_deref());
    }
}

// ---------------------------------------------------------------- heatmap

#[cfg(feature = "heatmap")]
mod heatmap {
    use super::*;
    use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapChartBuilder, HeatmapData};

    // `HeatmapChart` has no setters and no `new()`.

    fn ramp() -> ColorRamp<Rgb565, 8> {
        ColorRamp::from_colors(&[Rgb565::GREEN, Rgb565::MAGENTA]).unwrap()
    }

    fn other_ramp() -> ColorRamp<Rgb565, 8> {
        ColorRamp::from_colors(&[Rgb565::CYAN, Rgb565::YELLOW]).unwrap()
    }

    #[test]
    fn builder_values_are_readable() {
        let chart = HeatmapChart::<Rgb565>::builder()
            .ramp(other_ramp())
            .value_range(1.0, 5.0)
            .cell_gap(3)
            .cell_border(Rgb565::BLACK, 2)
            .background(Rgb565::WHITE)
            .margins(margins())
            .build()
            .unwrap();
        assert_eq!(chart.ramp().stops(), other_ramp().stops());
        assert_eq!(chart.value_range(), Some((1.0, 5.0)));
        assert_eq!(chart.style().cell_gap, 3);
        assert_eq!(chart.style().border, Some((Rgb565::BLACK, 2)));
        assert_eq!(chart.style().background, Some(Rgb565::WHITE));
        assert_eq!(chart.style().margins, margins());

        let mut data = HeatmapData::<3, 2>::new();
        data.set(1, 1, 4.0).unwrap();
        let writes = record(|t| chart.draw(&data, viewport(), t).unwrap());
        assert!(writes.iter().any(|w| w.2 == Rgb565::BLACK));
        assert!(writes.iter().any(|w| w.2 == Rgb565::WHITE));
    }

    const METHODS: &[Method<HeatmapChartBuilder<Rgb565, 8>>] = &[
        ("ramp", "ramp", |b| b.ramp(other_ramp())),
        ("value_range", "range", |b| b.value_range(1.0, 5.0)),
        ("cell_gap", "gap", |b| b.cell_gap(3)),
        ("cell_border", "border", |b| b.cell_border(Rgb565::BLACK, 2)),
        ("background", "background", |b| b.background(Rgb565::WHITE)),
        ("margins", "margins", |b| b.margins(margins())),
    ];

    #[test]
    fn builder_methods_are_kept_and_commute() {
        check_methods(
            || HeatmapChartBuilder::new().ramp(ramp()),
            |b| b.build().unwrap(),
            METHODS,
            &[],
            &[],
        );
    }
}

// ---------------------------------------------------------------- box plot

#[cfg(feature = "box-plot")]
mod box_plot {
    use super::*;
    use embedded_charts::chart::{
        BoxPlotChart, BoxPlotChartBuilder, BoxPlotData, BoxPlotStats, BoxWidth,
    };

    // `BoxPlotChart` has no setters and no getter for margins or background.

    fn box_picture(chart: &BoxPlotChart<Rgb565>) -> Picture {
        let mut data = BoxPlotData::<4>::new();
        data.push(BoxPlotStats::new(1.0, 2.0, 3.0, 4.0, 5.0).unwrap())
            .unwrap();
        data.push(BoxPlotStats::new(2.0, 3.0, 5.0, 6.0, 9.0).unwrap())
            .unwrap();
        let writes = record(|t| chart.draw(&data, viewport(), t).unwrap());
        assert!(!writes.is_empty(), "nothing drawn");
        writes
    }

    #[test]
    fn defaults_agree() {
        let built = BoxPlotChart::<Rgb565>::builder().build().unwrap();
        let set = BoxPlotChart::<Rgb565>::new();
        assert_same_debug(&built, &set);
        assert_eq!(box_picture(&built), box_picture(&set));
    }

    const METHODS: &[Method<BoxPlotChartBuilder<Rgb565>>] = &[
        ("box_color", "box", |b| b.box_color(Rgb565::CYAN)),
        ("median_color", "median", |b| b.median_color(Rgb565::YELLOW)),
        ("whisker_color", "whisker", |b| {
            b.whisker_color(Rgb565::MAGENTA)
        }),
        ("box_width_px", "width", |b| b.box_width_px(9)),
        ("box_width_fraction", "width", |b| b.box_width_fraction(0.3)),
        ("cap_width", "cap", |b| b.cap_width(11)),
        ("spacing", "spacing", |b| b.spacing(70)),
        ("value_range", "range", |b| b.value_range(0.0, 20.0)),
        ("margins", "margins", |b| b.margins(margins())),
        ("background_color", "background", |b| {
            b.background_color(Rgb565::WHITE)
        }),
    ];

    #[test]
    fn builder_values_are_readable_or_drawn() {
        let chart = BoxPlotChart::<Rgb565>::builder()
            .box_color(Rgb565::CYAN)
            .median_color(Rgb565::YELLOW)
            .whisker_color(Rgb565::MAGENTA)
            .box_width_px(9)
            .cap_width(11)
            .spacing(70)
            .value_range(0.0, 20.0)
            .build()
            .unwrap();
        let style = chart.style();
        assert_eq!(style.box_color, Rgb565::CYAN);
        assert_eq!(style.median_color, Rgb565::YELLOW);
        assert_eq!(style.whisker_color, Rgb565::MAGENTA);
        assert_eq!(style.box_width, BoxWidth::Fixed(9));
        assert_eq!(style.cap_width, 11);
        assert_eq!(style.spacing, 70);
        assert_eq!(chart.value_range(), Some((0.0, 20.0)));
        for name in METHODS.iter().map(|m| m.0) {
            let (_, _, set) = METHODS.iter().find(|m| m.0 == name).unwrap();
            let changed = set(BoxPlotChart::builder()).build().unwrap();
            // A spacing that does not narrow the boxes changes no pixel.
            if name != "spacing" {
                assert_ne!(
                    box_picture(&changed),
                    box_picture(&BoxPlotChart::new()),
                    "{name} is not drawn"
                );
            }
        }
    }

    #[test]
    fn builder_methods_are_kept_and_commute() {
        check_methods(
            BoxPlotChartBuilder::new,
            |b| b.build().unwrap(),
            METHODS,
            &[],
            &[],
        );
    }
}

// ---------------------------------------------------------------- error bar

#[cfg(feature = "error-bars")]
mod error_bar {
    use super::*;
    use embedded_charts::chart::{
        ErrorBarData, ErrorBarRenderer, ErrorBarRendererBuilder, ErrorPoint, ErrorValue,
    };
    use embedded_charts::data::DataBounds;

    // `ErrorBarRenderer` has no setters and no getter for margins or bounds.

    fn bounds() -> DataBounds<f32, f32> {
        DataBounds {
            min_x: -2.0,
            max_x: 8.0,
            min_y: -5.0,
            max_y: 20.0,
        }
    }

    fn bar_picture(renderer: &ErrorBarRenderer<Rgb565>) -> Picture {
        let mut data = ErrorBarData::<4>::new();
        for (x, y) in [(1.0, 3.0), (4.0, 9.0)] {
            data.push(ErrorPoint::new(
                Point2D::new(x, y),
                ErrorValue::symmetric(2.0),
            ))
            .unwrap();
        }
        let writes = record(|t| renderer.draw(&data, viewport(), t).unwrap());
        assert!(!writes.is_empty(), "nothing drawn");
        writes
    }

    #[test]
    fn defaults_agree() {
        let built = ErrorBarRenderer::<Rgb565>::builder().build();
        let set = ErrorBarRenderer::<Rgb565>::new();
        assert_same_debug(&built, &set);
        assert_eq!(bar_picture(&built), bar_picture(&set));
    }

    const METHODS: &[Method<ErrorBarRendererBuilder<Rgb565>>] = &[
        ("color", "color", |b| b.color(Rgb565::CYAN)),
        ("line_width", "width", |b| b.line_width(3)),
        ("cap_width", "cap", |b| b.cap_width(11)),
        ("margins", "margins", |b| b.margins(margins())),
        ("bounds", "bounds", |b| b.bounds(bounds())),
    ];

    #[test]
    fn builder_values_are_readable_or_drawn() {
        let renderer = ErrorBarRenderer::<Rgb565>::builder()
            .color(Rgb565::CYAN)
            .line_width(3)
            .cap_width(11)
            .build();
        assert_eq!(renderer.style().color, Rgb565::CYAN);
        assert_eq!(renderer.style().line_width, 3);
        assert_eq!(renderer.style().cap_width, 11);
        for &(name, _, set) in METHODS {
            let changed = set(ErrorBarRenderer::builder()).build();
            assert_ne!(
                bar_picture(&changed),
                bar_picture(&ErrorBarRenderer::new()),
                "{name} is not drawn"
            );
        }
    }

    #[test]
    fn builder_methods_are_kept_and_commute() {
        check_methods(
            ErrorBarRendererBuilder::new,
            |b| b.build(),
            METHODS,
            &[],
            &[],
        );
    }
}

// ---------------------------------------------------------------- custom

#[cfg(feature = "custom")]
#[test]
fn custom_chart_builder_has_no_options() {
    use embedded_charts::chart::CustomChart;
    assert!(CustomChart::<Rgb565>::builder().build().is_ok());
}

// ---------------------------------------------------------------- grid builders

mod grid_builders {
    use super::*;
    use embedded_charts::grid::{
        CustomGrid, CustomGridBuilder, Grid, GridBuilder, GridSpacing, GridStyle, GridVisibility,
        LinearGridBuilder, MajorGridStyle, MinorGridStyle, TickBasedGridBuilder,
    };

    fn style() -> GridStyle<Rgb565> {
        GridStyle::minimal().with_opacity(0.25)
    }

    fn major() -> MajorGridStyle<Rgb565> {
        MajorGridStyle::default().with_color(Rgb565::CYAN)
    }

    fn minor() -> MinorGridStyle<Rgb565> {
        MinorGridStyle::default().with_color(Rgb565::MAGENTA)
    }

    const SYSTEM: &[Method<GridBuilder<Rgb565>>] = &[
        ("horizontal_linear", "h", |b| {
            b.horizontal_linear(GridSpacing::Pixels(11))
        }),
        ("horizontal_tick_based_f32", "h", |b| {
            b.horizontal_tick_based_f32()
        }),
        ("horizontal_tick_based_i32", "h", |b| {
            b.horizontal_tick_based_i32()
        }),
        ("horizontal_custom", "h", |b| b.horizontal_custom(&[7, 19])),
        ("vertical_linear", "v", |b| {
            b.vertical_linear(GridSpacing::Pixels(13))
        }),
        ("vertical_tick_based_f32", "v", |b| {
            b.vertical_tick_based_f32()
        }),
        ("vertical_tick_based_i32", "v", |b| {
            b.vertical_tick_based_i32()
        }),
        ("vertical_custom", "v", |b| b.vertical_custom(&[9, 23])),
        ("style", "style", |b| b.style(style())),
        ("professional", "style", |b| b.professional()),
        ("minimal", "style", |b| b.minimal()),
        ("dashed", "style", |b| b.dashed()),
        ("visibility", "visibility", |b| {
            b.visibility(GridVisibility::none())
        }),
        ("enabled", "enabled", |b| b.enabled(false)),
        ("opacity", "opacity", |b| b.opacity(0.5)),
        ("major_grid", "major", |b| b.major_grid(major())),
        ("minor_grid", "minor", |b| b.minor_grid(minor())),
    ];

    /// Methods that replace the whole style, and methods that set one part.
    const WHOLE: [&str; 4] = ["style", "professional", "minimal", "dashed"];
    const PARTS: [&str; 4] = ["visibility", "opacity", "major_grid", "minor_grid"];

    #[test]
    fn system_methods_are_kept_and_commute() {
        let known: Vec<_> = WHOLE
            .iter()
            .flat_map(|&w| PARTS.iter().map(move |&p| (w, p)))
            .collect();
        check_methods(GridBuilder::new, |b| b.build(), SYSTEM, &[], &known);
    }

    fn method(name: &str) -> fn(GridBuilder<Rgb565>) -> GridBuilder<Rgb565> {
        SYSTEM.iter().find(|m| m.0 == name).unwrap().2
    }

    fn whole_keeps_parts(whole: &str) {
        for part in PARTS {
            let (whole, part_set) = (method(whole), method(part));
            let first = part_set(whole(GridBuilder::new())).build();
            let last = whole(part_set(GridBuilder::new())).build();
            assert_eq!(
                format!("{first:?}"),
                format!("{last:?}"),
                "order with {part}"
            );
        }
    }

    #[test]
    #[ignore = "known: GridBuilder::style discards visibility/opacity/major_grid/minor_grid set before it"]
    fn style_commutes_with_parts() {
        whole_keeps_parts("style");
    }

    #[test]
    #[ignore = "known: GridBuilder::professional discards the style parts set before it"]
    fn professional_commutes_with_parts() {
        whole_keeps_parts("professional");
    }

    #[test]
    #[ignore = "known: GridBuilder::minimal discards the style parts set before it"]
    fn minimal_commutes_with_parts() {
        whole_keeps_parts("minimal");
    }

    #[test]
    #[ignore = "known: GridBuilder::dashed discards the style parts set before it"]
    fn dashed_commutes_with_parts() {
        whole_keeps_parts("dashed");
    }

    #[test]
    fn system_values_are_readable() {
        let grid = GridBuilder::<Rgb565>::new()
            .horizontal_linear(GridSpacing::Pixels(11))
            .vertical_linear(GridSpacing::Pixels(13))
            .enabled(false)
            .opacity(0.5)
            .visibility(GridVisibility::none())
            .major_grid(major())
            .minor_grid(minor())
            .build();
        assert!(grid.horizontal_grid().is_some() && grid.vertical_grid().is_some());
        assert!(!grid.is_enabled());
        assert_eq!(grid.style().opacity, 0.5);
        assert!(!grid.style().visibility.any_visible());
        assert_same_debug(&grid.style().major, &major());
        assert_same_debug(&grid.style().minor, &minor());
    }

    const LINEAR: &[Method<LinearGridBuilder<Rgb565>>] = &[
        ("spacing", "spacing", |b| b.spacing(GridSpacing::Pixels(7))),
        ("spacing_pixels", "spacing", |b| b.spacing_pixels(9)),
        ("spacing_data_units", "spacing", |b| {
            b.spacing_data_units(2.5)
        }),
        ("style", "style", |b| b.style(style())),
        ("visible", "visible", |b| b.visible(false)),
    ];

    #[test]
    fn linear_methods_are_kept_and_commute() {
        check_methods(
            LinearGridBuilder::horizontal,
            |b| b.build(),
            LINEAR,
            &[],
            &[],
        );
        // `spacing_auto` restores the default, so it is checked on its own.
        let auto = LinearGridBuilder::<Rgb565>::vertical()
            .spacing_pixels(9)
            .spacing_auto()
            .build();
        assert_same_debug(&auto, &LinearGridBuilder::vertical().build());

        let grid = LinearGridBuilder::<Rgb565>::vertical()
            .spacing_pixels(9)
            .style(style())
            .visible(false)
            .build();
        assert_eq!(grid.spacing(), 9.0);
        assert!(!grid.is_visible());
        assert_same_debug(grid.style(), &style());
    }

    const TICK: &[Method<TickBasedGridBuilder<f32, Rgb565>>] = &[
        ("style", "style", |b| b.style(style())),
        ("visible", "visible", |b| b.visible(false)),
        ("major_ticks_only", "major", |b| b.major_ticks_only(true)),
    ];

    #[test]
    fn tick_based_methods_are_kept_and_commute() {
        check_methods(
            TickBasedGridBuilder::horizontal,
            |b| b.build(),
            TICK,
            &["visible"],
            &[],
        );
        let grid = TickBasedGridBuilder::<f32, Rgb565>::vertical()
            .style(style())
            .major_ticks_only(true)
            .build();
        assert!(grid.is_major_ticks_only());
        assert_same_debug(grid.style(), &style());
    }

    #[test]
    #[ignore = "known: TickBasedGridBuilder::visible is discarded by build()"]
    fn tick_based_visibility_is_kept() {
        let grid = TickBasedGridBuilder::<f32, Rgb565>::horizontal()
            .visible(false)
            .build();
        assert!(!grid.is_visible());
    }

    const CUSTOM: &[Method<CustomGridBuilder<Rgb565>>] = &[
        ("add_line", "lines", |b| b.add_line(5)),
        ("add_lines", "lines", |b| b.add_lines(&[6, 8])),
        ("evenly_spaced", "lines", |b| b.evenly_spaced(10, 40, 4)),
        ("style", "style", |b| b.style(style())),
        ("visible", "visible", |b| b.visible(false)),
    ];

    #[test]
    fn custom_methods_are_kept_and_commute() {
        check_methods(
            CustomGridBuilder::horizontal,
            |b| b.build(),
            CUSTOM,
            &[],
            &[],
        );
        let grid: CustomGrid<Rgb565> = CustomGridBuilder::vertical()
            .add_line(5)
            .add_lines(&[6, 8])
            .evenly_spaced(10, 40, 4)
            .style(style())
            .visible(false)
            .build();
        assert_eq!(
            grid.calculate_positions(viewport()).as_slice(),
            &[5, 6, 8, 10, 20, 30, 40]
        );
        assert!(!grid.is_visible());
        assert_same_debug(grid.style(), &style());
    }
}

// ---------------------------------------------------------------- axis builders

mod axis_builders {
    use super::*;
    use embedded_charts::axes::{
        Axis, AxisOrientation, AxisPosition, AxisStyle, CustomAxisBuilder, LinearAxis,
        LinearAxisBuilder, TickGenerator,
    };

    type Linear = LinearAxisBuilder<f32, Rgb565>;
    type Custom = CustomAxisBuilder<f32, Rgb565>;

    fn style() -> AxisStyle<Rgb565> {
        AxisStyle::new().with_label_offset(3)
    }

    fn linear() -> Linear {
        LinearAxisBuilder::new(AxisOrientation::Horizontal, AxisPosition::Bottom).range(0.0, 10.0)
    }

    fn custom() -> Custom {
        CustomAxisBuilder::new(AxisOrientation::Horizontal, AxisPosition::Bottom).range(0.0, 10.0)
    }

    fn axis_picture(axis: &LinearAxis<f32, Rgb565>) -> Picture {
        let area = Rectangle::new(Point::new(20, 20), Size::new(120, 80));
        record(|t| {
            axis.draw_grid_lines(area, area, t).unwrap();
            axis.draw_axis_only(area, t).unwrap();
        })
    }

    const LINEAR: &[Method<Linear>] = &[
        ("range", "range", |b| b.range(1.0, 9.0)),
        ("min", "min", |b| b.min(-5.0)),
        ("max", "max", |b| b.max(25.0)),
        ("tick_count", "count", |b| b.tick_count(8)),
        ("with_minor_ticks", "minor", |b| b.with_minor_ticks(3)),
        ("style", "style", |b| b.style(style())),
        ("minimal_style", "style", |b| b.minimal_style()),
        ("professional_style", "style", |b| b.professional_style()),
        ("show_line", "line", |b| b.show_line(false)),
        ("show_ticks", "ticks", |b| b.show_ticks(false)),
        ("show_labels", "labels", |b| b.show_labels(false)),
        ("show_grid", "grid", |b| b.show_grid(true)),
    ];

    #[test]
    fn linear_methods_are_kept_and_commute() {
        // `range` and `min`/`max` set the same two values.
        check_methods(
            linear,
            |b| b.build().unwrap(),
            LINEAR,
            &[],
            &[("range", "min"), ("range", "max")],
        );
        let plain = linear().with_minor_ticks(3);
        assert_ne!(
            format!("{:?}", linear().without_minor_ticks().build().unwrap()),
            format!("{:?}", plain.build().unwrap())
        );
    }

    #[test]
    fn linear_values_are_readable_or_drawn() {
        let axis = linear()
            .min(-5.0)
            .max(25.0)
            .tick_count(8)
            .style(style())
            .build()
            .unwrap();
        assert_eq!((axis.min(), axis.max()), (-5.0, 25.0));
        assert_eq!(
            TickGenerator::<f32>::preferred_tick_count(axis.tick_generator()),
            8
        );
        assert_same_debug(axis.style(), &style());

        // No getter for the four switches: they must change the picture.
        let base = axis_picture(&linear().build().unwrap());
        for name in ["show_line", "show_ticks", "show_grid"] {
            let (_, _, set) = LINEAR.iter().find(|m| m.0 == name).unwrap();
            // Grid lines need a grid style, which only some styles have.
            let start = linear().professional_style();
            let before = axis_picture(&linear().professional_style().build().unwrap());
            assert_ne!(
                axis_picture(&set(start).build().unwrap()),
                before,
                "{name} is not drawn"
            );
        }
        assert_ne!(
            axis_picture(&linear().show_labels(false).build().unwrap()),
            base,
            "show_labels is not drawn"
        );
    }

    #[test]
    #[ignore = "known: LinearAxisBuilder::tick_count clamps to 2..=20"]
    fn tick_count_is_the_value_set() {
        let axis = linear().tick_count(30).build().unwrap();
        assert_eq!(
            TickGenerator::<f32>::preferred_tick_count(axis.tick_generator()),
            30
        );
    }

    const CUSTOM: &[Method<Custom>] = &[
        ("range", "range", |b| b.range(1.0, 9.0)),
        ("add_major_tick", "ticks_list", |b| {
            b.add_major_tick(3.0, "three")
        }),
        ("add_minor_tick", "ticks_list", |b| b.add_minor_tick(7.0)),
        ("style", "style", |b| b.style(style())),
        ("show_line", "line", |b| b.show_line(false)),
        ("show_ticks", "ticks", |b| b.show_ticks(false)),
        ("show_labels", "labels", |b| b.show_labels(false)),
        ("show_grid", "grid", |b| b.show_grid(true)),
    ];

    #[test]
    fn custom_methods_are_kept_and_commute() {
        check_methods(
            custom,
            |b| b.build().unwrap(),
            CUSTOM,
            &["add_major_tick", "add_minor_tick"],
            &[],
        );
        let axis = custom().style(style()).range(1.0, 9.0).build().unwrap();
        assert_eq!((axis.min(), axis.max()), (1.0, 9.0));
        assert_same_debug(axis.style(), &style());
    }

    #[test]
    #[ignore = "known: CustomAxisBuilder::add_major_tick is discarded by build()"]
    fn custom_major_tick_is_drawn() {
        let with = custom().add_major_tick(3.3, "x").build().unwrap();
        assert_ne!(
            axis_picture(&with),
            axis_picture(&custom().build().unwrap())
        );
    }

    #[test]
    #[ignore = "known: CustomAxisBuilder::add_minor_tick is discarded by build()"]
    fn custom_minor_tick_is_drawn() {
        let with = custom().add_minor_tick(3.3).build().unwrap();
        assert_ne!(
            axis_picture(&with),
            axis_picture(&custom().build().unwrap())
        );
    }
}

// ---------------------------------------------------------------- legend builders

mod legend_builders {
    use super::*;
    use embedded_charts::legend::types::{
        CustomLayoutParams, MarkerShape, MarkerStyle, SymbolShape,
    };
    use embedded_charts::legend::{
        CompactLegendBuilder, CustomLegendBuilder, Legend, LegendAlignment, LegendBuilder,
        LegendEntryType, LegendMargins, LegendOrientation, LegendPosition, LegendStyle,
        StandardLegendBuilder,
    };

    type Standard = StandardLegendBuilder<Rgb565>;
    type Compact = CompactLegendBuilder<Rgb565>;
    type Custom = CustomLegendBuilder<Rgb565>;

    fn marker() -> MarkerStyle<Rgb565> {
        MarkerStyle::new(MarkerShape::Square, Rgb565::CYAN, 5, true)
    }

    const STANDARD: &[Method<Standard>] = &[
        ("position", "position", |b| {
            b.position(LegendPosition::Bottom)
        }),
        ("orientation", "orientation", |b| {
            b.orientation(LegendOrientation::Horizontal)
        }),
        ("style", "style", |b| b.style(LegendStyle::professional())),
        ("minimal_style", "style", |b| b.minimal_style()),
        ("professional_style", "style", |b| b.professional_style()),
        ("compact_style", "style", |b| b.compact_style()),
        ("alignment", "alignment", |b| {
            b.alignment(LegendAlignment::End)
        }),
        ("margins", "margins", |b| b.margins(LegendMargins::all(9))),
        ("add_line_entry", "entries", |b| {
            b.add_line_entry("a", Rgb565::RED).unwrap()
        }),
        ("add_line_entry_with_marker", "entries", |b| {
            b.add_line_entry_with_marker("b", Rgb565::RED, marker())
                .unwrap()
        }),
        ("add_bar_entry", "entries", |b| {
            b.add_bar_entry("c", Rgb565::RED).unwrap()
        }),
        ("add_bar_entry_with_border", "entries", |b| {
            b.add_bar_entry_with_border("d", Rgb565::RED, Rgb565::BLACK, 2)
                .unwrap()
        }),
        ("add_pie_entry", "entries", |b| {
            b.add_pie_entry("e", Rgb565::RED).unwrap()
        }),
        ("add_custom_entry", "entries", |b| {
            b.add_custom_entry("f", Rgb565::RED, SymbolShape::Star, 6)
                .unwrap()
        }),
        ("add_entry", "entries", |b| {
            let entry = LegendEntryType::Custom {
                color: Rgb565::GREEN,
                shape: SymbolShape::Cross,
                size: 7,
            };
            b.add_entry("g", entry).unwrap()
        }),
    ];

    #[test]
    fn standard_methods_are_kept_and_commute() {
        check_methods(
            Standard::new,
            |b| b.build().unwrap(),
            STANDARD,
            &["alignment", "margins"],
            &[],
        );
    }

    #[test]
    fn standard_values_are_readable() {
        let legend = Standard::new()
            .position(LegendPosition::Bottom)
            .orientation(LegendOrientation::Horizontal)
            .professional_style()
            .add_line_entry("a", Rgb565::RED)
            .unwrap()
            .add_bar_entry("b", Rgb565::GREEN)
            .unwrap()
            .build()
            .unwrap();
        assert_eq!(legend.position(), LegendPosition::Bottom);
        assert_eq!(legend.orientation(), LegendOrientation::Horizontal);
        assert_same_debug(legend.style(), &LegendStyle::professional());
        assert_eq!(legend.entries().len(), 2);

        let cleared = Standard::new()
            .add_line_entry("a", Rgb565::RED)
            .unwrap()
            .clear_entries()
            .build()
            .unwrap();
        assert!(cleared.entries().is_empty());
    }

    #[test]
    #[ignore = "known: StandardLegendBuilder::alignment is discarded by build()"]
    fn standard_alignment_is_kept() {
        let with = Standard::new().alignment(LegendAlignment::End);
        assert_ne!(
            format!("{:?}", with.build().unwrap()),
            format!("{:?}", Standard::new().build().unwrap())
        );
    }

    #[test]
    #[ignore = "known: StandardLegendBuilder::margins is discarded by build()"]
    fn standard_margins_are_kept() {
        let with = Standard::new().margins(LegendMargins::all(9));
        assert_ne!(
            format!("{:?}", with.build().unwrap()),
            format!("{:?}", Standard::new().build().unwrap())
        );
    }

    const COMPACT: &[Method<Compact>] = &[
        ("position", "position", |b| {
            b.position(LegendPosition::Bottom)
        }),
        ("orientation", "orientation", |b| {
            b.orientation(LegendOrientation::Horizontal)
        }),
        ("add_simple_entry", "entries", |b| {
            b.add_simple_entry("a", Rgb565::RED).unwrap()
        }),
    ];

    #[test]
    fn compact_methods_are_kept_and_commute() {
        check_methods(Compact::new, |b| b.build().unwrap(), COMPACT, &[], &[]);
        let legend = Compact::new()
            .position(LegendPosition::Bottom)
            .orientation(LegendOrientation::Horizontal)
            .add_simple_entry("a", Rgb565::RED)
            .unwrap()
            .build()
            .unwrap();
        assert_eq!(legend.position(), LegendPosition::Bottom);
        assert_eq!(legend.orientation(), LegendOrientation::Horizontal);
        assert_eq!(legend.entries().len(), 1);
    }

    fn params() -> CustomLayoutParams {
        CustomLayoutParams::default()
            .with_entry_spacing(3)
            .with_symbol_size(5)
    }

    // `CustomLegendBuilder` has no method that adds an entry.
    const CUSTOM: &[Method<Custom>] = &[
        ("position", "position", |b| {
            b.position(LegendPosition::Bottom)
        }),
        ("orientation", "orientation", |b| {
            b.orientation(LegendOrientation::Horizontal)
        }),
        ("layout_params", "params", |b| b.layout_params(params())),
        ("entry_spacing", "spacing", |b| b.entry_spacing(21)),
        ("symbol_size", "size", |b| b.symbol_size(23)),
        ("auto_layout", "auto", |b| b.auto_layout(false)),
    ];

    const PARAM_PARTS: [&str; 3] = ["entry_spacing", "symbol_size", "auto_layout"];

    #[test]
    fn custom_methods_are_kept_and_commute() {
        let known = PARAM_PARTS.map(|p| ("layout_params", p));
        check_methods(Custom::new, |b| b.build().unwrap(), CUSTOM, &[], &known);

        let legend = Custom::new()
            .position(LegendPosition::Bottom)
            .orientation(LegendOrientation::Horizontal)
            .entry_spacing(21)
            .symbol_size(23)
            .build()
            .unwrap();
        assert_eq!(legend.position(), LegendPosition::Bottom);
        assert_eq!(legend.orientation(), LegendOrientation::Horizontal);
        // The layout parameters have no getter; an empty horizontal legend is
        // `symbol_size + 16` high.
        assert_eq!(legend.calculate_size().height, 23 + 16);
    }

    #[test]
    #[ignore = "known: CustomLegendBuilder::layout_params discards the single parameters set before it"]
    fn layout_params_commutes_with_single_parameters() {
        for part in PARAM_PARTS {
            let (_, _, set) = CUSTOM.iter().find(|m| m.0 == part).unwrap();
            let first = set(Custom::new().layout_params(params()));
            let last = set(Custom::new()).layout_params(params());
            assert_eq!(
                format!("{:?}", first.build().unwrap()),
                format!("{:?}", last.build().unwrap()),
                "order with {part}"
            );
        }
    }

    /// The preset functions are the builder with those methods called.
    #[test]
    fn presets_are_their_method_calls() {
        use embedded_charts::legend::builder::presets;
        let at = Point::new(3, 4);
        assert_same_debug(
            &presets::floating_legend::<Rgb565>(at),
            &Standard::new()
                .position(LegendPosition::Floating(at))
                .orientation(LegendOrientation::Vertical),
        );
        assert_same_debug(
            &presets::bottom_legend::<Rgb565>(),
            &Standard::new()
                .position(LegendPosition::Bottom)
                .orientation(LegendOrientation::Horizontal),
        );
    }
}
