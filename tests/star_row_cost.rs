//! Pins the draw calls, and with them the pixels, of `PointShape::Star`, so
//! that work on the cost of its rows cannot change the picture.
//!
//! Every call is recorded relative to the marker's point and hashed. The
//! hashes hold for every math backend, with and without `anti-aliasing`.
//! Run with `--nocapture` to print them.

#![cfg(feature = "scatter")]

use embedded_charts::{
    chart::{traits::Chart, BorderStyle, PointShape, PointStyle, ScatterChart},
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// A draw target that records every call and keeps no frame buffer, so that
/// markers can sit at any position.
#[derive(Default)]
struct Recorder {
    /// Kind of call, area and colour.
    calls: Vec<(u8, Rectangle, Rgb565)>,
}

impl Dimensions for Recorder {
    fn bounding_box(&self) -> Rectangle {
        Rectangle::new(Point::new_equal(-4096), Size::new_equal(8192))
    }
}

impl DrawTarget for Recorder {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            self.calls.push((0, Rectangle::new(p, Size::new(1, 1)), c));
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        for c in colors.into_iter().take(1) {
            self.calls.push((1, *area, c));
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.calls.push((2, *area, color));
        Ok(())
    }
}

fn draw(shape: PointShape, size: u32, border: Option<u32>, viewport: Rectangle) -> Recorder {
    let mut series: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    series.push(Point2D::new(1.0, 1.0)).unwrap();
    let mut chart: ScatterChart<Rgb565> = ScatterChart::new();
    let mut style = chart.style().clone();
    style.point_style = PointStyle {
        shape,
        size,
        color: Rgb565::RED,
        border: border.map(|width| BorderStyle {
            color: Rgb565::BLUE,
            width,
        }),
        opacity: 1.0,
    };
    chart.set_style(style);
    let mut target = Recorder::default();
    chart
        .draw(&series, chart.config(), viewport, &mut target)
        .unwrap();
    target
}

/// Viewports around positive, mixed and negative positions, large enough for
/// the largest marker: the chart is clipped to them.
fn viewports() -> [Rectangle; 3] {
    [(700, 900), (-280, -260), (-1900, -1300)]
        .map(|(x, y)| Rectangle::new(Point::new(x, y), Size::new(561, 521)))
}

/// The pixel the chart puts its only point on in `viewport`.
fn point_position(viewport: Rectangle) -> Point {
    let calls = draw(PointShape::Square, 1, None, viewport).calls;
    assert_eq!(calls.len(), 1);
    calls[0].1.top_left
}

/// FNV-1a over 32-bit words.
fn mix(hash: &mut u64, word: u32) {
    for byte in word.to_le_bytes() {
        *hash = (*hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
    }
}

/// Hash of the stars of `sizes` with every border, and the number of calls.
/// The calls must be the same at every position.
fn pin(sizes: impl Iterator<Item = u32> + Clone) -> (u64, usize) {
    let mut hash = 0xcbf2_9ce4_8422_2325;
    let mut total = 0;
    for size in sizes {
        // Widths 0 to 14 reach both sides of the rule that hides the fill.
        for border in core::iter::once(None).chain((0..=14).chain([40, 102]).map(Some)) {
            let [first, rest @ ..] = viewports().map(|viewport| {
                let at = point_position(viewport);
                draw(PointShape::Star, size, border, viewport)
                    .calls
                    .into_iter()
                    .map(|(kind, area, color)| {
                        (kind, Rectangle::new(area.top_left - at, area.size), color)
                    })
                    .collect::<Vec<_>>()
            });
            for other in rest {
                assert_eq!(first, other, "size {size} border {border:?}");
            }
            mix(&mut hash, size);
            mix(&mut hash, border.unwrap_or(u32::MAX));
            mix(&mut hash, first.len() as u32);
            total += first.len();
            for (kind, area, color) in first {
                for word in [
                    u32::from(kind),
                    area.top_left.x as u32,
                    area.top_left.y as u32,
                    area.size.width,
                    area.size.height,
                    u32::from(embedded_graphics::pixelcolor::raw::RawU16::from(color).into_inner()),
                ] {
                    mix(&mut hash, word);
                }
            }
        }
    }
    println!("hash {hash:#018x}, {total} calls");
    (hash, total)
}

#[test]
fn small_stars_are_unchanged() {
    assert_eq!(pin(0..=64), (0x5a31_993c_a0c7_0e2f, 38_300));
}

#[test]
fn large_stars_are_unchanged() {
    // 512 is the largest marker size; larger ones are drawn as 512.
    let sizes = [65, 96, 127, 128, 199, 255, 256, 333, 511, 512, 513, 100_000];
    assert_eq!(pin(sizes.into_iter()), (0xa580_f9fb_3b2e_c56b, 91_437));
}
