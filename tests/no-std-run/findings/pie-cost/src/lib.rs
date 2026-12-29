//! The test pictures: pies on a small frame, reduced to checksums.
#![no_std]

use core::fmt::{self, Write};

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig},
        PieChart,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const W: usize = 96;
const H: usize = 80;

/// The slice colours; all different, so that a pixel tells its slice.
const COLORS: [Rgb565; 16] = {
    let mut colors = [Rgb565::BLACK; 16];
    let mut i = 0;
    while i < 16 {
        colors[i] = Rgb565::new(i as u8 + 1, 2 * i as u8 + 3, 31 - i as u8);
        i += 1;
    }
    colors
};

/// 64-bit FNV-1a.
struct Fnv(u64);

impl Fnv {
    const fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn add(&mut self, value: u32) {
        for byte in value.to_le_bytes() {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
}

/// A frame whose top left pixel is at `origin`. It also takes a checksum of
/// the solid rows it is sent, so that the calls are compared and not only
/// the pixels.
pub struct Frame {
    origin: Point,
    pixels: [Rgb565; W * H],
    calls: Fnv,
}

impl Frame {
    /// An empty frame.
    pub const fn new() -> Self {
        Self {
            origin: Point::zero(),
            pixels: [Rgb565::BLACK; W * H],
            calls: Fnv::new(),
        }
    }

    fn reset(&mut self, origin: Point) {
        self.origin = origin;
        self.pixels.fill(Rgb565::BLACK);
        self.calls = Fnv::new();
    }
}

impl Default for Frame {
    fn default() -> Self {
        Self::new()
    }
}

impl Dimensions for Frame {
    fn bounding_box(&self) -> Rectangle {
        Rectangle::new(self.origin, Size::new(W as u32, H as u32))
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
            let p = p - self.origin;
            if (0..W as i32).contains(&p.x) && (0..H as i32).contains(&p.y) {
                self.pixels[p.y as usize * W + p.x as usize] = color;
            }
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.calls.add(area.top_left.x as u32);
        self.calls.add(area.top_left.y as u32);
        self.calls.add(area.size.width);
        self.calls.add(area.size.height);
        self.calls.add(u32::from(color.into_storage()));
        self.fill_contiguous(area, core::iter::repeat(color))
    }
}

/// A target that throws every call away, to measure the library alone.
pub struct Nothing;

impl OriginDimensions for Nothing {
    fn size(&self) -> Size {
        Size::new(128, 128)
    }
}

impl DrawTarget for Nothing {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, _: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        core::hint::black_box((area, color));
        Ok(())
    }
}

/// One pie.
pub struct Pie {
    chart: PieChart<Rgb565>,
    data: StaticDataSeries<Point2D, 256>,
}

impl Pie {
    /// A pie of `values` with the first `colors` of the slice colours.
    pub fn new(values: &[f32], radius: u32, start: f32, hole: Option<u32>, colors: usize) -> Self {
        let mut builder = PieChart::builder()
            .radius(radius)
            .start_angle(start)
            .colors(&COLORS[..colors]);
        if let Some(hole) = hole {
            builder = builder.donut(hole);
        }
        let mut data = StaticDataSeries::new();
        for &value in values {
            data.push(Point2D::new(0.0, value)).unwrap();
        }
        Self {
            chart: builder.build().unwrap(),
            data,
        }
    }

    /// The pie of the measurements: radius 50, `slices` slices of 3 to 7
    /// parts, from 17 degrees.
    pub fn measured(slices: usize) -> Self {
        let mut values = [0.0; 16];
        for (i, value) in values.iter_mut().enumerate() {
            *value = (3 + (i * 7) % 5) as f32;
        }
        Self::new(&values[..slices], 50, 17.0, None, 16)
    }

    /// Draws into `view` of `target`; whether that succeeded.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(&self, view: Rectangle, target: &mut D) -> bool {
        self.chart
            .draw(&self.data, &ChartConfig::default(), view, target)
            .is_ok()
    }
}

/// The viewport of the measured pies.
pub fn whole() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(128, 128))
}

fn show(
    out: &mut impl Write,
    frame: &mut Frame,
    name: fmt::Arguments,
    pie: &Pie,
    origin: Point,
    view: Rectangle,
) -> fmt::Result {
    frame.reset(origin);
    let result = if pie.draw(view, frame) { "ok" } else { "error" };
    let mut sum = Fnv::new();
    let mut lit = 0;
    for pixel in &frame.pixels {
        sum.add(u32::from(pixel.into_storage()));
        lit += u32::from(*pixel != Rgb565::BLACK);
    }
    writeln!(
        out,
        "{name} {result} pixels={:016x} calls={:016x} lit={lit}",
        sum.0, frame.calls.0
    )
}

/// Pies chosen for their edges: on the axes and diagonals, thin, wide, whole.
const SHAPES: [&[f32]; 13] = [
    &[1.0],
    &[1.0, 1.0],
    &[3.0, 1.0],
    &[1.0, 3.0],
    &[1.0, 1.0, 1.0, 1.0],
    &[1.0, 0.0, 2.0, 0.0],
    &[1.0, 2.0, 3.0, 4.0, 5.0],
    &[1.0; 8],
    &[1.0; 16],
    // Thinner than a pixel; the last three round to one direction or to a
    // whole disc with some backends.
    &[1000.0, 1.0, 1000.0, 1.0, 500.0],
    &[1e4, 1.0, 1e4],
    &[1.0, 1e7, 1.0],
    &[1e6, 1.0, 1.0, 1.0],
];

fn fixed(out: &mut impl Write, frame: &mut Frame) -> fmt::Result {
    // Origin of the target and top left corner of the 80 x 80 viewport: all
    // inside, cut on each side, and around negative coordinates.
    let places = [
        ((0, 0), (8, 0)),
        ((0, 0), (-37, -21)),
        ((0, 0), (51, 33)),
        ((-90, -70), (-85, -66)),
        ((-1000, 40), (-1050, 20)),
    ];
    for (i, values) in SHAPES.iter().enumerate() {
        for (j, start) in [0.0, 90.0, 45.0, -30.0, 123.4].into_iter().enumerate() {
            // Each shape and start angle once inside, once somewhere else.
            for place in [0, 1 + (i + j) % 4] {
                let (origin, corner) = places[place];
                let hole = if place == 0 { None } else { Some(12) };
                let pie = Pie::new(values, 38, start, hole, 16);
                let view = Rectangle::new(corner.into(), Size::new(80, 80));
                show(
                    out,
                    frame,
                    format_args!("fixed-{i}-{start}-{place}"),
                    &pie,
                    origin.into(),
                    view,
                )?;
            }
        }
    }
    Ok(())
}

/// xorshift32
struct Random(u32);

impl Random {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    /// 0 to `n` - 1
    fn below(&mut self, n: u32) -> u32 {
        (self.next() >> 8) % n
    }

    /// 0 to 1
    fn unit(&mut self) -> f32 {
        self.below(1 << 20) as f32 / (1 << 20) as f32
    }
}

fn random(out: &mut impl Write, frame: &mut Frame, seed: u32) -> fmt::Result {
    let mut r = Random(seed.wrapping_mul(0x9e37_79b9) | 1);
    for _ in 0..4 {
        r.next();
    }
    let slices = 1 + r.below(16) as usize;
    let mut values = [0.0; 16];
    let kind = r.below(4);
    for value in &mut values {
        *value = match kind {
            0 => (1 + r.below(4)) as f32,
            1 => 0.01 + r.unit(),
            // Mostly slices thinner than a pixel, and slices of nothing.
            2 => [0.0, 1e-3, 1.0, 1e3, 1e5][r.below(5) as usize],
            _ => 1.0,
        };
    }
    values[r.below(slices as u32) as usize] += 1.0;
    let start = match r.below(4) {
        0 => r.below(24) as f32 * 15.0,
        1 => (r.unit() - 0.5) * 720.0,
        2 => r.below(8) as f32 * 45.0 + (r.unit() - 0.5) * 1e-3,
        // Slice angles far from 0 are coarse: slices overlap or leave gaps.
        _ => (r.unit() - 0.5) * [1e5, 1e6, 1e7, 1e9][r.below(4) as usize],
    };
    let radius = [0, 1, 2, 3, 7, 15, 24, 31, 38, 45, 70][r.below(11) as usize];
    let hole = (r.below(3) == 0).then(|| r.below(radius + 2));
    let colors = if r.below(4) == 0 { 3 } else { 16 };
    let pie = Pie::new(&values[..slices], radius, start, hole, colors);

    let origin = match r.below(3) {
        0 => Point::zero(),
        1 => Point::new(-(W as i32) / 2, -(H as i32) / 2),
        _ => Point::new(r.below(4000) as i32 - 2000, r.below(4000) as i32 - 2000),
    };
    // Viewports of odd and even size, half of them cut by the target.
    let size = Size::new(2 * radius + 1 + r.below(4), 2 * radius + 1 + r.below(4));
    let mut corner = origin
        + Point::new(
            (W as i32 - size.width as i32) / 2,
            (H as i32 - size.height as i32) / 2,
        );
    if r.below(2) == 0 {
        corner += Point::new(
            r.below(W as u32) as i32 - W as i32 / 2,
            r.below(H as u32) as i32 - H as i32 / 2,
        );
    }
    show(
        out,
        frame,
        format_args!("random-{seed}"),
        &pie,
        origin,
        Rectangle::new(corner, size),
    )
}

/// The maths backend in use, all fixed pictures, and `count` random ones.
pub fn pictures(out: &mut impl Write, frame: &mut Frame, count: u32) -> fmt::Result {
    writeln!(out, "backend {}", BACKEND)?;
    fixed(out, frame)?;
    for seed in 1..=count {
        random(out, frame, seed)?;
    }
    writeln!(out, "end")
}

const BACKEND: &str = if cfg!(feature = "floating-point") {
    "floating-point"
} else if cfg!(feature = "libm-math") {
    "libm-math"
} else if cfg!(feature = "fixed-point") {
    "fixed-point"
} else if cfg!(feature = "cordic-math") {
    "cordic-math"
} else if cfg!(feature = "integer-math") {
    "integer-math"
} else {
    "none"
};
