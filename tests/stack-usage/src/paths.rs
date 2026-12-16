//! The anti-aliased and smoothed draw paths (`aa_*`, `smooth_line`), built
//! with the `paths` feature, which turns on embedded-charts'
//! `anti-aliasing`, `scatter` and `donut`. Each scenario runs once in the
//! 128x64 `BinaryColor` frame of the base scenarios (`_bw`) and once in a
//! 320x240 `Rgb565` frame (`_565`), measured like line32/bar6/pie5.
//!
//! For `_565`, `fnv` hashes each pixel's raw `u16` as two little-endian
//! bytes and `lit` counts the pixels that are not black.

use crate::{measure, Frame, FrameBuffer, Series};
use core::hint::black_box;
use core::mem::MaybeUninit;
use cortex_m_semihosting::hprintln;
use embedded_charts::chart::scatter::BorderStyle as MarkerBorder;
use embedded_charts::prelude::*;
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Size},
    pixelcolor::{BinaryColor, IntoStorage, Rgb565, Rgb888, RgbColor},
    primitives::Rectangle,
    Pixel,
};

const W565: usize = 320;
const H565: usize = 240;

/// One `u16` per pixel, row-major, as an ILI9341/ST7789 driver keeps an
/// Rgb565 frame. It lives in its own section (`memory.x`): 150 KiB does not
/// fit in the 64 KiB RAM region that holds the stack.
struct Frame565 {
    px: [u16; W565 * H565],
}

impl Frame for Frame565 {
    fn clear(&mut self) {
        self.px.fill(0);
    }

    fn fnv(&self) -> u32 {
        let mut h: u32 = 0x811C_9DC5;
        for p in &self.px {
            for b in p.to_le_bytes() {
                h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
            }
        }
        h
    }

    fn lit(&self) -> u32 {
        self.px.iter().filter(|&&p| p != 0).count() as u32
    }
}

impl OriginDimensions for Frame565 {
    fn size(&self) -> Size {
        Size::new(W565 as u32, H565 as u32)
    }
}

impl DrawTarget for Frame565 {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < W565 && (p.y as usize) < H565 {
                self.px[p.y as usize * W565 + p.x as usize] = c.into_storage();
            }
        }
        Ok(())
    }
}

#[link_section = ".framebuffer"]
static mut FB565: MaybeUninit<Frame565> = MaybeUninit::uninit();

/// Colors of one frame type for the anti-aliased and smoothed scenarios.
/// `bg` is the cleared frame and the color the charts blend against.
#[derive(Clone, Copy)]
struct Palette<C> {
    bg: C,
    line: C,
    marker: C,
    border: C,
    slices: [C; 5],
    /// Pie outer radius and donut inner radius.
    radius: u32,
    inner: u32,
}

const BW: Palette<BinaryColor> = Palette {
    bg: BinaryColor::Off,
    line: BinaryColor::On,
    marker: BinaryColor::On,
    border: BinaryColor::On,
    // As pie5.
    slices: [
        BinaryColor::On,
        BinaryColor::Off,
        BinaryColor::On,
        BinaryColor::Off,
        BinaryColor::On,
    ],
    radius: 28,
    inner: 14,
};

const C565: Palette<Rgb565> = Palette {
    bg: Rgb565::BLACK,
    line: Rgb565::new(31, 40, 4),
    marker: Rgb565::new(4, 50, 31),
    border: Rgb565::WHITE,
    slices: [
        Rgb565::new(31, 8, 4),
        Rgb565::new(4, 50, 8),
        Rgb565::new(6, 20, 31),
        Rgb565::new(31, 52, 0),
        Rgb565::new(20, 8, 26),
    ],
    radius: 100,
    inner: 50,
};

/// The line32 points.
#[inline(always)]
fn push_line32(data: &mut Series) {
    for i in 0..32u8 {
        let x = f32::from(i);
        let y = f32::from((i * 7) % 23) + x * 0.5;
        let _ = data.push(Point2D::new(x, y));
    }
}

/// The pie5 slices.
#[inline(always)]
fn push_pie5(data: &mut Series) {
    for (i, v) in [30.0f32, 25.0, 20.0, 15.0, 10.0].iter().enumerate() {
        let _ = data.push(Point2D::new(i as f32 + 1.0, *v));
    }
}

/// The line32 chart, line width 2, anti-aliased against the background.
#[inline(never)]
fn draw_aa_line<C, D>(fb: &mut D, viewport: Rectangle, pal: &Palette<C>) -> bool
where
    C: PixelColor + 'static + Into<Rgb888> + From<Rgb565>,
    Rgb888: Into<C>,
    D: DrawTarget<Color = C>,
{
    let mut data = Series::new();
    push_line32(&mut data);
    match LineChart::builder()
        .line_color(pal.line)
        .line_width(2)
        .anti_alias(pal.bg)
        .build()
    {
        Ok(chart) => chart
            .draw(black_box(&data), chart.config(), viewport, fb)
            .is_ok(),
        Err(_) => false,
    }
}

/// The pie5 chart (a donut when `donut`), anti-aliased against the
/// background.
#[inline(never)]
fn draw_aa_pie<C, D>(fb: &mut D, viewport: Rectangle, pal: &Palette<C>, donut: bool) -> bool
where
    C: PixelColor + 'static + Into<Rgb888> + From<Rgb565>,
    Rgb888: Into<C>,
    D: DrawTarget<Color = C>,
{
    let mut data = Series::new();
    push_pie5(&mut data);
    let mut builder = PieChart::builder()
        .radius(pal.radius)
        .colors(&pal.slices)
        .anti_alias(pal.bg);
    if donut {
        builder = builder.donut(pal.inner);
    }
    match builder.build() {
        Ok(chart) => chart
            .draw(black_box(&data), chart.config(), viewport, fb)
            .is_ok(),
        Err(_) => false,
    }
}

/// The line32 points as circle markers of size 6 with a 1-pixel border,
/// anti-aliased against the background.
#[inline(never)]
fn draw_aa_scatter<C, D>(fb: &mut D, viewport: Rectangle, pal: &Palette<C>) -> bool
where
    C: PixelColor + 'static + Into<Rgb888> + From<Rgb565>,
    Rgb888: Into<C>,
    D: DrawTarget<Color = C>,
{
    let mut data = Series::new();
    push_line32(&mut data);
    match ScatterChart::builder()
        .point_shape(PointShape::Circle)
        .point_size(6)
        .point_color(pal.marker)
        .point_border(MarkerBorder {
            color: pal.border,
            width: 1,
        })
        .anti_alias(pal.bg)
        .build()
    {
        Ok(chart) => chart
            .draw(black_box(&data), chart.config(), viewport, fb)
            .is_ok(),
        Err(_) => false,
    }
}

/// The line32 chart smoothed (default 8 subdivisions), not anti-aliased.
#[inline(never)]
fn draw_smooth_line<C, D>(fb: &mut D, viewport: Rectangle, pal: &Palette<C>) -> bool
where
    C: PixelColor + 'static + From<Rgb565>,
    D: DrawTarget<Color = C>,
{
    let mut data = Series::new();
    push_line32(&mut data);
    match LineChart::builder()
        .line_color(pal.line)
        .smooth(true)
        .build()
    {
        Ok(chart) => chart
            .draw(black_box(&data), chart.config(), viewport, fb)
            .is_ok(),
        Err(_) => false,
    }
}

/// Runs the ten scenarios.
pub fn run(fb: &mut FrameBuffer, viewport: Rectangle) {
    // SAFETY: `FB565` is only referenced here, once; zeroing it makes every
    // bit pattern of the `u16` array initialized.
    let fb565: &mut Frame565 = unsafe {
        let fb565 = &mut *core::ptr::addr_of_mut!(FB565);
        fb565.as_mut_ptr().write_bytes(0, 1);
        fb565.assume_init_mut()
    };
    let viewport565 = Rectangle::new(Point::zero(), Size::new(W565 as u32, H565 as u32));

    hprintln!(
        "paths sizes line={} pie={} scatter={} ({}x{} Rgb565 frame at {:08x})",
        core::mem::size_of::<LineChart<BinaryColor>>(),
        core::mem::size_of::<PieChart<BinaryColor>>(),
        core::mem::size_of::<ScatterChart<BinaryColor>>(),
        W565,
        H565,
        fb565 as *const Frame565 as usize
    );

    measure("aa_line_bw", fb, |fb| draw_aa_line(fb, viewport, &BW));
    measure("aa_pie_bw", fb, |fb| draw_aa_pie(fb, viewport, &BW, false));
    measure("aa_donut_bw", fb, |fb| draw_aa_pie(fb, viewport, &BW, true));
    measure("aa_scatter_bw", fb, |fb| draw_aa_scatter(fb, viewport, &BW));
    measure("smooth_line_bw", fb, |fb| {
        draw_smooth_line(fb, viewport, &BW)
    });

    measure("aa_line_565", fb565, |fb| {
        draw_aa_line(fb, viewport565, &C565)
    });
    measure("aa_pie_565", fb565, |fb| {
        draw_aa_pie(fb, viewport565, &C565, false)
    });
    measure("aa_donut_565", fb565, |fb| {
        draw_aa_pie(fb, viewport565, &C565, true)
    });
    measure("aa_scatter_565", fb565, |fb| {
        draw_aa_scatter(fb, viewport565, &C565)
    });
    measure("smooth_line_565", fb565, |fb| {
        draw_smooth_line(fb, viewport565, &C565)
    });
}
