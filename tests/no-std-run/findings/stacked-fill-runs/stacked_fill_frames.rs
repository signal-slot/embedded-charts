//! Prints what `AnimatedStackedLineChart` draws for random charts, for
//! `check.sh` of this finding, which compares two builds of the library. It is
//! not a test of the repository: `check.sh` copies it into the `tests/` folder
//! of a scratch copy.
//!
//! `FRAME <case> <rows> <picture> <outline> <result>` for every chart:
//!
//! - `rows`: a hash of every fill call taken apart into its rows (colour, row,
//!   first column, width), in any order and not clipped. Equal for two builds
//!   that write the same pixels equally often, however they group the rows.
//! - `picture`: a hash of a 128x96 frame buffer, which clips like a display,
//!   so that the order of the drawing counts.
//! - `outline`: a hash of the `draw_iter` pixels in order, not clipped.
//!
//! `CALLS <case> <fill_solid calls>` follows each.

use embedded_charts::{
    chart::{
        traits::{Chart, ChartConfig, Margins},
        AnimatedStackedLineChart, StackedData,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use std::convert::Infallible;

const W: i32 = 128;
const H: i32 = 96;

/// Charts of each kind.
const CASES: u32 = 600;

fn mix(hash: u64, value: i64) -> u64 {
    // FNV-1a over whole words, spread so that sums of hashes stay distinct.
    let h = (hash ^ value as u64).wrapping_mul(0x0100_0000_01b3);
    h ^ (h >> 29)
}

struct Frame {
    pixels: Vec<u16>,
    rows: u64,
    outline: u64,
    fills: u64,
}

impl Frame {
    fn set(&mut self, p: Point, color: Rgb565) {
        if (0..W).contains(&p.x) && (0..H).contains(&p.y) {
            self.pixels[(p.y * W + p.x) as usize] = color.into_storage();
        }
    }
}

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        Size::new(W as u32, H as u32)
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Infallible> {
        for Pixel(p, color) in pixels {
            for value in [p.x, p.y, i32::from(color.into_storage())] {
                self.outline = mix(self.outline, value.into());
            }
            self.set(p, color);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Infallible> {
        self.fills += 1;
        let raw = color.into_storage();
        for y in area.rows() {
            let mut row = 0xcbf2_9ce4_8422_2325;
            for value in [
                i64::from(raw),
                y.into(),
                area.top_left.x.into(),
                area.size.width.into(),
            ] {
                row = mix(row, value);
            }
            self.rows = self.rows.wrapping_add(row);
        }
        let shown = area.intersection(&Rectangle::new(Point::zero(), self.size()));
        for p in shown.points() {
            self.set(p, color);
        }
        Ok(())
    }
}

/// xorshift64*, so that both builds draw the same charts.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// From `low` to `high`, both included.
    fn range(&mut self, low: i32, high: i32) -> i32 {
        low + (self.next() % (high - low + 1) as u64) as i32
    }

    fn one_of<T: Copy>(&mut self, values: &[T]) -> T {
        values[(self.next() % values.len() as u64) as usize]
    }
}

const KINDS: [&str; 9] = [
    "general",
    "steep",
    "zero-height",
    "narrow",
    "partly-outside",
    "far",
    "crossing",
    "extreme",
    "dense",
];

fn chart(kind: &str, random: &mut Random) -> (Vec<Vec<f32>>, Rectangle) {
    let layers = random.range(1, 5) as usize;
    let points = match kind {
        "dense" => random.range(40, 256),
        "steep" => random.range(2, 6),
        _ => random.range(2, 24),
    } as usize;
    let data = (0..layers)
        .map(|_| {
            // A whole layer without height, now and then.
            let flat = kind == "zero-height" && random.range(0, 2) == 0;
            (0..points)
                .map(|i| match kind {
                    _ if flat => 0.0,
                    "zero-height" => random.one_of(&[0.0, 0.0, 0.0, 7.0, 20.0]),
                    "steep" => {
                        let high = (i % 2) as i32 * 100;
                        (high + random.range(0, 3)) as f32
                    }
                    // Negative values put the top of a layer below its bottom.
                    "crossing" => random.range(-40, 40) as f32 + (i == 0) as u8 as f32,
                    "extreme" => random.one_of(&[
                        0.0,
                        1.0,
                        -1.0,
                        50.0,
                        f32::NAN,
                        f32::INFINITY,
                        f32::NEG_INFINITY,
                        f32::MAX,
                        f32::MIN,
                        1e-30,
                    ]),
                    "general" | "partly-outside" | "far" => random.range(-500, 3000) as f32 / 100.0,
                    _ => random.range(0, 50) as f32,
                })
                .collect()
        })
        .collect();

    let (x, y, width, height) = match kind {
        "narrow" => (
            random.range(0, 40),
            random.range(0, 20),
            random.range(1, points as i32 * 3),
            random.range(1, 90),
        ),
        "steep" => (
            random.range(0, 40),
            random.range(-20, 20),
            random.range(2, 30),
            random.range(60, 600),
        ),
        "partly-outside" => (
            random.range(-150, 120),
            random.range(-120, 90),
            random.range(1, 260),
            random.range(1, 220),
        ),
        "far" => {
            let mut far = || random.one_of(&[-1, 1]) * ((1 << 30) - random.range(0, 1000));
            let (x, y) = (far(), far());
            (x, y, random.range(1, 300), random.range(1, 300))
        }
        _ => (
            random.range(0, 8),
            random.range(0, 8),
            random.range(2, 120),
            random.range(2, 88),
        ),
    };
    let viewport = Rectangle::new(Point::new(x, y), Size::new(width as u32, height as u32));
    (data, viewport)
}

#[test]
fn stacked_fill_frames() {
    const COLORS: [Rgb565; 5] = [
        Rgb565::BLUE,
        Rgb565::RED,
        Rgb565::GREEN,
        Rgb565::YELLOW,
        Rgb565::CYAN,
    ];
    let mut random = Random(0x5eed_0f57_ac4e_d001);
    for kind in KINDS {
        for case in 0..CASES {
            let (layers, viewport) = chart(kind, &mut random);
            let mut data = StackedData::<Point2D, 256>::new();
            for (i, values) in layers.iter().enumerate() {
                let mut series = StaticDataSeries::<Point2D, 256>::new();
                for (x, &y) in values.iter().enumerate() {
                    series.push(Point2D::new(x as f32, y)).unwrap();
                }
                data.add_layer(series, "layer", COLORS[i]).unwrap();
            }
            // Width 0 draws no outline, which would hide the edges of a fill.
            let chart = AnimatedStackedLineChart::<Rgb565>::builder()
                .line_width(random.one_of(&[0, 0, 1, 2, 3]))
                .build()
                .unwrap();
            let mut config = ChartConfig::<Rgb565> {
                background_color: random.one_of(&[None, None, None, Some(Rgb565::WHITE)]),
                ..ChartConfig::default()
            };
            if random.range(0, 3) != 0 {
                config.margins = Margins {
                    top: 0,
                    right: 0,
                    bottom: 0,
                    left: 0,
                };
            }
            let mut frame = Frame {
                pixels: vec![0; (W * H) as usize],
                rows: 0,
                outline: 0,
                fills: 0,
            };
            let result = chart.draw(&data, &config, viewport, &mut frame);
            let picture = frame
                .pixels
                .iter()
                .fold(0xcbf2_9ce4_8422_2325, |h, &v| mix(h, v.into()));
            println!(
                "FRAME {kind}-{case} {:016x} {picture:016x} {:016x} {result:?}",
                frame.rows, frame.outline
            );
            println!("CALLS {kind}-{case} {}", frame.fills);
        }
    }
}
