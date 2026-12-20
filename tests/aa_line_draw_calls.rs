//! Draw-call counts of the anti-aliased line scenarios.
//!
//! Row-span numbers of `draw_aa_polyline_iter` (see `src/render/aa.rs`):
//! each row goes out as one `fill_contiguous` (or `fill_solid`) per stretch
//! of covered pixels, or, where that needs more calls, as `fill_solid` full
//! runs with the blended pixels between them in batched `draw_iter` calls.
//! Scenarios match `tests/aa_chart_baseline.rs`, where
//! the pixel output is pinned. `anti-aliasing` implies `floating-point`, the
//! only backend these paths run under. `BinaryColor` satisfies
//! `AntiAlias::over`, so the 128x64 scenario is real monochrome.

#![cfg(all(feature = "anti-aliasing", feature = "line"))]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder},
        LineChart,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{
    pixelcolor::{BinaryColor, Rgb565},
    prelude::*,
    primitives::Rectangle,
};

/// (draw_iter calls, draw_iter pixels, fill_contiguous calls,
/// fill_contiguous pixels, fill_solid calls, fill_solid pixels).
type Counts = (usize, usize, usize, usize, usize, usize);

/// Counts the draw calls made on it; pixels are discarded.
struct Counting<C: PixelColor> {
    w: u32,
    h: u32,
    draw_iter: usize,
    draw_iter_pixels: usize,
    fill_contiguous: usize,
    fill_contiguous_pixels: usize,
    fill_solid: usize,
    fill_solid_pixels: usize,
    _c: core::marker::PhantomData<C>,
}

impl<C: PixelColor> Counting<C> {
    fn new(w: u32, h: u32) -> Self {
        Self {
            w,
            h,
            draw_iter: 0,
            draw_iter_pixels: 0,
            fill_contiguous: 0,
            fill_contiguous_pixels: 0,
            fill_solid: 0,
            fill_solid_pixels: 0,
            _c: core::marker::PhantomData,
        }
    }

    fn counts(&self) -> Counts {
        (
            self.draw_iter,
            self.draw_iter_pixels,
            self.fill_contiguous,
            self.fill_contiguous_pixels,
            self.fill_solid,
            self.fill_solid_pixels,
        )
    }
}

impl<C: PixelColor> OriginDimensions for Counting<C> {
    fn size(&self) -> Size {
        Size::new(self.w, self.h)
    }
}

impl<C: PixelColor> DrawTarget for Counting<C> {
    type Color = C;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<C>>,
    {
        self.draw_iter += 1;
        self.draw_iter_pixels += pixels.into_iter().count();
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = C>,
    {
        self.fill_contiguous += 1;
        self.fill_contiguous_pixels += colors.into_iter().count();
        let _ = area;
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _color: C) -> Result<(), Self::Error> {
        self.fill_solid += 1;
        self.fill_solid_pixels += (area.size.width * area.size.height) as usize;
        Ok(())
    }
}

type Series = StaticDataSeries<Point2D, 256>;

/// Background the anti-aliasing blends against in the Rgb565 scenarios.
const RGB_BG: Rgb565 = Rgb565::new(0, 0, 0);

fn line32() -> Series {
    let mut data = Series::new();
    for i in 0..32u8 {
        let x = f32::from(i);
        let y = f32::from((i * 7) % 23) + x * 0.5;
        data.push(Point2D::new(x, y)).unwrap();
    }
    data
}

fn render<C: PixelColor + Copy>(
    w: u32,
    h: u32,
    draw: impl FnOnce(&mut Counting<C>, Rectangle) -> embedded_charts::error::ChartResult<()>,
) -> Counts {
    let mut t = Counting::new(w, h);
    draw(&mut t, Rectangle::new(Point::zero(), Size::new(w, h))).unwrap();
    t.counts()
}

fn aa_line_bw() -> Counts {
    let c = LineChart::builder()
        .line_color(BinaryColor::On)
        .line_width(2)
        .anti_alias(BinaryColor::Off)
        .build()
        .unwrap();
    render(128, 64, |fb, vp| c.draw(&line32(), c.config(), vp, fb))
}

fn aa_line_565(width: u32) -> Counts {
    let c = LineChart::builder()
        .line_color(Rgb565::GREEN)
        .line_width(width)
        .anti_alias(RGB_BG)
        .build()
        .unwrap();
    render(320, 240, |fb, vp| c.draw(&line32(), c.config(), vp, fb))
}

/// Counts of row-span drawing, in order: aa_line_bw, aa_line_565 (width 2),
/// aa_line_w1_565. Each row goes out through the emitter that needs fewer
/// calls (ties to the `fill_contiguous` spans), so a row such as partial,
/// full run, partial is one call.
///
/// Before (one draw_iter call per pixel): aa_line_bw (1114, 1114, 0, 0, 0, 0),
/// aa_line_565 (5736, 5736, 0, 0, 0, 0), aa_line_w1_565 (3881, 3881, 0, 0, 0, 0).
/// With runs only (full runs as fill_solid, partials as draw_iter):
/// aa_line_bw (669, 724, 0, 0, 377, 390), aa_line_565 (3714, 3785, 0, 0,
/// 1937, 1951), aa_line_w1_565 (1981, 3880, 0, 0, 1, 1).
const EXPECTED: [Counts; 3] = [
    (1, 2, 423, 1111, 1, 1),
    (5, 10, 1990, 5721, 5, 5),
    (0, 0, 1981, 3881, 0, 0),
];

#[test]
fn aa_line_draw_calls_spans() {
    let got = [aa_line_bw(), aa_line_565(2), aa_line_565(1)];
    assert_eq!(got, EXPECTED, "observed: {got:?}");
    // Total pixels written are unchanged by the span rewrite.
    for (g, before) in got.iter().zip([1114, 5736, 3881]) {
        assert_eq!(g.1 + g.3 + g.5, before);
    }
}

/// Structural check, independent of the exact pins: no per-pixel draw_iter
/// runs. A per-pixel emitter makes one draw_iter call per pixel; the span
/// emitter must make none, or at least 8 times fewer draw_iter calls than
/// pixels written in total, and far fewer calls overall than pixels.
#[test]
fn aa_line_no_per_pixel_draw_iter_runs() {
    let cases = [
        ("aa_line_bw", aa_line_bw()),
        ("aa_line_565", aa_line_565(2)),
        ("aa_line_w1_565", aa_line_565(1)),
    ];
    for (name, (di, di_px, fc, fc_px, fs, fs_px)) in cases {
        let pixels = di_px + fc_px + fs_px;
        assert!(
            di == 0 || di * 8 <= pixels,
            "{name}: per-pixel draw_iter runs: {di} draw_iter calls for {pixels} pixels"
        );
        let calls = di + fc + fs;
        assert!(
            calls * 4 < pixels * 3,
            "{name}: per-pixel draw calls: {calls} calls for {pixels} pixels"
        );
    }
}

/// Records every pixel written, for the NaN checks below.
struct Recording {
    w: usize,
    h: usize,
    px: Vec<Option<u16>>,
    calls: usize,
}

impl Recording {
    fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            px: vec![None; w * h],
            calls: 0,
        }
    }

    fn put(&mut self, p: Point, c: Rgb565) {
        if p.x >= 0 && p.y >= 0 && (p.x as usize) < self.w && (p.y as usize) < self.h {
            self.px[p.y as usize * self.w + p.x as usize] =
                Some(embedded_graphics::pixelcolor::raw::RawU16::from(c).into_inner());
        }
    }

    /// (FNV-1a over x, y and raw color of every written pixel, written
    /// pixels, draw calls).
    fn summary(&self) -> (u64, usize, usize) {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let mut lit = 0;
        for (i, c) in self.px.iter().enumerate() {
            if let Some(c) = c {
                lit += 1;
                let (x, y) = ((i % self.w) as u16, (i / self.w) as u16);
                for b in x
                    .to_le_bytes()
                    .into_iter()
                    .chain(y.to_le_bytes())
                    .chain(c.to_le_bytes())
                {
                    hash ^= u64::from(b);
                    hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
                }
            }
        }
        (hash, lit, self.calls)
    }
}

impl OriginDimensions for Recording {
    fn size(&self) -> Size {
        Size::new(self.w as u32, self.h as u32)
    }
}

impl DrawTarget for Recording {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.calls += 1;
        for Pixel(p, c) in pixels {
            self.put(p, c);
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        self.calls += 1;
        for (p, c) in area.points().zip(colors) {
            self.put(p, c);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.calls += 1;
        for p in area.points() {
            self.put(p, color);
        }
        Ok(())
    }
}

/// `line32` with the y value of point 10 replaced by NaN.
fn line32_nan() -> Series {
    let mut data = Series::new();
    for (i, p) in line32().iter().enumerate() {
        let y = if i == 10 { f32::NAN } else { p.y };
        data.push(Point2D::new(p.x, y)).unwrap();
    }
    data
}

fn aa_line_nan_565() -> (u64, usize, usize) {
    let c = LineChart::builder()
        .line_color(Rgb565::GREEN)
        .line_width(2)
        .anti_alias(RGB_BG)
        .build()
        .unwrap();
    let mut t = Recording::new(320, 240);
    let vp = Rectangle::new(Point::zero(), Size::new(320, 240));
    // An error is acceptable for a NaN point; a panic is not.
    let _ = c.draw(&line32_nan(), c.config(), vp, &mut t);
    t.summary()
}

/// A polyline through a NaN point, drawn straight through
/// `draw_aa_polyline` so the NaN reaches the coverage function.
fn aa_polyline_nan(width: f32) -> (u64, usize, usize) {
    use embedded_charts::render::aa::{draw_aa_polyline, AntiAlias};
    let points = [
        (10.0, 10.0),
        (40.5, 30.25),
        (f32::NAN, 20.0),
        (70.0, f32::NAN),
        (90.0, 50.0),
        (120.25, 15.5),
        (150.0, 60.0),
    ];
    let aa = AntiAlias::over(RGB_BG);
    let mut t = Recording::new(160, 80);
    draw_aa_polyline(&points, width, Rgb565::GREEN, &aa, &mut t).unwrap();
    t.summary()
}

/// A NaN data point on the anti-aliased line renders without panic and
/// gives the same pixels every time. NaN coverage counts as uncovered, as
/// it did before the row-span emitters were combined; the pinned hashes
/// were taken with the previous emitter (`fill_coverage_row` on every row).
#[test]
fn aa_line_nan_point_is_deterministic() {
    let chart = aa_line_nan_565();
    assert_eq!(chart, aa_line_nan_565());
    let direct = [
        aa_polyline_nan(1.0),
        aa_polyline_nan(2.0),
        aa_polyline_nan(3.5),
    ];
    for (w, d) in [1.0, 2.0, 3.5].into_iter().zip(direct) {
        assert_eq!(d, aa_polyline_nan(w));
    }
    let pixels = |s: (u64, usize, usize)| (s.0, s.1);
    let got = (
        pixels(chart),
        [pixels(direct[0]), pixels(direct[1]), pixels(direct[2])],
    );
    assert_eq!(got, NAN_EXPECTED, "observed: {got:?}");
}

/// (FNV, written pixels) of the NaN scenarios: chart, then the direct
/// polyline at widths 1, 2 and 3.5.
const NAN_EXPECTED: ((u64, usize), [(u64, usize); 3]) = (
    (4668707215673321059, 5315),
    [
        (15905318873716727625, 271),
        (3593935476793329233, 428),
        (8619948125239375100, 654),
    ],
);
