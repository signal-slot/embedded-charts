//! The draw-stream checksum: FNV-1a 32 over what a chart sends to its target.

use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::Dimensions,
    pixelcolor::{raw::RawU16, BinaryColor, PixelColor, Rgb565},
    primitives::Rectangle,
    Pixel,
};

/// FNV-1a, 32 bits (offset basis 0x811C9DC5, prime 0x01000193).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fnv1a(u32);

impl Fnv1a {
    /// Offset basis.
    pub const BASIS: u32 = 0x811C_9DC5;
    /// Prime.
    pub const PRIME: u32 = 0x0100_0193;

    /// A fresh hash.
    #[must_use]
    pub const fn new() -> Self {
        Self(Self::BASIS)
    }

    /// Hashes one byte.
    #[inline]
    pub fn byte(&mut self, b: u8) {
        self.0 = (self.0 ^ u32::from(b)).wrapping_mul(Self::PRIME);
    }

    /// Hashes bytes in order.
    #[inline]
    pub fn bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.byte(b);
        }
    }

    /// Hashes an `i32`, little endian.
    #[inline]
    pub fn i32(&mut self, v: i32) {
        self.bytes(&v.to_le_bytes());
    }

    /// Hashes a `u32`, little endian.
    #[inline]
    pub fn u32(&mut self, v: u32) {
        self.bytes(&v.to_le_bytes());
    }

    /// The hash so far.
    #[must_use]
    pub const fn value(&self) -> u32 {
        self.0
    }
}

impl Default for Fnv1a {
    fn default() -> Self {
        Self::new()
    }
}

/// A colour's raw storage, zero-extended to `u32`: what the checksum records.
pub trait ColorCode: PixelColor {
    /// `BinaryColor`: 0 or 1; `Rgb565`: its 16-bit RGB565 value.
    fn code(self) -> u32;
}

impl ColorCode for BinaryColor {
    #[inline]
    fn code(self) -> u32 {
        u32::from(self.is_on())
    }
}

impl ColorCode for Rgb565 {
    #[inline]
    fn code(self) -> u32 {
        u32::from(embedded_graphics::pixelcolor::raw::RawData::into_inner(
            RawU16::from(self),
        ))
    }
}

/// Wraps a draw target, forwards every call to the same method of the inner
/// target (no clipping, no reordering) and hashes the calls in order:
///
/// - `draw_iter`: per pixel `b'P'`, x `i32` LE, y `i32` LE, colour `u32` LE;
/// - `fill_contiguous`: `b'C'`, area top-left x, y `i32` LE, size w, h `u32`
///   LE, then each colour `u32` LE in iteration order;
/// - `fill_solid`: `b'S'`, area as above, colour;
/// - `clear`: `b'K'`, colour.
///
/// Pixels and colours are hashed as the inner target consumes them, so an
/// inner target must consume the whole iterator (the frame buffer, the null
/// target and the embedded-graphics defaults do).
///
/// A [`HashTarget::passthrough`] target forwards the same calls without
/// hashing: timed draws use it so that a chart's drawing code is compiled for
/// one target type only (`HashTarget<T>`), not once for `T` and once more for
/// the hashed draw. That keeps firmware images small.
pub struct HashTarget<'a, T: DrawTarget> {
    inner: &'a mut T,
    hash: Fnv1a,
    on: bool,
}

impl<'a, T: DrawTarget> HashTarget<'a, T> {
    /// Wraps `inner` with a fresh hash.
    pub fn new(inner: &'a mut T) -> Self {
        Self {
            inner,
            hash: Fnv1a::new(),
            on: true,
        }
    }

    /// Wraps `inner` without hashing: every call is forwarded unchanged and
    /// [`HashTarget::hash`] stays at the FNV-1a offset basis.
    pub fn passthrough(inner: &'a mut T) -> Self {
        Self {
            inner,
            hash: Fnv1a::new(),
            on: false,
        }
    }

    /// The checksum of the calls so far.
    #[must_use]
    pub fn hash(&self) -> u32 {
        self.hash.value()
    }

    /// The wrapped target.
    pub fn inner(&mut self) -> &mut T {
        self.inner
    }
}

fn area(hash: &mut Fnv1a, tag: u8, area: &Rectangle) {
    hash.byte(tag);
    hash.i32(area.top_left.x);
    hash.i32(area.top_left.y);
    hash.u32(area.size.width);
    hash.u32(area.size.height);
}

impl<T: DrawTarget> Dimensions for HashTarget<'_, T> {
    fn bounding_box(&self) -> Rectangle {
        self.inner.bounding_box()
    }
}

impl<T> DrawTarget for HashTarget<'_, T>
where
    T: DrawTarget,
    T::Color: ColorCode,
{
    type Color = T::Color;
    type Error = T::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        let (hash, on) = (&mut self.hash, self.on);
        self.inner
            .draw_iter(pixels.into_iter().inspect(|Pixel(p, c)| {
                if on {
                    hash.byte(b'P');
                    hash.i32(p.x);
                    hash.i32(p.y);
                    hash.u32(c.code());
                }
            }))
    }

    fn fill_contiguous<I>(&mut self, a: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Self::Color>,
    {
        let (hash, on) = (&mut self.hash, self.on);
        if on {
            area(hash, b'C', a);
        }
        self.inner.fill_contiguous(
            a,
            colors.into_iter().inspect(|c| {
                if on {
                    hash.u32(c.code());
                }
            }),
        )
    }

    fn fill_solid(&mut self, a: &Rectangle, color: Self::Color) -> Result<(), Self::Error> {
        if self.on {
            area(&mut self.hash, b'S', a);
            self.hash.u32(color.code());
        }
        self.inner.fill_solid(a, color)
    }

    fn clear(&mut self, color: Self::Color) -> Result<(), Self::Error> {
        if self.on {
            self.hash.byte(b'K');
            self.hash.u32(color.code());
        }
        self.inner.clear(color)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::pixelcolor::RgbColor;

    #[test]
    fn fnv_known_values() {
        // Published FNV-1a 32 test vectors.
        let mut h = Fnv1a::new();
        assert_eq!(h.value(), 0x811c_9dc5);
        h.bytes(b"a");
        assert_eq!(h.value(), 0xe40c_292c);
        let mut h = Fnv1a::new();
        h.bytes(b"foobar");
        assert_eq!(h.value(), 0xbf9c_f968);
    }

    #[test]
    fn passthrough_forwards_without_hashing() {
        use crate::{draw_scenario, FrameBuffer, FRDM_MCXA153};
        for s in &FRDM_MCXA153.standard {
            let mut a = FrameBuffer::new();
            let mut plain = HashTarget::passthrough(&mut a);
            assert!(draw_scenario(&FRDM_MCXA153, s, &mut plain));
            assert_eq!(plain.hash(), Fnv1a::BASIS);
            let mut b = FrameBuffer::new();
            let mut hashed = HashTarget::new(&mut b);
            assert!(draw_scenario(&FRDM_MCXA153, s, &mut hashed));
            assert_ne!(hashed.hash(), Fnv1a::BASIS);
            assert_eq!(a.bytes(), b.bytes());
        }
    }

    #[test]
    fn color_codes() {
        assert_eq!(BinaryColor::Off.code(), 0);
        assert_eq!(BinaryColor::On.code(), 1);
        assert_eq!(Rgb565::WHITE.code(), 0xFFFF);
        assert_eq!(Rgb565::RED.code(), 0xF800);
        assert_eq!(Rgb565::new(0, 1, 0).code(), 0x0020);
    }
}
