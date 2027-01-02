//! Shared support for the `tests/robustness_*.rs` property tests.
//!
//! Conventions:
//! - Use the default `ProptestConfig` (`proptest! { ... }` without a config) so
//!   the `PROPTEST_CASES` environment variable raises the case count.
//! - Add a plain `#[test]` regression case for every bug a property finds.
//! - Gate each file with `#![cfg(feature = "...")]` for the chart it needs, and
//!   on the math backend where float values are required.
//! - Tests run in debug, so an integer overflow counts as a panic.
//! - Draw only into [`RecordingTarget`] or [`ClippingTarget`]; never open an
//!   SDL window.
//!
//! Include it from a test file with `mod robustness_support;`.
#![allow(dead_code)]

use embedded_charts::data::Point2D;
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{Dimensions, OriginDimensions, Point, Size},
    pixelcolor::PixelColor,
    primitives::{PointsIter, Rectangle},
    Pixel,
};
use proptest::prelude::*;
use proptest::strategy::{NewTree, ValueTree};
use proptest::test_runner::TestRunner;

/// Edge length reported by [`RecordingTarget`]'s `bounding_box`: `u32::MAX / 2`
/// wide and high, anchored at the origin, so that charts never clip early.
pub const TARGET_SIZE: u32 = u32::MAX / 2;

/// In-memory `DrawTarget` that only counts pixels. It never panics, whatever
/// coordinate it is given (including `i32::MIN`/`i32::MAX`).
#[derive(Debug, Clone)]
pub struct RecordingTarget<C: PixelColor> {
    allowed: Option<Rectangle>,
    pixels: u64,
    outside: u64,
    first_outside: Option<Point>,
    last_color: Option<C>,
}

impl<C: PixelColor> RecordingTarget<C> {
    /// Target that counts every pixel and treats none as outside.
    pub fn new() -> Self {
        Self {
            allowed: None,
            pixels: 0,
            outside: 0,
            first_outside: None,
            last_color: None,
        }
    }

    /// Target that also counts pixels falling outside `allowed`.
    pub fn with_allowed(allowed: Rectangle) -> Self {
        Self {
            allowed: Some(allowed),
            ..Self::new()
        }
    }

    /// Total number of pixels drawn.
    pub fn pixels(&self) -> u64 {
        self.pixels
    }

    /// Number of pixels drawn outside the allowed rectangle (0 if none was set).
    pub fn outside(&self) -> u64 {
        self.outside
    }

    /// First pixel found outside the allowed rectangle, if any.
    pub fn first_outside(&self) -> Option<Point> {
        self.first_outside
    }

    /// Colour of the most recently drawn pixel.
    pub fn last_color(&self) -> Option<C> {
        self.last_color
    }

    /// Panics if any pixel was drawn outside the allowed rectangle.
    pub fn assert_inside(&self) {
        assert_eq!(
            self.outside, 0,
            "{} pixel(s) drawn outside {:?}, first at {:?}",
            self.outside, self.allowed, self.first_outside
        );
    }
}

impl<C: PixelColor> Default for RecordingTarget<C> {
    fn default() -> Self {
        Self::new()
    }
}

/// Overflow-safe containment test.
fn contains(r: &Rectangle, p: Point) -> bool {
    let x0 = r.top_left.x as i64;
    let y0 = r.top_left.y as i64;
    let (px, py) = (p.x as i64, p.y as i64);
    px >= x0 && py >= y0 && px < x0 + r.size.width as i64 && py < y0 + r.size.height as i64
}

impl<C: PixelColor> OriginDimensions for RecordingTarget<C> {
    fn size(&self) -> Size {
        Size::new(TARGET_SIZE, TARGET_SIZE)
    }
}

impl<C: PixelColor> DrawTarget for RecordingTarget<C> {
    type Color = C;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<C>>,
    {
        for Pixel(p, c) in pixels {
            self.pixels += 1;
            self.last_color = Some(c);
            if let Some(a) = &self.allowed {
                if !contains(a, p) {
                    self.outside += 1;
                    self.first_outside.get_or_insert(p);
                }
            }
        }
        Ok(())
    }
}

// Keep `Dimensions` in scope for callers that want `bounding_box()`.
#[allow(unused)]
fn _bounding_box_available<C: PixelColor>(t: &RecordingTarget<C>) -> Rectangle {
    t.bounding_box()
}

/// The values of [`adversarial_f32`] with their weights, handed to `$oneof`.
macro_rules! adversarial_f32_arms {
    ($oneof:ident) => {
        $oneof![
            3 => Just(f32::NAN),
            3 => Just(f32::INFINITY),
            3 => Just(f32::NEG_INFINITY),
            3 => Just(f32::MAX),
            3 => Just(f32::MIN),
            2 => Just(f32::MIN_POSITIVE),
            2 => Just(-f32::MIN_POSITIVE),
            2 => Just(0.0f32),
            2 => Just(-0.0f32),
            2 => Just(f32::EPSILON),
            2 => (1u32..0x0080_0000).prop_map(f32::from_bits), // positive subnormals
            1 => (0x8000_0001u32..0x8080_0000).prop_map(f32::from_bits), // negative subnormals
            3 => -1.0e-6f32..1.0e-6,
            3 => -1.0e12f32..1.0e12,
            12 => -1000.0f32..1000.0,
            2 => any::<f32>(),
        ]
    };
}

/// Any f32: NaN, ±inf, MAX, MIN, MIN_POSITIVE, ±0.0, subnormals, small/large
/// normal values and ordinary ranges.
pub fn adversarial_f32() -> impl Strategy<Value = f32> {
    adversarial_f32_arms!(prop_oneof)
}

/// Like `prop_oneof!`, but only the drawn arm is set up. `prop_oneof!` also
/// forks a random generator for every arm listed before the drawn one, to
/// shrink towards it, which takes most of the time of a test that builds
/// hundreds of values per case. A failing value is shrunk within its own arm
/// only.
#[derive(Debug)]
pub struct OneArm<T> {
    arms: Vec<(u32, BoxedStrategy<T>)>,
}

impl<T: core::fmt::Debug> Strategy for OneArm<T> {
    type Tree = Box<dyn ValueTree<Value = T>>;
    type Value = T;

    fn new_tree(&self, runner: &mut TestRunner) -> NewTree<Self> {
        let total: u32 = self.arms.iter().map(|(weight, _)| weight).sum();
        let mut pick = (0..total).new_tree(runner)?.current();
        for (weight, arm) in &self.arms {
            if pick < *weight {
                return arm.new_tree(runner);
            }
            pick -= weight;
        }
        unreachable!("the pick is below the sum of the weights")
    }
}

macro_rules! one_arm {
    ($($weight:expr => $arm:expr,)+) => {
        OneArm { arms: vec![$(($weight, $arm.boxed())),+] }
    };
}

/// [`series_of`] for long series: the same values with the same weights, built
/// with [`OneArm`].
pub fn long_series_of(
    len: impl Into<proptest::collection::SizeRange>,
) -> impl Strategy<Value = Vec<Point2D>> {
    let value = || adversarial_f32_arms!(one_arm);
    let point = (value(), value()).prop_map(|(x, y)| Point2D::new(x, y));
    proptest::collection::vec(point, len)
}

/// Finite f32 only (never NaN or ±inf), still including extremes.
pub fn finite_f32() -> impl Strategy<Value = f32> {
    adversarial_f32().prop_map(|v| if v.is_finite() { v } else { 0.0 })
}

/// Point with adversarial coordinates.
pub fn adversarial_point() -> impl Strategy<Value = Point2D> {
    (adversarial_f32(), adversarial_f32()).prop_map(|(x, y)| Point2D::new(x, y))
}

/// Vector of adversarial values with a length drawn from `len`.
pub fn series_of(
    len: impl Into<proptest::collection::SizeRange>,
) -> impl Strategy<Value = Vec<Point2D>> {
    proptest::collection::vec(adversarial_point(), len)
}

/// `n` points that all share one adversarial value for x and one for y
/// (zero range), `n` taken from `len`.
pub fn all_equal_series(
    len: impl Into<proptest::collection::SizeRange>,
) -> impl Strategy<Value = Vec<Point2D>> {
    (
        adversarial_f32(),
        adversarial_f32(),
        proptest::collection::vec(Just(()), len),
    )
        .prop_map(|(x, y, v)| v.iter().map(|_| Point2D::new(x, y)).collect())
}

fn extreme_i32() -> impl Strategy<Value = i32> {
    prop_oneof![
        2 => Just(i32::MIN),
        2 => Just(i32::MAX),
        1 => (0i32..64).prop_map(|d| i32::MIN + d),
        1 => (0i32..64).prop_map(|d| i32::MAX - d),
        2 => -64i32..64,
        3 => -100_000i32..100_000,
        2 => any::<i32>(),
    ]
}

fn adversarial_size() -> impl Strategy<Value = u32> {
    prop_oneof![
        2 => Just(0u32),
        3 => Just(1u32),
        2 => Just(2u32),
        4 => 3u32..16,
        4 => 16u32..64,
        4 => 64u32..2048,
        2 => Just(u32::MAX / 2),
        2 => Just(u32::MAX / 2 - 1),
        1 => Just(u32::MAX),
        1 => (u32::MAX / 4)..=(u32::MAX / 2),
    ]
}

/// Viewport anywhere in i32 space, with sizes from 0 up to ~`u32::MAX`.
pub fn adversarial_viewport() -> impl Strategy<Value = Rectangle> {
    (
        extreme_i32(),
        extreme_i32(),
        adversarial_size(),
        adversarial_size(),
    )
        .prop_map(|(x, y, w, h)| Rectangle::new(Point::new(x, y), Size::new(w, h)))
}

/// Ordinary viewport: near the origin, 40..=600 px each way.
pub fn normal_viewport() -> impl Strategy<Value = Rectangle> {
    (-50i32..200, -50i32..200, 40u32..=600, 40u32..=600)
        .prop_map(|(x, y, w, h)| Rectangle::new(Point::new(x, y), Size::new(w, h)))
}

/// Draw calls one case may make on a [`ClippingTarget`].
pub const MAX_CALLS: u32 = 20_000;

/// Pixels one case may hand a [`ClippingTarget`] one at a time.
pub const MAX_PIXELS: u64 = 500_000;

/// A display that, like many drivers, intersects rectangles with its own area.
///
/// embedded-graphics computes that intersection in `i32`, so a rectangle that
/// does not fit `i32` panics here, also in release builds, while
/// [`RecordingTarget`] accepts it. A draw that does not end runs into
/// [`MAX_CALLS`] or [`MAX_PIXELS`] and panics too.
pub struct ClippingTarget<C> {
    area: Rectangle,
    calls: u32,
    pixels: u64,
    color: core::marker::PhantomData<C>,
}

impl<C: PixelColor> ClippingTarget<C> {
    /// A display covering `area`, which must fit `i32`.
    pub fn new(area: Rectangle) -> Self {
        Self {
            area,
            calls: 0,
            pixels: 0,
            color: core::marker::PhantomData,
        }
    }

    fn call(&mut self) {
        self.calls += 1;
        assert!(self.calls <= MAX_CALLS, "more than {MAX_CALLS} draw calls");
    }

    /// Panics for the rectangles on which the intersection of embedded-graphics
    /// does: it adds the size to the corner in `i32`. Without debug assertions
    /// it wraps around instead, so the check is made here too.
    fn assert_fits(area: &Rectangle) {
        let fits = |start: i32, len: u32| {
            i32::try_from(len).is_ok_and(|len| start.checked_add(len).is_some())
        };
        assert!(
            area.is_zero_sized()
                || fits(area.top_left.x, area.size.width)
                    && fits(area.top_left.y, area.size.height),
            "{area:?} does not fit i32"
        );
    }

    fn pixel(&mut self) {
        self.pixels += 1;
        assert!(self.pixels <= MAX_PIXELS, "more than {MAX_PIXELS} pixels");
    }
}

impl<C: PixelColor> Dimensions for ClippingTarget<C> {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl<C: PixelColor> DrawTarget for ClippingTarget<C> {
    type Color = C;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<C>>,
    {
        self.call();
        // A driver drops the points off the display; taking them is what runs
        // the arithmetic of a lazy iterator.
        for _ in pixels {
            self.pixel();
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = C>,
    {
        self.call();
        Self::assert_fits(area);
        // A rectangle off the display takes no colours.
        if !area.intersection(&self.area).is_zero_sized() {
            for _ in area.points().zip(colors) {
                self.pixel();
            }
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _color: C) -> Result<(), Self::Error> {
        self.call();
        Self::assert_fits(area);
        let _ = area.intersection(&self.area);
        Ok(())
    }
}

/// Edge length of the display of [`assert_draws_clipped`].
const SCREEN: u32 = 240;

/// Calls `draw` for every viewport `(x, y, width, height)`, on a 240 x 240
/// display at the origin and on one at the viewport's corner, and panics at the
/// end with the list of the viewports whose draw panicked.
pub fn assert_draws_clipped<C: PixelColor>(
    viewports: &[(i32, i32, u32, u32)],
    draw: impl Fn(Rectangle, &mut ClippingTarget<C>),
) {
    let mut failed = Vec::new();
    for &(x, y, width, height) in viewports {
        let viewport = Rectangle::new(Point::new(x, y), Size::new(width, height));
        let near = |v: i32| v.min(i32::MAX - SCREEN as i32);
        let corners = [Point::zero(), Point::new(near(x), near(y))];
        for (i, corner) in corners.into_iter().enumerate() {
            if i == 1 && corner == corners[0] {
                continue;
            }
            let mut target = ClippingTarget::new(Rectangle::new(corner, Size::new_equal(SCREEN)));
            let call = std::panic::AssertUnwindSafe(|| draw(viewport, &mut target));
            if std::panic::catch_unwind(call).is_err() {
                failed.push((x, y, width, height));
                break;
            }
        }
    }
    assert!(failed.is_empty(), "panicked for viewports {failed:?}");
}

/// Viewports of an ordinary size that reach past `i32::MAX`. They are part of
/// [`CLIPPING_VIEWPORTS`] too.
pub const PAST_LIMIT_VIEWPORTS: &[(i32, i32, u32, u32)] = &[
    (i32::MAX - 239, 0, 240, 240),
    (0, i32::MAX - 239, 240, 240),
    (i32::MAX - 100, i32::MAX - 100, 240, 240),
];

/// Viewports at the limits of the coordinates and past them, and an ordinary
/// one.
pub const CLIPPING_VIEWPORTS: &[(i32, i32, u32, u32)] = &[
    (0, 0, 240, 240),
    (i32::MIN, i32::MIN, 40, 40),
    (i32::MAX - 20, 0, 40, 40),
    (0, i32::MAX - 20, 40, 40),
    (i32::MAX, i32::MAX, 40, 40),
    (i32::MIN, 0, u32::MAX, 40),
    (0, i32::MIN, 40, u32::MAX),
    (0, 0, u32::MAX, u32::MAX),
    (i32::MAX - 239, 0, 240, 240),
    (0, i32::MAX - 239, 240, 240),
    (i32::MAX - 100, i32::MAX - 100, 240, 240),
];

/// Three points, or as many as the series holds.
pub fn clipping_series<const N: usize>(
) -> embedded_charts::data::series::StaticDataSeries<Point2D, N> {
    let mut data = embedded_charts::data::series::StaticDataSeries::new();
    for (x, y) in [(0.0, 1.0), (1.0, 3.0), (2.0, 2.0)] {
        let _ = data.push(Point2D::new(x, y));
    }
    data
}
