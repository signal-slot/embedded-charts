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
//! rectangle and one pending run. The gauge uses it for needles too long for
//! the band mask; other needles go through a [`RowRects`].
//!
//! [`RowRects`] takes row runs of one colour in any order and writes a run
//! with the same columns on consecutive rows as one rectangle. The needle's
//! strokes, all of one colour, reach it from a bit mask.
//!
//! [`StairTarget`] turns the one-row scanlines of a filled shape, such as
//! the hub's `Circle`, into overlapping rectangles: a circle becomes one
//! rectangle per row width of its upper half.
//!
//! [`BandCache`] serves the gauge's arcs, which are many short thick `Line`s
//! drawn over each other. It keeps the pixels of a band of
//! [`BAND_ROWS`] rows as runs per row, later pixels over earlier ones, and
//! writes each run once: a run of one colour as `fill_solid`, touching runs
//! of several colours as one `fill_contiguous`, and equal runs on consecutive
//! rows as one taller rectangle, also across the edge to the next band. Its
//! state is 232 bytes.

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

/// Rectangles a [`RowRects`] keeps open.
const OPEN_RECTS: usize = 4;

/// An open rectangle of a [`RowRects`]: first column, width, first row and
/// height.
#[derive(Clone, Copy)]
struct OpenRect {
    x: i32,
    width: u32,
    y: i32,
    height: u32,
}

/// Writes same-coloured row runs as `fill_solid` rectangles, a run of the
/// same columns on the next row growing the rectangle above it.
///
/// For pixels of one colour whose drawing order does not matter: the
/// rectangles cover exactly the runs handed in, but are written in another
/// order. Runs may come in any order; one on the row below an open rectangle
/// with the same columns extends it. Up to [`OPEN_RECTS`] rectangles stay
/// open; when another is needed, the one that ends highest is written. Its
/// state is 68 bytes plus the colour.
pub(crate) struct RowRects<C> {
    open: [OpenRect; OPEN_RECTS],
    len: usize,
    color: C,
}

impl<C: Copy> RowRects<C> {
    pub(crate) const fn new(color: C) -> Self {
        Self {
            open: [OpenRect {
                x: 0,
                width: 0,
                y: 0,
                height: 0,
            }; OPEN_RECTS],
            len: 0,
            color,
        }
    }

    /// Add the `width` pixels of row `y` from column `x`.
    pub(crate) fn push<D>(
        &mut self,
        x: i32,
        width: u32,
        y: i32,
        target: &mut D,
    ) -> Result<(), D::Error>
    where
        D: DrawTarget<Color = C>,
    {
        for rect in self.open[..self.len].iter_mut() {
            if rect.x == x
                && rect.width == width
                && i64::from(rect.y) + i64::from(rect.height) == i64::from(y)
            {
                rect.height += 1;
                return Ok(());
            }
        }
        if self.len == OPEN_RECTS {
            let mut oldest = 0;
            for (i, rect) in self.open.iter().enumerate() {
                let bottom = |r: &OpenRect| i64::from(r.y) + i64::from(r.height);
                if bottom(rect) < bottom(&self.open[oldest]) {
                    oldest = i;
                }
            }
            self.write(oldest, target)?;
        }
        self.open[self.len] = OpenRect {
            x,
            width,
            y,
            height: 1,
        };
        self.len += 1;
        Ok(())
    }

    /// Write open rectangle `index` and close it.
    fn write<D>(&mut self, index: usize, target: &mut D) -> Result<(), D::Error>
    where
        D: DrawTarget<Color = C>,
    {
        let rect = self.open[index];
        self.len -= 1;
        // By hand: `copy_within` would link `memmove` for these few words.
        for i in index..self.len {
            self.open[i] = self.open[i + 1];
        }
        target.fill_solid(
            &Rectangle::new(
                Point::new(rect.x, rect.y),
                Size::new(rect.width, rect.height),
            ),
            self.color,
        )
    }

    /// Write every open rectangle.
    pub(crate) fn finish<D>(mut self, target: &mut D) -> Result<(), D::Error>
    where
        D: DrawTarget<Color = C>,
    {
        while self.len > 0 {
            self.write(self.len - 1, target)?;
        }
        Ok(())
    }
}

/// Levels a [`StairTarget`] keeps open.
const STAIR_LEVELS: usize = 4;

/// An open level of a [`StairTarget`]: first and last column and first row.
#[derive(Clone, Copy)]
struct Level {
    from: i32,
    to: i32,
    y: i32,
}

/// Draw target wrapper that turns the one-row `fill_solid` scanlines of a
/// filled shape into fewer, overlapping rectangles.
///
/// A scanline of the same colour on the row below the last one is a row of
/// the shape. Each open level is a rectangle from its first row down to the
/// last row, inside every row since its first; the widest level is the last
/// row itself. A scanline that does not contain a level closes it (writes
/// it, down to the row above); a scanline wider than the widest level opens
/// a new one. A circle, whose rows widen to the middle and narrow again,
/// becomes one rectangle per distinct row width of its upper half. Every
/// pixel written is a pixel of a scanline, and every scanline pixel is
/// written, so for one colour the final image is the same.
///
/// Any other call writes all levels first and is passed on. Up to
/// [`STAIR_LEVELS`] levels stay open; another one writes the narrowest
/// early. Call [`StairTarget::finish`] to write the rest.
pub(crate) struct StairTarget<'a, D>
where
    D: DrawTarget,
{
    target: &'a mut D,
    levels: [Level; STAIR_LEVELS],
    len: usize,
    /// Colour and row of the last scanline, while levels are open.
    last: Option<(D::Color, i32)>,
}

impl<'a, D> StairTarget<'a, D>
where
    D: DrawTarget,
{
    pub(crate) fn new(target: &'a mut D) -> Self {
        Self {
            target,
            levels: [Level {
                from: 0,
                to: 0,
                y: 0,
            }; STAIR_LEVELS],
            len: 0,
            last: None,
        }
    }

    /// Write the open level `index` down to row `bottom` and close it.
    fn close(&mut self, index: usize, bottom: i32, color: D::Color) -> Result<(), D::Error> {
        let level = self.levels[index];
        self.len -= 1;
        // By hand, as in `RowRects::write`.
        for i in index..self.len {
            self.levels[i] = self.levels[i + 1];
        }
        // Rows and columns of a level come from scanlines the target was
        // handed, so their differences fit in `u32`.
        self.target.fill_solid(
            &Rectangle::new(
                Point::new(level.from, level.y),
                Size::new(
                    (i64::from(level.to) - i64::from(level.from) + 1) as u32,
                    (i64::from(bottom) - i64::from(level.y) + 1) as u32,
                ),
            ),
            color,
        )
    }

    /// Write every open level.
    fn flush(&mut self) -> Result<(), D::Error> {
        if let Some((color, row)) = self.last.take() {
            while self.len > 0 {
                self.close(self.len - 1, row, color)?;
            }
        }
        Ok(())
    }

    /// Write the open levels and release the wrapped target.
    pub(crate) fn finish(mut self) -> Result<(), D::Error> {
        self.flush()
    }
}

impl<D> Drop for StairTarget<'_, D>
where
    D: DrawTarget,
{
    fn drop(&mut self) {
        // `finish` has written the levels already; this only covers early
        // returns.
        let _ = self.flush();
    }
}

impl<D> Dimensions for StairTarget<'_, D>
where
    D: DrawTarget,
{
    fn bounding_box(&self) -> Rectangle {
        self.target.bounding_box()
    }
}

impl<D> DrawTarget for StairTarget<'_, D>
where
    D: DrawTarget,
{
    type Color = D::Color;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        self.flush()?;
        self.target.draw_iter(pixels)
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Self::Color>,
    {
        self.flush()?;
        self.target.fill_contiguous(area, colors)
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Self::Color) -> Result<(), Self::Error> {
        let (x, y) = (area.top_left.x, area.top_left.y);
        let to = i64::from(x) + i64::from(area.size.width) - 1;
        if area.size.height != 1 || area.size.width == 0 || to > i64::from(i32::MAX) {
            self.flush()?;
            return self.target.fill_solid(area, color);
        }
        let to = to as i32;
        let follows =
            matches!(self.last, Some((c, row)) if c == color && i64::from(row) + 1 == i64::from(y));
        if !follows {
            self.flush()?;
        }
        // Close the levels this row does not contain, widest first; the
        // narrower ones are inside the wider ones.
        while self.len > 0 {
            let top = self.levels[self.len - 1];
            if top.from >= x && top.to <= to {
                break;
            }
            self.close(self.len - 1, y - 1, color)?;
        }
        let widest = self.len.checked_sub(1).map(|i| self.levels[i]);
        if widest.is_none_or(|l| l.from != x || l.to != to) {
            if self.len == STAIR_LEVELS {
                self.close(0, y - 1, color)?;
            }
            self.levels[self.len] = Level { from: x, to, y };
            self.len += 1;
        }
        self.last = Some((color, y));
        Ok(())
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
/// [`BandCache::flush_band`] and [`BandCache::finish`] write the rest.
///
/// Columns are relative to the `origin` given to `flush_band` and must be below
/// [`MAX_BAND_WIDTH`]; colour indices are mapped to colours by the `palette`
/// closure when a run is written.
pub(crate) struct BandCache {
    rows: [[u32; ROW_RUNS]; BAND_ROWS],
    /// Groups that reached the band's last row at [`BandCache::flush_band`],
    /// not yet written: their runs on that row, in the order they were
    /// taken; a group is a sequence of touching runs.
    carry: [u32; ROW_RUNS],
    /// Height of each carried group, at the index of its first run.
    carry_height: [u32; ROW_RUNS],
    /// Target position of column 0 of the carried groups' last row.
    carry_origin: Point,
}

impl BandCache {
    /// An empty cache. Not inlined: built in the caller's slot, the rows
    /// are not first assembled in a temporary of their own.
    #[inline(never)]
    pub(crate) fn new() -> Self {
        Self {
            rows: [[EMPTY; ROW_RUNS]; BAND_ROWS],
            carry: [EMPTY; ROW_RUNS],
            carry_height: [0; ROW_RUNS],
            carry_origin: Point::zero(),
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
            // By hand, as in `RowRects::write`.
            n -= end - start;
            for i in start..next.len() {
                next[i] = if i < n { next[i + end - start] } else { EMPTY };
            }
        }
        self.rows[row].copy_from_slice(&next[..ROW_RUNS]);
        Ok(())
    }

    /// Write everything and clear the cache: [`BandCache::flush_band`]
    /// and [`BandCache::finish`] in one.
    #[cfg(test)]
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
        self.flush_band(origin, palette, target)?;
        self.finish(palette, target)
    }

    /// Write the band and clear the cache, except for the runs on its last
    /// row: those are kept back and written by the next `flush_band` (as one
    /// rectangle with equal runs at the top of the next band, when that band
    /// starts on the row below) or by [`BandCache::finish`].
    ///
    /// Until then, no pixel of this band may be set again: the runs kept
    /// back are written after anything set later.
    #[inline(never)]
    pub(crate) fn flush_band<D, P>(
        &mut self,
        origin: Point,
        palette: &P,
        target: &mut D,
    ) -> Result<(), D::Error>
    where
        D: DrawTarget,
        P: Fn(u8) -> D::Color,
    {
        // Only a band that starts on the row below the groups kept back by
        // the band above, at the same column, continues them.
        let below =
            self.carry_origin.y.checked_add(1) == Some(origin.y) && self.carry_origin.x == origin.x;
        let mut kept = self.write_carried(below, palette, target)?;
        for row in 0..BAND_ROWS {
            while self.rows[row][0] != EMPTY {
                let (group, len) = self.take_group(row);
                // The same runs on the rows below make one rectangle.
                let mut height = 1;
                while row + height < BAND_ROWS && self.take_equal(row + height, &group[..len]) {
                    height += 1;
                }
                if row + height == BAND_ROWS && kept + len <= ROW_RUNS {
                    self.carry[kept..kept + len].copy_from_slice(&group[..len]);
                    self.carry_height[kept] = height as u32;
                    kept += len;
                    continue;
                }
                write_group(&group[..len], row, height as u32, origin, palette, target)?;
            }
        }
        self.carry_origin = Point::new(origin.x, origin.y.saturating_add(BAND_ROWS as i32 - 1));
        Ok(())
    }

    /// Write the runs kept back by [`BandCache::flush_band`].
    #[inline(never)]
    pub(crate) fn finish<D, P>(&mut self, palette: &P, target: &mut D) -> Result<(), D::Error>
    where
        D: DrawTarget,
        P: Fn(u8) -> D::Color,
    {
        self.write_carried(false, palette, target).map(|_| ())
    }

    /// Write the groups kept back by the last `flush_band`. With `below`,
    /// those whose runs repeat on the first rows of the cache are taken from
    /// the cache and written as one taller rectangle; those that repeat on
    /// every row of the cache are kept back again instead. Returns the
    /// number of runs kept back.
    #[inline(never)]
    fn write_carried<D, P>(
        &mut self,
        below: bool,
        palette: &P,
        target: &mut D,
    ) -> Result<usize, D::Error>
    where
        D: DrawTarget,
        P: Fn(u8) -> D::Color,
    {
        let carried = core::mem::replace(&mut self.carry, [EMPTY; ROW_RUNS]);
        let heights = self.carry_height;
        let mut kept = 0;
        let mut at = 0;
        while at < ROW_RUNS && carried[at] != EMPTY {
            let mut len = 1;
            while at + len < ROW_RUNS && touches(carried[at + len - 1], carried[at + len]) {
                len += 1;
            }
            let group = &carried[at..at + len];
            let mut rows = 0;
            while below && rows < BAND_ROWS && self.take_equal(rows, group) {
                rows += 1;
            }
            let height = heights[at] + rows as u32;
            if rows == BAND_ROWS {
                self.carry[kept..kept + len].copy_from_slice(group);
                self.carry_height[kept] = height;
                kept += len;
            } else {
                // The first row of the group on the target.
                let top = i64::from(self.carry_origin.y) - i64::from(heights[at]) + 1;
                write_group(
                    group,
                    0,
                    height,
                    Point::new(self.carry_origin.x, top as i32),
                    palette,
                    target,
                )?;
            }
            at += len;
        }
        Ok(kept)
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
    // By hand, as in `RowRects::write`.
    for i in at..ROW_RUNS {
        runs[i] = if i + count < ROW_RUNS {
            runs[i + count]
        } else {
            EMPTY
        };
    }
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
        primitives::{Arc, Circle, Line, PointsIter, Primitive, PrimitiveStyle, Rectangle, Sector},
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

    // ---- StairTarget ----

    /// Filled circles of every diameter up to 40, inside, across the edges
    /// and outside the frame, then other shapes and calls on top.
    struct CircleScene;

    impl Scene for CircleScene {
        fn draw<D: DrawTarget<Color = Rgb565>>(&self, t: &mut D) -> Result<(), D::Error> {
            for diameter in 0..=40 {
                for (x, y) in [(10, 4), (-9, -3), (50, 30), (-50, 2)] {
                    let color = PALETTE[(diameter % 4) as usize];
                    Circle::new(Point::new(x + diameter as i32 % 7, y), diameter)
                        .into_styled(PrimitiveStyle::with_fill(color))
                        .draw(t)?;
                }
            }
            // A rectangle and pixels between the circles end their levels.
            Rectangle::new(Point::new(3, 3), Size::new(9, 4))
                .into_styled(PrimitiveStyle::with_fill(Rgb565::WHITE))
                .draw(t)?;
            Circle::new(Point::new(20, 20), 13)
                .into_styled(PrimitiveStyle::with_fill(Rgb565::RED))
                .draw(t)?;
            t.draw_iter([Pixel(Point::new(25, 25), Rgb565::GREEN)])?;
            Circle::new(Point::new(20, 20), 13)
                .into_styled(PrimitiveStyle::with_fill(Rgb565::BLUE))
                .draw(t)
        }
    }

    /// Draw `scene` once directly and once through a `StairTarget`, assert
    /// identical frames, and return both buffers.
    fn stair_compare<S: Scene>(scene: &S) -> (CountingFb, CountingFb) {
        let mut direct = CountingFb::new();
        scene.draw(&mut direct).unwrap();
        let mut stairs = CountingFb::new();
        let mut wrapper = StairTarget::new(&mut stairs);
        scene.draw(&mut wrapper).unwrap();
        wrapper.finish().unwrap();
        assert!(direct.pixels == stairs.pixels, "frame buffers differ");
        (direct, stairs)
    }

    #[test]
    fn stair_circles_match_with_fewer_fills() {
        let (direct, stairs) = stair_compare(&CircleScene);
        assert!(stairs.fill_solid_calls * 2 < direct.fill_solid_calls);
        assert_eq!(stairs.draw_iter_calls, direct.draw_iter_calls);
    }

    #[test]
    fn stair_hub_is_three_rectangles() {
        // The gauge's default hub: radius 5.
        struct Hub;
        impl Scene for Hub {
            fn draw<D: DrawTarget<Color = Rgb565>>(&self, t: &mut D) -> Result<(), D::Error> {
                Circle::new(Point::new(20, 20), 10)
                    .into_styled(PrimitiveStyle::with_fill(Rgb565::WHITE))
                    .draw(t)
            }
        }
        let (direct, stairs) = stair_compare(&Hub);
        assert_eq!(direct.fill_solid_calls, 10);
        assert_eq!(stairs.fill_solid_calls, 3);
    }

    /// Random one-row scanlines, often on the row below the last, with
    /// other calls in between: more levels than the wrapper keeps, rows that
    /// neither contain nor widen the last, gaps and colour changes.
    struct RandomScanlines {
        seed: u32,
    }

    impl Scene for RandomScanlines {
        fn draw<D: DrawTarget<Color = Rgb565>>(&self, t: &mut D) -> Result<(), D::Error> {
            let mut rng = Lcg(self.seed);
            let mut y = 0;
            for _ in 0..300 {
                y = match rng.below(8) {
                    0 => rng.below(H as u32 + 8) as i32 - 4,
                    _ => y + 1,
                };
                let x = rng.below(W as u32 + 8) as i32 - 6;
                let width = rng.below(30);
                let color = PALETTE[(rng.below(9) / 8) as usize];
                let area = Rectangle::new(Point::new(x, y), Size::new(width, 1));
                match rng.below(30) {
                    0 => t.draw_iter([Pixel(Point::new(x, y), Rgb565::WHITE)])?,
                    1 => {
                        t.fill_solid(&Rectangle::new(area.top_left, Size::new(width, 2)), color)?
                    }
                    _ => t.fill_solid(&area, color)?,
                }
            }
            Ok(())
        }
    }

    #[test]
    fn stair_random_scanlines_match() {
        for seed in [2, 5, 99, 0xbeef, 31_337] {
            stair_compare(&RandomScanlines { seed });
        }
    }

    // ---- RowRects ----

    #[test]
    fn row_rects_cover_exactly_the_runs() {
        for seed in [4, 8, 15, 16, 23, 42] {
            let mut rng = Lcg(seed);
            let mut direct = CountingFb::new();
            let mut merged = CountingFb::new();
            let mut rects = RowRects::new(Rgb565::GREEN);
            let mut pushed = 0;
            // Thick-line-like rows, sometimes the same as the row above,
            // sometimes several runs on a row, and runs out of order.
            let mut x = 5i32;
            for y in 0..H as i32 {
                if rng.below(3) == 0 {
                    x += 1;
                }
                for k in 0..(rng.below(3) + 1) as i32 {
                    let width = 2 + k as u32 % 2;
                    let (run_x, run_y) = if rng.below(10) == 0 {
                        (rng.below(W as u32 - 4) as i32, rng.below(H as u32) as i32)
                    } else {
                        (x + 12 * k, y)
                    };
                    direct
                        .fill_solid(
                            &Rectangle::new(Point::new(run_x, run_y), Size::new(width, 1)),
                            Rgb565::GREEN,
                        )
                        .unwrap();
                    rects.push(run_x, width, run_y, &mut merged).unwrap();
                    pushed += 1;
                }
            }
            rects.finish(&mut merged).unwrap();
            assert!(direct.pixels == merged.pixels, "frame buffers differ");
            assert!(
                merged.fill_solid_calls < pushed,
                "{} of {pushed}",
                merged.fill_solid_calls
            );
        }
    }

    #[test]
    fn row_rects_merge_equal_rows() {
        let mut fb = CountingFb::new();
        let mut rects = RowRects::new(Rgb565::RED);
        for y in 3..9 {
            rects.push(2, 4, y, &mut fb).unwrap();
            rects.push(20, 1, y, &mut fb).unwrap();
        }
        rects.push(2, 4, 10, &mut fb).unwrap();
        rects.finish(&mut fb).unwrap();
        assert_eq!(fb.fill_solid_calls, 3);
        assert!((3..9).all(|y| fb.pixels[y][2..6] == [Rgb565::RED; 4]));
        assert_eq!(fb.pixels[9][2], Rgb565::BLACK);
        assert_eq!(fb.pixels[10][5], Rgb565::RED);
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

    /// Paint `runs` (absolute row, first column, last column, colour index),
    /// sorted by row, directly and through a `BandCache` band by band with
    /// `flush_band`, the first band's top at row `first`; assert equal frames
    /// and return the cache's frame.
    fn bands_compare(runs: &[(i32, u32, u32, u8)], first: i32, x: i32) -> CountingFb {
        let mut direct = CountingFb::new();
        let mut cached = CountingFb::new();
        let mut cache = BandCache::new();
        let mut top = first;
        for &(y, from, to, index) in runs {
            let area = Rectangle::new(Point::new(x + from as i32, y), Size::new(to - from + 1, 1));
            direct.fill_solid(&area, palette(index)).unwrap();
            while y >= top + BAND_ROWS as i32 {
                cache
                    .flush_band(Point::new(x, top), &palette, &mut cached)
                    .unwrap();
                top += BAND_ROWS as i32;
            }
            cache
                .set(
                    (y - top) as usize,
                    (from, to),
                    index,
                    Point::new(x, top),
                    &palette,
                    &mut cached,
                )
                .unwrap();
        }
        cache
            .flush_band(Point::new(x, top), &palette, &mut cached)
            .unwrap();
        cache.finish(&palette, &mut cached).unwrap();
        assert!(
            cache.rows.iter().flatten().all(|&run| run == EMPTY)
                && cache.carry.iter().all(|&run| run == EMPTY),
            "finish leaves the cache empty"
        );
        assert!(direct.pixels == cached.pixels, "frame buffers differ");
        assert_eq!(cached.draw_iter_pixels, 0);
        cached
    }

    #[test]
    fn band_equal_rows_grow_across_band_edges() {
        // One run on rows 2..=40 of four bands, a two-colour group on rows
        // 4..=15 across the first edge, and a one-row run.
        let mut runs = [(0, 0, 0, 0); 39 + 2 * 12 + 1];
        let mut n = 0;
        for y in 2..=40 {
            runs[n] = (y, 0, 5, 0);
            n += 1;
            if (4..=15).contains(&y) {
                runs[n] = (y, 20, 24, 1);
                runs[n + 1] = (y, 25, 26, 2);
                n += 2;
            }
            if y == 23 {
                runs[n] = (y, 40, 44, 3);
                n += 1;
            }
        }
        let fb = bands_compare(&runs[..n], -4, 3);
        assert_eq!(fb.fill_solid_calls, 2);
        assert_eq!(fb.fill_contiguous_calls, 1);
        // The same rows from a band top that is not on the row below write
        // the kept-back runs as they are.
        let mut cached = CountingFb::new();
        let mut cache = BandCache::new();
        for row in 0..BAND_ROWS {
            cache
                .set(row, (1, 3), 0, Point::new(0, 0), &palette, &mut cached)
                .unwrap();
        }
        cache
            .flush_band(Point::new(0, 0), &palette, &mut cached)
            .unwrap();
        assert_eq!(cached.fill_solid_calls, 0, "the band reaches its last row");
        cache
            .set(0, (1, 3), 0, Point::new(0, 30), &palette, &mut cached)
            .unwrap();
        cache
            .flush(Point::new(0, 30), &palette, &mut cached)
            .unwrap();
        assert_eq!(cached.fill_solid_calls, 2);
        assert!((0..BAND_ROWS).all(|y| cached.pixels[y][1..=3] == [Rgb565::RED; 3]));
        assert_eq!(cached.pixels[30][2], Rgb565::RED);
        assert_eq!(cached.pixels[BAND_ROWS][2], Rgb565::BLACK);
    }

    #[test]
    fn band_random_runs_across_bands_match_direct_painting() {
        for seed in [3, 9, 77, 0xfeed_f00d] {
            let mut rng = Lcg(seed);
            let mut runs = [(0i32, 0u32, 0u32, 0u8); 300];
            for (i, run) in runs.iter_mut().enumerate() {
                // Rows in order, often the same runs as the row above.
                let y = (i / 7) as i32;
                let from = rng.below(4) * 8;
                *run = (y, from, from + rng.below(2) * 3 + 2, rng.below(2) as u8);
            }
            bands_compare(&runs, -5, 1);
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
