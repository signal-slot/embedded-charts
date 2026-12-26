//! Golden pixel baseline for dashboard layouts with a chart in every panel.
//!
//! The dashboard API (`SimpleDashboard`, `GridLayout`, `DashboardLayout`) only
//! computes panel viewports, so each panel here draws a line chart (with fill
//! and lines) or a bar chart into its viewport through a clipped draw target.
//! Each case is pinned as (FNV-1a hash of x, y and raw colour, lit-pixel count)
//! on 128x64 `BinaryColor` and 320x240 `Rgb565`, per math backend (precedence
//! floating-point > libm-math > fixed-point > cordic-math > integer-math).
//! To regenerate a table, run
//!
//! ```text
//! PRINT_PINS=1 cargo test --no-default-features --features "<backend>,line,bar" \
//!     --test dashboard_render_baseline -- --nocapture
//! ```
//!
//! and paste the printed `const` lines into the matching `mod pins`.
//! If a hash changes, explain why in the change that updates it.

#![cfg(all(feature = "line", feature = "bar"))]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder},
        BarChart, LineChart,
    },
    dashboard::{DashboardLayout, GridLayout, GridPosition, LayoutPreset, SimpleDashboard},
    data::{Point2D, StaticDataSeries},
};
use embedded_graphics::{
    pixelcolor::{raw::RawU16, BinaryColor, Rgb565},
    prelude::*,
    primitives::Rectangle,
};

/// Colour handling that differs between the two pinned display types.
trait Px: PixelColor + From<Rgb565> + 'static {
    /// Colour no legend or chart draws; marks pixels left untouched.
    const UNTOUCHED: Self;
    /// Three distinguishable entry colours.
    fn palette() -> [Self; 3];
    fn key(self) -> u32;
}

impl Px for BinaryColor {
    const UNTOUCHED: Self = BinaryColor::Off;
    fn palette() -> [Self; 3] {
        [BinaryColor::On, BinaryColor::On, BinaryColor::On]
    }
    fn key(self) -> u32 {
        self.is_on() as u32
    }
}

impl Px for Rgb565 {
    const UNTOUCHED: Self = Rgb565::new(1, 2, 3);
    fn palette() -> [Self; 3] {
        [
            Rgb565::new(31, 0, 0),
            Rgb565::new(0, 63, 0),
            Rgb565::new(0, 0, 31),
        ]
    }
    fn key(self) -> u32 {
        RawU16::from(self).into_inner() as u32
    }
}

struct Fb<C: Px> {
    w: usize,
    h: usize,
    px: Vec<C>,
}

impl<C: Px> Fb<C> {
    fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            px: vec![C::UNTOUCHED; w * h],
        }
    }

    /// (FNV-1a over x, y and colour of every pixel, number of lit pixels).
    fn digest(&self) -> (u64, u32) {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut lit = 0;
        let mut eat = |b: u8| {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        };
        for y in 0..self.h {
            for x in 0..self.w {
                let c = self.px[y * self.w + x];
                eat(x as u8);
                eat((x >> 8) as u8);
                eat(y as u8);
                let k = c.key();
                eat(k as u8);
                eat((k >> 8) as u8);
                if c != C::UNTOUCHED {
                    lit += 1;
                }
            }
        }
        (h, lit)
    }
}

impl<C: Px> OriginDimensions for Fb<C> {
    fn size(&self) -> Size {
        Size::new(self.w as u32, self.h as u32)
    }
}

impl<C: Px> DrawTarget for Fb<C> {
    type Color = C;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<C>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < self.w && (p.y as usize) < self.h {
                self.px[p.y as usize * self.w + p.x as usize] = c;
            }
        }
        Ok(())
    }
}

type Series = StaticDataSeries<Point2D, 256>;

fn series(seed: u32) -> Series {
    let mut s = Series::new();
    for i in 0..12u32 {
        let y = ((i * 7 + seed * 5) % 13) as f32 * 2.0 + 3.0 + i as f32;
        s.push(Point2D::new(i as f32, y)).unwrap();
    }
    s
}

/// Draws panel `n` into `viewport`: even panels a filled line chart, odd ones bars.
fn draw_panel<C: Px>(n: usize, viewport: Rectangle, fb: &mut Fb<C>) {
    let pal = C::palette();
    let mut target = fb.clipped(&viewport);
    if n & 1 == 0 {
        let chart = LineChart::builder()
            .line_color(pal[n / 2 % 3])
            .line_width(2)
            .fill_area(pal[1])
            .background_color(C::from(Rgb565::new(28, 56, 28)))
            .build()
            .unwrap();
        chart
            .draw(&series(n as u32), chart.config(), viewport, &mut target)
            .unwrap();
    } else {
        let chart = BarChart::builder()
            .colors(&[pal[0], pal[1], pal[2]])
            .background_color(C::from(Rgb565::new(28, 56, 28)))
            .build()
            .unwrap();
        chart
            .draw(&series(n as u32), chart.config(), viewport, &mut target)
            .unwrap();
    }
}

fn draw_all<C: Px>(viewports: &[Rectangle], w: usize, h: usize) -> (u64, u32) {
    let mut fb = Fb::<C>::new(w, h);
    for (n, v) in viewports.iter().enumerate() {
        draw_panel(n, *v, &mut fb);
    }
    fb.digest()
}

const CASES: usize = 5;

fn run<C: Px>(w: usize, h: usize) -> [(u64, u32); CASES] {
    let total = Rectangle::new(Point::zero(), Size::new(w as u32, h as u32));
    let sp = 4;
    let side: heapless::Vec<Rectangle, 16> = SimpleDashboard::new(1, 2, sp)
        .get_all_viewports(total, 2)
        .unwrap();
    let quad: heapless::Vec<Rectangle, 16> = SimpleDashboard::new(2, 2, sp)
        .get_all_viewports(total, 4)
        .unwrap();
    let preset = LayoutPreset::Quadrants
        .to_layout()
        .calculate_viewports(total, 4, 2)
        .unwrap();
    let grid = GridLayout::new(2, 2);
    let spanned = [
        grid.calculate_cell_viewport(total, GridPosition::with_span(0, 0, 1, 2), sp),
        grid.calculate_cell_viewport(total, GridPosition::new(1, 0), sp),
        grid.calculate_cell_viewport(total, GridPosition::new(1, 1), sp),
    ];
    let three = DashboardLayout::Grid(GridLayout::new(3, 1))
        .calculate_viewports(total, 3, 0)
        .unwrap();
    [
        draw_all::<C>(&side, w, h),
        draw_all::<C>(&quad, w, h),
        draw_all::<C>(&preset, w, h),
        draw_all::<C>(&spanned, w, h),
        draw_all::<C>(&three, w, h),
    ]
}

fn check(name: &str, got: [(u64, u32); CASES], want: [(u64, u32); CASES]) {
    if std::env::var_os("PRINT_PINS").is_some() {
        println!("const {name}: [(u64, u32); {CASES}] = [");
        for (h, l) in got {
            println!("    ({h:#018x}, {l}),");
        }
        println!("];");
        return;
    }
    for (i, (g, w)) in got.iter().zip(want.iter()).enumerate() {
        assert_eq!(g, w, "{name} case {i}");
    }
}

#[test]
fn dashboards_binary_128x64_are_pinned() {
    check(
        "BINARY_128X64",
        run::<BinaryColor>(128, 64),
        pins::BINARY_128X64,
    );
}

#[test]
fn dashboards_rgb565_320x240_are_pinned() {
    check(
        "RGB565_320X240",
        run::<Rgb565>(320, 240),
        pins::RGB565_320X240,
    );
}

#[test]
fn dashboards_draw_something() {
    assert!(run::<Rgb565>(320, 240).iter().all(|&(_, lit)| lit > 0));
}

// ---- Pinned values, one table per math backend ----

// With no math backend, `Number` is f32 on the fallback path, which matches the
// floating-point pins.
#[cfg(any(
    feature = "floating-point",
    not(any(
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math",
        feature = "integer-math"
    ))
))]
mod pins {
    use super::CASES;
    pub const BINARY_128X64: [(u64, u32); CASES] = [
        (0x8e004d2baab0d1a5, 7936),
        (0xfee3d44ab4c0c1a5, 7440),
        (0x3ddbf8d359f209f1, 7812),
        (0xc393568faedafe45, 7560),
        (0x90448a443110e925, 8064),
    ];
    pub const RGB565_320X240: [(u64, u32); CASES] = [
        (0x3a48cca23debd64c, 75840),
        (0xe39337e3e77d15be, 74576),
        (0x84061794967ace1b, 75684),
        (0x71601da925dbff79, 75048),
        (0x040b34fe98baa14c, 76800),
    ];
}

#[cfg(all(not(feature = "floating-point"), feature = "libm-math"))]
mod pins {
    use super::CASES;
    pub const BINARY_128X64: [(u64, u32); CASES] = [
        (0x8e004d2baab0d1a5, 7936),
        (0xfee3d44ab4c0c1a5, 7440),
        (0x3ddbf8d359f209f1, 7812),
        (0xc393568faedafe45, 7560),
        (0x90448a443110e925, 8064),
    ];
    pub const RGB565_320X240: [(u64, u32); CASES] = [
        (0x3a48cca23debd64c, 75840),
        (0xe39337e3e77d15be, 74576),
        (0x84061794967ace1b, 75684),
        (0x71601da925dbff79, 75048),
        (0x040b34fe98baa14c, 76800),
    ];
}

#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    feature = "fixed-point"
))]
mod pins {
    use super::CASES;
    pub const BINARY_128X64: [(u64, u32); CASES] = [
        (0x8e004d2baab0d1a5, 7936),
        (0xfee3d44ab4c0c1a5, 7440),
        (0x3ddbf8d359f209f1, 7812),
        (0xc393568faedafe45, 7560),
        (0x90448a443110e925, 8064),
    ];
    pub const RGB565_320X240: [(u64, u32); CASES] = [
        (0x3a48cca23debd64c, 75840),
        (0xe39337e3e77d15be, 74576),
        (0x84061794967ace1b, 75684),
        (0x71601da925dbff79, 75048),
        (0x040b34fe98baa14c, 76800),
    ];
}

#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    not(feature = "fixed-point"),
    feature = "cordic-math"
))]
mod pins {
    use super::CASES;
    pub const BINARY_128X64: [(u64, u32); CASES] = [
        (0x8e004d2baab0d1a5, 7936),
        (0xfee3d44ab4c0c1a5, 7440),
        (0x3ddbf8d359f209f1, 7812),
        (0xc393568faedafe45, 7560),
        (0x90448a443110e925, 8064),
    ];
    pub const RGB565_320X240: [(u64, u32); CASES] = [
        (0x3a48cca23debd64c, 75840),
        (0xe39337e3e77d15be, 74576),
        (0x84061794967ace1b, 75684),
        (0x71601da925dbff79, 75048),
        (0x040b34fe98baa14c, 76800),
    ];
}

#[cfg(all(
    not(feature = "floating-point"),
    not(feature = "libm-math"),
    not(feature = "fixed-point"),
    not(feature = "cordic-math"),
    feature = "integer-math"
))]
mod pins {
    use super::CASES;
    pub const BINARY_128X64: [(u64, u32); CASES] = [
        (0x8e004d2baab0d1a5, 7936),
        (0xfee3d44ab4c0c1a5, 7440),
        (0x3ddbf8d359f209f1, 7812),
        (0xc393568faedafe45, 7560),
        (0x90448a443110e925, 8064),
    ];
    pub const RGB565_320X240: [(u64, u32); CASES] = [
        (0x3a48cca23debd64c, 75840),
        (0xe39337e3e77d15be, 74576),
        (0x84061794967ace1b, 75684),
        (0x71601da925dbff79, 75048),
        (0x040b34fe98baa14c, 76800),
    ];
}
