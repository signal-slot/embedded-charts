//! Every chart type must draw the same picture through the `embedded-graphics`
//! target adapters as it draws straight into a display:
//!
//! - `clipped(area)`: the normal pixels inside `area`, nothing outside;
//! - `translated(offset)`: the normal picture moved by `offset`, also when a
//!   part of it leaves the display;
//! - `cropped(area)`, viewport at the origin: the picture of a display of that
//!   size (compared inside `area`; whether a chart stays inside its viewport is
//!   not the subject of this file);
//! - `color_converted()`: the normal picture with every colour converted;
//! - a target whose bounding box does not start at (0, 0).
//!
//! The frame buffer remembers which pixels were written, so "untouched" means
//! never written, whatever the colour.
//!
//! `CustomChart` (feature `custom`) has no draw method, so none of this applies
//! to it.

#![cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
))]
#![allow(dead_code, unused_imports)]

use embedded_charts::{
    chart::traits::{Chart, ChartBuilder, ChartConfig, Margins},
    data::{point::Point2D, series::StaticDataSeries},
    error::ChartResult,
};
use embedded_graphics::{
    pixelcolor::{BinaryColor, Rgb565, Rgb888},
    prelude::*,
    primitives::Rectangle,
};

// ------------------------------------------------------------ frame buffer

/// A display that ignores pixels outside its bounding box.
struct Frame<C> {
    area: Rectangle,
    /// `None`: never written.
    px: Vec<Option<C>>,
}

impl<C: PixelColor> Frame<C> {
    fn new(area: Rectangle) -> Self {
        let len = (area.size.width * area.size.height) as usize;
        Self {
            area,
            px: vec![None; len],
        }
    }

    fn get(&self, p: Point) -> Option<C> {
        if !self.area.contains(p) {
            return None;
        }
        let d = p - self.area.top_left;
        self.px[(d.y as u32 * self.area.size.width) as usize + d.x as usize]
    }

    fn written(&self) -> impl Iterator<Item = Point> + '_ {
        self.area.points().filter(|&p| self.get(p).is_some())
    }
}

impl<C: PixelColor> Dimensions for Frame<C> {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl<C: PixelColor> DrawTarget for Frame<C> {
    type Color = C;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<C>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        for Pixel(p, c) in pixels {
            if self.area.contains(p) {
                let d = p - self.area.top_left;
                let i = (d.y as u32 * self.area.size.width) as usize + d.x as usize;
                self.px[i] = Some(c);
            }
        }
        Ok(())
    }
}

/// Require `got.get(p) == want(p)` for every `p` of `over`.
fn compare<C: PixelColor + core::fmt::Debug>(
    what: &str,
    got: &Frame<C>,
    over: Rectangle,
    want: impl Fn(Point) -> Option<C>,
) -> Result<(), String> {
    let mut count = 0;
    let mut first = None;
    for p in over.points() {
        let (w, g) = (want(p), got.get(p));
        if w != g {
            count += 1;
            first.get_or_insert((p, w, g));
        }
    }
    match first {
        None => Ok(()),
        Some((p, w, g)) => Err(format!(
            "{what}: {count} pixels differ; first at ({}, {}): expected {w:?}, got {g:?}",
            p.x, p.y
        )),
    }
}

fn assert_no_failures(failures: Vec<String>) {
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

// ------------------------------------------------------------------ scenes

/// One chart with its data.
trait Scene {
    fn draw<D>(viewport: Rectangle, target: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = Rgb565>;
}

fn rect(x: i32, y: i32, w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(w, h))
}

/// The display of the normal picture.
fn display() -> Rectangle {
    rect(0, 0, 96, 72)
}

/// The viewport of the normal picture, inset so that whatever a chart draws
/// just outside it is still part of the reference.
fn viewport() -> Rectangle {
    rect(7, 5, 80, 60)
}

fn render<S: Scene, C>(
    area: Rectangle,
    draw: impl FnOnce(&mut Frame<C>) -> ChartResult<()>,
) -> Frame<C>
where
    C: PixelColor,
{
    let mut frame = Frame::new(area);
    draw(&mut frame).expect("drawing failed");
    frame
}

fn normal<S: Scene>() -> Frame<Rgb565> {
    let frame = render::<S, _>(display(), |t| S::draw(viewport(), t));
    assert!(frame.written().count() > 20, "the scene draws too little");
    frame
}

// ------------------------------------------------------------- the checks

fn clip_areas(normal: &Frame<Rgb565>) -> Vec<(String, Rectangle)> {
    let v = viewport();
    let (l, t) = (v.top_left.x, v.top_left.y);
    let (w, h) = (v.size.width as i32, v.size.height as i32);
    let mut areas = vec![
        // Through the plot.
        ("centre".into(), rect(l + 23, t + 17, 31, 23)),
        ("column".into(), rect(l + w / 2 - 1, t - 2, 3, 70)),
        ("row".into(), rect(l - 2, t + h / 2, 90, 1)),
        // At the edges of the viewport.
        ("viewport left".into(), rect(l - 4, t + 9, 17, 37)),
        ("viewport right".into(), rect(l + w - 13, t + 9, 17, 37)),
        ("viewport top".into(), rect(l + 11, t - 3, 53, 15)),
        ("viewport bottom".into(), rect(l + 11, t + h - 12, 53, 15)),
        // At (and over) the edges of the display.
        ("display left".into(), rect(-10, 3, 30, 60)),
        ("display right".into(), rect(70, 3, 40, 60)),
        ("display top".into(), rect(3, -10, 90, 30)),
        ("display bottom".into(), rect(3, 50, 90, 40)),
        ("whole display".into(), rect(-5, -5, 120, 90)),
        // Empty.
        ("empty".into(), rect(l + 30, t + 20, 0, 0)),
        ("zero width".into(), rect(l + 30, t, 0, 40)),
        ("zero height".into(), rect(l, t + 20, 40, 0)),
        ("off the display".into(), rect(200, 200, 20, 20)),
    ];
    // One pixel: three that the chart draws and one that it does not.
    let drawn: Vec<Point> = normal.written().collect();
    for (i, p) in [drawn[0], drawn[drawn.len() / 2], drawn[drawn.len() - 1]]
        .into_iter()
        .enumerate()
    {
        areas.push((
            format!("drawn pixel {i} at ({}, {})", p.x, p.y),
            Rectangle::new(p, Size::new(1, 1)),
        ));
    }
    if let Some(p) = display().points().find(|&p| normal.get(p).is_none()) {
        areas.push((
            format!("blank pixel at ({}, {})", p.x, p.y),
            Rectangle::new(p, Size::new(1, 1)),
        ));
    }
    areas
}

fn check_clipped<S: Scene>() {
    let normal = normal::<S>();
    let mut failures = Vec::new();
    for (name, area) in clip_areas(&normal) {
        let mut frame = Frame::new(display());
        if let Err(e) = S::draw(viewport(), &mut frame.clipped(&area)) {
            failures.push(format!("clipped {name}: {e:?}"));
            continue;
        }
        let result = compare(&format!("clipped {name}"), &frame, display(), |p| {
            area.contains(p).then(|| normal.get(p)).flatten()
        });
        failures.extend(result.err());
    }
    assert_no_failures(failures);
}

fn check_translated<S: Scene>() {
    let normal = normal::<S>();
    let mut failures = Vec::new();
    for (x, y) in [
        (0, 0),
        (5, 3),
        (-4, -2),
        // Partly off each side of the display.
        (-41, 0),
        (43, 0),
        (0, -33),
        (0, 37),
        (-47, -36),
        (49, 39),
        // Wholly off the display.
        (500, -500),
    ] {
        let offset = Point::new(x, y);
        let mut frame = Frame::new(display());
        if let Err(e) = S::draw(viewport(), &mut frame.translated(offset)) {
            failures.push(format!("translated ({x}, {y}): {e:?}"));
            continue;
        }
        let result = compare(&format!("translated ({x}, {y})"), &frame, display(), |p| {
            normal.get(p - offset)
        });
        failures.extend(result.err());
    }
    assert_no_failures(failures);
}

fn check_cropped<S: Scene>() {
    let mut failures = Vec::new();
    let parent = rect(0, 0, 128, 96);
    for area in [
        rect(0, 0, 80, 60),
        rect(9, 8, 80, 60),
        rect(48, 36, 80, 60),
        rect(31, 17, 64, 48),
    ] {
        let own = Rectangle::new(Point::zero(), area.size);
        let reference = render::<S, Rgb565>(own, |t| S::draw(own, t));
        assert!(
            reference.written().count() > 20,
            "the scene draws too little"
        );

        let mut frame = Frame::new(parent);
        let name = format!(
            "cropped {}x{} at ({}, {})",
            area.size.width, area.size.height, area.top_left.x, area.top_left.y
        );
        if let Err(e) = S::draw(own, &mut frame.cropped(&area)) {
            failures.push(format!("{name}: {e:?}"));
            continue;
        }
        let result = compare(&name, &frame, area, |p| reference.get(p - area.top_left));
        failures.extend(result.err());
    }
    assert_no_failures(failures);
}

fn check_converted_to<S: Scene, O>(name: &str, failures: &mut Vec<String>)
where
    O: PixelColor + From<Rgb565> + core::fmt::Debug,
{
    let normal = normal::<S>();
    let mut frame = Frame::<O>::new(display());
    if let Err(e) = S::draw(viewport(), &mut frame.color_converted::<Rgb565>()) {
        failures.push(format!("{name}: {e:?}"));
        return;
    }
    let result = compare(name, &frame, display(), |p| normal.get(p).map(O::from));
    failures.extend(result.err());
}

fn check_converted<S: Scene>() {
    let mut failures = Vec::new();
    check_converted_to::<S, Rgb888>("converted to Rgb888", &mut failures);
    check_converted_to::<S, BinaryColor>("converted to BinaryColor", &mut failures);
    assert_no_failures(failures);
}

/// A display of the normal size whose bounding box starts at each of
/// `origins`, with the viewport moved along.
fn check_offset_box<S: Scene>(origins: &[(i32, i32)]) {
    let normal = normal::<S>();
    let mut failures = Vec::new();
    for &(x, y) in origins {
        let origin = Point::new(x, y);
        let moved = Rectangle::new(origin, display().size);
        let mut frame = Frame::new(moved);
        let view = Rectangle::new(viewport().top_left + origin, viewport().size);
        let name = format!("bounding box at ({x}, {y})");
        if let Err(e) = S::draw(view, &mut frame) {
            failures.push(format!("{name}: {e:?}"));
            continue;
        }
        let result = compare(&name, &frame, moved, |p| normal.get(p - origin));
        failures.extend(result.err());
    }
    assert_no_failures(failures);
}

/// The five properties for one scene. Property (e), the bounding box away
/// from (0, 0), is three tests: a small offset, a large one, and origins that
/// put (part of) the viewport at negative coordinates. `ignore` takes the
/// attribute that ignores a test with the defect it shows.
macro_rules! adapter_tests {
    (
        $(#[$feature:meta])*
        $name:ident,
        $(ignore clipped: #[$clipped:meta],)?
        $(ignore offset_bounding_box_far: #[$far:meta],)?
        $(ignore offset_bounding_box_negative: #[$negative:meta],)?
        |$vp:ident, $target:ident| $body:block
    ) => {
        $(#[$feature])*
        mod $name {
            use super::*;

            struct S;

            impl Scene for S {
                fn draw<D>($vp: Rectangle, $target: &mut D) -> ChartResult<()>
                where
                    D: DrawTarget<Color = Rgb565>,
                $body
            }

            #[test]
            $(#[$clipped])?
            fn clipped() {
                check_clipped::<S>();
            }

            #[test]
            fn translated() {
                check_translated::<S>();
            }

            #[test]
            fn cropped() {
                check_cropped::<S>();
            }

            #[test]
            fn color_converted() {
                check_converted::<S>();
            }

            #[test]
            fn offset_bounding_box() {
                check_offset_box::<S>(&[(40, 25), (-7, -5)]);
            }

            #[test]
            $(#[$far])?
            fn offset_bounding_box_far() {
                check_offset_box::<S>(&[(1000, 2000)]);
            }

            #[test]
            $(#[$negative])?
            fn offset_bounding_box_negative() {
                check_offset_box::<S>(&[(-20, 0), (0, -20), (-300, -200)]);
            }
        }
    };
}

// -------------------------------------------------------------------- data

fn series(values: &[f32]) -> StaticDataSeries<Point2D, 256> {
    let mut s = StaticDataSeries::new();
    for (i, v) in values.iter().enumerate() {
        s.push(Point2D::new(i as f32, *v)).unwrap();
    }
    s
}

fn zigzag() -> StaticDataSeries<Point2D, 256> {
    series(&[5.0, 28.0, 12.0, 35.0, 18.0, 30.0, 2.0, 22.0])
}

fn styled_config() -> ChartConfig<Rgb565> {
    ChartConfig {
        background_color: Some(Rgb565::CSS_NAVY),
        margins: Margins {
            top: 4,
            right: 5,
            bottom: 8,
            left: 9,
        },
        ..ChartConfig::default()
    }
}

// -------------------------------------------------------------------- line

adapter_tests!(
    #[cfg(feature = "line")]
    line,
    |vp, t| {
        use embedded_charts::chart::LineChart;
        LineChart::<Rgb565>::builder()
            .line_color(Rgb565::YELLOW)
            .build()?
            .draw(&zigzag(), &ChartConfig::default(), vp, t)
    }
);

adapter_tests!(
    #[cfg(feature = "line")]
    line_styled,
    |vp, t| {
        use embedded_charts::{
            axes::{AxisOrientation, AxisPosition, LinearAxis},
            chart::{LineChart, MarkerShape, MarkerStyle},
            grid::{GridSpacing, GridSystem},
        };
        LineChart::<Rgb565>::builder()
            .line_color(Rgb565::YELLOW)
            .line_width(3)
            .fill_area(Rgb565::CSS_GRAY)
            .with_markers(MarkerStyle {
                shape: MarkerShape::Circle,
                size: 6,
                color: Rgb565::RED,
                visible: true,
            })
            .with_x_axis(LinearAxis::new(
                0.0,
                7.0,
                AxisOrientation::Horizontal,
                AxisPosition::Bottom,
            ))
            .with_y_axis(LinearAxis::new(
                0.0,
                40.0,
                AxisOrientation::Vertical,
                AxisPosition::Left,
            ))
            .with_grid(
                GridSystem::<Rgb565>::builder()
                    .horizontal_linear(GridSpacing::Pixels(12))
                    .vertical_linear(GridSpacing::Pixels(15))
                    .build(),
            )
            .build()?
            .draw(&zigzag(), &styled_config(), vp, t)
    }
);

adapter_tests!(
    #[cfg(feature = "line")]
    line_smooth,
    |vp, t| {
        use embedded_charts::chart::LineChart;
        LineChart::<Rgb565>::builder()
            .line_color(Rgb565::GREEN)
            .line_width(2)
            .smooth(true)
            .fill_area(Rgb565::CSS_GRAY)
            .build()?
            .draw(&zigzag(), &ChartConfig::default(), vp, t)
    }
);

adapter_tests!(
    #[cfg(all(feature = "line", feature = "anti-aliasing"))]
    line_anti_aliased,
    ignore offset_bounding_box_far: #[ignore = "known: anti-aliased line edge pixels depend on the absolute position: two differ by one colour level at (1000, 2000)"],
    ignore offset_bounding_box_negative: #[ignore = "known: anti-aliased line edge pixels depend on the absolute position: one differs by one colour level at (-300, -200)"],
    |vp, t| {
        use embedded_charts::chart::LineChart;
        LineChart::<Rgb565>::builder()
            .line_color(Rgb565::WHITE)
            .line_width(3)
            .anti_alias(Rgb565::BLACK)
            .build()?
            .draw(&zigzag(), &ChartConfig::default(), vp, t)
    }
);

// --------------------------------------------------------------------- bar

adapter_tests!(
    #[cfg(feature = "bar")]
    bar,
    |vp, t| {
        use embedded_charts::{
            chart::BarChart,
            style::{BorderStyle, LineStyle},
        };
        BarChart::<Rgb565>::builder()
            .colors(&[Rgb565::GREEN, Rgb565::RED])
            .with_border(BorderStyle::new(LineStyle::solid(Rgb565::WHITE)))
            .build()?
            .draw(&zigzag(), &styled_config(), vp, t)
    }
);

adapter_tests!(
    #[cfg(feature = "bar")]
    bar_horizontal,
    |vp, t| {
        use embedded_charts::chart::{BarChart, BarOrientation};
        BarChart::<Rgb565>::builder()
            .orientation(BarOrientation::Horizontal)
            .colors(&[Rgb565::CYAN])
            .build()?
            .draw(&zigzag(), &ChartConfig::default(), vp, t)
    }
);

// --------------------------------------------------------------------- pie

adapter_tests!(
    #[cfg(feature = "pie")]
    pie,
    ignore offset_bounding_box_negative: #[ignore = "known: the solid pie rasteriser never draws at negative x or y, so slices are cut off there"],
    |vp, t| {
        use embedded_charts::chart::PieChart;
        PieChart::<Rgb565>::builder()
            .radius(24)
            .colors(&[Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE])
            .build()?
            .draw(
                &series(&[30.0, 20.0, 40.0, 10.0]),
                &ChartConfig::default(),
                vp,
                t,
            )
    }
);

adapter_tests!(
    #[cfg(feature = "pie")]
    pie_donut,
    ignore offset_bounding_box_negative: #[ignore = "known: the solid pie rasteriser never draws at negative x or y, so slices are cut off there"],
    |vp, t| {
        use embedded_charts::{
            chart::PieChart,
            style::{BorderStyle, LineStyle},
        };
        PieChart::<Rgb565>::builder()
            .radius(26)
            .donut(11)
            .start_angle(33.0)
            .colors(&[Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE])
            .with_border(BorderStyle::new(LineStyle::solid(Rgb565::WHITE)))
            .build()?
            .draw(&series(&[30.0, 20.0, 40.0]), &styled_config(), vp, t)
    }
);

adapter_tests!(
    #[cfg(all(feature = "pie", feature = "anti-aliasing"))]
    pie_anti_aliased,
    |vp, t| {
        use embedded_charts::chart::PieChart;
        PieChart::<Rgb565>::builder()
            .radius(25)
            .donut(9)
            .colors(&[Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE])
            .anti_alias(Rgb565::BLACK)
            .build()?
            .draw(&series(&[30.0, 20.0, 40.0]), &ChartConfig::default(), vp, t)
    }
);

// ----------------------------------------------------------------- scatter

adapter_tests!(
    #[cfg(feature = "scatter")]
    scatter,
    |vp, t| {
        use embedded_charts::chart::{PointShape, ScatterChart};
        ScatterChart::<Rgb565>::builder()
            .point_shape(PointShape::Circle)
            .point_size(7)
            .point_color(Rgb565::CYAN)
            .build()?
            .draw(&zigzag(), &ChartConfig::default(), vp, t)
    }
);

adapter_tests!(
    #[cfg(feature = "scatter")]
    scatter_styled,
    |vp, t| {
        use embedded_charts::chart::{BorderStyle, PointShape, ScatterChart};
        ScatterChart::<Rgb565>::builder()
            .point_shape(PointShape::Star)
            .point_size(11)
            .point_color(Rgb565::CYAN)
            .point_border(BorderStyle {
                color: Rgb565::WHITE,
                width: 1,
            })
            .build()?
            .draw(&zigzag(), &styled_config(), vp, t)
    }
);

adapter_tests!(
    #[cfg(feature = "scatter")]
    scatter_connected,
    ignore clipped: #[ignore = "known: a connection segment with both ends more than 10 px outside the target is skipped even when it crosses it"],
    |vp, t| {
        use embedded_charts::chart::{ConnectionStyle, LinePattern, PointShape, ScatterChart};
        ScatterChart::<Rgb565>::builder()
            .point_shape(PointShape::Square)
            .point_size(5)
            .point_color(Rgb565::CYAN)
            .with_connections(ConnectionStyle {
                color: Rgb565::RED,
                width: 2,
                pattern: LinePattern::Solid,
            })
            .build()?
            .draw(&zigzag(), &styled_config(), vp, t)
    }
);

adapter_tests!(
    #[cfg(all(feature = "scatter", feature = "anti-aliasing"))]
    scatter_anti_aliased,
    |vp, t| {
        use embedded_charts::chart::{PointShape, ScatterChart};
        ScatterChart::<Rgb565>::builder()
            .point_shape(PointShape::Circle)
            .point_size(9)
            .point_color(Rgb565::WHITE)
            .anti_alias(Rgb565::BLACK)
            .build()?
            .draw(&zigzag(), &ChartConfig::default(), vp, t)
    }
);

// ------------------------------------------------------------------- gauge

#[cfg(feature = "gauge")]
fn gauge<D: DrawTarget<Color = Rgb565>>(
    gauge_type: embedded_charts::chart::GaugeType,
    radius: u32,
    viewport: Rectangle,
    target: &mut D,
) -> ChartResult<()> {
    use embedded_charts::chart::GaugeChart;
    let mut value = StaticDataSeries::<Point2D, 1>::new();
    value.push(Point2D::new(0.0, 65.0)).unwrap();
    GaugeChart::<Rgb565>::builder()
        .gauge_type(gauge_type)
        .value_range(0.0, 100.0)
        .radius(radius)
        .add_threshold_zone(0.0, 40.0, Rgb565::GREEN)
        .add_threshold_zone(40.0, 70.0, Rgb565::YELLOW)
        .add_threshold_zone(70.0, 100.0, Rgb565::RED)
        .build()?
        .draw(&value, &styled_config(), viewport, target)
}

adapter_tests!(
    #[cfg(feature = "gauge")]
    gauge_semicircle,
    |vp, t| { gauge(embedded_charts::chart::GaugeType::Semicircle, 30, vp, t) }
);

adapter_tests!(
    #[cfg(feature = "gauge")]
    gauge_full_circle,
    |vp, t| { gauge(embedded_charts::chart::GaugeType::FullCircle, 25, vp, t) }
);

// ----------------------------------------------------------------- stacked

#[cfg(any(feature = "stacked-bars", feature = "stacked-lines"))]
fn stacked_data() -> embedded_charts::chart::StackedData<Point2D, 256> {
    let mut data = embedded_charts::chart::StackedData::new();
    data.add_layer(series(&[10.0, 14.0, 9.0, 16.0, 12.0]), "A", Rgb565::BLUE)
        .unwrap();
    data.add_layer(series(&[6.0, 3.0, 8.0, 5.0, 7.0]), "B", Rgb565::RED)
        .unwrap();
    data.add_layer(series(&[4.0, 5.0, 6.0, 7.0, 8.0]), "C", Rgb565::GREEN)
        .unwrap();
    data
}

adapter_tests!(
    #[cfg(feature = "stacked-bars")]
    stacked_bar,
    |vp, t| {
        use embedded_charts::chart::AnimatedStackedBarChart;
        AnimatedStackedBarChart::<Rgb565>::new().draw(&stacked_data(), &styled_config(), vp, t)
    }
);

adapter_tests!(
    #[cfg(feature = "stacked-lines")]
    stacked_line,
    |vp, t| {
        use embedded_charts::chart::AnimatedStackedLineChart;
        AnimatedStackedLineChart::<Rgb565>::new().draw(&stacked_data(), &styled_config(), vp, t)
    }
);

// ------------------------------------------------------------------- curve

adapter_tests!(
    #[cfg(feature = "line")]
    curve,
    |vp, t| {
        use embedded_charts::chart::{CurveChart, MarkerShape, MarkerStyle};
        CurveChart::<Rgb565>::builder()
            .line_color(Rgb565::CYAN)
            .line_width(2)
            .fill_area(Rgb565::CSS_GRAY)
            .with_markers(MarkerStyle {
                shape: MarkerShape::Square,
                size: 5,
                color: Rgb565::RED,
                visible: true,
            })
            .build()?
            .draw(&zigzag(), &styled_config(), vp, t)
    }
);

// ----------------------------------------------------------------- heatmap

adapter_tests!(
    #[cfg(feature = "heatmap")]
    heatmap,
    |vp, t| {
        use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapData};
        let ramp =
            ColorRamp::<Rgb565, 8>::from_colors(&[Rgb565::BLUE, Rgb565::GREEN, Rgb565::RED])?;
        let mut data = HeatmapData::<7, 5>::new();
        for row in 0..5 {
            for col in 0..7 {
                if (col, row) != (3, 2) {
                    data.set(col, row, (col * 5 + row) as f32)?;
                }
            }
        }
        HeatmapChart::<Rgb565, 8>::builder()
            .ramp(ramp)
            .cell_gap(1)
            .cell_border(Rgb565::WHITE, 1)
            .build()?
            .draw(&data, vp, t)
    }
);

// ---------------------------------------------------------------- box plot

adapter_tests!(
    #[cfg(feature = "box-plot")]
    box_plot,
    |vp, t| {
        use embedded_charts::chart::{BoxPlotChart, BoxPlotData, BoxPlotStats};
        let mut data = BoxPlotData::<8>::new();
        for i in 0..5 {
            let o = i as f32 * 2.0;
            data.push(BoxPlotStats::new(
                1.0 + o,
                3.0 + o,
                5.0 + o,
                7.0 + o,
                10.0 + o,
            )?)?;
        }
        BoxPlotChart::<Rgb565>::builder()
            .build()?
            .draw(&data, vp, t)
    }
);

// -------------------------------------------------------------- error bars

adapter_tests!(
    #[cfg(feature = "error-bars")]
    error_bars,
    |vp, t| {
        use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
        let mut data = ErrorBarData::<8>::new();
        for (i, y) in [20.0, 27.0, 14.0, 23.0, 30.0, 17.0].into_iter().enumerate() {
            data.push(ErrorPoint::new(
                Point2D::new(i as f32, y),
                ErrorValue::symmetric(3.0).with_x(0.3),
            ))?;
        }
        ErrorBarRenderer::<Rgb565>::builder()
            .color(Rgb565::WHITE)
            .line_width(2)
            .cap_width(7)
            .build()
            .draw(&data, vp, t)
    }
);
