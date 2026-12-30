//! The gauge's rasteriser where the other gauge tests do not look, found by
//! mutating `src/chart/gauge.rs`: both sides of each limit that picks a way of
//! drawing, bands and rows cut by the target, tiny rings, and the number of
//! draw calls.
//!
//! No checksums are stored. The pictures are compared with references drawn
//! here from the documented geometry: embedded-graphics' styled [`Line`]s for
//! the arcs, zones and needle, whole pixels on the exact ring for the gauges
//! drawn as one, and a styled [`Circle`] for the hub. The draw calls are
//! compared with the number of rectangles the reference picture itself needs.
#![cfg(all(
    feature = "gauge",
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math",
        feature = "integer-math"
    )
))]

use embedded_charts::{
    chart::{
        traits::{Chart, Margins},
        GaugeChart, GaugeType, NeedleShape,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{Circle, Line, PrimitiveStyle, Rectangle},
};
use std::collections::HashSet;

const GRAY: Rgb565 = Rgb565::CSS_GRAY;
const NEEDLE: Rgb565 = Rgb565::BLUE;
/// Width of the arcs and zones, which the builder does not change.
const WIDTH: u32 = 8;
/// The hub's rectangles, always the last calls of a gauge.
const HUB_CALLS: usize = 3;
/// The farthest coordinate of a centre at which needle and hub are drawn.
const FARTHEST: i32 = i32::MAX / 4;

// ---- The target ----

/// A target anywhere in the `i32` range that keeps its pixels and calls.
struct Frame {
    area: Rectangle,
    px: Vec<Option<Rgb565>>,
    calls: Vec<Rectangle>,
    /// Pixels that came through `draw_iter`.
    single: usize,
}

impl Frame {
    fn new(area: Rectangle) -> Self {
        Self {
            area,
            px: vec![None; (area.size.width * area.size.height) as usize],
            calls: Vec::new(),
            single: 0,
        }
    }

    fn set(&mut self, p: Point, color: Rgb565) {
        let (x, y) = (
            i64::from(p.x) - i64::from(self.area.top_left.x),
            i64::from(p.y) - i64::from(self.area.top_left.y),
        );
        let (w, h) = (
            i64::from(self.area.size.width),
            i64::from(self.area.size.height),
        );
        if (0..w).contains(&x) && (0..h).contains(&y) {
            self.px[(y * w + x) as usize] = Some(color);
        }
    }

    fn rows(&self) -> impl Iterator<Item = &[Option<Rgb565>]> {
        self.px.chunks(self.area.size.width.max(1) as usize)
    }

    /// The rectangles this picture needs when touching runs of a row are
    /// written together and rows that repeat the runs above belong to them.
    fn rectangles(&self) -> usize {
        let mut above = HashSet::new();
        let mut count = 0;
        for row in self.rows() {
            let mut groups = HashSet::new();
            let mut start = 0;
            for part in row.split(|c| c.is_none()) {
                if !part.is_empty() {
                    groups.insert((start, part));
                }
                start += part.len() + 1;
            }
            count += groups.difference(&above).count();
            above = groups;
        }
        count
    }

    /// The runs of one colour in the rows of this picture.
    fn runs(&self) -> usize {
        self.rows()
            .flat_map(|row| row.chunk_by(|a, b| a == b))
            .filter(|run| run[0].is_some())
            .count()
    }
}

impl Dimensions for Frame {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, color) in pixels {
            self.single += 1;
            self.set(p, color);
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        self.calls.push(*area);
        for (p, color) in area.points().zip(colors) {
            self.set(p, color);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.calls.push(*area);
        for p in area.points() {
            self.set(p, color);
        }
        Ok(())
    }
}

/// Whether `part` is empty or lies in `whole`.
fn within(part: &Rectangle, whole: &Rectangle) -> bool {
    let inside = |a: i32, a_len: u32, b: i32, b_len: u32| {
        a >= b && i64::from(a) + i64::from(a_len) <= i64::from(b) + i64::from(b_len)
    };
    let (p, w) = (part, whole);
    inside(p.top_left.x, p.size.width, w.top_left.x, w.size.width)
        && inside(p.top_left.y, p.size.height, w.top_left.y, w.size.height)
}

// ---- The gauges ----

#[derive(Clone, Debug)]
struct Gauge {
    /// Start and end angle.
    angles: (f32, f32),
    radius: u32,
    /// Start and end, as angles, and colour.
    zones: Vec<(f32, f32, Rgb565)>,
    shape: NeedleShape,
    /// The needle's length in radii, its width and the angle it points to.
    needle: (f32, u32, f32),
    center: Point,
    target: Rectangle,
}

/// A gauge without zones and needle in the middle of a 120x120 target.
fn gauge(start: f32, end: f32, radius: u32) -> Gauge {
    Gauge {
        angles: (start, end),
        radius,
        zones: Vec::new(),
        shape: NeedleShape::Line,
        needle: (0.0, 0, start),
        center: Point::new(60, 60),
        target: Rectangle::new(Point::zero(), Size::new(120, 120)),
    }
}

impl Gauge {
    /// Move the centre so that the point of the ring at `degrees` is in the
    /// middle of the target.
    fn looking_at(mut self, degrees: f64) -> Self {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let r = f64::from(self.radius);
        self.center = self.target.center() - Point::new((r * cos) as i32, (r * sin) as i32);
        self
    }

    fn zone(mut self, from: f32, to: f32, color: Rgb565) -> Self {
        self.zones.push((from, to, color));
        self
    }

    fn needle(mut self, shape: NeedleShape, length: f32, width: u32, degrees: f32) -> Self {
        self.shape = shape;
        self.needle = (length, width, degrees);
        self
    }

    fn on(mut self, x: i32, y: i32, width: u32, height: u32) -> Self {
        self.target = Rectangle::new(Point::new(x, y), Size::new(width, height));
        self
    }

    fn at(mut self, x: i32, y: i32) -> Self {
        self.center = Point::new(x, y);
        self
    }

    /// Whether needle and hub are drawn at this centre.
    fn near(&self) -> bool {
        let near = |v: i32| (-FARTHEST..=FARTHEST).contains(&v);
        near(self.center.x) && near(self.center.y)
    }

    fn draw(&self) -> Frame {
        let (start, end) = self.angles;
        // Values are angles, so that a zone starts and ends where it says.
        let mut builder = GaugeChart::<Rgb565>::builder()
            .gauge_type(GaugeType::Custom {
                start_angle: start,
                end_angle: end,
            })
            .value_range(0.0, end - start)
            .radius(self.radius)
            .needle_style(self.shape, NEEDLE, self.needle.0, self.needle.1)
            .clear_threshold_zones();
        for &(from, to, color) in &self.zones {
            builder = builder.add_threshold_zone(from - start, to - start, color);
        }
        let chart = builder.build().unwrap();
        let mut config = chart.config().clone();
        config.margins = Margins::new(0, 0, 0, 0);
        let mut data = StaticDataSeries::<Point2D, 1>::new();
        data.push(Point2D::new(0.0, self.needle.2 - start)).unwrap();
        let mut frame = Frame::new(self.target);
        // An empty viewport has the gauge's centre at its corner.
        let viewport = Rectangle::new(self.center, Size::zero());
        chart.draw(&data, &config, viewport, &mut frame).unwrap();

        assert_eq!(frame.single, 0, "{self:?}: pixels through draw_iter");
        let hub = if self.near() { HUB_CALLS } else { 0 };
        for call in &frame.calls[..frame.calls.len() - hub] {
            assert!(
                within(call, &self.target),
                "{self:?}: {call:?} off the target"
            );
        }
        frame
    }

    /// The angle of `degrees` as the gauge computes it from the value.
    fn angle_of(&self, degrees: f32) -> f32 {
        let (start, end) = self.angles;
        let span = end - start;
        start + ((degrees - start) / span).clamp(0.0, 1.0) * span
    }

    /// The zones' angles; those that cover nothing are left out.
    fn zone_angles(&self) -> Vec<(f32, f32, Rgb565)> {
        let angles = |z: &(f32, f32, Rgb565)| {
            let inside = |degrees| self.angle_of(degrees).max(self.angles.0).min(self.angles.1);
            (inside(z.0), inside(z.1), z.2)
        };
        self.zones
            .iter()
            .map(angles)
            .filter(|z| z.0 < z.1)
            .collect()
    }

    /// The arcs as thick `Line`s, without needle and hub.
    fn lines(&self) -> Frame {
        let mut frame = Frame::new(self.target);
        let mut stroke = |start: f32, step: f32, segments: u32, color: Option<Rgb565>| {
            let at = |k: u32| {
                let radians = (start + k as f32 * step).to_radians();
                self.center + arc_point(self.radius, radians, color.is_none())
            };
            for k in 0..segments {
                let (from, mut to) = (at(k), at(k + 1));
                if segments == 1 {
                    to = across_the_ring(self.center, from, to);
                }
                Line::new(from, to)
                    .into_styled(PrimitiveStyle::with_stroke(color.unwrap_or(GRAY), WIDTH))
                    .draw(&mut frame)
                    .unwrap();
            }
        };
        let (start, end) = self.angles;
        stroke(start, (end - start) / 60.0, 60, None);
        for (from, to, color) in self.zone_angles() {
            let mut segments = ((to - from) / 3.0).max(1.0) as u32;
            // A zone about a pixel long on a small ring is one segment.
            if self.radius < 24 && (2..=20).contains(&segments) {
                let step = (to - from) / segments as f32;
                let at = |k: u32| {
                    let radians = (from + k as f32 * step).to_radians();
                    self.center + arc_point(self.radius, radians, false)
                };
                let (a, b) = (at(0), at(segments));
                if a == b || across_the_ring(self.center, a, b) != b {
                    segments = 1;
                }
            }
            stroke(from, (to - from) / segments as f32, segments, Some(color));
        }
        frame
    }

    /// The arcs as the exact ring, without needle and hub, and which pixels
    /// lie so close to the edge of an arc that their colour is not checked.
    fn ring(&self) -> (Frame, Vec<bool>) {
        let mut frame = Frame::new(self.target);
        let mut close = Vec::new();
        let mut arcs = vec![(self.angles.0, self.angles.1, GRAY)];
        arcs.extend(self.zone_angles());
        let half = i64::from(WIDTH / 2);
        let r = i64::from(self.radius);
        let on_ring = (r - half).max(0).pow(2)..=(r + half).pow(2);
        for p in self.target.points() {
            let (dx, dy) = (
                i64::from(p.x) - i64::from(self.center.x),
                i64::from(p.y) - i64::from(self.center.y),
            );
            let mut near = false;
            if on_ring.contains(&(dx * dx + dy * dy)) {
                for &(from, to, color) in &arcs {
                    let (x, y) = (dx as f64, dy as f64);
                    // Distance from the line through the centre at an angle,
                    // positive clockwise of it.
                    let after = |degrees: f32| {
                        let (sin, cos) = f64::from(degrees % 360.0).to_radians().sin_cos();
                        // The sine and cosine of an axis are 0 and 1.
                        let exact = |v: f64| (v * 1e12).round() / 1e12;
                        (
                            exact(cos) * y - exact(sin) * x,
                            exact(cos) * x + exact(sin) * y,
                        )
                    };
                    let ((s, s_ahead), (e, e_ahead)) = (after(from), after(to));
                    let sweep = to - from;
                    let inside = match sweep {
                        360.0.. => true,
                        ..=180.0 => s >= 0.0 && e <= 0.0,
                        _ => s >= 0.0 || e <= 0.0,
                    };
                    if inside {
                        frame.set(p, color);
                    }
                    // An edge on an axis is exact under every backend.
                    let at_edge = |degrees: f32, (d, ahead): (f64, f64)| {
                        degrees % 90.0 != 0.0 && ahead > 0.0 && d.abs() < EDGE * r as f64
                    };
                    near |=
                        sweep < 360.0 && (at_edge(from, (s, s_ahead)) || at_edge(to, (e, e_ahead)));
                }
            }
            close.push(near);
        }
        (frame, close)
    }

    /// The needle's lines: start, end and stroke width.
    fn needle_lines(&self) -> Vec<(Point, Point, u32)> {
        let (length, width, degrees) = self.needle;
        let radians = self.angle_of(degrees).to_radians();
        let tip = self.center + needle_point((self.radius as f32 * length) as u32, radians);
        let mut lines = vec![(self.center, tip)];
        if self.shape != NeedleShape::Line {
            for side in [0.5, -0.5] {
                lines.push((tip, tip - needle_point(8, radians + side)));
            }
        }
        // embedded-graphics can stroke a line this wide at most.
        let widest = |(p, q): (Point, Point)| {
            let d = q - p;
            let length2 = i64::from(d.x).pow(2) + i64::from(d.y).pow(2);
            let limit = f64::from(i32::MAX / 4) / length2.max(1) as f64;
            (p, q, width.min(limit.sqrt() as u32 - 1))
        };
        lines.into_iter().map(widest).collect()
    }

    /// The needle alone.
    fn needle_alone(&self) -> Frame {
        let mut frame = Frame::new(self.target);
        self.add_needle(&mut frame);
        frame
    }

    fn add_needle(&self, frame: &mut Frame) {
        for (p, q, width) in self.needle_lines() {
            Line::new(p, q)
                .into_styled(PrimitiveStyle::with_stroke(NEEDLE, width))
                .draw(frame)
                .unwrap();
        }
    }

    /// Calls for the needle's pixels when each run along a row or a column,
    /// in the order of the lines' pixels, is one: what a long needle costs.
    fn needle_runs(&self) -> usize {
        let mut calls = 0;
        // Last pixel and direction of the open run.
        let mut open: Option<(Point, Option<Point>)> = None;
        for (p, q, width) in self.needle_lines() {
            let style = PrimitiveStyle::with_stroke(NEEDLE, width);
            for Pixel(at, _) in Line::new(p, q).into_styled(style).pixels() {
                if !self.target.contains(at) {
                    continue;
                }
                open = match open {
                    Some((last, way)) => {
                        let step = at - last;
                        let forward = step == Point::new(1, 0) || step == Point::new(0, 1);
                        if forward && way.is_none_or(|way| way == step) {
                            Some((at, Some(step)))
                        } else {
                            calls += 1;
                            Some((at, None))
                        }
                    }
                    None => {
                        calls += 1;
                        Some((at, None))
                    }
                };
            }
        }
        calls
    }

    fn add_hub(&self, frame: &mut Frame) {
        Circle::new(self.center - Point::new(5, 5), 10)
            .into_styled(PrimitiveStyle::with_fill(hub_color()))
            .draw(frame)
            .unwrap();
    }

    /// The calls the needle adds to the gauge.
    fn needle_calls(&self) -> usize {
        let mut bare = self.clone();
        bare.needle.1 = 0;
        self.draw().calls.len() - bare.draw().calls.len()
    }

    /// The gauge is drawn as thick lines, needle and hub on top.
    fn check_lines(&self) {
        let got = self.draw();
        let mut want = self.lines();
        self.add_needle(&mut want);
        self.add_hub(&mut want);
        assert_eq!(differences(&got, &want, &[]), [], "{self:?}");
    }

    /// Arcs and zones take no more calls than their picture has rectangles.
    fn check_arc_calls(&self) {
        let calls = self.draw().calls.len() - HUB_CALLS;
        let most = self.lines().rectangles();
        assert!(calls <= most, "{self:?}: {calls} calls for {most}");
    }

    /// A long needle takes one call per run of its lines' pixels.
    fn check_needle_runs(&self) {
        assert_eq!(self.needle_calls(), self.needle_runs(), "{self:?}");
    }

    /// The gauge is drawn as the exact ring with the hub on top, one call per
    /// run of a row.
    fn check_ring(&self) {
        let got = self.draw();
        let (mut want, close) = self.ring();
        let runs = want.runs();
        let mut hub = 0;
        if self.near() {
            self.add_hub(&mut want);
            hub = HUB_CALLS;
        }
        assert_eq!(differences(&got, &want, &close), [], "{self:?}");
        if !close.contains(&true) {
            assert_eq!(got.calls.len(), runs + hub, "{self:?}: draw calls");
        }
    }
}

/// The first pixels that differ, with their two colours, except those that
/// `skip` marks.
fn differences(
    got: &Frame,
    want: &Frame,
    skip: &[bool],
) -> Vec<(Point, Option<Rgb565>, Option<Rgb565>)> {
    let pixels = got.area.points().zip(got.px.iter().zip(&want.px));
    pixels
        .enumerate()
        .filter(|(i, (_, (g, w)))| g != w && !skip.get(*i).copied().unwrap_or(false))
        .map(|(_, (p, (g, w)))| (p, *g, *w))
        .take(4)
        .collect()
}

fn hub_color() -> Rgb565 {
    GaugeChart::<Rgb565>::builder()
        .build()
        .unwrap()
        .style()
        .center_style
        .color
}

/// The end of a zone's only segment `a`-`b`: with no length, or as a step of
/// one pixel in the wrong direction, it would lie along the ring.
fn across_the_ring(center: Point, a: Point, b: Point) -> Point {
    let sideways = (a.x - center.x).abs() > (a.y - center.y).abs();
    match (sideways, b.x - a.x, b.y - a.y) {
        (true, -1..=1, 0) => a + Point::new(0, 1),
        (false, 0, -1 | 1) => a,
        _ => b,
    }
}

// ---- Points on the circle, as the active math backend places them ----

#[cfg(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math"
))]
mod points {
    use embedded_charts::math::{Math, NumericConversion};
    use embedded_graphics::prelude::Point;

    pub fn arc_point(radius: u32, radians: f32, background: bool) -> Point {
        if !background {
            return needle_point(radius, radians);
        }
        let angle = radians.to_number();
        let radius = f32::from_number((radius as f32).to_number());
        Point::new(
            (radius * f32::from_number(Math::cos(angle))) as i32,
            (radius * f32::from_number(Math::sin(angle))) as i32,
        )
    }

    pub fn needle_point(length: u32, radians: f32) -> Point {
        let angle = radians.to_number();
        let length = (length as f32).to_number();
        Point::new(
            f32::from_number(length * Math::cos(angle)) as i32,
            f32::from_number(length * Math::sin(angle)) as i32,
        )
    }
}

/// `integer-math` takes the correctly rounded sine and cosine.
#[cfg(not(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math"
)))]
mod points {
    use embedded_graphics::prelude::Point;

    pub fn arc_point(radius: u32, radians: f32, _background: bool) -> Point {
        let (sin, cos) = f64::from(radians).sin_cos();
        let along = |v: f64| (radius as f32 * v as f32) as i32;
        Point::new(along(cos), along(sin))
    }

    /// In steps of 2^-20, so that the axes are exact.
    pub fn needle_point(length: u32, radians: f32) -> Point {
        let (sin, cos) = f64::from(radians).sin_cos();
        let one = f64::from(1 << 20);
        let along = |v: f64| (length as f32 * ((v * one).round() / one) as f32) as i32;
        Point::new(along(cos), along(sin))
    }
}
use points::{arc_point, needle_point};

/// How far the edge of an arc of the exact ring may lie from the true one, in
/// radii: the error of the backend's sine and cosine.
const EDGE: f64 = if cfg!(feature = "floating-point") {
    1.5e-3
} else if cfg!(feature = "libm-math") {
    2e-6
} else if cfg!(feature = "fixed-point") {
    3e-5
} else if cfg!(feature = "cordic-math") {
    3e-4
} else {
    2e-6
};

const COLORS: [Rgb565; 8] = [
    Rgb565::CYAN,
    Rgb565::MAGENTA,
    Rgb565::WHITE,
    Rgb565::RED,
    Rgb565::GREEN,
    Rgb565::YELLOW,
    Rgb565::BLACK,
    Rgb565::CSS_ORANGE,
];

// ---- Which way of drawing ----

/// Each limit up to which the arcs are thick lines, and the first gauge
/// beyond it, which is the exact ring.
#[test]
fn lines_up_to_each_limit_and_the_ring_beyond_it() {
    // Segments of 30 degrees: 2574 pixels long at most.
    for degrees in [15.0, 100.0, 200.0, 310.0] {
        gauge(0.0, 1800.0, 4912).looking_at(degrees).check_lines();
        gauge(0.0, 1800.0, 4913).looking_at(degrees).check_ring();
    }
    // Eight zones of 120 segments and the 60 of the background, then 121.
    for (end, is_lines) in [(360.0, true), (363.0, false)] {
        let mut all = gauge(0.0, end, 40);
        for color in COLORS {
            all = all.zone(0.0, end, color);
        }
        if is_lines {
            all.check_lines();
        } else {
            all.check_ring();
        }
    }
    // Angles up to 36000 degrees either way.
    gauge(35_950.0, 36_000.0, 50).check_lines();
    gauge(-36_000.0, -35_950.0, 50).check_lines();
    gauge(35_990.0, 36_010.0, 50).check_ring();
    gauge(-36_010.0, -35_990.0, 50).check_ring();
    // Targets up to 8192 columns.
    let wide = gauge(10.0, 100.0, 30).at(50, 5);
    wide.clone().on(0, 0, 8192, 40).check_lines();
    wide.on(0, 0, 8193, 40).check_ring();
}

/// Needle and hub are drawn up to a quarter of the `i32` range from the
/// origin, as anywhere else, and the ring alone beyond.
#[test]
fn a_centre_at_the_coordinate_limit_and_beyond() {
    let near = gauge(0.0, 270.0, 40).zone(20.0, 80.0, Rgb565::RED).needle(
        NeedleShape::Arrow,
        0.8,
        3,
        200.0,
    );
    let want = near.draw();
    for (x, y) in [(FARTHEST, 0), (-FARTHEST, 0), (0, FARTHEST), (0, -FARTHEST)] {
        let at = |x: i32, y: i32| near.clone().at(x, y).on(x - 60, y - 60, 120, 120);
        let got = at(x, y).draw();
        assert!(got.px == want.px, "centre ({x}, {y})");
        assert_eq!(got.calls.len(), want.calls.len(), "centre ({x}, {y})");
        at(x + x.signum(), y + y.signum()).check_ring();
    }
}

// ---- Arcs and zones as lines ----

/// Segments of 15 to 30 degrees, on targets that hold a few rows of the
/// gauge: a segment is not left out where only its middle reaches them.
#[test]
fn long_segments_on_a_low_target() {
    for (radius, sweep) in [(23, 923.0), (55, 1800.0), (83, 1800.0), (90, 1000.0)] {
        for top in (-100..100).step_by(5) {
            gauge(0.0, sweep, radius)
                .at(100, 0)
                .on(0, top, 200, 5)
                .check_lines();
        }
    }
}

/// On a ring of a pixel or two a zone under 63 degrees whose ends round to
/// one pixel is one segment, and a longer one is not.
#[test]
fn zones_on_the_smallest_rings() {
    for radius in 1..=3 {
        for (from, to) in [(0.0, 60.0), (0.0, 63.0), (57.5, 90.0), (58.8, 65.4)] {
            let one = gauge(0.0, 360.0, radius).zone(from, to, Rgb565::RED);
            one.check_lines();
            one.check_arc_calls();
        }
        for axis in [90.0, 180.0, 270.0] {
            for (before, length) in [
                (30.0, 60.0),
                (30.0, 63.0),
                (1.5, 6.0),
                (3.0, 6.0),
                (5.0, 6.0),
                (6.0, 9.0),
            ] {
                let from = axis - before;
                let one = gauge(0.0, 360.0, radius).zone(from, from + length, Rgb565::RED);
                one.check_lines();
                one.check_arc_calls();
            }
        }
    }
    // Zones whose collapsed segment differs from its first part under the hub
    // only, where it decides how many calls the rows need.
    for zones in [
        [(177.0, 216.0), (87.0, 96.7), (0.0, 0.0)],
        [(177.0, 288.0), (357.5, 360.0), (178.5, 184.5)],
        [(270.0, 294.0), (174.0, 183.0), (175.5, 265.5)],
    ] {
        let mut tiny = gauge(0.0, 360.0, 1);
        for ((from, to), color) in zones.into_iter().zip(COLORS) {
            tiny = tiny.zone(from, to, color);
        }
        tiny.check_lines();
        tiny.check_arc_calls();
    }
}

// ---- The exact ring ----

/// Every direction of an arc's edge, on both sides of an axis and of a
/// diagonal, and arcs of less and more than half a turn.
#[test]
fn the_ring_ends_where_its_angles_say() {
    for radius in [16_385, 32_700] {
        for start in [
            -1e-5f32, 0.0, 20.0, 44.0, 45.0, 46.0, 65.0, 89.0, 90.0, 130.0, 160.0, 215.0, 250.0,
            300.0, 340.0,
        ] {
            for sweep in [30.0, 180.0, 300.0] {
                let arc = gauge(start, start + sweep, radius);
                arc.clone().looking_at(f64::from(start)).check_ring();
                arc.looking_at(f64::from(start + sweep)).check_ring();
            }
        }
    }
}

/// Eight zones over the background, each over the one before, on rings that
/// the target holds and that it cuts on each side.
#[test]
fn a_ring_with_eight_zones() {
    let start = 36_100.0;
    for radius in [3, 5, 6, 30, 50] {
        let mut ring = gauge(start, start + 360.0, radius);
        for (i, color) in COLORS.into_iter().enumerate() {
            let from = start + i as f32 * 40.0;
            ring = ring.zone(from, from + 90.0, color);
        }
        for (x, y) in [(60, 60), (0, 60), (119, 60), (60, 0), (60, 119), (20, 100)] {
            ring.clone().at(x, y).check_ring();
        }
    }
}

// ---- The needle ----

/// Up to 384 pixels either way, its width and two pixels on either side
/// included, a needle's equal rows are one rectangle; a longer needle, or one
/// on a target wider than 8192 columns, takes one call per run.
#[test]
fn needle_calls_on_both_sides_of_the_mask_limit() {
    let upright = |length: u32, x: i32| {
        gauge(0.0, 360.0, length)
            .needle(NeedleShape::Line, 1.0, 4, 90.0)
            .at(x, 0)
            .on(0, 0, 8192, 250)
    };
    let flat = |length: u32, y: i32| {
        gauge(0.0, 360.0, length)
            .needle(NeedleShape::Line, 1.0, 4, 0.0)
            .at(0, y)
            .on(0, 0, 30, 800)
    };
    // The length as drawn: a backend may end the needle a pixel short.
    let drawn = |g: &Gauge| {
        let (p, q, _) = g.needle_lines()[0];
        (q.x - p.x).max(q.y - p.y)
    };
    for x in [100, 700] {
        for make in [upright as fn(u32, i32) -> Gauge, flat] {
            let at = |length: i32| {
                (length as u32..)
                    .map(|l| make(l, x))
                    .find(|g| drawn(g) == length)
                    .unwrap()
            };
            let (short, long) = (at(372), at(373));
            assert_eq!(short.needle_calls(), short.needle_alone().rectangles());
            assert_eq!(long.needle_calls(), long.needle_runs());
            assert!(long.needle_runs() > short.needle_calls());
            at(600).check_needle_runs();
        }
    }
    let wider = upright(100, 100).on(0, 0, 8193, 120);
    assert_eq!(wider.needle_calls(), wider.needle_runs());
    let wide = upright(100, 100).on(0, 0, 8192, 120);
    assert_eq!(wide.needle_calls(), wide.needle_alone().rectangles());
}

/// The rows of a needle are not cut into more runs than they have, wherever
/// the needle lies on the target.
#[test]
fn needle_rows_are_not_cut() {
    let needles = [
        // Upright and wide, slanted, and with a head.
        gauge(0.0, 360.0, 100).needle(NeedleShape::Line, 1.0, 14, 90.0),
        gauge(0.0, 360.0, 100).needle(NeedleShape::Line, 1.0, 3, 70.0),
        gauge(0.0, 360.0, 100).needle(NeedleShape::Line, 1.0, 3, 290.0),
        gauge(0.0, 360.0, 60).needle(NeedleShape::Arrow, 1.0, 2, 250.0),
        gauge(0.0, 360.0, 60).needle(NeedleShape::Pointer, 1.0, 2, 60.0),
    ];
    for needle in needles {
        for (left, top) in [(0, 0), (-300, 40), (500, -700)] {
            for x in [0, 1, 40, 60, 119] {
                for y in [-40, 0, 60, 119, 150] {
                    let placed = needle.clone().at(left + x, top + y).on(left, top, 120, 120);
                    placed.check_lines();
                    let calls = placed.needle_calls();
                    let most = placed.needle_alone().rectangles();
                    assert!(calls <= most, "{placed:?}: {calls} calls for {most}");
                }
            }
        }
    }
}

/// The head of a needle too long for its width is wider than its shaft and
/// drawn in full.
#[test]
fn a_head_wider_than_its_shaft() {
    for degrees in [45.0, 135.0, 225.0, 315.0] {
        // The tip is in the middle of the target.
        gauge(0.0, 360.0, 290)
            .needle(NeedleShape::Arrow, 1.0, 200, degrees)
            .on(0, 0, 240, 240)
            .looking_at(f64::from(degrees))
            .check_lines();
    }
}

/// The two strokes of a long needle's head follow its shaft in order.
#[test]
fn the_head_of_a_long_needle() {
    for shape in [NeedleShape::Arrow, NeedleShape::Pointer] {
        for width in [2, 6] {
            for degrees in (0..360).step_by(20) {
                let degrees = degrees as f32;
                let long = gauge(0.0, 360.0, 600)
                    .needle(shape, 1.0, width, degrees)
                    .looking_at(f64::from(degrees));
                long.check_lines();
                long.check_needle_runs();
            }
        }
    }
}

// ---- Targets that hold little or nothing ----

#[test]
fn a_target_of_one_column_or_row_shows_its_part() {
    let whole =
        gauge(0.0, 270.0, 40)
            .zone(20.0, 80.0, Rgb565::RED)
            .needle(NeedleShape::Line, 0.8, 5, 90.0);
    for i in [15, 20, 60, 62, 100] {
        whole.clone().on(i, 0, 1, 120).check_lines();
        whole.clone().on(0, i, 120, 1).check_lines();
    }
}

#[test]
fn an_empty_target_gets_the_hub_only() {
    let whole = gauge(0.0, 270.0, 40).needle(NeedleShape::Line, 0.8, 5, 90.0);
    for (width, height) in [(120, 0), (0, 120), (0, 0)] {
        let frame = whole.clone().on(0, 0, width, height).draw();
        assert_eq!(frame.calls.len(), HUB_CALLS, "{width}x{height}");
    }
}

/// A viewport that misses the target, or only touches it, has no background.
#[test]
fn a_background_off_the_target_is_no_call() {
    let chart = GaugeChart::<Rgb565>::builder().build().unwrap();
    let mut config = chart.config().clone();
    let data = StaticDataSeries::<Point2D, 1>::new();
    let calls = |color, x: i32, y: i32| {
        let mut frame = Frame::new(Rectangle::new(Point::zero(), Size::new(120, 120)));
        config.background_color = color;
        let viewport = Rectangle::new(Point::new(x, y), Size::new(120, 120));
        chart.draw(&data, &config, viewport, &mut frame).unwrap();
        frame.calls.len()
    };
    let mut added = {
        let mut calls = calls;
        move |x, y| calls(Some(Rgb565::WHITE), x, y) - calls(None, x, y)
    };
    assert_eq!(added(119, 0), 1);
    for (x, y) in [(120, 0), (-120, 0), (0, 120), (0, -120), (500, 500)] {
        assert_eq!(added(x, y), 0, "viewport at ({x}, {y})");
    }
}

/// Radius, centre and zones of rings whose top or bottom is on the target.
type Flat = (u32, (i32, i32), [(f32, f32); 3]);
const FLAT: [Flat; 2] = [
    (
        917,
        (222, 923),
        [(261.2, 269.6), (257.0, 259.4), (288.4, 289.1)],
    ),
    (
        463,
        (188, -433),
        [(91.1, 111.2), (96.4, 106.4), (77.8, 78.5)],
    ),
];

/// Rows along the top or bottom of a large ring, where a row meets many
/// segments: each run is still written once.
#[test]
fn flat_parts_of_large_rings_are_written_once() {
    for (radius, (x, y), zones) in FLAT {
        let mut flat = gauge(0.0, 360.0, radius).at(x, y).on(0, 0, 160, 60);
        for ((from, to), color) in zones.into_iter().zip(COLORS) {
            flat = flat.zone(from, to, color);
        }
        flat.check_lines();
        flat.check_arc_calls();
    }
}
