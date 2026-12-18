//! Draw-call counts of the anti-aliased pie, donut and scatter scenarios.
//!
//! The pie and donut counts are those of `PieChart::draw_slices_anti_aliased`
//! after it sends each row's span of drawn pixels as one `fill_contiguous`
//! (one call per row instead of `fill_solid` runs plus `draw_iter` groups);
//! the scatter counts are those of `draw_circle_anti_aliased` after its own
//! draw-call cut. Items that cut draw calls update them.
//! Scenarios match `tests/aa_chart_baseline.rs`, where the pixel output is
//! pinned. `anti-aliasing` implies `floating-point`, the only backend these
//! paths run under. `BinaryColor` satisfies `AntiAlias::over`, so the 128x64
//! scenarios are real monochrome.

#![cfg(all(feature = "anti-aliasing", feature = "pie", feature = "scatter"))]

use embedded_charts::{
    chart::{
        pie::PieChart,
        scatter::{BorderStyle, PointShape, ScatterChart},
        traits::{Chart, ChartBuilder},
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

fn pie5() -> Series {
    let mut data = Series::new();
    for (i, v) in [30.0f32, 25.0, 20.0, 15.0, 10.0].iter().enumerate() {
        data.push(Point2D::new(i as f32 + 1.0, *v)).unwrap();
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

fn aa_pie_bw(inner: Option<u32>) -> Counts {
    let mut b = PieChart::builder()
        .radius(28)
        .colors(&[BinaryColor::On, BinaryColor::Off])
        .anti_alias(BinaryColor::Off);
    if let Some(i) = inner {
        b = b.donut(i);
    }
    render(128, 64, |fb, vp| {
        let c = b.build().unwrap();
        c.draw(&pie5(), c.config(), vp, fb)
    })
}

fn aa_pie_565(inner: Option<u32>) -> Counts {
    let mut b = PieChart::builder()
        .radius(100)
        .colors(&[
            Rgb565::RED,
            Rgb565::GREEN,
            Rgb565::BLUE,
            Rgb565::YELLOW,
            Rgb565::CYAN,
        ])
        .anti_alias(RGB_BG);
    if let Some(i) = inner {
        b = b.donut(i);
    }
    render(320, 240, |fb, vp| {
        let c = b.build().unwrap();
        c.draw(&pie5(), c.config(), vp, fb)
    })
}

fn aa_scatter_bw() -> Counts {
    let c = ScatterChart::builder()
        .point_shape(PointShape::Circle)
        .point_size(6)
        .point_color(BinaryColor::On)
        .point_border(BorderStyle {
            color: BinaryColor::On,
            width: 1,
        })
        .anti_alias(BinaryColor::Off)
        .build()
        .unwrap();
    render(128, 64, |fb, vp| c.draw(&line32(), c.config(), vp, fb))
}

fn aa_scatter_565(border: bool) -> Counts {
    let mut b = ScatterChart::builder()
        .point_shape(PointShape::Circle)
        .point_size(6)
        .point_color(Rgb565::RED)
        .anti_alias(RGB_BG);
    if border {
        b = b.point_border(BorderStyle {
            color: Rgb565::WHITE,
            width: 1,
        });
    }
    render(320, 240, |fb, vp| {
        let c = b.build().unwrap();
        c.draw(&line32(), c.config(), vp, fb)
    })
}

/// Counts, in order: aa_pie_bw, aa_pie_565, aa_donut_bw, aa_donut_565,
/// aa_scatter_bw, aa_scatter_565, aa_scatter_noborder_565.
///
/// Before the pie rows were drawn as one span each, the pie and donut
/// counts were (186, 320, 0, 0, 129, 2241), (679, 1145, 0, 0, 478, 30580),
/// (200, 341, 0, 0, 143, 2220) and (734, 1226, 0, 0, 533, 30499): 315,
/// 1157, 343 and 1267 calls for the same 2561, 31725, 2561 and 31725
/// pixels.
const EXPECTED: [Counts; 7] = [
    (0, 0, 57, 2561, 0, 0),
    (0, 0, 201, 31725, 0, 0),
    (0, 0, 57, 2561, 0, 0),
    (0, 0, 201, 31725, 0, 0),
    (0, 0, 128, 1536, 0, 0), // was (512, 896, 0, 0, 192, 640)
    (0, 0, 128, 1536, 0, 0), // was (512, 896, 0, 0, 192, 640)
    (0, 0, 96, 1024, 0, 0),  // was (320, 512, 0, 0, 128, 512)
];

#[test]
fn aa_pie_scatter_draw_calls() {
    let got = [
        aa_pie_bw(None),
        aa_pie_565(None),
        aa_pie_bw(Some(14)),
        aa_pie_565(Some(50)),
        aa_scatter_bw(),
        aa_scatter_565(true),
        aa_scatter_565(false),
    ];
    assert_eq!(got, EXPECTED, "observed: {got:?}");
}
