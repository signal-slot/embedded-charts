//! The panel as the one draw target of the firmware.
//!
//! Every chart, timed or checksummed, and the label strip are drawn through
//! [`Panel`], so the chart code is built for this one type only (wrapping it
//! in chart-bench's `HashTarget` for the checksum draw would build all of it
//! a second time). While [`Panel::start_hash`] is in effect it hashes every
//! call exactly as `HashTarget` around it would (see chart-bench's
//! `hash.rs`), before it clips or forwards anything.
//!
//! Nothing here depends on esp-hal, so it can be checked on the host against
//! `HashTarget<Panel<NullTarget>>`.

use chart_bench::{BenchTarget, ColorCode, Fnv1a};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Forwards to the display, but clips every call to the panel itself and
/// always consumes the whole pixel or colour iterator, so the checksum sees
/// exactly what it sees around the host's `NullTarget` (mipidsi's
/// `draw_iter` does not clip, and its `fill_contiguous` stops reading
/// colours at the clipped area).
pub struct Panel<D> {
    pub display: D,
    /// `Some` while the draw calls are hashed.
    hash: Option<Fnv1a>,
}

impl<D> Panel<D> {
    pub const fn new(display: D) -> Self {
        Self {
            display,
            hash: None,
        }
    }

    /// Hashes the calls from now on, starting from a fresh checksum.
    pub fn start_hash(&mut self) {
        self.hash = Some(Fnv1a::new());
    }

    /// Stops hashing and returns the checksum of the calls since
    /// [`Panel::start_hash`].
    pub fn take_hash(&mut self) -> u32 {
        self.hash.take().unwrap_or_default().value()
    }
}

/// `tag`, area top-left x, y `i32` LE, size w, h `u32` LE.
fn hash_area(hash: &mut Fnv1a, tag: u8, area: &Rectangle) {
    hash.byte(tag);
    hash.i32(area.top_left.x);
    hash.i32(area.top_left.y);
    hash.u32(area.size.width);
    hash.u32(area.size.height);
}

impl<D: DrawTarget<Color = Rgb565>> Panel<D> {
    /// The display's `draw_iter`, clipped to the panel; consumes all pixels.
    fn clipped_iter<I>(&mut self, pixels: I) -> Result<(), D::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        let bb = self.display.bounding_box();
        self.display
            .draw_iter(pixels.into_iter().filter(|p| bb.contains(p.0)))
    }
}

impl<D: DrawTarget<Color = Rgb565>> Dimensions for Panel<D> {
    fn bounding_box(&self) -> Rectangle {
        self.display.bounding_box()
    }
}

impl<D: DrawTarget<Color = Rgb565>> DrawTarget for Panel<D> {
    type Color = Rgb565;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        let mut hash = self.hash.take();
        let result = self.clipped_iter(pixels.into_iter().inspect(|Pixel(p, c)| {
            if let Some(h) = &mut hash {
                h.byte(b'P');
                h.i32(p.x);
                h.i32(p.y);
                h.u32(c.code());
            }
        }));
        self.hash = hash;
        result
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        let mut hash = self.hash.take();
        if let Some(h) = &mut hash {
            hash_area(h, b'C', area);
        }
        let colors = colors.into_iter().inspect(|c| {
            if let Some(h) = &mut hash {
                h.u32(c.code());
            }
        });
        let bb = self.display.bounding_box();
        let result = if area.intersection(&bb) == *area {
            // Inside the panel: mipidsi reads exactly width * height colours.
            self.display.fill_contiguous(area, colors)
        } else {
            self.clipped_iter(area.points().zip(colors).map(|(p, c)| Pixel(p, c)))
        };
        self.hash = hash;
        result
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        if let Some(h) = &mut self.hash {
            hash_area(h, b'S', area);
            h.u32(color.code());
        }
        // mipidsi clips fill_solid itself.
        self.display.fill_solid(area, color)
    }

    fn clear(&mut self, color: Rgb565) -> Result<(), Self::Error> {
        if let Some(h) = &mut self.hash {
            h.byte(b'K');
            h.u32(color.code());
        }
        // What the DrawTarget default `clear` does.
        let bb = self.display.bounding_box();
        self.display.fill_solid(&bb, color)
    }
}

impl<D: DrawTarget<Color = Rgb565>> BenchTarget for Panel<D> {
    /// Clears the chart's viewport (outside the timing and the checksum), so
    /// the other charts of a `std` run stay on screen.
    fn prepare(&mut self, viewport: Rectangle) {
        let _ = self.display.fill_solid(&viewport, Rgb565::BLACK);
    }

    fn fnv(&self) -> Option<u32> {
        None
    }

    fn lit(&self) -> Option<u32> {
        None
    }
}
