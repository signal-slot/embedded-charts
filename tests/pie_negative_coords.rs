//! A pie looks the same wherever its pixels are, also where the target's
//! bounding box starts at negative coordinates.
//!
//! Every check compares renderings made by the same build, so it holds for
//! each math backend; with `anti-aliasing` it covers that path too.

#![cfg(feature = "pie")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig},
        PieChart,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const SIDE: i32 = 72;
const RADIUS: u32 = 30;
/// A colour no chart here draws, so untouched pixels can be told apart.
const UNTOUCHED: Rgb565 = Rgb565::new(1, 2, 3);

/// Where the pie's viewport starts: all four quadrants, the pie straddling
/// x = 0 and y = 0, and far away.
const OFFSETS: [(i32, i32); 10] = [
    (-200, -150),
    (-SIDE, -SIDE),
    (-36, 0),
    (0, -36),
    (-36, -36),
    (-1, -1),
    (37, 53),
    (500, -500),
    (-500, 500),
    (i32::MIN / 8, i32::MIN / 8),
];

/// A target of `SIDE` x `SIDE` pixels whose bounding box starts at `origin`.
struct Fb {
    origin: Point,
    pixels: Vec<Rgb565>,
}

impl Fb {
    fn new(origin: Point) -> Self {
        Self {
            origin,
            pixels: vec![UNTOUCHED; (SIDE * SIDE) as usize],
        }
    }

    /// The pixel at `x`, `y` counted from the box's top-left corner.
    fn get(&self, x: i32, y: i32) -> Rgb565 {
        self.pixels[(y * SIDE + x) as usize]
    }
}

impl Dimensions for Fb {
    fn bounding_box(&self) -> Rectangle {
        Rectangle::new(self.origin, Size::new(SIDE as u32, SIDE as u32))
    }
}

impl DrawTarget for Fb {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            let (x, y) = (p.x - self.origin.x, p.y - self.origin.y);
            if (0..SIDE).contains(&x) && (0..SIDE).contains(&y) {
                self.pixels[(y * SIDE + x) as usize] = c;
            }
        }
        Ok(())
    }
}

/// Both rendering paths this build has (`true`: anti-aliased).
fn modes() -> &'static [bool] {
    if cfg!(feature = "anti-aliasing") {
        &[true, false]
    } else {
        &[false]
    }
}

fn chart(anti_aliased: bool, donut: bool) -> PieChart<Rgb565> {
    let mut builder =
        PieChart::builder()
            .radius(RADIUS)
            .colors(&[Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE]);
    if donut {
        builder = builder.donut(12).background_color(Rgb565::WHITE);
    }
    #[cfg(feature = "anti-aliasing")]
    if anti_aliased {
        builder = builder.anti_alias(Rgb565::BLACK);
    }
    let _ = anti_aliased;
    builder.build().unwrap()
}

fn data() -> StaticDataSeries<Point2D, 256> {
    let mut data = StaticDataSeries::new();
    for (i, v) in [50.0, 30.0, 20.0].iter().enumerate() {
        data.push(Point2D::new(i as f32, *v)).unwrap();
    }
    data
}

/// Draw into a target starting at `origin`, the viewport at `corner`.
fn render(chart: &PieChart<Rgb565>, origin: Point, corner: Point) -> Fb {
    let mut fb = Fb::new(origin);
    let viewport = Rectangle::new(corner, Size::new(SIDE as u32, SIDE as u32));
    // No background in the draw config: it would paint the whole viewport.
    let config: ChartConfig<Rgb565> = ChartConfig {
        background_color: None,
        ..ChartConfig::default()
    };
    chart.draw(&data(), &config, viewport, &mut fb).unwrap();
    fb
}

fn assert_shifted(fb: &Fb, reference: &Fb, dx: i32, dy: i32, what: &str) {
    for y in 0..SIDE {
        for x in 0..SIDE {
            let (rx, ry) = (x - dx, y - dy);
            let expected = if (0..SIDE).contains(&rx) && (0..SIDE).contains(&ry) {
                reference.get(rx, ry)
            } else {
                UNTOUCHED
            };
            assert_eq!(fb.get(x, y), expected, "{what}: pixel ({x}, {y})");
        }
    }
}

#[test]
fn same_picture_at_negative_and_positive_offsets() {
    for &anti_aliased in modes() {
        for donut in [false, true] {
            let chart = chart(anti_aliased, donut);
            let reference = render(&chart, Point::zero(), Point::zero());
            for (x, y) in OFFSETS {
                let at = Point::new(x, y);
                let what = format!("aa {anti_aliased}, donut {donut}, at ({x}, {y})");
                assert_shifted(&render(&chart, at, at), &reference, 0, 0, &what);
            }
        }
    }
}

/// The target's box still limits the drawing, at negative coordinates too.
#[test]
fn clipped_to_a_box_at_negative_coordinates() {
    let origin = Point::new(-50, -40);
    for &anti_aliased in modes() {
        for donut in [false, true] {
            let chart = chart(anti_aliased, donut);
            let reference = render(&chart, Point::zero(), Point::zero());
            for (dx, dy) in [(-30, 0), (0, -30), (-30, -30), (30, 30)] {
                let what = format!("aa {anti_aliased}, donut {donut}, shift ({dx}, {dy})");
                let fb = render(&chart, origin, origin + Point::new(dx, dy));
                assert_shifted(&fb, &reference, dx, dy, &what);
            }
        }
    }
}

/// Records the spans of a target whose bounding box is as large as it can be.
struct Spans {
    origin: Point,
    spans: Vec<Rectangle>,
}

impl Dimensions for Spans {
    fn bounding_box(&self) -> Rectangle {
        Rectangle::new(self.origin, Size::new(u32::MAX, u32::MAX))
    }
}

impl DrawTarget for Spans {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.spans.extend(
            pixels
                .into_iter()
                .map(|Pixel(p, _)| Rectangle::new(p, Size::new(1, 1))),
        );
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _: Rgb565) -> Result<(), Self::Error> {
        self.spans.push(*area);
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        assert_eq!(colors.into_iter().count(), area.size.width as usize);
        self.spans.push(*area);
        Ok(())
    }
}

/// With a huge box, rows and columns are bounded by the radius and by `i32`.
#[test]
fn huge_box_is_bounded_by_radius_and_i32() {
    let reach = i64::from(RADIUS) + 1;
    for &anti_aliased in modes() {
        let chart = chart(anti_aliased, false);
        for (origin, corner) in [
            (Point::new(-1000, -1000), Point::new(-500, -500)),
            (
                Point::new(i32::MIN, i32::MIN),
                Point::new(i32::MIN, i32::MIN),
            ),
            // The pie reaches past i32::MAX.
            (Point::zero(), Point::new(i32::MAX - 40, i32::MAX - 40)),
        ] {
            let mut target = Spans {
                origin,
                spans: Vec::new(),
            };
            let viewport = Rectangle::new(corner, Size::new(SIDE as u32, SIDE as u32));
            chart
                .draw(&data(), &ChartConfig::default(), viewport, &mut target)
                .unwrap();
            let cx = i64::from(corner.x.saturating_add(SIDE / 2));
            let cy = i64::from(corner.y.saturating_add(SIDE / 2));
            assert!(!target.spans.is_empty(), "nothing drawn at {corner:?}");
            for span in &target.spans {
                let (x, y) = (i64::from(span.top_left.x), i64::from(span.top_left.y));
                let end = x + i64::from(span.size.width);
                assert!(
                    x >= cx - reach && end <= cx + reach + 1 && (y - cy).abs() <= reach,
                    "aa {anti_aliased}, at {corner:?}: span {span:?}"
                );
                assert!(end - 1 <= i64::from(i32::MAX), "span {span:?}");
            }
        }
    }
}
