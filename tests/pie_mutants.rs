//! Pie chart behaviour that a mutation run of `src/chart/pie.rs` found few
//! or no tests for.
//!
//! The expected pictures come from a model of the documented geometry, worked
//! out here in `f64` without looking at what the chart draws:
//!
//! - the pie is centred in the viewport, slices run counter-clockwise from
//!   the start angle, each over its share of the turn;
//! - plain, the disc is every pixel with `dx² + dy² <= r² + r`, and where two
//!   slices touch the later one wins;
//! - anti-aliased, coverage falls from 1 to 0 over one pixel across the rim,
//!   the edge of the hole and the line between two slices.
//!
//! Pixels so close to a limit that the approximate maths may put them on
//! either side are left out.

#![cfg(feature = "pie")]

use embedded_charts::{chart::PieChartBuilder, prelude::*};
use embedded_graphics::{prelude::*, primitives::Rectangle, Pixel};
use std::collections::BTreeMap;

/// Records every pixel inside `area`, how often it was written, and the
/// rectangles of the calls.
struct Canvas<C> {
    area: Rectangle,
    pixels: BTreeMap<(i32, i32), (C, u32)>,
    calls: Vec<Rectangle>,
}

impl<C: PixelColor> Canvas<C> {
    fn new(area: Rectangle) -> Self {
        Self {
            area,
            pixels: BTreeMap::new(),
            calls: Vec::new(),
        }
    }

    fn get(&self, x: i32, y: i32) -> Option<C> {
        self.pixels.get(&(x, y)).map(|p| p.0)
    }
}

impl<C: PixelColor> Dimensions for Canvas<C> {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl<C: PixelColor> DrawTarget for Canvas<C> {
    type Color = C;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<C>>,
    {
        for Pixel(p, c) in pixels {
            if self.area.contains(p) {
                let times = self.pixels.get(&(p.x, p.y)).map_or(0, |p| p.1);
                self.pixels.insert((p.x, p.y), (c, times + 1));
            }
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = C>,
    {
        self.calls.push(*area);
        self.draw_iter(area.points().zip(colors).map(|(p, c)| Pixel(p, c)))
    }

    fn fill_solid(&mut self, area: &Rectangle, color: C) -> Result<(), Self::Error> {
        self.calls.push(*area);
        let seen = area.intersection(&self.area);
        self.draw_iter(seen.points().map(|p| Pixel(p, color)))
    }
}

fn series(values: &[f32]) -> StaticDataSeries<Point2D, 256> {
    let mut data = StaticDataSeries::new();
    for (x, &y) in values.iter().enumerate() {
        data.push(Point2D::new(x as f32, y)).unwrap();
    }
    data
}

fn square(side: u32) -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(side, side))
}

/// The slices of a pie, in degrees counter-clockwise from the right.
struct Model {
    /// Start and end of each slice.
    slices: Vec<(f64, f64)>,
}

impl Model {
    fn new(values: &[f32], start: f64) -> Self {
        let total: f64 = values.iter().map(|&v| f64::from(v)).sum();
        let mut from = start;
        let slices = values
            .iter()
            .map(|&v| {
                let to = from + f64::from(v) / total * 360.0;
                let slice = (from, to);
                from = to;
                slice
            })
            .collect();
        Self { slices }
    }

    /// The slice in which the offset (`x`, `y`) from the centre lies, y up.
    fn slice_at(&self, x: f64, y: f64) -> usize {
        let angle = y.atan2(x).to_degrees();
        self.slices
            .iter()
            .position(|&(from, to)| (angle - from).rem_euclid(360.0) < to - from)
            .unwrap_or(0)
    }

    /// Distance ahead along the start edge of slice `i`, and to its left
    /// (into the slice).
    fn edge(&self, i: usize, x: f64, y: f64) -> (f64, f64) {
        let (sin, cos) = self.slices[i].0.to_radians().sin_cos();
        (x * cos + y * sin, y * cos - x * sin)
    }

    #[cfg(feature = "anti-aliasing")]
    fn sweep(&self, i: usize) -> f64 {
        self.slices[i].1 - self.slices[i].0
    }

    /// Coverage by slice `i` of a pixel deep in the disc, from its distances
    /// to the lines of both edges: inside both for a slice of up to a half
    /// turn, inside either for a wider one. Not limited to `0..=1`.
    #[cfg(feature = "anti-aliasing")]
    fn coverage(&self, i: usize, x: f64, y: f64) -> f64 {
        let from_start = self.edge(i, x, y).1 + 0.5;
        let from_end = 0.5 - self.edge((i + 1) % self.slices.len(), x, y).1;
        if self.sweep(i) > 180.0 {
            from_start.max(from_end)
        } else {
            from_start.min(from_end)
        }
    }
}

mod plain {
    use super::*;
    use embedded_graphics::pixelcolor::Rgb565;

    pub const COLORS: [Rgb565; 5] = [
        Rgb565::RED,
        Rgb565::GREEN,
        Rgb565::BLUE,
        Rgb565::YELLOW,
        Rgb565::CYAN,
    ];

    /// Draws into a square viewport with the pie's centre in its middle.
    pub fn draw(values: &[f32], radius: u32, start: f32, hole: Option<u32>) -> Canvas<Rgb565> {
        let mut builder = PieChart::builder()
            .radius(radius)
            .start_angle(start)
            .colors(&COLORS);
        if let Some(hole) = hole {
            builder = builder.donut(hole);
        }
        let chart = builder.build().unwrap();
        let viewport = square(2 * radius + 5);
        let mut canvas = Canvas::new(viewport);
        chart
            .draw(&series(values), chart.config(), viewport, &mut canvas)
            .unwrap();
        canvas
    }
}

#[cfg(feature = "anti-aliasing")]
mod anti_aliased {
    use super::*;
    use embedded_graphics::pixelcolor::Rgb888;

    /// Channels far apart, so that a blend shows its coverage.
    const COLORS: [Rgb888; 7] = [
        Rgb888::new(250, 10, 10),
        Rgb888::new(10, 250, 10),
        Rgb888::new(10, 10, 250),
        Rgb888::new(250, 250, 10),
        Rgb888::new(10, 250, 250),
        Rgb888::new(250, 10, 250),
        Rgb888::new(250, 250, 250),
    ];
    const OUTSIDE: Rgb888 = Rgb888::new(0, 0, 0);
    const HOLE: Rgb888 = Rgb888::new(130, 130, 130);

    /// Distances closer than this to a limit are left to the maths.
    const NEAR: f64 = 0.03;
    /// Largest difference of a channel, of 255: 0.03 pixels of coverage.
    const TOLERANCE: i32 = 8;

    fn mix(under: Rgb888, over: Rgb888, coverage: f64) -> Rgb888 {
        let channel =
            |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * coverage).round() as u8;
        Rgb888::new(
            channel(under.r(), over.r()),
            channel(under.g(), over.g()),
            channel(under.b(), over.b()),
        )
    }

    struct Pie<'a> {
        values: &'a [f32],
        radius: u32,
        hole: u32,
        start: f32,
    }

    /// What the model says about a pixel.
    enum Expected {
        Untouched,
        Color(Rgb888),
        /// Too close to a limit to tell.
        Open,
    }

    impl Pie<'_> {
        fn draw(&self, viewport: Rectangle, target: Rectangle) -> Canvas<Rgb888> {
            let mut builder = PieChart::builder()
                .radius(self.radius)
                .start_angle(self.start)
                .colors(&COLORS)
                .background_color(HOLE)
                .anti_alias(OUTSIDE);
            if self.hole > 0 {
                builder = builder.donut(self.hole);
            }
            let chart = builder.build().unwrap();
            // The hole takes the chart's own background; none is painted.
            let config = ChartConfig {
                background_color: None,
                ..chart.config().clone()
            };
            let mut canvas = Canvas::new(target);
            chart
                .draw(&series(self.values), &config, viewport, &mut canvas)
                .unwrap();
            canvas
        }

        /// The pixel at (`x`, `y`) from the centre, y up.
        fn expected(&self, model: &Model, x: i32, y: i32) -> Expected {
            let (x, y) = (f64::from(x), f64::from(y));
            let (radius, hole) = (f64::from(self.radius), f64::from(self.hole));
            let distance = x.hypot(y);
            let near = |limit: f64| (distance - limit).abs() < NEAR;

            if near(radius + 0.5) || self.hole > 0 && near(hole - 0.5) {
                return Expected::Open;
            }
            if distance > radius + 0.5 {
                return Expected::Untouched;
            }
            if self.hole > 0 && distance < hole - 0.5 {
                return Expected::Color(HOLE);
            }

            // Seams are blended where the disc covers the pixel whole. Near the
            // centre there may be several: the last one that covers the pixel
            // wins.
            let from = if self.hole > 0 { hole + 0.5 } else { 1.0 };
            let count = model.slices.len();
            let mut seams = Vec::new();
            for i in 0..count {
                let (ahead, left) = model.edge(i, x, y);
                if count > 1 && ahead > -NEAR && left.abs() < 1.0 + NEAR {
                    seams.push((i, ahead, left));
                }
            }
            if !seams.is_empty() && (near(from) || near(radius - 0.5)) {
                return Expected::Open;
            }
            if distance > from && distance < radius - 0.5 {
                let mut blend = None;
                for &(i, ahead, left) in &seams {
                    let before = (i + count - 1) % count;
                    let coverage = model.coverage(i, x, y);
                    let unsure = |v: f64| v.abs() < NEAR;
                    if seams.len() > 1
                        && (unsure(ahead)
                            || unsure(left.abs() - 1.0)
                            || unsure(coverage)
                            // A slice narrower than a pixel here.
                            || model.sweep(before).to_radians() * distance < 0.5)
                    {
                        return Expected::Open;
                    }
                    if ahead > 0.0 && left.abs() < 1.0 && coverage > 0.0 {
                        // Where the slice also ends in the pixel, the rest of
                        // it belongs to the next slice, not to the one
                        // before: which one is blended in is left open.
                        let ends = coverage < (left + 0.5).min(1.0) - NEAR;
                        blend = Some(if ends {
                            Expected::Open
                        } else {
                            let coverage = coverage.min(1.0);
                            Expected::Color(mix(COLORS[before], COLORS[i], coverage))
                        });
                    }
                }
                if let Some(expected) = blend {
                    return expected;
                }
            }
            if seams.iter().any(|&(_, _, left)| left.abs() < NEAR) {
                return Expected::Open;
            }

            let slice = COLORS[model.slice_at(x, y)];
            let rim = (radius + 0.5 - distance).min(1.0);
            let edge = if self.hole > 0 {
                (distance - hole + 0.5).min(1.0)
            } else {
                1.0
            };
            Expected::Color(if edge < rim {
                mix(HOLE, slice, edge)
            } else {
                mix(OUTSIDE, slice, rim)
            })
        }

        /// Compares every pixel with the model.
        fn check(&self) {
            let viewport = square(2 * self.radius + 7);
            let centre = self.radius as i32 + 3;
            let canvas = self.draw(viewport, viewport);
            let model = Model::new(self.values, f64::from(self.start));
            for p in viewport.points() {
                let (x, y) = (p.x - centre, centre - p.y);
                let what = format!(
                    "({x}, {y}) of {:?}, radius {}, hole {}, start {}",
                    self.values, self.radius, self.hole, self.start
                );
                let drawn = canvas.pixels.get(&(p.x, p.y));
                match self.expected(&model, x, y) {
                    Expected::Open => {}
                    Expected::Untouched => assert!(drawn.is_none(), "{what}: {drawn:?}"),
                    Expected::Color(color) => {
                        let Some(&(got, times)) = drawn else {
                            panic!("{what}: not drawn, expected {color:?}");
                        };
                        assert_eq!(times, 1, "{what}: written more than once");
                        let apart = |a: u8, b: u8| (i32::from(a) - i32::from(b)).abs();
                        let most = apart(got.r(), color.r())
                            .max(apart(got.g(), color.g()))
                            .max(apart(got.b(), color.b()));
                        assert!(most <= TOLERANCE, "{what}: {got:?}, expected {color:?}");
                    }
                }
            }
        }
    }

    /// Slices of all kinds: narrow, wide (over a half turn), alone; edges on
    /// the axes and between them.
    #[test]
    fn every_pixel_follows_the_documented_coverage() {
        for values in [
            &[1.0][..],
            &[1.0, 1.0],
            &[3.0, 1.0],
            &[1.0, 3.0],
            &[1.0, 5.0],
            &[1.0, 2.0, 3.0],
            &[2.0, 3.0, 4.0, 1.0],
            &[1.0; 7],
            &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0],
        ] {
            for (radius, hole) in [
                (3, 0),
                (12, 0),
                (21, 0),
                (21, 2),
                (21, 3),
                (21, 9),
                (21, 16),
                (9, 8),
            ] {
                for start in [0.0, 30.0, 90.0, 200.0, 317.0] {
                    Pie {
                        values,
                        radius,
                        hole,
                        start,
                    }
                    .check();
                }
            }
        }
    }
}

mod plain_pictures {
    use super::plain::*;
    use super::*;

    /// How far, in pixels, an edge may be off with the coarsest maths.
    const NEAR: f64 = 0.15;

    /// Every pixel of the disc has the colour of the slice it lies in, and no
    /// other pixel is touched.
    #[test]
    fn every_pixel_has_the_colour_of_its_slice() {
        for values in [
            &[1.0][..],
            &[1.0, 1.0],
            &[3.0, 1.0],
            &[1.0, 5.0],
            &[1.0, 2.0, 3.0],
            &[2.0, 3.0, 4.0, 1.0, 5.0],
        ] {
            for radius in [1, 2, 9, 24] {
                for start in [0.0, 30.0, 90.0, 200.0, 317.0, -70.0] {
                    let canvas = draw(values, radius, start, None);
                    let model = Model::new(values, f64::from(start));
                    let (r, centre) = (radius as i32, radius as i32 + 2);
                    for p in canvas.area.points() {
                        let (x, y) = (p.x - centre, centre - p.y);
                        let what = format!("({x}, {y}) of {values:?}, {radius}, {start}");
                        let got = canvas.get(p.x, p.y);
                        if x * x + y * y > r * r + r {
                            assert_eq!(got, None, "{what}");
                            continue;
                        }
                        assert!(got.is_some(), "{what}: not drawn");
                        let (x, y) = (f64::from(x), f64::from(y));
                        let at_an_edge = (0..values.len()).any(|i| {
                            let (ahead, left) = model.edge(i, x, y);
                            values.len() > 1 && ahead > -NEAR && left.abs() < NEAR
                        });
                        if !at_an_edge {
                            assert_eq!(got, Some(COLORS[model.slice_at(x, y)]), "{what}");
                        }
                    }
                }
            }
        }
    }
}

/// A target that shows only part of the pie gets the same pixels as a larger
/// one, and no call reaches past its sides.
mod clipped {
    use super::*;
    use embedded_graphics::pixelcolor::Rgb565;

    fn check(chart: &PieChart<Rgb565>, name: &str) {
        let data = series(&[3.0, 2.0, 4.0]);
        let viewport = square(45);
        let mut whole = Canvas::new(viewport);
        chart
            .draw(&data, chart.config(), viewport, &mut whole)
            .unwrap();
        for (x, y, width, height) in [
            (0, 0, 30, 45),
            (0, 0, 45, 30),
            (12, 0, 33, 45),
            (0, 12, 45, 33),
            (10, 14, 20, 17),
            (22, 0, 1, 45),
            (0, 22, 45, 1),
        ] {
            let area = Rectangle::new(Point::new(x, y), Size::new(width, height));
            let mut part = Canvas::new(area);
            chart
                .draw(&data, chart.config(), viewport, &mut part)
                .unwrap();
            for p in area.points() {
                let (got, want) = (part.get(p.x, p.y), whole.get(p.x, p.y));
                assert_eq!(got, want, "{name}, {area:?}: {p:?}");
            }
            assert!(!part.calls.is_empty(), "{name}, {area:?}");
            for call in &part.calls {
                let seen = call.intersection(&area);
                assert_eq!(seen, *call, "{name}, {area:?}: call past the target");
            }
        }
    }

    fn builder() -> PieChartBuilder<Rgb565> {
        PieChart::builder()
            .radius(20)
            .colors(&[Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE])
    }

    #[test]
    fn plain_rows_stay_inside_the_target() {
        check(&builder().build().unwrap(), "plain");
    }

    #[cfg(feature = "anti-aliasing")]
    #[test]
    fn anti_aliased_rows_stay_inside_the_target() {
        let chart = builder().anti_alias(Rgb565::BLACK).build().unwrap();
        check(&chart, "anti-aliased");
        let donut = builder().donut(8).anti_alias(Rgb565::BLACK);
        check(&donut.build().unwrap(), "anti-aliased donut");
    }
}

/// Without anti-aliasing the hole of a donut has a limit: a radius of at most
/// 8192, and no further from the origin than a quarter of the `i32` range.
/// Past it the hole is left out and the slices are drawn all the same.
mod hole_limits {
    use super::plain::COLORS;
    use super::*;
    use embedded_graphics::pixelcolor::Rgb565;

    /// Is the centre pixel of this donut, centred on `centre`, in the hole?
    /// The target is that pixel alone.
    fn has_hole(centre: Point, radius: u32, hole: u32) -> bool {
        let chart = PieChart::builder()
            .radius(radius)
            .donut(hole)
            .colors(&COLORS)
            .build()
            .unwrap();
        let corner = centre - Point::new_equal(radius as i32 + 2);
        let viewport = Rectangle::new(corner, Size::new_equal(2 * radius + 5));
        let mut canvas = Canvas::new(Rectangle::new(centre, Size::new_equal(1)));
        chart
            .draw(&series(&[1.0]), chart.config(), viewport, &mut canvas)
            .unwrap();
        match canvas.get(centre.x, centre.y) {
            Some(Rgb565::WHITE) => true,
            Some(color) if color == COLORS[0] => false,
            other => panic!("{centre:?}, {radius}, {hole}: {other:?}"),
        }
    }

    #[test]
    fn a_hole_has_a_radius_of_at_most_8192() {
        assert!(has_hole(Point::zero(), 9000, 8192));
        assert!(!has_hole(Point::zero(), 9000, 8193));
    }

    #[test]
    fn a_hole_lies_within_a_quarter_of_the_i32_range() {
        let limit = i32::MAX / 4;
        for (x, y) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            // The far side of a hole of radius 5 lies on the limit.
            let last = Point::new(x * (limit - 5), y * (limit - 5));
            assert!(has_hole(last, 10, 5), "{last:?}");
            let past = last + Point::new(x, y);
            assert!(!has_hole(past, 10, 5), "{past:?}");
        }
    }
}

/// The last slice ends where the first one starts, at angle 0, but its end is
/// a sum of rounded spans and falls a hair short. The pixels right of the
/// centre still belong to the first slice.
#[test]
fn the_first_slice_keeps_its_start_edge_when_the_sum_falls_short() {
    use plain::{draw, COLORS};
    let canvas = draw(&[1.0, 5.0], 10, 0.0, None);
    for x in 1..=10 {
        assert_eq!(canvas.get(12 + x, 12), Some(COLORS[0]), "{x}");
    }
}

/// An edge closer to an axis than two millionths of a radian lies on the
/// axis, and there the later slice wins.
#[test]
fn an_edge_a_hair_past_an_axis_lies_on_it() {
    use plain::{draw, COLORS};
    // The second half starts at 180.0001 degrees.
    let canvas = draw(&[1.0, 1.0], 10, 0.0001, None);
    for x in 1..=10 {
        assert_eq!(canvas.get(12 - x, 12), Some(COLORS[1]), "{x}");
    }
}

/// A title takes 30 rows, so a viewport of 30 rows or fewer holds no pie, also
/// where those rows would lie past the end of `i32`.
#[test]
fn a_title_leaves_no_pie_in_a_viewport_of_30_rows() {
    let chart = PieChart::builder()
        .radius(40)
        .colors(&plain::COLORS)
        .with_title("t")
        .build()
        .unwrap();
    // Too low for the title itself too, so that nothing at all is drawn.
    for top in [-40, 0, i32::MAX - 100, i32::MAX - 5] {
        let viewport = Rectangle::new(Point::new(0, top), Size::new(100, 17));
        let target_top = top.min(i32::MAX - 100);
        let mut canvas = Canvas::new(Rectangle::new(
            Point::new(0, target_top),
            Size::new(100, 100),
        ));
        chart
            .draw(&series(&[1.0]), chart.config(), viewport, &mut canvas)
            .unwrap();
        assert!(canvas.pixels.is_empty(), "{top}: {:?}", canvas.calls);
    }
}

/// `with_border` and `labels` store their style and keep what was set before.
#[test]
fn border_and_labels_are_stored_beside_earlier_options() {
    use embedded_charts::chart::LabelStyle;
    use embedded_graphics::pixelcolor::Rgb565;
    let labels = LabelStyle {
        visible: true,
        show_percentage: false,
        show_values: true,
        offset: 23,
    };
    let line = LineStyle::solid(Rgb565::CYAN).width(3);
    let bordered: PieChart<Rgb565> = PieChart::builder()
        .radius(17)
        .with_border(BorderStyle::new(line))
        .build()
        .unwrap();
    assert_eq!(bordered.radius(), 17);
    let border = bordered.style().border.expect("the border is kept");
    assert_eq!((border.line.color, border.line.width), (Rgb565::CYAN, 3));

    let labelled: PieChart<Rgb565> = PieChart::builder()
        .radius(17)
        .labels(labels)
        .build()
        .unwrap();
    assert_eq!(labelled.radius(), 17);
    assert_eq!(labelled.style().labels, labels);
}

/// The centre pixel of a solid pie has the colour of a slice even if rounding
/// leaves none on the ray to its right: here the first slice starts a hair
/// past that ray, and the last ends, in places, a hair before it. Which slice
/// it is does not matter.
#[test]
fn the_centre_is_painted_when_rounding_leaves_no_slice_right_of_it() {
    use plain::{draw, COLORS};
    for count in 1..=16 {
        let canvas = draw(&vec![1.0; count], 4, 1e-6, None);
        let centre = canvas.get(6, 6);
        assert!(
            centre.is_some_and(|c| COLORS.contains(&c)),
            "{count} slices: {centre:?}"
        );
    }
}

#[cfg(feature = "anti-aliasing")]
#[test]
fn the_anti_aliased_centre_is_painted_when_rounding_leaves_no_slice_there() {
    use embedded_graphics::pixelcolor::Rgb565;
    let colors = &plain::COLORS;
    for start in [1e-6, 359.9999] {
        for count in 1..=16 {
            let chart = PieChart::builder()
                .radius(4)
                .start_angle(start)
                .colors(colors)
                .anti_alias(Rgb565::BLACK)
                .build()
                .unwrap();
            let mut canvas = Canvas::new(square(13));
            chart
                .draw(
                    &series(&vec![1.0; count]),
                    chart.config(),
                    square(13),
                    &mut canvas,
                )
                .unwrap();
            let centre = canvas.get(6, 6);
            assert!(
                centre.is_some_and(|c| colors.contains(&c)),
                "{count} slices from {start}: {centre:?}"
            );
        }
    }
}

/// On the rim, where seams are not blended, a pixel exactly on the edge
/// between two slices goes to the slice that starts there.
#[cfg(feature = "anti-aliasing")]
#[test]
fn an_anti_aliased_rim_pixel_on_an_edge_goes_to_the_slice_that_starts_there() {
    use embedded_graphics::pixelcolor::Rgb888;
    let colors = [
        Rgb888::new(250, 0, 0),
        Rgb888::new(0, 250, 0),
        Rgb888::new(0, 0, 250),
        Rgb888::new(250, 250, 0),
    ];
    // Quarters, and halves; (5, 5) is 7.07 from the centre: on the rim.
    for (start, corners) in [
        (0.0, &[(7, 0), (0, 7), (-7, 0), (0, -7)][..]),
        (90.0, &[(0, 7), (-7, 0), (0, -7), (7, 0)]),
        (180.0, &[(-7, 0), (0, -7), (7, 0), (0, 7)]),
        (270.0, &[(0, -7), (7, 0), (0, 7), (-7, 0)]),
        (45.0, &[(5, 5), (-5, -5)]),
    ] {
        let chart = PieChart::builder()
            .radius(7)
            .start_angle(start)
            .colors(&colors)
            .anti_alias(Rgb888::new(0, 0, 0))
            .build()
            .unwrap();
        let mut canvas = Canvas::new(square(21));
        chart
            .draw(
                &series(&vec![1.0; corners.len()]),
                chart.config(),
                square(21),
                &mut canvas,
            )
            .unwrap();
        for (&(x, y), color) in corners.iter().zip(colors) {
            let got = canvas.get(10 + x, 10 - y).unwrap();
            // Partly covered: the colour of that slice only, darkened.
            let channels = |c: Rgb888| [c.r() > 0, c.g() > 0, c.b() > 0];
            assert_eq!(channels(got), channels(color), "({x}, {y}): {got:?}");
            assert_ne!(got, color, "({x}, {y})");
        }
    }
}

/// A slice too thin for an edge of its own (here its start and end round to
/// the same angle) does not disturb its neighbours, two halves that meet
/// straight above and below the centre.
#[cfg(feature = "anti-aliasing")]
#[test]
fn a_slice_too_thin_to_draw_leaves_its_neighbours_in_place() {
    use embedded_graphics::pixelcolor::Rgb888;
    let colors = [
        Rgb888::new(250, 0, 0),
        Rgb888::new(0, 250, 0),
        Rgb888::new(0, 0, 250),
    ];
    let chart = PieChart::builder()
        .radius(10)
        .start_angle(-90.0)
        .colors(&colors)
        .anti_alias(Rgb888::new(0, 0, 0))
        .build()
        .unwrap();
    let mut canvas = Canvas::new(square(25));
    chart
        .draw(
            &series(&[5e-8, 1.0, 1.0]),
            chart.config(),
            square(25),
            &mut canvas,
        )
        .unwrap();
    // Away from both edges and from the rim.
    for y in -4..=4 {
        for x in 3..=7 {
            assert_eq!(canvas.get(12 + x, 12 + y), Some(colors[1]), "({x}, {y})");
            assert_eq!(canvas.get(12 - x, 12 + y), Some(colors[2]), "(-{x}, {y})");
        }
    }
}

/// Quarters that start on the axes: each pixel beside the centre lies on the
/// edge between two slices and is half of each. The two edges that pass it at
/// one pixel's distance do not count, as it is not ahead along them.
#[cfg(feature = "anti-aliasing")]
#[test]
fn the_pixels_beside_the_centre_are_halves_of_the_two_quarters_they_touch() {
    use embedded_graphics::pixelcolor::Rgb888;
    // One channel (or none) per slice.
    let colors = [
        Rgb888::new(200, 0, 0),
        Rgb888::new(0, 200, 0),
        Rgb888::new(0, 0, 200),
        Rgb888::new(0, 0, 0),
    ];
    let chart = PieChart::builder()
        .radius(6)
        .start_angle(0.0)
        .colors(&colors)
        .anti_alias(Rgb888::new(0, 0, 0))
        .build()
        .unwrap();
    let mut canvas = Canvas::new(square(17));
    chart
        .draw(&series(&[1.0; 4]), chart.config(), square(17), &mut canvas)
        .unwrap();
    // The edge at angle 0 (right), 90 (up), 180 and 270.
    for ((x, y), halves) in [
        ((1, 0), [100, 0, 0]),
        ((0, 1), [100, 100, 0]),
        ((-1, 0), [0, 100, 100]),
        ((0, -1), [0, 0, 100]),
    ] {
        let got = canvas.get(8 + x, 8 - y).unwrap();
        for (channel, half) in [got.r(), got.g(), got.b()].into_iter().zip(halves) {
            let apart = (i32::from(channel) - half).abs();
            assert!(apart <= 4, "({x}, {y}): {got:?}, expected {halves:?}");
        }
    }
}

/// Beside a sliver, a slice of almost the whole disc starts and ends on nearly
/// the same ray. Only that ray is an edge, not its continuation past the
/// centre, which lies deep in the slice.
#[cfg(feature = "anti-aliasing")]
#[test]
fn an_edge_does_not_go_on_past_the_centre() {
    use embedded_graphics::pixelcolor::Rgb888;
    let colors = [Rgb888::new(250, 0, 0), Rgb888::new(0, 0, 250)];
    let chart = PieChart::builder()
        .radius(12)
        .start_angle(45.0)
        .colors(&colors)
        .anti_alias(Rgb888::new(0, 0, 0))
        .build()
        .unwrap();
    let mut canvas = Canvas::new(square(29));
    chart
        .draw(
            &series(&[1.0, 1e-5]),
            chart.config(),
            square(29),
            &mut canvas,
        )
        .unwrap();
    for n in 2..=7 {
        // Down and left of the centre, in steps along the diagonal.
        assert_eq!(canvas.get(14 - n, 14 + n), Some(colors[0]), "{n}");
    }
}

/// Three slices that start a hair past angle 0: the rim pixel right of the
/// centre lies between the last slice and the first. Whether rounding leaves
/// it undrawn is not checked here, but it never takes the colour of the second
/// slice, which lies on the other side of the centre.
#[cfg(feature = "anti-aliasing")]
#[test]
fn the_rim_right_of_the_centre_never_shows_the_slice_on_the_left() {
    use embedded_graphics::pixelcolor::Rgb888;
    let colors = [
        Rgb888::new(250, 0, 0),
        Rgb888::new(0, 250, 0),
        Rgb888::new(0, 0, 250),
    ];
    for radius in 1..=8 {
        let chart = PieChart::builder()
            .radius(radius)
            .start_angle(360.0001)
            .colors(&colors)
            .anti_alias(Rgb888::new(0, 0, 0))
            .build()
            .unwrap();
        let viewport = square(2 * radius + 5);
        let mut canvas = Canvas::new(viewport);
        chart
            .draw(&series(&[1.0; 3]), chart.config(), viewport, &mut canvas)
            .unwrap();
        let (r, centre) = (radius as i32, radius as i32 + 2);
        let right = canvas.get(centre + r, centre);
        assert!(right.is_none_or(|c| c.g() == 0), "{radius}: {right:?}");
        let left = canvas.get(centre - r, centre).unwrap();
        assert!(left.g() > 0, "{radius}: {left:?}");
    }
}
