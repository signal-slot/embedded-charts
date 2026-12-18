//! Whole-frame FNV-1a baselines for anti-aliased and smoothed charts on
//! clipped, translated and partly off-screen targets.
//!
//! The anti-aliased paths clip to `target.bounding_box()` themselves, so
//! shapes crossing the frame edge, an `embedded-graphics` `Clipped` view or
//! a `Translated` view (whose bounding box need not start at (0,0)) are
//! where a change of draw primitive is most likely to move pixels. Each
//! test hashes the complete underlying frame buffer.

#![cfg(all(
    feature = "line",
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math",
        feature = "integer-math"
    )
))]

use embedded_charts::chart::line::LineChart;
use embedded_charts::chart::traits::{Chart, ChartBuilder, ChartConfig};
use embedded_charts::data::{point::Point2D, series::StaticDataSeries};
use embedded_graphics::{
    pixelcolor::{raw::ToBytes, BinaryColor, Rgb565, RgbColor},
    prelude::*,
    primitives::Rectangle,
};

/// Plain frame buffer that records raw pixel values.
struct Frame<C: PixelColor> {
    size: Size,
    px: Vec<C>,
}

impl<C: PixelColor + Default> Frame<C> {
    fn new(w: u32, h: u32) -> Self {
        Self {
            size: Size::new(w, h),
            px: vec![C::default(); (w * h) as usize],
        }
    }
}

impl<C: PixelColor> OriginDimensions for Frame<C> {
    fn size(&self) -> Size {
        self.size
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
            if p.x >= 0
                && p.y >= 0
                && (p.x as u32) < self.size.width
                && (p.y as u32) < self.size.height
            {
                self.px[(p.y as u32 * self.size.width + p.x as u32) as usize] = c;
            }
        }
        Ok(())
    }
}

/// FNV-1a 64-bit over the frame's pixel bytes.
fn fnv<C: PixelColor + ToBytes>(f: &Frame<C>) -> u64
where
    C::Bytes: AsRef<[u8]>,
{
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for c in &f.px {
        for b in c.to_le_bytes().as_ref() {
            h ^= *b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

fn series(pts: &[(f32, f32)]) -> StaticDataSeries<Point2D, 256> {
    let mut s = StaticDataSeries::new();
    for &(x, y) in pts {
        s.push(Point2D::new(x, y)).unwrap();
    }
    s
}

const LINE_PTS: [(f32, f32); 8] = [
    (0.0, 2.0),
    (1.0, 9.0),
    (2.0, 3.0),
    (3.0, 8.0),
    (4.0, 1.0),
    (5.0, 10.0),
    (6.0, 4.0),
    (7.0, 7.0),
];

/// How the chart's target relates to the frame.
#[derive(Clone, Copy)]
enum View {
    /// Draw straight into the frame.
    Plain,
    /// `display.clipped(rect)`.
    Clipped(Rectangle),
    /// `display.translated(offset)`.
    Translated(Point),
}

/// Run `draw` against the view of `frame`.
macro_rules! on_view {
    ($frame:expr, $view:expr, |$t:ident| $body:expr) => {
        match $view {
            View::Plain => {
                let $t = &mut $frame;
                $body
            }
            View::Clipped(r) => {
                let mut c = $frame.clipped(&r);
                let $t = &mut c;
                $body
            }
            View::Translated(o) => {
                let mut c = $frame.translated(o);
                let $t = &mut c;
                $body
            }
        }
    };
}

/// A viewport larger than a `w`x`h` frame and offset into negative
/// coordinates, so the chart runs past every edge.
fn oversize(w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::new(-20, -10), Size::new(w + 40, h + 20))
}

fn cut(w: u32, h: u32) -> Rectangle {
    Rectangle::new(
        Point::new((w / 4) as i32, (h / 5) as i32),
        Size::new(w / 2 + 5, h / 2 + 3),
    )
}

const T_OFF: Point = Point::new(-7, 5);

fn cfg<C: PixelColor>() -> ChartConfig<C> {
    ChartConfig {
        background_color: None,
        ..ChartConfig::default()
    }
}

fn line_rgb565(view: View, aa: bool, smooth: bool) -> u64 {
    let mut f = Frame::<Rgb565>::new(320, 240);
    let mut b = LineChart::builder().line_color(Rgb565::RED).line_width(2);
    if smooth {
        b = b.smooth(true);
    }
    #[cfg(feature = "anti-aliasing")]
    if aa {
        b = b.anti_alias(Rgb565::BLACK);
    }
    let _ = aa;
    let chart = b.build().unwrap();
    let data = series(&LINE_PTS);
    on_view!(f, view, |t| chart
        .draw(&data, &cfg(), oversize(320, 240), t)
        .unwrap());
    fnv(&f)
}

fn line_binary(view: View, aa: bool, smooth: bool) -> u64 {
    let mut f = Frame::<BinaryColor>::new(128, 64);
    let mut b = LineChart::builder()
        .line_color(BinaryColor::On)
        .line_width(2);
    if smooth {
        b = b.smooth(true);
    }
    #[cfg(feature = "anti-aliasing")]
    if aa {
        b = b.anti_alias(BinaryColor::Off);
    }
    let _ = aa;
    let chart = b.build().unwrap();
    let data = series(&LINE_PTS);
    on_view!(f, view, |t| chart
        .draw(&data, &cfg(), oversize(128, 64), t)
        .unwrap());
    fnv(&f)
}

fn views(w: u32, h: u32) -> [(&'static str, View); 3] {
    [
        ("plain", View::Plain),
        ("clipped", View::Clipped(cut(w, h))),
        ("translated", View::Translated(T_OFF)),
    ]
}

/// Check each (view, hash) of a case; prints the actual hashes on failure.
fn check(case: &str, w: u32, h: u32, run: impl Fn(View) -> u64, want: [u64; 3]) {
    let mut bad = false;
    for ((n, v), want) in views(w, h).into_iter().zip(want) {
        let got = run(v);
        if got != want {
            bad = true;
            eprintln!("MISMATCH {case} {n}: got {got:#018x}, want {want:#018x}");
        }
    }
    assert!(!bad, "{case}");
}

// ---- smoothed line, no anti-aliasing (any feature set) ----

// Smoothing differs per math backend (precedence floating-point > libm-math >
// fixed-point > cordic-math > integer-math), so expected hashes are per backend.
fn want_rgb565() -> [u64; 3] {
    #[cfg(feature = "floating-point")]
    return [
        0xc1ef8b882e9fd74d, // smooth line rgb565 floating-point plain
        0xdd609601857ee1a5, // smooth line rgb565 floating-point clipped
        0xee6ff2b9f57fe915, // smooth line rgb565 floating-point translated
    ];
    #[cfg(all(feature = "libm-math", not(feature = "floating-point")))]
    return [
        0xc1ef8b882e9fd74d, // smooth line rgb565 libm-math plain
        0xdd609601857ee1a5, // smooth line rgb565 libm-math clipped
        0xee6ff2b9f57fe915, // smooth line rgb565 libm-math translated
    ];
    #[cfg(all(
        feature = "fixed-point",
        not(any(feature = "floating-point", feature = "libm-math"))
    ))]
    return [
        0xc1ef8b882e9fd74d, // smooth line rgb565 fixed-point plain
        0xdd609601857ee1a5, // smooth line rgb565 fixed-point clipped
        0xee6ff2b9f57fe915, // smooth line rgb565 fixed-point translated
    ];
    #[cfg(all(
        feature = "cordic-math",
        not(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point"
        ))
    ))]
    return [
        0xc1ef8b882e9fd74d, // smooth line rgb565 cordic-math plain
        0xdd609601857ee1a5, // smooth line rgb565 cordic-math clipped
        0xee6ff2b9f57fe915, // smooth line rgb565 cordic-math translated
    ];
    #[cfg(all(
        feature = "integer-math",
        not(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point",
            feature = "cordic-math"
        ))
    ))]
    return [
        0xf330112f50655b5d, // smooth line rgb565 integer-math plain
        0x14fb7eca05cb7715, // smooth line rgb565 integer-math clipped
        0xba47ad72cdbe3fcd, // smooth line rgb565 integer-math translated
    ];
}

fn want_binary() -> [u64; 3] {
    #[cfg(feature = "floating-point")]
    return [
        0x92cdb0c7923d23b5, // smooth line binary floating-point plain
        0x9bb23a1c8a782083, // smooth line binary floating-point clipped
        0xff0904872cb92aae, // smooth line binary floating-point translated
    ];
    #[cfg(all(feature = "libm-math", not(feature = "floating-point")))]
    return [
        0x92cdb0c7923d23b5, // smooth line binary libm-math plain
        0x9bb23a1c8a782083, // smooth line binary libm-math clipped
        0xff0904872cb92aae, // smooth line binary libm-math translated
    ];
    #[cfg(all(
        feature = "fixed-point",
        not(any(feature = "floating-point", feature = "libm-math"))
    ))]
    return [
        0x732c30004a0e99d4, // smooth line binary fixed-point plain
        0xf03e5e7f07fc0d69, // smooth line binary fixed-point clipped
        0xd59e9d21fd2d7686, // smooth line binary fixed-point translated
    ];
    #[cfg(all(
        feature = "cordic-math",
        not(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point"
        ))
    ))]
    return [
        0x92cdb0c7923d23b5, // smooth line binary cordic-math plain
        0x9bb23a1c8a782083, // smooth line binary cordic-math clipped
        0xff0904872cb92aae, // smooth line binary cordic-math translated
    ];
    #[cfg(all(
        feature = "integer-math",
        not(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point",
            feature = "cordic-math"
        ))
    ))]
    return [
        0x20b8176d8a2ad6f4, // smooth line binary integer-math plain
        0x5babd451d40cc731, // smooth line binary integer-math clipped
        0x2bc44c14085d243e, // smooth line binary integer-math translated
    ];
}

#[test]
fn smooth_line_rgb565() {
    // order: plain (viewport past the frame), clipped, translated(-7,5)
    check(
        "smooth line 320x240 Rgb565",
        320,
        240,
        |v| line_rgb565(v, false, true),
        want_rgb565(),
    );
}

#[test]
fn smooth_line_binary() {
    check(
        "smooth line 128x64 BinaryColor",
        128,
        64,
        |v| line_binary(v, false, true),
        want_binary(),
    );
}

#[cfg(all(feature = "anti-aliasing", feature = "pie", feature = "scatter"))]
mod aa {
    use super::*;
    use embedded_charts::chart::{pie::PieChart, scatter::ScatterChart};

    #[test]
    fn aa_line_rgb565() {
        check(
            "aa line 320x240 Rgb565",
            320,
            240,
            |v| line_rgb565(v, true, false),
            [
                0x7b97dcf7e0136f0d, // plain
                0xeaca9c4d49239165, // clipped
                0x6e074db6a6f6d9c5, // translated
            ],
        );
    }

    #[test]
    fn aa_line_binary() {
        check(
            "aa line 128x64 BinaryColor",
            128,
            64,
            |v| line_binary(v, true, false),
            [
                0xafc5c493fa370b69, // plain
                0x420dab2333700dbb, // clipped
                0x93748064ca7653b8, // translated
            ],
        );
    }

    fn pie565(view: View, donut: bool) -> u64 {
        let colors = [Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE, Rgb565::YELLOW];
        let mut b = PieChart::builder()
            .radius(70)
            .colors(&colors)
            .anti_alias(Rgb565::BLACK);
        if donut {
            b = b.donut(28);
        }
        let chart = b.build().unwrap();
        let data = series(&[(0.0, 30.0), (1.0, 25.0), (2.0, 20.0), (3.0, 25.0)]);
        let mut f = Frame::<Rgb565>::new(320, 240);
        // Viewport centred near the top-left so the disc crosses the edge.
        let vp = Rectangle::new(Point::new(-30, -20), Size::new(200, 140));
        on_view!(f, view, |t| chart.draw(&data, &cfg(), vp, t).unwrap());
        fnv(&f)
    }

    fn pie_bin(view: View, donut: bool) -> u64 {
        let colors = [BinaryColor::On, BinaryColor::Off, BinaryColor::On];
        let mut b = PieChart::builder()
            .radius(30)
            .colors(&colors)
            .anti_alias(BinaryColor::Off);
        if donut {
            b = b.donut(12);
        }
        let chart = b.build().unwrap();
        let data = series(&[(0.0, 3.0), (1.0, 2.0), (2.0, 4.0)]);
        let mut f = Frame::<BinaryColor>::new(128, 64);
        let vp = Rectangle::new(Point::new(30, -8), Size::new(110, 60));
        on_view!(f, view, |t| chart.draw(&data, &cfg(), vp, t).unwrap());
        fnv(&f)
    }

    #[test]
    fn aa_pie_rgb565() {
        check(
            "aa pie 320x240 Rgb565",
            320,
            240,
            |v| pie565(v, false),
            [
                0x8d660aa8de6f5800, // plain
                0xd03560e123bd9e4f, // clipped
                0x5aabead7b3cd4b65, // translated
            ],
        );
    }

    #[test]
    fn aa_donut_rgb565() {
        check(
            "aa donut 320x240 Rgb565",
            320,
            240,
            |v| pie565(v, true),
            [
                0x1dbc1a4e456dccd3, // plain
                0x100e640d4bf222b7, // clipped
                0x9c56ec4ca618d692, // translated
            ],
        );
    }

    #[test]
    fn aa_pie_binary() {
        check(
            "aa pie 128x64 BinaryColor",
            128,
            64,
            |v| pie_bin(v, false),
            [
                0x8198c4b2a2db82da, // plain
                0x95fa590b18266aa9, // clipped
                0x7c8abe0bf76f7cd9, // translated
            ],
        );
    }

    #[test]
    fn aa_donut_binary() {
        check(
            "aa donut 128x64 BinaryColor",
            128,
            64,
            |v| pie_bin(v, true),
            [
                0x418ddffffdc9509e, // plain
                0x0ad617edcea2aab1, // clipped
                0x6ec00f767972662d, // translated
            ],
        );
    }

    // Markers sit on the frame edges and corners (data bounds span the
    // whole viewport, and the viewport is the whole frame).
    const EDGE_PTS: [(f32, f32); 7] = [
        (0.0, 0.0),
        (10.0, 0.0),
        (0.0, 10.0),
        (10.0, 10.0),
        (5.0, 0.0),
        (0.0, 5.0),
        (5.0, 5.0),
    ];

    fn scatter565(view: View) -> u64 {
        let chart = ScatterChart::builder()
            .point_size(14)
            .point_color(Rgb565::RED)
            .point_border(embedded_charts::chart::scatter::BorderStyle {
                color: Rgb565::BLUE,
                width: 2,
            })
            .anti_alias(Rgb565::BLACK)
            .build()
            .unwrap();
        let data = series(&EDGE_PTS);
        let mut f = Frame::<Rgb565>::new(320, 240);
        let vp = Rectangle::new(Point::zero(), Size::new(320, 240));
        on_view!(f, view, |t| chart.draw(&data, &cfg(), vp, t).unwrap());
        fnv(&f)
    }

    fn scatter_bin(view: View) -> u64 {
        let chart = ScatterChart::builder()
            .point_size(9)
            .point_color(BinaryColor::On)
            .anti_alias(BinaryColor::Off)
            .build()
            .unwrap();
        let data = series(&EDGE_PTS);
        let mut f = Frame::<BinaryColor>::new(128, 64);
        let vp = Rectangle::new(Point::zero(), Size::new(128, 64));
        on_view!(f, view, |t| chart.draw(&data, &cfg(), vp, t).unwrap());
        fnv(&f)
    }

    #[test]
    fn aa_scatter_rgb565() {
        check(
            "aa scatter 320x240 Rgb565",
            320,
            240,
            scatter565,
            [
                0x69ff51c19c86bc15, // plain
                0x50f07b1cf06f72f5, // clipped
                0x2dfba51baca01ce9, // translated
            ],
        );
    }

    #[test]
    fn aa_scatter_binary() {
        check(
            "aa scatter 128x64 BinaryColor",
            128,
            64,
            scatter_bin,
            [
                0xb81e220451185520, // plain
                0x4a73001e684e7352, // clipped
                0x7016396c1a1617ed, // translated
            ],
        );
    }
}
