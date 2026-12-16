//! Span accumulator for gauge drawing.
//!
//! The gauge draws its needle with thick embedded-graphics `Line`s, which
//! hand the draw target one pixel at a time through `draw_iter`. On targets
//! with a real `fill_solid` (frame buffers, display drivers that set an
//! address window) that is slower than writing runs.
//!
//! [`SpanTarget`] wraps a draw target and collects consecutive pixels of the
//! same colour into one run along a row (left to right) or a column (top to
//! bottom), which it writes with a single `fill_solid`. A pixel that does not
//! extend the pending run (a gap, another direction, another colour, or any
//! other draw call) flushes the run first, so the pixels reach the target in
//! the original order and the final image is unchanged.
//!
//! Pixels outside the target's bounding box are dropped, as the
//! embedded-graphics `DrawTarget` contract requires of `draw_iter`. Runs are
//! therefore always inside the bounding box.
//!
//! The wrapper uses no heap: its state is the wrapped reference, the clip
//! rectangle and one pending run.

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
            Some(run) => self.target.fill_solid(
                &Rectangle::new(run.start, Size::new(run.width, run.height)),
                run.color,
            ),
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
        for Pixel(point, color) in pixels {
            if !self.clip.contains(point) {
                // Off-screen: the wrapped target would ignore it, and it
                // cannot cover any on-screen pixel, so the run stays pending.
                continue;
            }
            if let Some(run) = self.run.as_mut() {
                if run.color == color && run.extend(point) {
                    continue;
                }
            }
            self.flush()?;
            self.run = Some(Run {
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

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::{
        geometry::{AngleUnit, OriginDimensions},
        pixelcolor::{Rgb565, RgbColor},
        primitives::{Arc, Circle, Line, PointsIter, Primitive, PrimitiveStyle, Sector},
        Drawable,
    };

    const W: usize = 64;
    const H: usize = 48;

    /// Array-backed frame buffer that drops off-screen pixels and counts the
    /// calls it receives.
    struct CountingFb {
        pixels: [[Rgb565; W]; H],
        draw_iter_calls: u32,
        draw_iter_pixels: u32,
        fill_solid_calls: u32,
    }

    impl CountingFb {
        fn new() -> Self {
            Self {
                pixels: [[Rgb565::BLACK; W]; H],
                draw_iter_calls: 0,
                draw_iter_pixels: 0,
                fill_solid_calls: 0,
            }
        }

        /// Single-pixel writes plus fill calls: what each costs a display bus.
        fn writes(&self) -> u32 {
            self.draw_iter_pixels + self.fill_solid_calls
        }

        fn set(&mut self, p: Point, c: Rgb565) {
            if p.x >= 0 && p.y >= 0 && (p.x as usize) < W && (p.y as usize) < H {
                self.pixels[p.y as usize][p.x as usize] = c;
            }
        }
    }

    impl OriginDimensions for CountingFb {
        fn size(&self) -> Size {
            Size::new(W as u32, H as u32)
        }
    }

    impl DrawTarget for CountingFb {
        type Color = Rgb565;
        type Error = core::convert::Infallible;

        fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = Pixel<Self::Color>>,
        {
            self.draw_iter_calls += 1;
            for Pixel(p, c) in pixels {
                self.draw_iter_pixels += 1;
                self.set(p, c);
            }
            Ok(())
        }

        fn fill_solid(&mut self, area: &Rectangle, color: Self::Color) -> Result<(), Self::Error> {
            self.fill_solid_calls += 1;
            for p in area.points() {
                self.set(p, color);
            }
            Ok(())
        }
    }

    /// A drawing that can be replayed on any target.
    trait Scene {
        fn draw<D: DrawTarget<Color = Rgb565>>(&self, target: &mut D) -> Result<(), D::Error>;
    }

    /// Draw `scene` once directly and once through a `SpanTarget`, assert
    /// identical frames, and return both buffers for call-count checks.
    fn compare<S: Scene>(scene: &S) -> (CountingFb, CountingFb) {
        let mut direct = CountingFb::new();
        scene.draw(&mut direct).unwrap();

        let mut spans = CountingFb::new();
        let mut wrapper = SpanTarget::new(&mut spans);
        scene.draw(&mut wrapper).unwrap();
        wrapper.finish().unwrap();

        assert!(direct.pixels == spans.pixels, "frame buffers differ");
        (direct, spans)
    }

    /// Assert that the wrapper wrote fewer times and never per pixel.
    fn assert_fewer(direct: &CountingFb, spans: &CountingFb) {
        assert_eq!(spans.draw_iter_pixels, 0);
        assert!(
            spans.writes() < direct.writes(),
            "spans {} writes, direct {} writes",
            spans.writes(),
            direct.writes()
        );
    }

    // Small fixed-seed LCG (Numerical Recipes constants).
    struct Lcg(u32);
    impl Lcg {
        fn next(&mut self) -> u32 {
            self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            self.0 >> 8
        }
        fn below(&mut self, n: u32) -> u32 {
            self.next() % n
        }
    }

    const PALETTE: [Rgb565; 4] = [Rgb565::RED, Rgb565::GREEN, Rgb565::BLUE, Rgb565::WHITE];

    /// Gauge-like scene: background arc, overlapping zone arcs, a filled
    /// sector, a thick needle and a filled hub, partly off-screen.
    struct GaugeScene;

    impl Scene for GaugeScene {
        fn draw<D: DrawTarget<Color = Rgb565>>(&self, t: &mut D) -> Result<(), D::Error> {
            let top_left = Point::new(-6, 4);
            Arc::new(top_left, 76, 180.0.deg(), 180.0.deg())
                .into_styled(PrimitiveStyle::with_stroke(Rgb565::WHITE, 8))
                .draw(t)?;
            for (start, sweep, color) in [
                (180.0, 70.0, Rgb565::GREEN),
                (240.0, 60.0, Rgb565::YELLOW),
                (290.0, 70.0, Rgb565::RED),
            ] {
                Arc::new(top_left + Point::new(4, 4), 68, start.deg(), sweep.deg())
                    .into_styled(PrimitiveStyle::with_stroke(color, 5))
                    .draw(t)?;
            }
            Sector::new(Point::new(30, 20), 40, 10.0.deg(), 100.0.deg())
                .into_styled(PrimitiveStyle::with_fill(Rgb565::CYAN))
                .draw(t)?;
            Sector::new(Point::new(10, 30), 30, 200.0.deg(), 120.0.deg())
                .into_styled(PrimitiveStyle::with_stroke(Rgb565::MAGENTA, 3))
                .draw(t)?;
            Line::new(Point::new(32, 42), Point::new(70, 10))
                .into_styled(PrimitiveStyle::with_stroke(Rgb565::BLUE, 3))
                .draw(t)?;
            Circle::with_center(Point::new(32, 42), 9)
                .into_styled(PrimitiveStyle::with_fill(Rgb565::RED))
                .draw(t)?;
            Ok(())
        }
    }

    #[test]
    fn gauge_arcs_match_with_fewer_writes() {
        let (direct, spans) = compare(&GaugeScene);
        assert_fewer(&direct, &spans);
        // The arcs are thick, so runs average well above one pixel.
        assert!(spans.writes() * 2 < direct.writes());
    }

    /// Random pixel runs, colours and draw calls from a fixed seed. Runs
    /// start and end off-screen, overlap and are interleaved with fills.
    struct RandomScene {
        seed: u32,
    }

    impl Scene for RandomScene {
        fn draw<D: DrawTarget<Color = Rgb565>>(&self, t: &mut D) -> Result<(), D::Error> {
            let mut rng = Lcg(self.seed);
            for _ in 0..200 {
                match rng.below(10) {
                    0 => {
                        let area = Rectangle::new(
                            Point::new(
                                rng.below(W as u32 + 8) as i32 - 4,
                                rng.below(H as u32) as i32,
                            ),
                            Size::new(rng.below(8) + 1, rng.below(4) + 1),
                        );
                        t.fill_solid(&area, PALETTE[rng.below(4) as usize])?;
                    }
                    _ => {
                        let runs = rng.below(6) + 1;
                        let mut pixels = [Pixel(Point::zero(), Rgb565::BLACK); 96];
                        let mut n = 0;
                        for _ in 0..runs {
                            let color = PALETTE[rng.below(4) as usize];
                            let y = rng.below(H as u32 + 8) as i32 - 4;
                            let x0 = rng.below(W as u32 + 16) as i32 - 8;
                            for dx in 0..(rng.below(16) + 1) as i32 {
                                pixels[n] = Pixel(Point::new(x0 + dx, y), color);
                                n += 1;
                            }
                        }
                        // Single stray pixels between runs, sometimes on
                        // top of earlier ones.
                        if rng.below(2) == 0 && n > 0 {
                            let p = pixels[rng.below(n as u32) as usize].0;
                            pixels[n] = Pixel(p, PALETTE[rng.below(4) as usize]);
                            n += 1;
                        }
                        t.draw_iter(pixels[..n].iter().copied())?;
                    }
                }
            }
            Ok(())
        }
    }

    #[test]
    fn random_streams_match_with_fewer_writes() {
        for seed in [1, 7, 42, 0xdead_beef, 12_345_678] {
            let (direct, spans) = compare(&RandomScene { seed });
            assert_fewer(&direct, &spans);
        }
    }

    /// Pixels drawn one at a time, one `draw_iter` call each, as a worst case
    /// for call boundaries: runs must continue across calls.
    struct SinglePixelCalls;

    impl Scene for SinglePixelCalls {
        fn draw<D: DrawTarget<Color = Rgb565>>(&self, t: &mut D) -> Result<(), D::Error> {
            for x in -3..(W as i32 + 3) {
                t.draw_iter([Pixel(Point::new(x, 5), Rgb565::RED)])?;
            }
            Ok(())
        }
    }

    #[test]
    fn runs_continue_across_calls_and_clip_to_bounds() {
        let (direct, spans) = compare(&SinglePixelCalls);
        assert_eq!(direct.draw_iter_pixels, W as u32 + 6);
        assert_eq!(spans.fill_solid_calls, 1);
        assert!(spans.pixels[5].iter().all(|&c| c == Rgb565::RED));
    }

    #[test]
    fn column_runs_become_one_fill() {
        let mut fb = CountingFb::new();
        let mut spans = SpanTarget::new(&mut fb);
        spans
            .draw_iter((2..10).map(|y| Pixel(Point::new(7, y), Rgb565::RED)))
            .unwrap();
        // A row run after a column run, and a pixel that would extend the
        // column but follows the row run, start new runs.
        spans
            .draw_iter([
                Pixel(Point::new(8, 9), Rgb565::RED),
                Pixel(Point::new(9, 9), Rgb565::RED),
                Pixel(Point::new(7, 10), Rgb565::RED),
            ])
            .unwrap();
        spans.finish().unwrap();
        assert_eq!(fb.fill_solid_calls, 3);
        assert!((2..=10).all(|y| fb.pixels[y][7] == Rgb565::RED));
        assert_eq!(fb.pixels[9][9], Rgb565::RED);
        assert_eq!(fb.pixels[1][7], Rgb565::BLACK);
    }

    #[test]
    fn overdraw_keeps_draw_order() {
        let mut fb = CountingFb::new();
        let mut spans = SpanTarget::new(&mut fb);
        spans
            .draw_iter([
                Pixel(Point::new(5, 5), Rgb565::RED),
                Pixel(Point::new(6, 5), Rgb565::RED),
                Pixel(Point::new(5, 5), Rgb565::BLUE),
                Pixel(Point::new(6, 5), Rgb565::RED),
                Pixel(Point::new(6, 5), Rgb565::GREEN),
            ])
            .unwrap();
        spans.finish().unwrap();
        assert_eq!(fb.pixels[5][5], Rgb565::BLUE);
        assert_eq!(fb.pixels[5][6], Rgb565::GREEN);
        assert_eq!(fb.fill_solid_calls, 4);
    }

    #[test]
    fn fills_flush_the_pending_run_first() {
        let mut fb = CountingFb::new();
        let mut spans = SpanTarget::new(&mut fb);
        spans
            .draw_iter([Pixel(Point::new(1, 1), Rgb565::RED)])
            .unwrap();
        spans
            .fill_solid(
                &Rectangle::new(Point::new(0, 0), Size::new(3, 3)),
                Rgb565::GREEN,
            )
            .unwrap();
        spans
            .draw_iter([Pixel(Point::new(2, 2), Rgb565::BLUE)])
            .unwrap();
        spans
            .fill_contiguous(
                &Rectangle::new(Point::new(2, 2), Size::new(1, 1)),
                [Rgb565::WHITE],
            )
            .unwrap();
        spans.finish().unwrap();
        assert_eq!(fb.pixels[1][1], Rgb565::GREEN);
        assert_eq!(fb.pixels[2][2], Rgb565::WHITE);
    }

    #[test]
    fn drop_writes_the_last_run() {
        let mut fb = CountingFb::new();
        {
            let mut spans = SpanTarget::new(&mut fb);
            spans
                .draw_iter([
                    Pixel(Point::new(0, 0), Rgb565::RED),
                    Pixel(Point::new(1, 0), Rgb565::RED),
                ])
                .unwrap();
        }
        assert_eq!(fb.fill_solid_calls, 1);
        assert_eq!(fb.pixels[0][1], Rgb565::RED);
    }

    #[test]
    fn empty_and_off_screen_streams_write_nothing() {
        let mut fb = CountingFb::new();
        let mut spans = SpanTarget::new(&mut fb);
        spans.draw_iter(core::iter::empty()).unwrap();
        spans
            .draw_iter([
                Pixel(Point::new(-1, 0), Rgb565::RED),
                Pixel(Point::new(W as i32, 0), Rgb565::RED),
                Pixel(Point::new(0, H as i32), Rgb565::RED),
            ])
            .unwrap();
        assert_eq!(
            spans.bounding_box(),
            Rectangle::new(Point::zero(), Size::new(W as u32, H as u32))
        );
        spans.finish().unwrap();
        assert_eq!(fb.writes(), 0);
    }
}
