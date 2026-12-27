//! A few hundred random gauges, checked against what the rustdoc of the gauge
//! says rather than against stored pictures.
//!
//! The generator has a fixed seed, so every run draws the same gauges; a
//! failure names the case, which holds all of its inputs. Checked for each:
//!
//! - nothing panics, also in viewports too small for the gauge;
//! - in a viewport that holds the gauge, no pixel lies outside the viewport,
//!   and none further from the centre than the gauge reaches;
//! - building and drawing the gauge again gives the same pixels;
//! - a value outside the range draws like the nearer end of the range;
//! - the needle ends where the value belongs on the dial;
//! - a zone at least [`SHOWN`] pixels long has its colour on the ring.
//!
//! The angles of the preset gauge types are written down in [`angles`].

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
        traits::{Chart, ChartConfig},
        GaugeChart, GaugeType, NeedleShape,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const SEED: u64 = 0x6761_7567_6531;
const CASES: u32 = 400;

/// Shortest zone, in pixels of arc, whose colour is looked for.
const SHOWN: f64 = 4.0;

/// The default margin on each side of the viewport.
const MARGIN: i32 = 10;
/// Half the default width of the ring.
const HALF_RING: f64 = 4.0;
/// The default radius of the hub, and the length of an arrow head.
const HUB: f64 = 5.0;
const ARROW: f64 = 8.0;

/// How far the target reaches past the viewport, to catch stray pixels.
const BORDER: i32 = 12;

const ZONE_COLOURS: [Rgb565; 8] = [
    Rgb565::RED,
    Rgb565::GREEN,
    Rgb565::YELLOW,
    Rgb565::CYAN,
    Rgb565::MAGENTA,
    Rgb565::CSS_ORANGE,
    Rgb565::CSS_PURPLE,
    Rgb565::CSS_BROWN,
];
const NEEDLE: Rgb565 = Rgb565::BLUE;
const BACKGROUND: Rgb565 = Rgb565::WHITE;

/// What the backend in use may be off by, in pixels, at `radius`: rounding
/// to whole pixels, and for two backends their coarser sine and cosine.
fn tolerance(radius: f64) -> f64 {
    let coarse = cfg!(all(
        any(feature = "fixed-point", feature = "cordic-math"),
        not(any(feature = "floating-point", feature = "libm-math"))
    ));
    if coarse {
        2.5 + radius / 40.0
    } else {
        2.0
    }
}

/// SplitMix64.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// 0 to `n - 1`.
    fn below(&mut self, n: u32) -> u32 {
        (self.next() % u64::from(n)) as u32
    }

    fn between(&mut self, low: i32, high: i32) -> i32 {
        low + self.below((high - low + 1) as u32) as i32
    }

    /// 0.0 up to 1.0.
    fn unit(&mut self) -> f32 {
        self.below(1 << 24) as f32 / (1 << 24) as f32
    }

    fn real(&mut self, low: f32, high: f32) -> f32 {
        low + self.unit() * (high - low)
    }
}

#[derive(Debug, Clone)]
struct Case {
    gauge_type: GaugeType,
    radius: u32,
    min: f32,
    max: f32,
    value: f32,
    shape: NeedleShape,
    length: f32,
    width: u32,
    /// `None` keeps the three default zones.
    zones: Option<Vec<(f32, f32)>>,
    background: bool,
    viewport: Rectangle,
    /// Whether the viewport holds the whole gauge.
    fits: bool,
}

impl Case {
    fn random(random: &mut Random) -> Self {
        let gauge_type = match random.below(8) {
            0 => GaugeType::Semicircle,
            1 => GaugeType::ThreeQuarter,
            2 => GaugeType::FullCircle,
            kind => {
                // Mostly ordinary dials, some of many turns.
                let limit = if kind == 3 { 36_000.0 } else { 360.0 };
                let start_angle = random.real(-limit, limit);
                let end_angle = if kind < 6 {
                    random.real(-limit, limit)
                } else {
                    (start_angle + random.real(1.0, 360.0)).min(36_000.0)
                };
                GaugeType::Custom {
                    start_angle,
                    end_angle,
                }
            }
        };

        let radius = match random.below(8) {
            0 => random.below(16),
            _ => 16 + random.below(105),
        };

        let low = random.real(-1000.0, 1000.0);
        let span = 10f32.powi(random.between(-1, 4)) * random.real(1.0, 10.0);
        let (min, max) = if random.below(5) == 0 {
            (low + span, low)
        } else {
            (low, low + span)
        };
        let value = match random.below(16) {
            0 => min,
            1 => max,
            2 => [f32::MAX, f32::INFINITY, f32::MIN, f32::NEG_INFINITY][random.below(4) as usize],
            3..=5 => low + span * random.real(-1.0, 2.0),
            _ => low + span * random.unit(),
        };

        // A zone, from very short to the whole dial. In a reversed range the
        // larger value is its start.
        let zone = |random: &mut Random| {
            let part = match random.below(4) {
                0 => 1.0,
                1 => random.unit(),
                2 => random.real(0.01, 0.1),
                _ => random.real(0.0, 0.01),
            };
            let from = random.real(0.0, 1.0 - part.min(0.999));
            // Some reach past the ends of the range.
            let from = if part == 1.0 {
                -0.1 * random.unit()
            } else {
                from
            };
            let (a, b) = (min + (max - min) * from, min + (max - min) * (from + part));
            (a.max(b), a.min(b))
        };
        let zones = (random.below(8) != 0).then(|| {
            (0..random.below(9))
                .map(|_| {
                    let (high, low) = zone(random);
                    if min < max {
                        (low, high)
                    } else {
                        (high, low)
                    }
                })
                .collect()
        });

        let shape =
            [NeedleShape::Line, NeedleShape::Arrow, NeedleShape::Pointer][random.below(3) as usize];
        let length = if random.below(4) == 0 {
            1.0
        } else {
            random.unit()
        };
        let width = 1 + random.below(6);

        let fits = random.below(8) != 0;
        let side = if fits {
            2 * (reach(radius, length, width).ceil() as i32 + MARGIN)
        } else {
            0
        };
        let size = |random: &mut Random| match fits {
            true => (side + random.between(0, 40)) as u32,
            false => random.below(2 * radius + 40),
        };
        let size = Size::new(size(random), size(random));
        let top_left = Point::new(random.between(-2000, 2000), random.between(-2000, 2000));

        Self {
            gauge_type,
            radius,
            min,
            max,
            value,
            shape,
            length,
            width,
            zones,
            background: random.below(4) == 0,
            viewport: Rectangle::new(top_left, size),
            fits,
        }
    }

    /// The zones the gauge has, in drawing order.
    fn zones(&self) -> Vec<(f32, f32, Rgb565)> {
        match &self.zones {
            None => vec![
                (0.0, 30.0, Rgb565::GREEN),
                (30.0, 70.0, Rgb565::YELLOW),
                (70.0, 100.0, Rgb565::RED),
            ],
            Some(zones) => zones
                .iter()
                .zip(ZONE_COLOURS)
                .map(|(&(start, end), colour)| (start, end, colour))
                .collect(),
        }
    }

    fn draw(&self, value: f32, needle_width: u32) -> Frame {
        let mut builder = GaugeChart::<Rgb565>::builder()
            .gauge_type(self.gauge_type)
            .value_range(self.min, self.max)
            .radius(self.radius)
            .needle_style(self.shape, NEEDLE, self.length, needle_width);
        if let Some(zones) = &self.zones {
            builder = builder.clear_threshold_zones();
            for (&(start, end), colour) in zones.iter().zip(ZONE_COLOURS) {
                builder = builder.add_threshold_zone(start, end, colour);
            }
        }
        let chart = builder
            .build()
            .unwrap_or_else(|e| panic!("{e:?}: {self:?}"));
        let mut config: ChartConfig<Rgb565> = chart.config().clone();
        if self.background {
            config.background_color = Some(BACKGROUND);
        }
        let mut data = StaticDataSeries::<Point2D, 1>::new();
        data.push(Point2D::new(0.0, value)).unwrap();
        let mut frame = Frame::around(self.viewport);
        chart
            .draw(&data, &config, self.viewport, &mut frame)
            .unwrap_or_else(|e| panic!("{e:?}: {self:?}"));
        frame
    }

    /// The centre of the viewport inside the margins.
    fn centre(&self) -> Point {
        let middle = |size: u32| MARGIN + (size as i32 - 2 * MARGIN).max(0) / 2;
        self.viewport.top_left
            + Point::new(
                middle(self.viewport.size.width),
                middle(self.viewport.size.height),
            )
    }

    /// Where `value` is on the dial, 0 at its start and 1 at its end.
    fn part(&self, value: f32) -> f64 {
        let (value, min, max) = (f64::from(value), f64::from(self.min), f64::from(self.max));
        ((value - min) / (max - min)).clamp(0.0, 1.0)
    }
}

/// Start and end of the dial, in degrees clockwise from the right.
fn angles(gauge_type: GaugeType) -> (f64, f64) {
    match gauge_type {
        GaugeType::Semicircle => (-90.0, 90.0),
        GaugeType::ThreeQuarter => (-135.0, 135.0),
        GaugeType::FullCircle => (0.0, 360.0),
        GaugeType::Custom {
            start_angle,
            end_angle,
        } => (f64::from(start_angle), f64::from(end_angle)),
    }
}

/// The furthest from the centre that a gauge draws: its ring, its hub or its
/// needle with the arrow head.
fn reach(radius: u32, length: f32, width: u32) -> f64 {
    let radius = f64::from(radius);
    let needle = radius * f64::from(length);
    (radius + HALF_RING).max(needle.max(ARROW)).max(HUB) + f64::from(width) + tolerance(radius)
}

/// A display somewhat larger than the viewport.
#[derive(PartialEq)]
struct Frame {
    area: Rectangle,
    /// The first pixel drawn off the display.
    off: Option<Point>,
    pixels: Vec<Option<Rgb565>>,
}

impl Frame {
    fn around(viewport: Rectangle) -> Self {
        let area = Rectangle::new(
            viewport.top_left - Point::new(BORDER, BORDER),
            viewport.size + Size::new_equal(2 * BORDER as u32),
        );
        Self {
            area,
            off: None,
            pixels: vec![None; (area.size.width * area.size.height) as usize],
        }
    }

    fn index(&self, at: Point) -> Option<usize> {
        let offset = at - self.area.top_left;
        self.area
            .contains(at)
            .then(|| offset.y as usize * self.area.size.width as usize + offset.x as usize)
    }

    fn get(&self, at: Point) -> Option<Rgb565> {
        self.index(at).and_then(|i| self.pixels[i])
    }

    /// Every drawn pixel on the display.
    fn drawn(&self) -> impl Iterator<Item = (Point, Rgb565)> + '_ {
        let width = self.area.size.width as usize;
        self.pixels.iter().enumerate().filter_map(move |(i, c)| {
            let at = Point::new((i % width) as i32, (i / width) as i32);
            c.map(|c| (self.area.top_left + at, c))
        })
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
        for Pixel(at, colour) in pixels {
            match self.index(at) {
                Some(i) => self.pixels[i] = Some(colour),
                None => {
                    self.off.get_or_insert(at);
                }
            }
        }
        Ok(())
    }

    // Row by row: a background a pixel at a time is slow in a debug build.
    fn fill_solid(&mut self, area: &Rectangle, colour: Rgb565) -> Result<(), Self::Error> {
        let on = area.intersection(&self.area);
        if on != *area && !area.is_zero_sized() {
            self.off.get_or_insert(area.top_left);
        }
        if let Some(first) = self.index(on.top_left) {
            let stride = self.area.size.width as usize;
            for row in 0..on.size.height as usize {
                let from = first + row * stride;
                self.pixels[from..from + on.size.width as usize].fill(Some(colour));
            }
        }
        Ok(())
    }
}

/// Only for viewports that hold the gauge: the gauge stays in them, and the
/// display does not clip it.
fn check_bounds(case: &Case, frame: &Frame) {
    let centre = case.centre();
    let reach = reach(case.radius, case.length, case.width);
    // The gauge is told the size of the display, and its viewport is well
    // inside it.
    assert_eq!(frame.off, None, "drawn off the display: {case:?}");
    for (at, colour) in frame.drawn() {
        assert!(
            case.viewport.contains(at),
            "{at:?} is outside the viewport: {case:?}"
        );
        if case.background && colour == BACKGROUND {
            continue;
        }
        let from = at - centre;
        assert!(
            f64::from(from.x).hypot(f64::from(from.y)) <= reach,
            "{at:?} is further than {reach:.1} px from the centre {centre:?}: {case:?}"
        );
    }
}

/// The pixel of the needle furthest from the centre is at its tip.
fn check_needle(case: &Case, frame: &Frame) -> bool {
    let radius = f64::from(case.radius);
    let length = (case.radius as f32 * case.length).floor();
    // A shorter one hides in the hub and behind its own arrow head.
    if length < 16.0 {
        return false;
    }
    let (start, end) = angles(case.gauge_type);
    let (sin, cos) = (start + case.part(case.value) * (end - start))
        .to_radians()
        .sin_cos();
    let (x, y) = (f64::from(length) * cos, f64::from(length) * sin);
    let centre = case.centre();
    let (dx, dy) = frame
        .drawn()
        .filter(|&(_, c)| c == NEEDLE)
        .map(|(at, _)| (f64::from(at.x - centre.x), f64::from(at.y - centre.y)))
        .max_by(|a, b| a.0.hypot(a.1).total_cmp(&b.0.hypot(b.1)))
        .unwrap_or_else(|| panic!("no needle: {case:?}"));
    let off = (dx - x).hypot(dy - y);
    let allowed = f64::from(case.width) + tolerance(radius);
    assert!(
        off <= allowed,
        "the needle ends at ({dx}, {dy}), {off:.1} px from ({x:.1}, {y:.1}): {case:?}"
    );
    true
}

/// Each long enough zone has its colour in the middle of its arc, unless a
/// later zone lies there. Returns how many zones were looked at.
fn check_zones(case: &Case) -> u32 {
    let radius = f64::from(case.radius);
    // A smaller ring is partly under the hub and the arrow head.
    if case.radius < 16 {
        return 0;
    }
    let (start, end) = angles(case.gauge_type);
    // A dial whose angles run backwards has no zones.
    if start >= end {
        return 0;
    }
    let arcs: Vec<(f64, f64, Rgb565)> = case
        .zones()
        .iter()
        .map(|&(from, to, colour)| {
            let angle = |v| start + case.part(v) * (end - start);
            (angle(from), angle(to), colour)
        })
        .filter(|&(from, to, _)| from < to)
        .collect();
    if arcs.is_empty() {
        return 0;
    }
    // Without the needle, which could lie over the zone.
    let mut bare = case.clone();
    bare.length = 0.0;
    bare.shape = NeedleShape::Line;
    let frame = bare.draw(case.value, 0);
    let centre = case.centre();
    let mut looked = 0;
    for (i, &(from, to, colour)) in arcs.iter().enumerate() {
        if radius * (to - from).to_radians() < SHOWN {
            continue;
        }
        let middle = (from + to) / 2.0;
        // Degrees that 4 px of the ring take.
        let near = (4.0 / radius).to_degrees();
        let covered = arcs[i + 1..].iter().any(|&(from, to, _)| {
            to - from + 2.0 * near >= 360.0
                || (middle - from + near).rem_euclid(360.0) <= to - from + 2.0 * near
        });
        if covered {
            continue;
        }
        let (sin, cos) = middle.to_radians().sin_cos();
        let (x, y) = (radius * cos, radius * sin);
        let slack = tolerance(radius);
        // Only the pixels around that point: a whole frame per zone is slow.
        let reach = slack.ceil() as i32;
        let shown = (-reach..=reach)
            .flat_map(|dy| (-reach..=reach).map(move |dx| Point::new(dx, dy)))
            .map(|d| Point::new(x.round() as i32, y.round() as i32) + d)
            .filter(|at| (f64::from(at.x) - x).hypot(f64::from(at.y) - y) <= slack)
            .any(|at| frame.get(centre + at) == Some(colour));
        assert!(
            shown,
            "zone {colour:?} from {from} to {to} degrees is not at ({x:.1}, {y:.1}): {case:?}"
        );
        looked += 1;
    }
    looked
}

#[test]
fn random_gauges_keep_what_the_rustdoc_says() {
    let mut random = Random(SEED);
    let (mut clamped, mut needles, mut zones) = (0, 0, 0);
    for _ in 0..CASES {
        let case = Case::random(&mut random);
        let frame = case.draw(case.value, case.width);
        assert!(
            frame == case.draw(case.value, case.width),
            "two draws differ: {case:?}"
        );

        let (low, high) = (case.min.min(case.max), case.min.max(case.max));
        if case.value < low || case.value > high {
            let nearer = case.value.clamp(low, high);
            assert!(
                frame == case.draw(nearer, case.width),
                "not drawn like {nearer}: {case:?}"
            );
            clamped += 1;
        }

        if case.fits {
            check_bounds(&case, &frame);
            needles += u32::from(check_needle(&case, &frame));
            zones += check_zones(&case);
        }
    }
    // The generator still reaches every check.
    assert!(
        clamped > 40 && needles > 200 && zones > 250,
        "{clamped} values outside the range, {needles} needles, {zones} zones"
    );
}
