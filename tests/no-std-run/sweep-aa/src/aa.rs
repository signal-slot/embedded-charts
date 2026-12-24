//! The anti-aliased cases: the functions of `render::aa` and every chart with
//! an `anti_alias` option.

use crate::{
    cases::{area, color, Draw},
    frame::Frame,
    rng::{Rng, Scale},
};
use embedded_charts::{
    animation::{ChartAnimator, EasingFunction},
    chart::{self, AnimatedChart, AnimatedLineChart},
    prelude::*,
    render::aa::{
        draw_aa_polyline, draw_aa_polyline_iter, draw_aa_ring, fill_aa_circle, fill_aa_sector,
        AntiAlias,
    },
};

/// Every anti-aliased mark and chart.
pub const MARKS: [(&str, Draw); 12] = [
    ("aa_line", line),
    ("aa_polyline", polyline),
    ("aa_polyline_iter", polyline_iter),
    ("aa_circle", circle),
    ("aa_ring", ring),
    ("aa_sector", sector),
    ("aa_line_chart", line_chart),
    ("aa_smoothed_chart", smoothed_chart),
    ("aa_animated_chart", animated_chart),
    ("aa_pie_chart", pie_chart),
    ("aa_donut_chart", donut_chart),
    ("aa_scatter_chart", scatter_chart),
];

type Series = StaticDataSeries<Point2D, 256>;

/// The colour to blend against: black like the frame, or any.
fn background(rng: &mut Rng) -> Rgb565 {
    if rng.one_in(2) {
        Rgb565::BLACK
    } else {
        color(rng)
    }
}

/// A place in the frame or a little outside, in steps of a fraction of a pixel.
fn place(rng: &mut Rng) -> (f32, f32) {
    let div = rng.pick(&[1, 2, 7, 64, 1000]);
    (
        rng.real(-20 * div, 148 * div, div),
        rng.real(-16 * div, 80 * div, div),
    )
}

/// A length from 0 to `max` pixels.
fn length(rng: &mut Rng, max: i32) -> f32 {
    let div = rng.pick(&[1, 2, 7, 64, 1000]);
    rng.real(0, max * div, div)
}

/// The library's result for a target that cannot fail.
fn done(result: Result<(), core::convert::Infallible>) -> ChartResult<()> {
    let Ok(()) = result;
    Ok(())
}

/// One to three single segments; some are shorter than two pixels.
fn line(rng: &mut Rng, frame: &mut Frame) -> ChartResult<()> {
    let aa = AntiAlias::over(background(rng));
    for _ in 0..rng.uint(1, 3) {
        let a = place(rng);
        let b = if rng.one_in(6) {
            (a.0 + length(rng, 1), a.1 + length(rng, 1))
        } else {
            place(rng)
        };
        let width = length(rng, 7);
        done(draw_aa_polyline(&[a, b], width, color(rng), &aa, frame))?;
    }
    Ok(())
}

fn polyline(rng: &mut Rng, frame: &mut Frame) -> ChartResult<()> {
    let aa = AntiAlias::over(background(rng));
    let points: [(f32, f32); 12] = core::array::from_fn(|_| place(rng));
    let used = &points[..rng.uint(2, 12) as usize];
    let width = length(rng, 6);
    done(draw_aa_polyline(used, width, color(rng), &aa, frame))
}

/// Short steps from left to right, as a chart draws them.
fn polyline_iter(rng: &mut Rng, frame: &mut Frame) -> ChartResult<()> {
    let aa = AntiAlias::over(Rgb565::BLACK).with_background(background(rng));
    let ys: [f32; 40] = core::array::from_fn(|_| rng.real(-200, 6600, 100));
    let step = rng.real(10, 160, 20);
    let n = rng.uint(2, 40) as usize;
    let points = ys[..n].iter().zip(0u8..);
    let points = points.map(|(&y, i)| (f32::from(i) * step, y));
    let width = length(rng, 4);
    done(draw_aa_polyline_iter(points, width, color(rng), &aa, frame))
}

fn circle(rng: &mut Rng, frame: &mut Frame) -> ChartResult<()> {
    let aa = AntiAlias::over(background(rng));
    for _ in 0..rng.uint(1, 4) {
        let (center, radius) = (place(rng), length(rng, 40));
        done(fill_aa_circle(center, radius, color(rng), &aa, frame))?;
    }
    Ok(())
}

fn ring(rng: &mut Rng, frame: &mut Frame) -> ChartResult<()> {
    let aa = AntiAlias::over(background(rng));
    for _ in 0..rng.uint(1, 3) {
        let (center, outer) = (place(rng), length(rng, 40));
        // Up to a hole a little larger than the disc.
        let inner = outer * rng.real(0, 105, 100);
        done(draw_aa_ring(center, outer, inner, color(rng), &aa, frame))?;
    }
    Ok(())
}

/// Slices and ring segments; the angles span several turns either way.
fn sector(rng: &mut Rng, frame: &mut Frame) -> ChartResult<()> {
    let aa = AntiAlias::over(background(rng));
    for _ in 0..rng.uint(1, 3) {
        let (center, outer) = (place(rng), length(rng, 50));
        let inner = if rng.one_in(2) { 0.0 } else { length(rng, 30) };
        let start = rng.real(-2000, 2000, 100);
        // A thin slice, or any.
        let end = if rng.one_in(4) {
            start + rng.real(1, 100, 1000)
        } else {
            rng.real(-2000, 2000, 100)
        };
        let color = color(rng);
        done(fill_aa_sector(
            center, outer, inner, start, end, color, &aa, frame,
        ))?;
    }
    Ok(())
}

fn margins(rng: &mut Rng) -> Margins {
    let mut side = || rng.uint(0, 8);
    Margins::new(side(), side(), side(), side())
}

/// `n` points with growing x in uneven steps.
fn walk(rng: &mut Rng, n: u32, y: Scale) -> ChartResult<Series> {
    let mut data = Series::new();
    let div = rng.pick(&[1, 3, 10, 64]);
    let mut x = rng.int(-200, 200);
    for _ in 0..n {
        data.push(Point2D::new(x as f32 / div as f32, y.value(rng)))?;
        x += rng.int(1, 40);
    }
    Ok(data)
}

fn markers(rng: &mut Rng) -> MarkerStyle<Rgb565> {
    MarkerStyle {
        shape: rng.pick(&[
            MarkerShape::Circle,
            MarkerShape::Square,
            MarkerShape::Diamond,
            MarkerShape::Triangle,
        ]),
        size: rng.uint(1, 9),
        color: color(rng),
        visible: true,
    }
}

fn line_builder(rng: &mut Rng) -> LineChartBuilder<Rgb565> {
    let mut b = LineChart::builder()
        .line_color(color(rng))
        .line_width(rng.uint(1, 6))
        .anti_alias(background(rng));
    if rng.one_in(2) {
        b = b.margins(margins(rng));
    }
    if rng.one_in(3) {
        b = b.fill_area(color(rng));
    }
    if rng.one_in(3) {
        b = b.with_markers(markers(rng));
    }
    if rng.one_in(4) {
        b = b.background_color(color(rng));
    }
    b
}

fn view(rng: &mut Rng) -> Rectangle {
    area(rng, Size::new(24, 24))
}

fn line_chart(rng: &mut Rng, frame: &mut Frame) -> ChartResult<()> {
    let (n, y) = (rng.uint(2, 40), rng.scale());
    let data = walk(rng, n, y)?;
    let chart = line_builder(rng).build()?;
    chart.draw(&data, chart.config(), view(rng), frame)
}

/// At most 15 points: with 16 subdivisions the chart has room for no more.
fn smoothed_chart(rng: &mut Rng, frame: &mut Frame) -> ChartResult<()> {
    let (n, y) = (rng.uint(2, 15), rng.scale());
    let data = walk(rng, n, y)?;
    let chart = line_builder(rng)
        .smooth(true)
        .smooth_subdivisions(rng.uint(1, 16))
        .build()?;
    chart.draw(&data, chart.config(), view(rng), frame)
}

/// A frame of the transition between two series.
fn animated_chart(rng: &mut Rng, frame: &mut Frame) -> ChartResult<()> {
    let (n, y) = (rng.uint(2, 15), rng.scale());
    let (from, to) = (walk(rng, n, y)?, walk(rng, n, y)?);
    let easing = rng.pick(&[
        EasingFunction::Linear,
        EasingFunction::EaseIn,
        EasingFunction::EaseOut,
        EasingFunction::EaseInOut,
    ]);
    let animator = ChartAnimator::new(from, to, easing);
    let progress = rng.uint(0, 100) as u8;
    let data = AnimatedLineChart::<Rgb565>::interpolate_with_animator(&animator, progress)
        .ok_or(ChartError::InvalidConfiguration)?;
    let chart = AnimatedLineChart::builder()
        .line_color(color(rng))
        .line_width(rng.uint(1, 6))
        .anti_alias(background(rng))
        .smooth(rng.one_in(2))
        .margins(margins(rng))
        .build()?;
    chart.draw_animated(&data, chart.config(), view(rng), frame, progress)
}

/// The slices and everything but the hole.
fn pie_parts(rng: &mut Rng) -> ChartResult<(Series, PieChartBuilder<Rgb565>)> {
    let (n, y) = (rng.uint(1, 12), rng.positive_scale());
    let mut data = Series::new();
    for x in 0..n {
        data.push(Point2D::new(x as f32, y.value(rng)))?;
    }
    let colors: [Rgb565; 7] = core::array::from_fn(|_| color(rng));
    let mut b = PieChart::builder()
        .radius(rng.uint(2, 44))
        .colors(&colors)
        .start_angle(rng.real(-3600, 3600, 8))
        .anti_alias(background(rng));
    if rng.one_in(2) {
        b = b.background_color(color(rng));
    }
    Ok((data, b))
}

fn pie_chart(rng: &mut Rng, frame: &mut Frame) -> ChartResult<()> {
    let (data, b) = pie_parts(rng)?;
    let chart = b.build()?;
    chart.draw(&data, chart.config(), view(rng), frame)
}

fn donut_chart(rng: &mut Rng, frame: &mut Frame) -> ChartResult<()> {
    let (data, b) = pie_parts(rng)?;
    let chart = if rng.one_in(2) {
        b.donut(rng.uint(1, 40))
    } else {
        b.donut_percentage(rng.uint(1, 100))
    }
    .build()?;
    chart.draw(&data, chart.config(), view(rng), frame)
}

/// Circles only: the option changes no other marker.
fn scatter_chart(rng: &mut Rng, frame: &mut Frame) -> ChartResult<()> {
    let (x, y) = (rng.scale(), rng.scale());
    let mut data = Series::new();
    for _ in 0..rng.uint(1, 30) {
        data.push(Point2D::new(x.value(rng), y.value(rng)))?;
    }
    let mut b = ScatterChart::builder()
        .point_shape(PointShape::Circle)
        .point_size(rng.uint(1, 16))
        .point_color(color(rng))
        .anti_alias(background(rng));
    if rng.one_in(2) {
        b = b.margins(margins(rng));
    }
    if rng.one_in(2) {
        b = b.point_border(chart::BorderStyle {
            color: color(rng),
            width: rng.uint(1, 4),
        });
    }
    if rng.one_in(2) {
        b = b.with_size_mapping(SizeMapping {
            min_size: rng.uint(1, 5),
            max_size: rng.uint(6, 20),
            scaling: rng.pick(&[
                SizeScaling::Linear,
                SizeScaling::SquareRoot,
                SizeScaling::Logarithmic,
            ]),
        });
    }
    let chart = b.build()?;
    chart.draw(&data, chart.config(), view(rng), frame)
}
