//! Host render of the FRDM-MCXA153 scenarios; prints reference fnv and lit.
//! The scenario code mirrors hardware/frdm-mcxa153/src/main.rs.
use embedded_charts::prelude::*;
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Size},
    pixelcolor::BinaryColor,
    primitives::Rectangle,
    Pixel,
};

const W: usize = 128;
const H: usize = 64;

/// One bit per pixel, row-major, as an SSD1306 driver keeps it.
struct FrameBuffer {
    bits: [u8; W * H / 8],
}

impl FrameBuffer {
    fn fnv(&self) -> u32 {
        let mut h: u32 = 0x811C_9DC5;
        for b in self.bits {
            h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
        }
        h
    }

    fn lit(&self) -> u32 {
        self.bits.iter().map(|b| b.count_ones()).sum()
    }

    fn ascii(&self) {
        for y in 0..H {
            let row: std::string::String = (0..W)
                .map(|x| {
                    let i = y * W + x;
                    if self.bits[i / 8] >> (i % 8) & 1 == 1 {
                        '#'
                    } else {
                        '.'
                    }
                })
                .collect();
            println!("{row}");
        }
    }
}

impl OriginDimensions for FrameBuffer {
    fn size(&self) -> Size {
        Size::new(W as u32, H as u32)
    }
}

impl DrawTarget for FrameBuffer {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, c) in pixels {
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < W && (p.y as usize) < H {
                let i = p.y as usize * W + p.x as usize;
                let mask = 1u8 << (i % 8);
                if c.is_on() {
                    self.bits[i / 8] |= mask;
                } else {
                    self.bits[i / 8] &= !mask;
                }
            }
        }
        Ok(())
    }
}

type Series = StaticDataSeries<Point2D, 256>;

fn draw_line(fb: &mut FrameBuffer, viewport: Rectangle) -> bool {
    let mut data = Series::new();
    for i in 0..32u8 {
        let x = f32::from(i);
        let y = f32::from((i * 7) % 23) + x * 0.5;
        let _ = data.push(Point2D::new(x, y));
    }
    match LineChart::builder().line_color(BinaryColor::On).build() {
        Ok(chart) => chart.draw(&data, chart.config(), viewport, fb).is_ok(),
        Err(_) => false,
    }
}

fn draw_bars(fb: &mut FrameBuffer, viewport: Rectangle) -> bool {
    let mut data = Series::new();
    for (i, v) in [30.0f32, 50.0, 20.0, 60.0, 40.0, 55.0].iter().enumerate() {
        let _ = data.push(Point2D::new(i as f32, *v));
    }
    match BarChart::builder()
        .bar_width(BarWidth::Fixed(12))
        .colors(&[BinaryColor::On])
        .build()
    {
        Ok(chart) => chart.draw(&data, chart.config(), viewport, fb).is_ok(),
        Err(_) => false,
    }
}

fn draw_pie(fb: &mut FrameBuffer, viewport: Rectangle) -> bool {
    let mut data = Series::new();
    for (i, v) in [30.0f32, 25.0, 20.0, 15.0, 10.0].iter().enumerate() {
        let _ = data.push(Point2D::new(i as f32 + 1.0, *v));
    }
    match PieChart::builder()
        .radius(28)
        .colors(&[BinaryColor::On, BinaryColor::Off])
        .build()
    {
        Ok(chart) => chart.draw(&data, chart.config(), viewport, fb).is_ok(),
        Err(_) => false,
    }
}

fn main() {
    let ascii = std::env::args().any(|a| a == "--ascii");
    let viewport = Rectangle::new(Point::zero(), Size::new(W as u32, H as u32));
    type Draw = fn(&mut FrameBuffer, Rectangle) -> bool;
    let scenarios: [(&str, Draw); 3] = [("line", draw_line), ("bar", draw_bars), ("pie", draw_pie)];
    for (name, draw) in scenarios {
        let mut fb = FrameBuffer {
            bits: [0; W * H / 8],
        };
        let ok = draw(&mut fb, viewport);
        if !ok {
            eprintln!("scenario {name} failed to draw");
        }
        println!("REF scn={} fnv={:08x} lit={}", name, fb.fnv(), fb.lit());
        if ascii {
            fb.ascii();
        }
    }
}
