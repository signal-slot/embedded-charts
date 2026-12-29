//! Library code that no other family reaches: legends, grids, axes, renderers,
//! layout, series operations and similar.

use crate::{DataSum, FrameBuffer, Scenario};
use core::hint::black_box;
use embedded_graphics::{
    geometry::{Dimensions, Point, Size},
    pixelcolor::{BinaryColor, Rgb565, RgbColor},
    primitives::Rectangle,
};

/// The scenarios of this family.
pub static SCENARIOS: &[Scenario] = &[
    Scenario::draw("legend_render", legend_render),
    Scenario::data("layout_areas", layout_areas),
    Scenario::draw("scatter_connected", scatter_connected),
    Scenario::draw("scatter_mapped", scatter_mapped),
    Scenario::draw("grid_builders", grid_builders),
    Scenario::draw("render_primitives", render_primitives),
    Scenario::draw("axis_all_sides", axis_all_sides),
    Scenario::draw("optimized_renderers", optimized_renderers),
    Scenario::data("series_ops", series_ops),
    Scenario::draw("animated_charts", animated_charts),
    Scenario::data("ticks_and_curves", ticks_and_curves),
    Scenario::draw("gauge_wide_target", gauge_wide_target),
    Scenario::draw("styled_charts", styled_charts),
    Scenario::data("math_wrappers", math_wrappers),
    Scenario::data("legend_boxes", legend_boxes),
];

fn rect(sum: &mut DataSum, r: Rectangle) {
    sum.i32(r.top_left.x);
    sum.i32(r.top_left.y);
    sum.u32(r.size.width);
    sum.u32(r.size.height);
}

fn point(sum: &mut DataSum, p: Point) {
    sum.i32(p.x);
    sum.i32(p.y);
}

fn size(sum: &mut DataSum, s: Size) {
    sum.u32(s.width);
    sum.u32(s.height);
}

fn legend_render(fb: &mut FrameBuffer) -> bool {
    use embedded_charts::legend::types::{MarkerShape, MarkerStyle, SymbolShape};
    use embedded_charts::legend::{
        DefaultLegend, DefaultLegendRenderer, LegendBuilder, LegendEntryType, LegendOrientation,
        LegendPosition, LegendRenderer, StandardLegendBuilder, StandardLegendRenderer,
    };
    use embedded_charts::style::LinePattern;
    let marker = |shape, filled| Some(MarkerStyle::new(shape, Rgb565::WHITE, black_box(9), filled));
    let line = |pattern, marker| LegendEntryType::Line {
        color: Rgb565::GREEN,
        width: 1,
        pattern,
        marker,
    };
    let custom = |shape| LegendEntryType::Custom {
        color: Rgb565::YELLOW,
        shape,
        size: black_box(9),
    };
    let columns = [
        [
            line(LinePattern::Solid, marker(MarkerShape::Circle, true)),
            line(LinePattern::Dashed, marker(MarkerShape::Triangle, false)),
            line(LinePattern::Dotted, marker(MarkerShape::Diamond, true)),
            line(LinePattern::DashDot, marker(MarkerShape::Cross, true)),
        ],
        [
            line(LinePattern::Solid, marker(MarkerShape::Plus, false)),
            line(LinePattern::Solid, marker(MarkerShape::Square, true)),
            LegendEntryType::Bar {
                color: Rgb565::RED,
                border_color: Some(Rgb565::WHITE),
                border_width: 2,
            },
            LegendEntryType::Pie {
                color: Rgb565::BLUE,
                border_color: Some(Rgb565::WHITE),
                border_width: 1,
            },
        ],
        [
            custom(SymbolShape::Circle),
            custom(SymbolShape::Triangle),
            custom(SymbolShape::Diamond),
            custom(SymbolShape::Star),
        ],
    ];
    let mut ok = true;
    let mut x = 0;
    for column in columns {
        let mut builder = StandardLegendBuilder::<Rgb565>::new()
            .position(LegendPosition::Right)
            .orientation(LegendOrientation::Vertical)
            .professional_style();
        for entry in column {
            builder = match builder.add_entry("ab", black_box(entry)) {
                Ok(b) => b,
                Err(_) => return false,
            };
        }
        let Ok(standard) = builder.build() else {
            return false;
        };
        let area = black_box(Rectangle::new(Point::new(x, 0), Size::new(21, 64)));
        let renderer = StandardLegendRenderer::<Rgb565>::new();
        ok &= renderer.render(&standard, area, fb).is_ok();
        ok &= renderer.calculate_layout(&standard, area).is_ok();
        let mut legend = DefaultLegend::<Rgb565>::new(LegendPosition::Right);
        for e in embedded_charts::legend::Legend::entries(&standard) {
            ok &= legend
                .add_entry(
                    "ab",
                    embedded_charts::legend::LegendEntry::entry_type(e).clone(),
                )
                .is_ok();
        }
        let renderer = DefaultLegendRenderer::<Rgb565>::new();
        let area = black_box(Rectangle::new(Point::new(x + 21, 0), Size::new(21, 64)));
        ok &= renderer.render(&legend, area, fb).is_ok();
        ok &= renderer.calculate_layout(&legend, area).is_ok();
        x += 43;
    }
    ok
}

fn layout_areas(sum: &mut DataSum) -> bool {
    use embedded_charts::chart::traits::Margins;
    use embedded_charts::layout::{ChartLayout, ComponentPositioning, LegendPosition, Viewport};
    let total = black_box(Rectangle::new(Point::new(-3, 5), Size::new(317, 239)));
    let child = black_box(Size::new(37, 21));
    for position in [
        LegendPosition::Top,
        LegendPosition::Right,
        LegendPosition::Bottom,
        LegendPosition::Left,
    ] {
        let layout = ChartLayout::new(total)
            .with_margins(Margins::all(black_box(7)))
            .with_title(black_box(13))
            .and_then(|l| l.with_legend(position, child))
            .and_then(|l| l.with_x_axis(black_box(17)))
            .and_then(|l| l.with_y_axis(black_box(29)));
        let Ok(layout) = layout else { return false };
        sum.bool(layout.validate().is_ok());
        rect(sum, layout.chart_area());
        for area in [
            layout.title_area,
            layout.legend_area,
            layout.x_axis_area,
            layout.y_axis_area,
        ] {
            match area {
                Some(a) => rect(sum, a),
                None => sum.bool(false),
            }
        }
    }
    for zoom in black_box([1.0f32, 1.7, 0.3, 23.9]) {
        let view = Viewport::new(total)
            .with_zoom(zoom)
            .with_offset(black_box(Point::new(11, -7)));
        let data = black_box(Rectangle::new(Point::new(-100, -50), Size::new(1001, 777)));
        let p = view.transform_point(black_box(Point::new(333, 111)), data);
        point(sum, p);
        sum.bool(view.is_point_visible(p));
        rect(sum, view.visible_data_bounds(data));
    }
    point(sum, ComponentPositioning::center_in_container(child, total));
    point(
        sum,
        ComponentPositioning::align_top_left(total, black_box(3)),
    );
    point(
        sum,
        ComponentPositioning::align_top_right(child, total, black_box(3)),
    );
    point(
        sum,
        ComponentPositioning::align_bottom_left(child, total, black_box(3)),
    );
    point(
        sum,
        ComponentPositioning::align_bottom_right(child, total, black_box(3)),
    );
    let across = ComponentPositioning::distribute_horizontal(&[child; 3], total, black_box(5));
    let down = ComponentPositioning::distribute_vertical(&[child; 3], total, black_box(5));
    let (Ok(across), Ok(down)) = (across, down) else {
        return false;
    };
    for p in across.iter().chain(down.iter()) {
        point(sum, *p);
    }
    true
}

const CLOUD: [(f32, f32); 12] = [
    (0.0, 2.0),
    (1.3, 9.1),
    (1.5, 9.0),
    (3.7, 4.2),
    (4.1, 15.0),
    (6.0, 7.7),
    (6.2, 7.9),
    (7.9, -3.0),
    (9.4, 12.3),
    (10.0, 30.0),
    (11.6, 6.0),
    (13.0, 11.0),
];

fn cloud() -> Option<embedded_charts::data::StaticDataSeries<embedded_charts::data::Point2D, 256>> {
    use embedded_charts::data::{Point2D, StaticDataSeries};
    let mut data = StaticDataSeries::new();
    for (x, y) in black_box(CLOUD) {
        data.push(Point2D::new(x, y)).ok()?;
    }
    Some(data)
}

fn scatter_connected(fb: &mut FrameBuffer) -> bool {
    use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
    use embedded_charts::chart::{
        BorderStyle, Chart, ConnectionStyle, LinePattern, PointShape, ScatterChart,
    };
    let Some(data) = cloud() else { return false };
    let mut ok = true;
    let patterns = [
        LinePattern::Solid,
        LinePattern::Dashed,
        LinePattern::Dotted,
        LinePattern::Solid,
    ];
    for (i, pattern) in patterns.into_iter().enumerate() {
        let x = LinearAxis::<f32, Rgb565>::new(
            0.5,
            12.0,
            AxisOrientation::Horizontal,
            AxisPosition::Bottom,
        );
        let y = LinearAxis::<f32, Rgb565>::new(
            0.0,
            17.0,
            AxisOrientation::Vertical,
            AxisPosition::Left,
        );
        let chart = ScatterChart::<Rgb565>::builder()
            .with_connections(ConnectionStyle {
                color: Rgb565::GREEN,
                width: black_box(1 + (i as u32 % 3)),
                pattern: black_box(pattern),
            })
            .point_shape(PointShape::Circle)
            .point_size(black_box(5))
            .point_border(BorderStyle {
                color: Rgb565::RED,
                width: 1,
            })
            .with_x_axis(x)
            .with_y_axis(y)
            .background_color(Rgb565::BLUE)
            .build();
        let Ok(chart) = chart else { return false };
        let area = Rectangle::new(
            Point::new((i as i32 % 2) * 64, (i as i32 / 2) * 32),
            Size::new(64, 32),
        );
        ok &= chart
            .draw(&data, chart.config(), black_box(area), fb)
            .is_ok();
    }
    ok
}

fn scatter_mapped(fb: &mut FrameBuffer) -> bool {
    use embedded_charts::chart::{
        Chart, CollisionSettings, CollisionStrategy, ColorMapping, ColorMappingStrategy,
        ScatterChart,
    };
    let Some(data) = cloud() else { return false };
    let palette = [
        Rgb565::RED,
        Rgb565::GREEN,
        Rgb565::BLUE,
        Rgb565::YELLOW,
        Rgb565::CYAN,
    ];
    let cases = [
        (ColorMappingStrategy::ValueBased, CollisionStrategy::Hide),
        (ColorMappingStrategy::IndexBased, CollisionStrategy::Offset),
        (
            ColorMappingStrategy::DistanceBased,
            CollisionStrategy::Merge,
        ),
        (ColorMappingStrategy::DistanceBased, CollisionStrategy::None),
    ];
    let mut ok = true;
    for (i, (strategy, collision)) in cases.into_iter().enumerate() {
        let Ok(colors) = embedded_charts::heapless::Vec::from_slice(&palette) else {
            return false;
        };
        let chart = ScatterChart::<Rgb565>::builder()
            .point_size(black_box(7))
            .with_color_mapping(ColorMapping {
                colors,
                strategy: black_box(strategy),
            })
            .with_collision_detection(CollisionSettings {
                enabled: true,
                min_distance: black_box(3),
                strategy: black_box(collision),
            })
            .build();
        let Ok(chart) = chart else { return false };
        let area = Rectangle::new(
            Point::new((i as i32 % 2) * 64, (i as i32 / 2) * 32),
            Size::new(64, 32),
        );
        ok &= chart
            .draw(&data, chart.config(), black_box(area), fb)
            .is_ok();
    }
    ok
}

fn grid_builders(fb: &mut FrameBuffer) -> bool {
    use embedded_charts::axes::{AxisOrientation, AxisPosition, LinearAxis};
    use embedded_charts::grid::{
        CustomGridBuilder, Grid, GridBuilder, GridLineStyle, GridSpacing, LinearGridBuilder,
        TickBasedGridBuilder,
    };
    let area = |i: i32| black_box(Rectangle::new(Point::new(i * 32, 0), Size::new(31, 31)));
    let mut ok = true;
    let presets = [
        GridBuilder::<Rgb565>::new()
            .horizontal_custom(black_box(&[3, 11, 27]))
            .vertical_custom(black_box(&[5, 19]))
            .dashed()
            .build(),
        GridBuilder::<Rgb565>::new()
            .horizontal_linear(GridSpacing::DataUnits(black_box(2.5)))
            .vertical_linear(GridSpacing::Auto)
            .professional()
            .opacity(black_box(0.6))
            .build(),
        GridBuilder::<Rgb565>::new()
            .horizontal_tick_based_f32()
            .vertical_tick_based_i32()
            .minimal()
            .build(),
    ];
    for (i, grid) in presets.iter().enumerate() {
        ok &= grid.draw(area(i as i32), fb).is_ok();
    }
    let custom = CustomGridBuilder::<Rgb565>::horizontal()
        .evenly_spaced(black_box(2), black_box(29), black_box(5))
        .add_lines(black_box(&[7]))
        .build();
    ok &= custom.draw(area(3), fb).is_ok();
    let lower = |i: i32| black_box(Rectangle::new(Point::new(i * 32, 32), Size::new(31, 31)));
    let tick = TickBasedGridBuilder::<f32, Rgb565>::vertical()
        .major_ticks_only(false)
        .build();
    ok &= tick.draw(lower(0), fb).is_ok();
    let linear = LinearGridBuilder::<Rgb565>::horizontal()
        .spacing_pixels(black_box(6))
        .build();
    ok &= linear.draw(lower(1), fb).is_ok();
    let axis = LinearAxis::<f32, Rgb565>::new(
        -3.0,
        black_box(17.5),
        AxisOrientation::Horizontal,
        AxisPosition::Bottom,
    );
    let system = GridBuilder::<Rgb565>::new()
        .vertical_tick_based_f32()
        .horizontal_tick_based_f32()
        .build();
    ok &= system
        .draw_with_axes(lower(2), Some(&axis), None::<&()>.map(|_| &axis), fb)
        .is_ok();
    let dash_dot = TickBasedGridBuilder::<f32, Rgb565>::horizontal()
        .style({
            let mut s = embedded_charts::grid::GridStyle::<Rgb565>::professional();
            s.major.line = GridLineStyle::new(
                embedded_charts::style::LineStyle::solid(Rgb565::RED)
                    .pattern(embedded_charts::style::LinePattern::DashDot),
            );
            s
        })
        .build();
    ok &= dash_dot.draw(lower(3), fb).is_ok();
    ok
}

fn render_primitives(fb: &mut FrameBuffer) -> bool {
    use embedded_charts::render::{ChartRenderer, ClippingRenderer, PrimitiveRenderer};
    use embedded_charts::style::{FillStyle, LineStyle, StrokeStyle};
    let stroke = StrokeStyle::new(Rgb565::YELLOW, 2);
    let line = LineStyle::solid(Rgb565::GREEN);
    let fill = FillStyle::solid(Rgb565::BLUE);
    let p = |x, y| black_box(Point::new(x, y));
    let mut ok = ChartRenderer::draw_line(p(0, 0), p(127, 17), &line, fb).is_ok();
    ok &= ChartRenderer::draw_polyline(&[p(0, 20), p(9, 40), p(17, 22), p(30, 63)], &line, fb)
        .is_ok();
    let r = black_box(Rectangle::new(Point::new(34, 20), Size::new(21, 15)));
    ok &= ChartRenderer::draw_rectangle(r, Some(&stroke), Some(&fill), fb).is_ok();
    ok &= ChartRenderer::draw_circle(p(75, 30), black_box(19), Some(&stroke), Some(&fill), fb)
        .is_ok();
    let g = black_box(Rectangle::new(Point::new(90, 2), Size::new(37, 29)));
    ok &= ChartRenderer::draw_grid(g, black_box(Size::new(7, 5)), &line, fb).is_ok();
    ok &= PrimitiveRenderer::draw_triangle(
        p(95, 35),
        p(126, 41),
        p(101, 62),
        Some(&stroke),
        None,
        fb,
    )
    .is_ok();
    ok &= PrimitiveRenderer::draw_triangle(p(60, 45), p(90, 50), p(70, 63), None, Some(&fill), fb)
        .is_ok();
    ok &= PrimitiveRenderer::draw_diamond(p(45, 50), black_box(9), Some(&stroke), Some(&fill), fb)
        .is_ok();
    let bounds = black_box(Rectangle::new(Point::new(20, 10), Size::new(80, 40)));
    for (a, b) in [
        (p(-50, -13), p(200, 77)),
        (p(0, 30), p(127, 31)),
        (p(64, -100), p(66, 100)),
        (p(0, 0), p(5, 63)),
    ] {
        if let Some((a, b)) = ClippingRenderer::clip_line(a, b, bounds) {
            ok &= ClippingRenderer::is_point_visible(a, bounds)
                || ClippingRenderer::is_rectangle_visible(r, bounds);
            ok &= ChartRenderer::draw_line(a, b, &LineStyle::solid(Rgb565::RED), fb).is_ok();
        }
    }
    ok
}

fn axis_all_sides(fb: &mut FrameBuffer) -> bool {
    use embedded_charts::axes::{presets, Axis, AxisOrientation, AxisPosition, LinearAxisBuilder};
    let area = black_box(Rectangle::new(Point::new(24, 10), Size::new(80, 44)));
    let mut ok = true;
    for (orientation, position) in [
        (AxisOrientation::Horizontal, AxisPosition::Top),
        (AxisOrientation::Vertical, AxisPosition::Right),
    ] {
        let axis = LinearAxisBuilder::<f32, Rgb565>::new(orientation, position)
            .range(black_box(-7.3), black_box(41.9))
            .tick_count(black_box(5))
            .with_minor_ticks(black_box(4))
            .professional_style()
            .build();
        let Ok(axis) = axis else { return false };
        ok &= axis.draw(area, fb).is_ok();
        ok &= axis.required_space() > 0;
    }
    let Ok(x) = presets::professional_x_axis(black_box(0i32), black_box(97)).build() else {
        return false;
    };
    ok &= x.draw(area, fb).is_ok();
    let Ok(y) = presets::minimal_y_axis(black_box(0.001f32), black_box(0.0173)).build() else {
        return false;
    };
    ok &= y.draw(area, fb).is_ok();
    ok
}

/// The renderers own their display, so lend them a borrowed one.
struct Ref<'a, T>(&'a mut T);

impl<T: Dimensions> Dimensions for Ref<'_, T> {
    fn bounding_box(&self) -> Rectangle {
        self.0.bounding_box()
    }
}

impl<T: embedded_graphics::draw_target::DrawTarget> embedded_graphics::draw_target::DrawTarget
    for Ref<'_, T>
{
    type Color = T::Color;
    type Error = T::Error;
    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = embedded_graphics::Pixel<T::Color>>,
    {
        self.0.draw_iter(pixels)
    }
}

fn optimized_renderers(fb: &mut FrameBuffer) -> bool {
    use embedded_charts::render::{EPaperRenderer, OLEDRenderer, OptimizedRenderer, TFTRenderer};
    use embedded_graphics::draw_target::DrawTargetExt;
    let p = |x, y| black_box(Point::new(x, y));
    let r = |x, y| black_box(Rectangle::new(Point::new(x, y), Size::new(17, 9)));
    let mut ok = true;
    {
        let mut tft = TFTRenderer::new(Ref(&mut *fb));
        tft.begin_batch();
        for w in [1, 4] {
            ok &= tft
                .draw_line_optimized(p(2, 3 + w as i32), p(61, 29), Rgb565::RED, w)
                .is_ok();
        }
        ok &= tft
            .draw_filled_rect_optimized(r(3, 40), Rgb565::GREEN)
            .is_ok();
        tft.end_batch();
    }
    let mut mono = fb.color_converted::<BinaryColor>();
    {
        let mut oled = OLEDRenderer::new(Ref(&mut mono));
        ok &= oled
            .draw_line_optimized(p(64, 1), p(125, 30), BinaryColor::On, 3)
            .is_ok();
        ok &= oled
            .draw_filled_rect_optimized(r(70, 35), BinaryColor::On)
            .is_ok();
    }
    {
        let mut paper = EPaperRenderer::new(Ref(&mut mono));
        paper.begin_batch();
        ok &= paper
            .draw_line_optimized(p(64, 62), p(127, 33), BinaryColor::On, 2)
            .is_ok();
        ok &= paper
            .draw_filled_rect_optimized(r(100, 45), BinaryColor::On)
            .is_ok();
        paper.end_batch();
    }
    ok
}

fn series_ops(sum: &mut DataSum) -> bool {
    use embedded_charts::data::{
        calculate_multi_series_bounds, DataPoint, DataSeries, FloatBounds, IntPoint, MultiSeries,
        Point2D, SlidingWindowSeries, StaticDataSeries,
    };
    let mut big = StaticDataSeries::<Point2D, 256>::new();
    let mut small = StaticDataSeries::<Point2D, 16>::new();
    for i in 0..97u32 {
        let k = black_box(i);
        let p = Point2D::new(((k * 37) % 97) as f32 / 7.0, ((k * 61) % 89) as f32 - 40.5);
        if big.push(p).is_err() {
            return false;
        }
        if i < 11 && small.push(p).is_err() {
            return false;
        }
    }
    let mut multi = MultiSeries::<Point2D, 4, 16>::new();
    sum.bool(multi.add_series(small.clone()).is_ok());
    let tuples = black_box([(-2.5f32, 100.25f32), (13.0, -77.5), (0.1, 0.2)]);
    let Ok(other) = StaticDataSeries::<Point2D, 16>::from_tuples(&tuples) else {
        return false;
    };
    sum.bool(multi.add_series(other.clone()).is_ok());
    let Ok(b) = multi.combined_bounds() else {
        return false;
    };
    for v in [b.min_x, b.max_x, b.min_y, b.max_y, b.width(), b.height()] {
        sum.f32(v);
    }
    sum.bool(b.contains(&Point2D::new(black_box(1.0), 1.0)));
    let Ok(m) = calculate_multi_series_bounds([small.iter(), other.iter()].into_iter()) else {
        return false;
    };
    let float = FloatBounds {
        min_x: m.min_x,
        max_x: m.max_x,
        min_y: m.min_y,
        max_y: m.max_y,
    };
    for f in [float.nice_bounds(), float.with_padding(black_box(7.5))] {
        for v in [f.min_x, f.max_x, f.min_y, f.max_y] {
            sum.f32(v);
        }
    }
    // Sorting needs `Ord` coordinates, so it is only there for integer points.
    let mut ints = StaticDataSeries::<IntPoint, 64>::new();
    let mut few = StaticDataSeries::<IntPoint, 16>::new();
    for i in 0..59i32 {
        let k = black_box(i);
        let p = IntPoint::new((k * 37) % 59 - 20, (k * 61) % 53 - 7);
        if ints.push(p).is_err() || (i < 11 && few.push(p).is_err()) {
            return false;
        }
    }
    ints.sort_by_x();
    few.sort_by_x();
    for p in few.iter().chain(ints.iter()) {
        sum.i32(p.x);
        sum.i32(p.y);
    }
    ints.sort_by_y();
    few.sort_by_y();
    for p in few.iter().chain(ints.iter()) {
        sum.i32(p.y);
        sum.f32(p.to_f32().x);
    }
    let mut last = Point2D::new(0.0, 0.0);
    for p in small.iter().chain(big.iter()) {
        sum.f32(p.x());
        sum.f32(p.distance_to(&last));
        last = p;
    }
    let mut window = SlidingWindowSeries::<Point2D, 8>::new();
    for p in big.iter().take(21) {
        window.push(p);
    }
    for p in window.iter_chronological() {
        sum.f32(p.x);
    }
    sum.usize(DataSeries::len(&window));
    true
}

fn animated_charts(fb: &mut FrameBuffer) -> bool {
    use embedded_charts::animation::Interpolatable;
    use embedded_charts::chart::{
        AnimatedBarChart, AnimatedChart, AnimatedLineChart, AnimatedStackedBarChart,
        AnimatedStackedLineChart, Chart, StackedData,
    };
    use embedded_charts::data::{Point2D, StaticDataSeries};
    let Some(data) = cloud() else { return false };
    let area = |x, y| black_box(Rectangle::new(Point::new(x, y), Size::new(63, 31)));
    let Ok(bar) = AnimatedBarChart::<Rgb565>::builder().build() else {
        return false;
    };
    let mut ok = bar.draw(&data, bar.config(), area(0, 0), fb).is_ok();
    let Ok(line) = AnimatedLineChart::<Rgb565>::builder().build() else {
        return false;
    };
    ok &= line.draw(&data, line.config(), area(64, 0), fb).is_ok();
    let mut from = StackedData::<Point2D, 256>::new();
    let mut to = StackedData::<Point2D, 256>::new();
    for layer in 0..2u32 {
        let (mut a, mut b) = (StaticDataSeries::new(), StaticDataSeries::new());
        for i in 0..5u32 {
            let k = black_box(i + layer * 3) as f32;
            if a.push(Point2D::new(i as f32, k + 1.0)).is_err()
                || b.push(Point2D::new(i as f32, 9.0 - k * 0.7)).is_err()
            {
                return false;
            }
        }
        if from.add_layer(a, "a", Rgb565::RED).is_err()
            || to.add_layer(b, "a", Rgb565::RED).is_err()
        {
            return false;
        }
    }
    let progress = black_box(37u8);
    let Ok(stacked) = AnimatedStackedBarChart::<Rgb565>::builder().build() else {
        return false;
    };
    let t = f32::from(progress) / 100.0;
    let Some(mid) = from.clone().interpolate(to.clone(), t) else {
        return false;
    };
    if let Ok(layers) = mid.calculate_cumulative() {
        ok &= !layers.is_empty();
    } else {
        return false;
    }
    ok &= stacked
        .draw_animated(&mid, stacked.config(), area(0, 32), fb, progress)
        .is_ok();
    let Ok(lines) = AnimatedStackedLineChart::<Rgb565>::builder().build() else {
        return false;
    };
    ok &= lines
        .draw_animated(&mid, lines.config(), area(64, 32), fb, progress)
        .is_ok();
    ok
}

fn ticks_and_curves(sum: &mut DataSum) -> bool {
    use embedded_charts::axes::{
        calculate_nice_range, CustomTickGenerator, LogTickGenerator, RangeCalculationConfig,
        TickGenerator,
    };
    use embedded_charts::data::Point2D;
    use embedded_charts::math::interpolation::{
        CurveInterpolator, InterpolationConfig, InterpolationType,
    };
    for (lo, hi) in black_box([
        (0.3f32, 97.0f32),
        (-12.5, -0.7),
        (1003.0, 1017.0),
        (5.0, 5.0),
    ]) {
        let (a, b) = calculate_nice_range(lo, hi, RangeCalculationConfig::default());
        sum.f32(a);
        sum.f32(b);
        for t in LogTickGenerator::new().generate_ticks(lo.max(0.01), hi.max(100.0), 8) {
            sum.f32(t.value);
        }
        let custom = CustomTickGenerator::<f32>::new()
            .add_major_tick(lo, "a")
            .add_minor_tick(hi);
        for t in custom.generate_ticks(lo, hi, 8) {
            sum.f32(t.value);
        }
    }
    let points = black_box([
        Point2D::new(0.0, 1.0),
        Point2D::new(1.0, 7.5),
        Point2D::new(2.5, -3.0),
        Point2D::new(4.0, 2.0),
        Point2D::new(7.0, 9.0),
    ]);
    for kind in [
        InterpolationType::Linear,
        InterpolationType::CubicSpline,
        InterpolationType::CatmullRom,
        InterpolationType::Bezier,
    ] {
        let config = InterpolationConfig::new(black_box(kind));
        let Ok(out) = CurveInterpolator::interpolate(&points, &config) else {
            return false;
        };
        let Ok(smooth) = CurveInterpolator::smooth_series(&points, black_box(0.5), black_box(3))
        else {
            return false;
        };
        for p in out.iter().chain(smooth.iter()) {
            sum.f32(p.x);
            sum.f32(p.y);
        }
    }
    true
}

/// A frame buffer that says it is very wide, as a long strip display would.
struct Wide<'a>(&'a mut FrameBuffer);

impl Dimensions for Wide<'_> {
    fn bounding_box(&self) -> Rectangle {
        Rectangle::new(Point::zero(), Size::new(black_box(9000), 64))
    }
}

impl embedded_graphics::draw_target::DrawTarget for Wide<'_> {
    type Color = Rgb565;
    type Error = <FrameBuffer as embedded_graphics::draw_target::DrawTarget>::Error;
    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = embedded_graphics::Pixel<Rgb565>>,
    {
        self.0.draw_iter(pixels)
    }
}

fn gauge_wide_target(fb: &mut FrameBuffer) -> bool {
    use embedded_charts::chart::{Chart, GaugeChart, GaugeType, NeedleShape};
    let chart = GaugeChart::<Rgb565>::builder()
        .gauge_type(GaugeType::ThreeQuarter)
        .value_range(0.0, 100.0)
        .radius(black_box(30))
        .add_threshold_zone(60.0, 100.0, Rgb565::RED)
        .needle_style(NeedleShape::Line, Rgb565::WHITE, 0.8, black_box(3))
        .build();
    let Ok(chart) = chart else { return false };
    let mut data =
        embedded_charts::data::StaticDataSeries::<embedded_charts::data::Point2D, 1>::new();
    if data
        .push(embedded_charts::data::Point2D::new(0.0, black_box(73.0)))
        .is_err()
    {
        return false;
    }
    let area = black_box(Rectangle::new(Point::new(32, 0), Size::new(64, 64)));
    chart
        .draw(&data, chart.config(), area, &mut Wide(fb))
        .is_ok()
}

fn styled_charts(fb: &mut FrameBuffer) -> bool {
    use embedded_charts::chart::{
        BarChart, Chart, ChartBuilder, ColorRamp, HeatmapChart, HeatmapData, LineChart,
        MarkerShape, MarkerStyle, PieChart,
    };
    use embedded_charts::data::{Point2D, StaticDataSeries};
    use embedded_charts::style::LineStyle;
    let Some(data) = cloud() else { return false };
    let area = |x, y| black_box(Rectangle::new(Point::new(x, y), Size::new(63, 31)));
    let Ok(bar) = BarChart::<Rgb565>::builder()
        .background_color(Rgb565::BLUE)
        .with_border(embedded_charts::style::BorderStyle::new(LineStyle::solid(
            Rgb565::WHITE,
        )))
        .build()
    else {
        return false;
    };
    let mut ok = bar.draw(&data, bar.config(), area(0, 0), fb).is_ok();
    let Ok(line) = LineChart::<Rgb565>::builder()
        .background_color(Rgb565::BLUE)
        .with_markers(MarkerStyle {
            shape: black_box(MarkerShape::Triangle),
            color: Rgb565::RED,
            size: black_box(7),
            visible: true,
        })
        .build()
    else {
        return false;
    };
    ok &= line.draw(&data, line.config(), area(64, 0), fb).is_ok();
    let Ok(pie) = PieChart::<Rgb565>::builder()
        .with_title("t")
        .background_color(Rgb565::BLUE)
        .build()
    else {
        return false;
    };
    let mut slices = StaticDataSeries::<Point2D, 256>::new();
    for v in black_box([3.0f32, 5.0, 2.0]) {
        if slices.push(Point2D::new(0.0, v)).is_err() {
            return false;
        }
    }
    ok &= pie.draw(&slices, pie.config(), area(0, 32), fb).is_ok();
    let grid = HeatmapData::from_rows(black_box([
        [0.0f32, 1.0, 2.5, 3.0],
        [4.0, 5.5, 6.0, 7.0],
        [8.0, 9.5, 10.0, 11.0],
    ]));
    let Ok(ramp) = ColorRamp::<Rgb565, 4>::from_colors(&black_box([Rgb565::BLUE, Rgb565::RED]))
    else {
        return false;
    };
    for t in black_box([0.0f32, 0.13, 0.5, 0.87, 1.0]) {
        ok &= ramp.color_at_blended(t).is_some();
    }
    let Ok(heat) = HeatmapChart::<Rgb565, 4>::builder()
        .ramp(ramp.clone())
        .cell_border(Rgb565::WHITE, 1)
        .background(Rgb565::GREEN)
        .build()
    else {
        return false;
    };
    ok &= heat.draw(&grid, area(64, 32), fb).is_ok();
    for (i, t) in black_box([0.1f32, 0.4, 0.73, 0.99]).into_iter().enumerate() {
        if let Some(c) = ramp.color_at_blended(t) {
            ok &= embedded_charts::render::ChartRenderer::clear_area(
                Rectangle::new(Point::new(i as i32 * 3, 62), Size::new(3, 2)),
                c,
                fb,
            )
            .is_ok();
        }
    }
    ok
}

fn math_wrappers(sum: &mut DataSum) -> bool {
    use embedded_charts::math::{Math, NumericConversion};
    for v in black_box([0.0f32, 0.4, 1.0, -2.5, 7.25, 33.3, -0.001]) {
        let n = v.to_number();
        let m = black_box(3.5f32).to_number();
        for r in [
            Math::abs(n),
            Math::min(n, m),
            Math::max(n, m),
            Math::ceil(n),
            Math::floor(n),
            Math::tan(n),
            Math::to_radians(n),
            Math::to_degrees(n),
            Math::atan2(n, m),
            Math::atan2(m, n),
        ] {
            sum.f32(f32::from_number(r));
        }
    }
    true
}

fn legend_boxes(sum: &mut DataSum) -> bool {
    use embedded_charts::legend::{
        CompactLegendBuilder, CustomLegendBuilder, Legend, LegendBuilder, LegendEntryType,
        LegendMargins, LegendPosition, PositionCalculator, StandardLegendBuilder,
    };
    let entry = || LegendEntryType::Bar {
        color: Rgb565::RED,
        border_color: None,
        border_width: 0,
    };
    let Ok(standard) = StandardLegendBuilder::<Rgb565>::new()
        .add_bar_entry("one", Rgb565::RED)
        .and_then(|b| b.add_entry("seventeen", entry()))
    else {
        return false;
    };
    let Ok(standard) = standard.build() else {
        return false;
    };
    let Ok(compact) = CompactLegendBuilder::<Rgb565>::new().add_simple_entry("ab", Rgb565::RED)
    else {
        return false;
    };
    let Ok(compact) = compact.build() else {
        return false;
    };
    let Ok(custom) = CustomLegendBuilder::<Rgb565>::new()
        .symbol_size(black_box(11))
        .build()
    else {
        return false;
    };
    size(sum, standard.calculate_size());
    size(sum, compact.calculate_size());
    size(sum, custom.calculate_size());
    let chart = black_box(Rectangle::new(Point::new(3, -2), Size::new(301, 211)));
    let calc = PositionCalculator::new(chart, chart)
        .with_margins(black_box(LegendMargins::new(3, 5, 7, 9)));
    let legend = standard.calculate_size();
    for position in [
        LegendPosition::Top,
        LegendPosition::Bottom,
        LegendPosition::Left,
        LegendPosition::Right,
        LegendPosition::TopLeft,
        LegendPosition::TopRight,
        LegendPosition::BottomLeft,
        LegendPosition::BottomRight,
        LegendPosition::Floating(Point::new(13, 17)),
    ] {
        match calc.calculate_legend_rect(black_box(position), legend) {
            Ok(r) => rect(sum, r),
            Err(_) => sum.bool(false),
        }
        match calc.calculate_adjusted_plot_area(position, legend) {
            Ok(r) => rect(sum, r),
            Err(_) => sum.bool(false),
        }
        sum.bool(calc.validate_legend_fit(position, legend).is_ok());
    }
    true
}
