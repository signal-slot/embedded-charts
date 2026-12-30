//! Draw target wrapper that turns pixel runs into solid fills, shared by the
//! gauge and [`PanelTarget`](crate::dashboard::PanelTarget).
//!
//! [`SpanTarget`] wraps a draw target and collects consecutive pixels of the
//! same colour into one run along a row (left to right) or a column (top to
//! bottom), which it writes with a single `fill_solid`. A pixel that does not
//! extend the pending run (a gap, another direction, another colour, or any
//! other draw call) flushes the run first, so the pixels reach the target in
//! the original order and the final image is unchanged.
//!
//! Pixels outside the target's bounding box are dropped, as the
//! embedded-graphics `DrawTarget` contract requires of `draw_iter`.
//!
//! The wrapper uses no heap: its state is the wrapped reference, the clip
//! rectangle and one pending run.
//!
//! Its unit tests are in the gauge's span module (`chart::gauge_spans`), and
//! `tests/dashboard_panel_target.rs` covers it without the `gauge` feature.

use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{Dimensions, Point, Size},
    primitives::Rectangle,
    Pixel,
};

/// A pending run of same-coloured pixels: one row (`height == 1`) or one
/// column (`width == 1`).
#[derive(Clone, Copy)]
struct Run<C> {
    start: Point,
    width: u32,
    height: u32,
    color: C,
}

impl<C> Run<C> {
    /// The rectangle the run covers.
    fn area(&self) -> Rectangle {
        Rectangle::new(self.start, Size::new(self.width, self.height))
    }

    /// Grow the run by `point` if it is the next pixel to the right of a row
    /// run or below a column run. A single pixel can grow either way.
    fn extend(&mut self, point: Point) -> bool {
        let x = i64::from(point.x);
        let y = i64::from(point.y);
        let x0 = i64::from(self.start.x);
        let y0 = i64::from(self.start.y);
        if self.height == 1 && y == y0 && x == x0 + i64::from(self.width) {
            self.width += 1;
            true
        } else if self.width == 1 && x == x0 && y == y0 + i64::from(self.height) {
            self.height += 1;
            true
        } else {
            false
        }
    }
}

/// The pending run while `draw_iter` holds it in a local, so that the per-pixel
/// loop does not go through `&mut SpanTarget`, which costs CPU time. Dropping it
/// stores the run back, also when the pixel iterator panics.
struct Held<'r, C: Copy> {
    slot: &'r mut Option<Run<C>>,
    run: Option<Run<C>>,
}

impl<C: Copy> Drop for Held<'_, C> {
    fn drop(&mut self) {
        *self.slot = self.run;
    }
}

/// Draw target wrapper that turns same-colour row and column pixel runs into
/// `fill_solid` calls.
///
/// Call [`SpanTarget::finish`] to write the last run and get its error, if
/// any. Dropping the wrapper also writes the last run but discards the error.
pub(crate) struct SpanTarget<'a, D>
where
    D: DrawTarget,
{
    target: &'a mut D,
    clip: Rectangle,
    run: Option<Run<D::Color>>,
}

impl<'a, D> SpanTarget<'a, D>
where
    D: DrawTarget,
{
    /// Wrap `target`. Pixels are clipped to its bounding box at this moment.
    pub(crate) fn new(target: &'a mut D) -> Self {
        let clip = target.bounding_box();
        Self {
            target,
            clip,
            run: None,
        }
    }

    /// Write the pending run, if any.
    fn flush(&mut self) -> Result<(), D::Error> {
        match self.run.take() {
            Some(run) => self.target.fill_solid(&run.area(), run.color),
            None => Ok(()),
        }
    }

    /// Write the last pending run and release the wrapped target.
    pub(crate) fn finish(mut self) -> Result<(), D::Error> {
        self.flush()
    }
}

impl<D> Drop for SpanTarget<'_, D>
where
    D: DrawTarget,
{
    fn drop(&mut self) {
        // `finish` has taken the run already; this only covers early returns.
        let _ = self.flush();
    }
}

impl<D> Dimensions for SpanTarget<'_, D>
where
    D: DrawTarget,
{
    fn bounding_box(&self) -> Rectangle {
        self.clip
    }
}

impl<D> DrawTarget for SpanTarget<'_, D>
where
    D: DrawTarget,
{
    type Color = D::Color;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        let clip = self.clip;
        let target = &mut *self.target;
        let run = self.run.take();
        let mut held = Held {
            slot: &mut self.run,
            run,
        };
        for Pixel(point, color) in pixels {
            if !clip.contains(point) {
                // Off-screen: the wrapped target would ignore it, and it
                // cannot cover any on-screen pixel, so the run stays pending.
                continue;
            }
            if let Some(run) = held.run.as_mut() {
                if run.color == color && run.extend(point) {
                    continue;
                }
            }
            // On an error the run is gone, as after `flush`.
            if let Some(done) = held.run.take() {
                target.fill_solid(&done.area(), done.color)?;
            }
            held.run = Some(Run {
                start: point,
                width: 1,
                height: 1,
                color,
            });
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Self::Color>,
    {
        self.flush()?;
        self.target.fill_contiguous(area, colors)
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Self::Color) -> Result<(), Self::Error> {
        self.flush()?;
        self.target.fill_solid(area, color)
    }

    fn clear(&mut self, color: Self::Color) -> Result<(), Self::Error> {
        self.flush()?;
        self.target.clear(color)
    }
}
