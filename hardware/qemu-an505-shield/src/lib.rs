//! The pictures of the FRDM-MCXA153's shield panel and a 320x240 `Rgb565`
//! target that records them. The emulated image and the host program both run
//! [`Picture::draw`] and [`report`], so `check.sh` can compare their lines.
//!
//! The panel, its SPI bus and the ST7789 driver are not modelled: [`Panel`]
//! takes the place of the driver.
#![cfg_attr(not(test), no_std)]

use chart_bench::{
    draw_scenario, parse, write_dec, write_hex8, Command, Fnv1a, FrameBuffer, HashTarget, Scenario,
    Sink, FRDM_MCXA153,
};
use core::convert::Infallible;
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Point, Size},
    pixelcolor::{IntoStorage, Rgb565},
    primitives::{PointsIter, Rectangle},
    Pixel,
};
use frdm_shield::{HEIGHT, WIDTH};

/// The command list of `hardware/qemu-an505`, whose charts are drawn. A copy;
/// `check.sh` fails when the two differ.
pub const COMMANDS: [&[u8]; 2] = [b"std", b"run kind=pie n=7 radius=20"];

const PIXELS: usize = (WIDTH * HEIGHT) as usize;
/// Distinct colours a picture may use before it is reported as failed.
const MAX_COLORS: usize = 16;

/// The panel's memory: 150 KiB of colour and one "was written" bit per pixel.
pub struct Buffers {
    frame: [u16; PIXELS],
    covered: [u8; PIXELS / 8],
}

impl Buffers {
    /// Empty buffers (usable in a `static`).
    pub const fn new() -> Self {
        Self {
            frame: [0; PIXELS],
            covered: [0; PIXELS / 8],
        }
    }

    fn is_covered(&self, i: usize) -> bool {
        self.covered[i / 8] >> (i % 8) & 1 != 0
    }
}

impl Default for Buffers {
    fn default() -> Self {
        Self::new()
    }
}

/// A 320x240 `Rgb565` target. It keeps the final picture and, separately,
/// figures over every write, so overdraw and write order stay visible.
pub struct Panel<'a> {
    buffers: &'a mut Buffers,
    /// Pixels written inside the panel, overwrites included.
    writes: u32,
    /// Order-independent sum over position and colour of every write.
    wsum: u64,
    /// Calls of `fill_contiguous`.
    contiguous: u32,
    /// Pixels addressed outside the panel.
    outside: u32,
    /// (colour, writes), in order of first use.
    colors: [(u16, u32); MAX_COLORS],
    used: usize,
    overflow: bool,
}

/// `SplitMix64`'s finalizer: spreads one write's key over 64 bits, so that the
/// sum over all writes does not cancel out for moved or recoloured pixels.
fn mix(key: u64) -> u64 {
    let mut z = key.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

impl<'a> Panel<'a> {
    /// A fresh panel over `buffers`, which are cleared.
    pub fn new(buffers: &'a mut Buffers) -> Self {
        buffers.frame.fill(0);
        buffers.covered.fill(0);
        Self {
            buffers,
            writes: 0,
            wsum: 0,
            contiguous: 0,
            outside: 0,
            colors: [(0, 0); MAX_COLORS],
            used: 0,
            overflow: false,
        }
    }

    fn put(&mut self, p: Point, color: Rgb565) {
        let (Ok(x), Ok(y)) = (u32::try_from(p.x), u32::try_from(p.y)) else {
            self.outside += 1;
            return;
        };
        if x >= WIDTH || y >= HEIGHT {
            self.outside += 1;
            return;
        }
        let c = color.into_storage();
        let i = (y * WIDTH + x) as usize;
        self.buffers.frame[i] = c;
        self.buffers.covered[i / 8] |= 1 << (i % 8);
        self.writes += 1;
        let key = u64::from(x) | u64::from(y) << 16 | u64::from(c) << 32;
        self.wsum = self.wsum.wrapping_add(mix(key));
        if let Some(slot) = self.colors[..self.used].iter_mut().find(|s| s.0 == c) {
            slot.1 += 1;
        } else if self.used < MAX_COLORS {
            self.colors[self.used] = (c, 1);
            self.used += 1;
        } else {
            self.overflow = true;
        }
    }

    /// FNV-1a over the final picture in row-major order: per pixel the
    /// "was written" flag and the colour.
    fn frame_fnv(&self) -> u32 {
        let mut h = Fnv1a::new();
        for (i, &c) in self.buffers.frame.iter().enumerate() {
            let [hi, lo] = c.to_be_bytes();
            h.bytes(&[u8::from(self.buffers.is_covered(i)), hi, lo]);
        }
        h.value()
    }
}

impl OriginDimensions for Panel<'_> {
    fn size(&self) -> Size {
        Size::new(WIDTH, HEIGHT)
    }
}

// The same three methods the ST7789 driver overrides, so that `fill_solid`
// does not count as a `fill_contiguous` call.
impl DrawTarget for Panel<'_> {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, c) in pixels {
            self.put(p, c);
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Self::Color>,
    {
        self.contiguous += 1;
        for (p, c) in area.points().zip(colors) {
            self.put(p, c);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Self::Color) -> Result<(), Self::Error> {
        for p in area.points() {
            self.put(p, color);
        }
        Ok(())
    }
}

/// One picture the panel shows.
#[derive(Clone, Copy)]
pub enum Picture {
    /// `draw_boot`.
    Boot,
    /// `draw_frame` after one draw of a chart.
    Chart(Scenario),
}

/// A picture's name in the output: `boot`, `line32`, `pie5r28`, ...
pub struct Name {
    buf: [u8; 24],
    len: usize,
}

impl Name {
    /// The name's bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.buf[..self.len]
    }
}

impl Sink for Name {
    fn write(&mut self, bytes: &[u8]) {
        let n = bytes.len().min(self.buf.len() - self.len);
        self.buf[self.len..self.len + n].copy_from_slice(&bytes[..n]);
        self.len += n;
    }
}

impl Picture {
    /// The boot pattern, then every chart of [`COMMANDS`]. A command that does
    /// not parse yields nothing, which the host test below rejects.
    pub fn all() -> impl Iterator<Item = Picture> {
        let charts = COMMANDS.into_iter().flat_map(|line| {
            let (standard, run) = match parse(line, &FRDM_MCXA153) {
                Ok(Some(Command::Std { .. })) => (Some(FRDM_MCXA153.standard), None),
                Ok(Some(Command::Run { scenario, .. })) => (None, Some(scenario)),
                _ => (None, None),
            };
            standard.into_iter().flatten().chain(run)
        });
        core::iter::once(Picture::Boot).chain(charts.map(Picture::Chart))
    }

    /// The name in the output line.
    pub fn name(&self) -> Name {
        let mut n = Name {
            buf: [0; 24],
            len: 0,
        };
        match self {
            Picture::Boot => n.write(b"boot"),
            Picture::Chart(s) => s.write_name(&mut n),
        }
        n
    }

    /// Draws the picture as the firmware does: a chart goes into the cleared
    /// frame buffer, then `draw_frame` puts it on the panel, labelled with the
    /// chart's kind (the firmware's label after `run`). False if drawing failed.
    pub fn draw(&self, fb: &mut FrameBuffer, panel: &mut Panel<'_>) -> bool {
        match self {
            Picture::Boot => frdm_shield::draw_boot(panel).is_ok(),
            Picture::Chart(s) => {
                fb.clear_all();
                let drawn = draw_scenario(&FRDM_MCXA153, s, &mut HashTarget::passthrough(fb));
                let shown = frdm_shield::draw_frame(panel, fb, s.kind.as_str().as_bytes()).is_ok();
                drawn && shown
            }
        }
    }
}

fn field<S: Sink + ?Sized>(sink: &mut S, key: &str, value: u32) {
    sink.write(key.as_bytes());
    write_dec(sink, u64::from(value));
}

/// Writes the one line of a drawn picture:
///
/// `PIC name=<n> ok=<0|1> fb=<hex|-> lit=<n|-> writes=<n> covered=<n>
/// wsum=<16 hex> frame=<8 hex> contiguous=<n> outside=<n>
/// colors=<rgb565>:<written>/<final>,...`
///
/// `fb` and `lit` are the chart's frame buffer (the label strip's numbers).
pub fn report<S: Sink + ?Sized>(
    picture: &Picture,
    ok: bool,
    fb: &FrameBuffer,
    panel: &mut Panel<'_>,
    sink: &mut S,
) {
    sink.write(b"PIC name=");
    sink.write(picture.name().as_bytes());
    field(sink, " ok=", u32::from(ok && !panel.overflow));
    if matches!(picture, Picture::Boot) {
        sink.write(b" fb=- lit=-");
    } else {
        sink.write(b" fb=");
        write_hex8(sink, fb.fnv());
        field(sink, " lit=", fb.lit());
    }
    field(sink, " writes=", panel.writes);
    let covered = panel.buffers.covered.iter().map(|b| b.count_ones()).sum();
    field(sink, " covered=", covered);
    sink.write(b" wsum=");
    write_hex8(sink, (panel.wsum >> 32) as u32);
    write_hex8(sink, panel.wsum as u32);
    sink.write(b" frame=");
    write_hex8(sink, panel.frame_fnv());
    field(sink, " contiguous=", panel.contiguous);
    field(sink, " outside=", panel.outside);
    sink.write(b" colors=");
    // By colour value, not by order of first use.
    panel.colors[..panel.used].sort_unstable();
    for (i, &(color, written)) in panel.colors[..panel.used].iter().enumerate() {
        if i > 0 {
            sink.write(b",");
        }
        let shown = (0..PIXELS)
            .filter(|&p| panel.buffers.is_covered(p) && panel.buffers.frame[p] == color)
            .count();
        let mut hex = Name {
            buf: [0; 24],
            len: 0,
        };
        write_hex8(&mut hex, u32::from(color));
        sink.write(&hex.as_bytes()[4..]);
        field(sink, ":", written);
        field(sink, "/", shown as u32);
    }
    sink.write(b"\n");
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::pixelcolor::RgbColor;

    fn px(x: i32, y: i32, c: Rgb565) -> Pixel<Rgb565> {
        Pixel(Point::new(x, y), c)
    }

    fn figures(pixels: &[Pixel<Rgb565>]) -> (u32, u64, u32, u32) {
        let mut b = Box::new(Buffers::new());
        let mut p = Panel::new(&mut b);
        p.draw_iter(pixels.iter().copied()).unwrap();
        (p.writes, p.wsum, p.frame_fnv(), p.outside)
    }

    #[test]
    fn write_sum_ignores_order_but_not_position_or_colour() {
        let (a, b) = (px(1, 2, Rgb565::RED), px(3, 4, Rgb565::BLUE));
        assert_eq!(figures(&[a, b]), figures(&[b, a]));
        let swapped = [px(1, 2, Rgb565::BLUE), px(3, 4, Rgb565::RED)];
        assert_ne!(figures(&[a, b]).1, figures(&swapped).1);
        assert_ne!(figures(&[a]).1, figures(&[px(2, 1, Rgb565::RED)]).1);
    }

    #[test]
    fn overwrite_shows_in_writes_and_final_picture() {
        let (r, g) = (px(0, 0, Rgb565::RED), px(0, 0, Rgb565::GREEN));
        let (rg, gr) = (figures(&[r, g]), figures(&[g, r]));
        assert_eq!((rg.0, rg.1), (gr.0, gr.1));
        assert_ne!(rg.2, gr.2);
        assert_eq!(rg.2, figures(&[g]).2);
        // Writing black differs from writing nothing.
        assert_ne!(figures(&[px(0, 0, Rgb565::BLACK)]).2, figures(&[]).2);
    }

    #[test]
    fn outside_pixels_are_counted_not_written() {
        let c = Rgb565::WHITE;
        let out = [px(-1, 0, c), px(0, -1, c), px(320, 0, c), px(0, 240, c)];
        assert_eq!(figures(&out), (0, 0, figures(&[]).2, 4));
        let mut b = Box::new(Buffers::new());
        let mut p = Panel::new(&mut b);
        let area = Rectangle::new(Point::new(319, 239), Size::new(2, 2));
        p.fill_solid(&area, c).unwrap();
        p.fill_contiguous(&area, [c; 4]).unwrap();
        assert_eq!((p.writes, p.outside, p.contiguous), (2, 6, 1));
    }

    #[test]
    fn pictures_are_boot_and_every_chart_of_the_commands() {
        let names: Vec<Vec<u8>> = Picture::all()
            .map(|p| p.name().as_bytes().to_vec())
            .collect();
        let want: [&[u8]; 5] = [b"boot", b"line32", b"bar6", b"pie5r28", b"pie7r20"];
        assert_eq!(names, want);
    }
}
