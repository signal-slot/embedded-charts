//! Helpers for checking anti-aliased (coverage-blended) pixel output.
//!
//! They do not depend on the `anti-aliasing` feature. Charts may overdraw or
//! draw out of bounds, so build the display with [`aa_display`].

use embedded_graphics::{
    mock_display::MockDisplay,
    pixelcolor::{Rgb565, RgbColor},
    prelude::*,
    primitives::Rectangle,
};

/// Read access to drawn pixels. Implemented for `MockDisplay<Rgb565>`;
/// implement it for a framebuffer to reuse the helpers.
pub trait PixelSource {
    /// Size of the readable area (origin at 0,0).
    fn extent(&self) -> Size;
    /// Colour at `p`, or `None` if nothing was drawn there.
    fn color_at(&self, p: Point) -> Option<Rgb565>;
}

impl PixelSource for MockDisplay<Rgb565> {
    fn extent(&self) -> Size {
        self.bounding_box().size
    }
    fn color_at(&self, p: Point) -> Option<Rgb565> {
        self.get_pixel(p)
    }
}

/// A blank `MockDisplay` that tolerates overdraw and out-of-bounds drawing.
pub fn aa_display() -> MockDisplay<Rgb565> {
    let mut d = MockDisplay::new();
    d.set_allow_overdraw(true);
    d.set_allow_out_of_bounds_drawing(true);
    d
}

/// (a) All drawn pixels with their colours, in row-major order.
pub fn drawn_pixels<D>(display: &D) -> Vec<(Point, Rgb565)>
where
    D: PixelSource,
{
    let size = display.extent();
    let mut out = Vec::new();
    for y in 0..size.height as i32 {
        for x in 0..size.width as i32 {
            let p = Point::new(x, y);
            if let Some(c) = display.color_at(p) {
                out.push((p, c));
            }
        }
    }
    out
}

/// (b) Number of drawn pixels that are neither `background` nor `foreground`.
pub fn count_blended<D>(display: &D, background: Rgb565, foreground: Rgb565) -> usize
where
    D: PixelSource,
{
    drawn_pixels(display)
        .into_iter()
        .filter(|&(_, c)| c != background && c != foreground)
        .count()
}

/// (c) True if every channel of `color` lies between `background` and
/// `foreground` (either order), allowing `tolerance` raw channel units.
pub fn is_between(color: Rgb565, background: Rgb565, foreground: Rgb565, tolerance: u8) -> bool {
    let ch = |c: Rgb565| [c.r(), c.g(), c.b()];
    let (c, b, f) = (ch(color), ch(background), ch(foreground));
    (0..3).all(|i| {
        let lo = b[i].min(f[i]).saturating_sub(tolerance);
        let hi = b[i].max(f[i]).saturating_add(tolerance);
        (lo..=hi).contains(&c[i])
    })
}

/// (c) Check the pixel at `p` is drawn and its colour lies between
/// `background` and `foreground`.
pub fn pixel_is_between<D>(
    display: &D,
    p: Point,
    background: Rgb565,
    foreground: Rgb565,
    tolerance: u8,
) -> bool
where
    D: PixelSource,
{
    display
        .color_at(p)
        .is_some_and(|c| is_between(c, background, foreground, tolerance))
}

/// (d) Check a disc: every pixel whose centre is strictly inside `radius` of
/// `center` is solid `foreground`, and nothing farther than `radius + 1.5` is
/// drawn. Pixel centres are at integer coordinates plus 0.5, and `center` is
/// in the same continuous coordinates (so a circle with top-left `(x, y)` and
/// diameter `d` has centre `(x + d/2, y + d/2)`). Returns the first violation.
pub fn check_disc<D>(
    display: &D,
    center: (f32, f32),
    radius: f32,
    foreground: Rgb565,
) -> Result<(), String>
where
    D: PixelSource,
{
    let size = display.extent();
    for y in 0..size.height as i32 {
        for x in 0..size.width as i32 {
            let dx = x as f32 + 0.5 - center.0;
            let dy = y as f32 + 0.5 - center.1;
            let dist = (dx * dx + dy * dy).sqrt();
            let px = display.color_at(Point::new(x, y));
            if dist < radius && px != Some(foreground) {
                return Err(format!(
                    "pixel ({x},{y}) at distance {dist:.2} < {radius} is {px:?}, expected solid"
                ));
            }
            if dist > radius + 1.5 && px.is_some() {
                return Err(format!(
                    "pixel ({x},{y}) at distance {dist:.2} > {} was drawn: {px:?}",
                    radius + 1.5
                ));
            }
        }
    }
    Ok(())
}

/// (e) Check a rectangle for bars: the interior and the edge pixels (the
/// outermost ring of `rect`) must all be solid `foreground`, so no edge pixel
/// is blended. Pixels outside `rect` are not checked.
pub fn check_solid_rect<D>(display: &D, rect: Rectangle, foreground: Rgb565) -> Result<(), String>
where
    D: PixelSource,
{
    for p in rect.points() {
        let px = display.color_at(p);
        if px != Some(foreground) {
            let edge = p.x == rect.top_left.x
                || p.y == rect.top_left.y
                || p.x == rect.top_left.x + rect.size.width as i32 - 1
                || p.y == rect.top_left.y + rect.size.height as i32 - 1;
            let kind = if edge { "edge" } else { "interior" };
            return Err(format!("{kind} pixel {p:?} is {px:?}, expected solid"));
        }
    }
    Ok(())
}
