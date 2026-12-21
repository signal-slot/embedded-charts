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
//!
//! [`BandCache`] serves the gauge's arcs, which are many short thick `Line`s
//! drawn over each other. It keeps the pixels of a band of
//! [`BAND_ROWS`] rows as runs per row, later pixels over earlier ones, and
//! writes each run once: a run of one colour as `fill_solid`, touching runs
//! of several colours as one `fill_contiguous`, and equal runs on consecutive
//! rows as one taller rectangle. Its state is 192 bytes.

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

/// Rows of one [`BandCache`] band.
pub(crate) const BAND_ROWS: usize = 12;

/// Runs a [`BandCache`] row holds before it is written out early.
const ROW_RUNS: usize = 4;

/// Widest band a [`BandCache`] can hold, in pixels (13 bits).
pub(crate) const MAX_BAND_WIDTH: u32 = 1 << 13;

/// Most colour indices a [`BandCache`] tells apart.
#[cfg(test)]
const MAX_BAND_COLORS: u8 = 63;

/// An unused run slot. Sorts after every run.
const EMPTY: u32 = u32::MAX;

/// A run: first column (13 bits), length minus one (13 bits) and colour
/// index (6 bits), most significant first, so that runs sort by column.
#[inline]
fn pack(first: u32, last: u32, color: u8) -> u32 {
    (first << 19) | ((last - first) << 6) | color as u32
}

#[inline]
fn first(run: u32) -> u32 {
    run >> 19
}

#[inline]
fn last(run: u32) -> u32 {
    first(run) + ((run >> 6) & 0x1fff)
}

#[inline]
fn color(run: u32) -> u8 {
    (run & 0x3f) as u8
}

/// Whether `b` starts in the column after `a` ends.
#[inline]
fn touches(a: u32, b: u32) -> bool {
    a != EMPTY && b != EMPTY && last(a) + 1 == first(b)
}

/// Write-combining cache for one band of [`BAND_ROWS`] rows.
///
/// [`BandCache::set`] records a pixel by row, column and colour index; a
/// later pixel replaces an earlier one at the same place. Each row holds up
/// to [`ROW_RUNS`] runs; when a row would need more, some of its runs are
/// written to the target early, which keeps the drawing order: what is
/// written early is older than everything that reaches the cache later.
/// [`BandCache::flush`] writes the rest.
///
/// Columns are relative to the `origin` given to `flush` and must be below
/// [`MAX_BAND_WIDTH`]; colour indices are mapped to colours by the `palette`
/// closure when a run is written.
pub(crate) struct BandCache {
    rows: [[u32; ROW_RUNS]; BAND_ROWS],
}

impl BandCache {
    pub(crate) const fn new() -> Self {
        Self {
            rows: [[EMPTY; ROW_RUNS]; BAND_ROWS],
        }
    }

    /// Record the pixels `from..=to` of `row` with colour index `index`.
    ///
    /// `origin` is the target position of column 0, row 0.
    #[inline(never)]
    pub(crate) fn set<D, P>(
        &mut self,
        row: usize,
        (from, to): (u32, u32),
        index: u8,
        origin: Point,
        palette: &P,
        target: &mut D,
    ) -> Result<(), D::Error>
    where
        D: DrawTarget,
        P: Fn(u8) -> D::Color,
    {
        let runs = self.rows[row];
        // The row with the pixels put in: what is left of the runs before
        // them, the pixels, what is right of them. At most two runs more: a
        // run around the pixels becomes two.
        let mut next = [EMPTY; ROW_RUNS + 2];
        let mut n = 0;
        let mut push = |run: u32| {
            if n > 0 && color(next[n - 1]) == color(run) && touches(next[n - 1], run) {
                next[n - 1] = pack(first(next[n - 1]), last(run), color(run));
            } else {
                next[n] = run;
                n += 1;
            }
        };
        for &run in runs.iter() {
            if run != EMPTY && first(run) < from {
                push(pack(first(run), last(run).min(from - 1), color(run)));
            }
        }
        push(pack(from, to, index));
        for &run in runs.iter() {
            if run != EMPTY && last(run) > to {
                push(pack(first(run).max(to + 1), last(run), color(run)));
            }
        }

        // Too many runs: write some out. Whatever is in the cache is newer
        // than everything on the target, so any of it may go first. Runs
        // that touch go together, and those far from the new pixels first:
        // they are the least likely to change again.
        while n > ROW_RUNS {
            let mut head = 1;
            while head < n && touches(next[head - 1], next[head]) {
                head += 1;
            }
            let mut tail = n - 1;
            while tail > 0 && touches(next[tail - 1], next[tail]) {
                tail -= 1;
            }
            let before = from.saturating_sub(last(next[head - 1]));
            let after = first(next[tail]).saturating_sub(to);
            let (start, end) = if tail < head || before >= after {
                (0, head)
            } else {
                (tail, n)
            };
            write_group(&next[start..end], row, 1, origin, palette, target)?;
            next.copy_within(end.., start);
            n -= end - start;
            next[n..].fill(EMPTY);
        }
        self.rows[row].copy_from_slice(&next[..ROW_RUNS]);
        Ok(())
    }

    /// Write everything and clear the cache.
    #[inline(never)]
    pub(crate) fn flush<D, P>(
        &mut self,
        origin: Point,
        palette: &P,
        target: &mut D,
    ) -> Result<(), D::Error>
    where
        D: DrawTarget,
        P: Fn(u8) -> D::Color,
    {
        for row in 0..BAND_ROWS {
            while self.rows[row][0] != EMPTY {
                let (group, len) = self.take_group(row);
                // The same runs on the rows below make one rectangle.
                let mut height = 1;
                while row + height < BAND_ROWS && self.take_equal(row + height, &group[..len]) {
                    height += 1;
                }
                write_group(&group[..len], row, height as u32, origin, palette, target)?;
            }
        }
        Ok(())
    }

    /// Remove and return the first runs of `row` that touch each other.
    fn take_group(&mut self, row: usize) -> ([u32; ROW_RUNS], usize) {
        let runs = &mut self.rows[row];
        let mut len = 1;
        while len < ROW_RUNS && touches(runs[len - 1], runs[len]) {
            len += 1;
        }
        let mut group = [EMPTY; ROW_RUNS];
        group[..len].copy_from_slice(&runs[..len]);
        remove(runs, 0, len);
        (group, len)
    }

    /// Remove `group` from `row` if the row has exactly these runs and no
    /// other run touches them.
    fn take_equal(&mut self, row: usize, group: &[u32]) -> bool {
        let runs = &mut self.rows[row];
        let Some(at) = runs.iter().position(|&run| run == group[0]) else {
            return false;
        };
        let end = at + group.len();
        if end > ROW_RUNS || runs[at..end] != *group {
            return false;
        }
        if (at > 0 && touches(runs[at - 1], runs[at]))
            || (end < ROW_RUNS && touches(runs[end - 1], runs[end]))
        {
            return false;
        }
        remove(runs, at, group.len());
        true
    }
}

/// Remove `count` runs at `at`, moving the later ones down.
fn remove(runs: &mut [u32; ROW_RUNS], at: usize, count: usize) {
    runs.copy_within(at + count.., at);
    runs[ROW_RUNS - count..].fill(EMPTY);
}

/// Write touching runs, `height` rows tall, as one call.
fn write_group<D, P>(
    group: &[u32],
    row: usize,
    height: u32,
    origin: Point,
    palette: &P,
    target: &mut D,
) -> Result<(), D::Error>
where
    D: DrawTarget,
    P: Fn(u8) -> D::Color,
{
    let start = first(group[0]);
    let end = last(group[group.len() - 1]);
    let area = Rectangle::new(
        Point::new(origin.x + start as i32, origin.y + row as i32),
        Size::new(end - start + 1, height),
    );
    if group.len() == 1 {
        return target.fill_solid(&area, palette(color(group[0])));
    }
    target.fill_contiguous(
        &area,
        (0..height).flat_map(|_| {
            group.iter().flat_map(|&run| {
                core::iter::repeat_n(palette(color(run)), (last(run) - first(run) + 1) as usize)
            })
        }),
    )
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
        fill_contiguous_calls: u32,
    }

    impl CountingFb {
        fn new() -> Self {
            Self {
                pixels: [[Rgb565::BLACK; W]; H],
                draw_iter_calls: 0,
                draw_iter_pixels: 0,
                fill_solid_calls: 0,
                fill_contiguous_calls: 0,
            }
        }

        /// Single-pixel writes plus fill calls: what each costs a display bus.
        fn writes(&self) -> u32 {
            self.draw_iter_pixels + self.fill_solid_calls + self.fill_contiguous_calls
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

        fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = Self::Color>,
        {
            self.fill_contiguous_calls += 1;
            let mut colors = colors.into_iter();
            for p in area.points() {
                // The cache hands over exactly one colour per pixel.
                self.set(p, colors.next().expect("a colour for every pixel"));
            }
            assert!(colors.next().is_none(), "more colours than pixels");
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

    // ---- BandCache ----

    fn palette(index: u8) -> Rgb565 {
        PALETTE[index as usize]
    }

    /// Paint `runs` (row, first column, last column, colour index) into a
    /// frame directly and through a `BandCache` at `origin`, flushing the
    /// cache where `flush_after` says so; assert the frames are equal and
    /// return the cache's frame.
    fn band_compare(
        runs: &[(usize, u32, u32, u8)],
        origin: Point,
        flush_after: impl Fn(usize) -> bool,
    ) -> CountingFb {
        let mut direct = CountingFb::new();
        let mut cached = CountingFb::new();
        let mut cache = BandCache::new();
        for (i, &(row, from, to, index)) in runs.iter().enumerate() {
            let area = Rectangle::new(
                origin + Point::new(from as i32, row as i32),
                Size::new(to - from + 1, 1),
            );
            direct.fill_solid(&area, palette(index)).unwrap();
            cache
                .set(row, (from, to), index, origin, &palette, &mut cached)
                .unwrap();
            if flush_after(i) {
                cache.flush(origin, &palette, &mut cached).unwrap();
            }
        }
        cache.flush(origin, &palette, &mut cached).unwrap();
        assert!(
            cache.rows.iter().flatten().all(|&run| run == EMPTY),
            "flush leaves the cache empty"
        );
        assert!(direct.pixels == cached.pixels, "frame buffers differ");
        assert_eq!(cached.draw_iter_pixels, 0);
        cached
    }

    #[test]
    fn band_run_packing_round_trips() {
        for (from, to, index) in [
            (0, 0, 0),
            (0, MAX_BAND_WIDTH - 1, MAX_BAND_COLORS - 1),
            (MAX_BAND_WIDTH - 1, MAX_BAND_WIDTH - 1, 8),
            (17, 4000, 3),
        ] {
            let run = pack(from, to, index);
            assert_ne!(run, EMPTY);
            assert_eq!((first(run), last(run), color(run)), (from, to, index));
        }
        // Runs sort by their first column, and an empty slot after all.
        assert!(pack(3, 900, 5) < pack(4, 4, 0));
        assert!(pack(MAX_BAND_WIDTH - 1, MAX_BAND_WIDTH - 1, 8) < EMPTY);
    }

    #[test]
    fn band_equal_rows_become_one_rectangle() {
        // The same run on five rows, then a different one.
        let mut runs = [(0, 10, 19, 0); 6];
        for (row, run) in runs.iter_mut().enumerate() {
            run.0 = row;
        }
        runs[5] = (5, 11, 19, 0);
        let fb = band_compare(&runs, Point::new(3, 4), |_| false);
        assert_eq!(fb.fill_solid_calls, 2);
        assert_eq!(fb.fill_contiguous_calls, 0);
    }

    #[test]
    fn band_touching_colours_are_one_fill_contiguous() {
        // Three colours side by side on two rows, and one run apart.
        let runs = [
            (2, 4, 9, 0),
            (2, 10, 15, 1),
            (2, 16, 20, 2),
            (3, 4, 9, 0),
            (3, 10, 15, 1),
            (3, 16, 20, 2),
            (3, 30, 33, 2),
        ];
        let fb = band_compare(&runs, Point::new(0, 0), |_| false);
        assert_eq!(fb.fill_contiguous_calls, 1);
        assert_eq!(fb.fill_solid_calls, 1);
    }

    #[test]
    fn band_later_pixels_replace_earlier_ones() {
        let runs = [
            (0, 0, 30, 0),
            // Inside: splits the run.
            (0, 10, 12, 1),
            // Over the left end, over a boundary, and the same colour again.
            (0, 0, 3, 2),
            (0, 11, 20, 3),
            (0, 15, 16, 3),
            // Everything.
            (1, 5, 9, 0),
            (1, 20, 25, 1),
            (1, 0, 40, 2),
            // Joins two runs of its colour.
            (2, 0, 4, 1),
            (2, 6, 9, 1),
            (2, 5, 5, 1),
        ];
        let fb = band_compare(&runs, Point::new(7, 9), |_| false);
        // Rows 1 and 2 end as one run each. Row 0 needs five runs, one more
        // than a row holds: they are written early, and the pixels that
        // follow once more.
        assert_eq!(fb.fill_solid_calls + fb.fill_contiguous_calls, 4);
    }

    #[test]
    fn band_full_rows_write_runs_early_in_order() {
        // More runs than a row holds, then pixels over all of them.
        let mut runs = [(4, 0, 0, 0); 14];
        for (i, run) in runs.iter_mut().take(12).enumerate() {
            *run = (4, 4 * i as u32, 4 * i as u32 + 1, (i % 4) as u8);
        }
        runs[12] = (4, 0, 50, 3);
        runs[13] = (4, 20, 21, 0);
        band_compare(&runs, Point::new(1, 1), |_| false);
    }

    #[test]
    fn band_random_runs_match_direct_painting() {
        for seed in [1, 7, 42, 0xdead_beef, 12_345_678] {
            let mut rng = Lcg(seed);
            let mut runs = [(0usize, 0u32, 0u32, 0u8); 400];
            for run in runs.iter_mut() {
                let from = rng.below(50);
                let len = match rng.below(3) {
                    0 => 1,
                    1 => rng.below(4) + 1,
                    _ => rng.below(30) + 1,
                };
                *run = (
                    rng.below(BAND_ROWS as u32) as usize,
                    from,
                    (from + len - 1).min(55),
                    rng.below(4) as u8,
                );
            }
            band_compare(&runs, Point::new(4, 20), |_| false);
            // The same with flushes in between, as between two bands.
            band_compare(&runs, Point::new(4, 20), |i| i % 37 == 36);
        }
    }

    #[test]
    fn band_disjoint_pixels_are_written_once() {
        // Thick-line-like rows that shift by a column per row: no run is
        // written twice when no row overflows.
        let mut runs = [(0usize, 0u32, 0u32, 0u8); 2 * BAND_ROWS];
        for row in 0..BAND_ROWS {
            runs[2 * row] = (row, row as u32, row as u32 + 7, 0);
            runs[2 * row + 1] = (row, row as u32 + 2, row as u32 + 5, 1);
        }
        let fb = band_compare(&runs, Point::new(0, 0), |_| false);
        // One group of three touching runs per row.
        assert_eq!(fb.fill_contiguous_calls, BAND_ROWS as u32);
        assert_eq!(fb.fill_solid_calls, 0);
    }
}
