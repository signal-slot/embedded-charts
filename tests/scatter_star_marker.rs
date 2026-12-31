//! `PointShape::Star` is a real five-pointed star, drawn as horizontal spans.
//!
//! The checks go through `ScatterChart::draw` with a single point. Only pixel
//! positions relative to the marker are looked at, so they hold for every math
//! backend, with and without the `anti-aliasing` feature. Run with
//! `--nocapture` to print enlarged dumps and the draw-call counts.
//!
//! Build with one backend, e.g.
//! `cargo test --no-default-features --features "basic-charts,scatter,integer-math" --test scatter_star_marker`.

#![cfg(feature = "scatter")]

use embedded_charts::{
    chart::{traits::Chart, BorderStyle, PointShape, PointStyle, ScatterChart},
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const FILL: Rgb565 = Rgb565::RED;
const BORDER: Rgb565 = Rgb565::BLUE;

/// Smallest size drawn from the star outline; smaller ones use the fallback.
const MIN_STAR: u32 = 5;
/// The fill colour shows from `size >= FILL_FACTOR * border width`.
const FILL_FACTOR: u32 = 5;

/// Frame buffer that counts draw calls. Pixels outside it are recorded, too.
struct Canvas {
    size: u32,
    px: Vec<Option<Rgb565>>,
    fill_solid: usize,
    fill_contiguous: usize,
    draw_iter: usize,
    /// Pixels sent, overdraw included.
    written: usize,
    outside: usize,
    /// The `fill_solid` calls in order.
    solids: Vec<(Rectangle, Rgb565)>,
}

impl Canvas {
    fn new(size: u32) -> Self {
        Self {
            size,
            px: vec![None; (size * size) as usize],
            fill_solid: 0,
            fill_contiguous: 0,
            draw_iter: 0,
            written: 0,
            outside: 0,
            solids: Vec::new(),
        }
    }

    fn put(&mut self, p: Point, c: Rgb565) {
        self.written += 1;
        let n = self.size as i32;
        if p.x >= 0 && p.y >= 0 && p.x < n && p.y < n {
            self.px[(p.y * n + p.x) as usize] = Some(c);
        } else {
            self.outside += 1;
        }
    }
}

impl OriginDimensions for Canvas {
    fn size(&self) -> Size {
        Size::new(self.size, self.size)
    }
}

impl DrawTarget for Canvas {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.draw_iter += 1;
        for Pixel(p, c) in pixels {
            self.put(p, c);
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        self.fill_contiguous += 1;
        for (p, c) in area.points().zip(colors) {
            self.put(p, c);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.fill_solid += 1;
        self.solids.push((*area, color));
        for p in area.points() {
            self.put(p, color);
        }
        Ok(())
    }
}

/// Draws one marker with its point at the middle of `viewport`.
fn draw(shape: PointShape, size: u32, border: Option<u32>, viewport: Rectangle, c: &mut Canvas) {
    draw_with(shape, size, border, false, viewport, c);
}

/// [`draw`], optionally with the style's `anti_alias` set. Without the
/// `anti-aliasing` feature there is no such field and `anti_alias` is ignored.
fn draw_with(
    shape: PointShape,
    size: u32,
    border: Option<u32>,
    anti_alias: bool,
    viewport: Rectangle,
    c: &mut Canvas,
) {
    let mut series: StaticDataSeries<Point2D, 256> = StaticDataSeries::new();
    series.push(Point2D::new(1.0, 1.0)).unwrap();
    let mut chart: ScatterChart<Rgb565> = ScatterChart::new();
    let mut style = chart.style().clone();
    style.point_style = PointStyle {
        shape,
        size,
        color: FILL,
        border: border.map(|width| BorderStyle {
            color: BORDER,
            width,
        }),
        opacity: 1.0,
    };
    #[cfg(feature = "anti-aliasing")]
    if anti_alias {
        style.anti_alias = Some(embedded_charts::render::aa::AntiAlias::over(Rgb565::BLACK));
    }
    #[cfg(not(feature = "anti-aliasing"))]
    let _ = anti_alias;
    chart.set_style(style);
    chart.draw(&series, chart.config(), viewport, c).unwrap();
}

/// A marker cut out of the canvas: rows of the `size` x `size` box.
struct Marker {
    rows: Vec<Vec<Option<Rgb565>>>,
    canvas: Canvas,
}

impl Marker {
    fn set(&self, x: usize, y: usize) -> bool {
        self.rows[y][x].is_some()
    }
    /// Runs of set pixels in row `y`, as (first, last).
    fn runs(&self, y: usize) -> Vec<(usize, usize)> {
        let mut runs: Vec<(usize, usize)> = Vec::new();
        for x in (0..self.rows.len()).filter(|&x| self.set(x, y)) {
            match runs.last_mut() {
                Some(r) if r.1 + 1 == x => r.1 = x,
                _ => runs.push((x, x)),
            }
        }
        runs
    }
    fn count(&self, color: Rgb565) -> usize {
        self.rows
            .iter()
            .flatten()
            .flatten()
            .filter(|&&c| c == color)
            .count()
    }
    fn mask(&self) -> Vec<bool> {
        self.rows.iter().flatten().map(|c| c.is_some()).collect()
    }
    fn transactions(&self) -> usize {
        self.canvas.fill_solid + self.canvas.fill_contiguous + self.canvas.draw_iter
    }
    fn dump(&self) -> String {
        let mut s = String::new();
        for row in &self.rows {
            for c in row {
                s.push_str(match c {
                    None => " .",
                    Some(c) if *c == BORDER => " o",
                    Some(_) => " #",
                });
            }
            s.push('\n');
        }
        s
    }
}

/// The pixel the chart puts its only point on, for a canvas of `n` pixels.
fn marker_center(n: u32) -> Point {
    let mut c = Canvas::new(n);
    let area = c.bounding_box();
    draw(PointShape::Square, 1, None, area, &mut c);
    assert_eq!(c.written, 1);
    let i = c.px.iter().position(|p| p.is_some()).unwrap() as i32;
    Point::new(i % n as i32, i / n as i32)
}

/// Draws a marker and checks that no pixel leaves its size box.
fn marker_on(n: u32, at: Point, shape: PointShape, size: u32, border: Option<u32>) -> Marker {
    let mut c = Canvas::new(n);
    let area = c.bounding_box();
    draw(shape, size, border, area, &mut c);
    let origin = at - Point::new_equal(size as i32 / 2);
    let get = |x: i32, y: i32| c.px[(y * n as i32 + x) as usize];
    let s = size as i32;
    let rows: Vec<Vec<_>> = (0..s)
        .map(|y| (0..s).map(|x| get(origin.x + x, origin.y + y)).collect())
        .collect();
    if shape == PointShape::Star {
        let in_box = rows.iter().flatten().flatten().count();
        let all = c.px.iter().flatten().count();
        assert_eq!(
            c.outside, 0,
            "size {size} border {border:?}: off the canvas"
        );
        assert_eq!(
            in_box, all,
            "size {size} border {border:?}: outside the box"
        );
    }
    Marker { rows, canvas: c }
}

fn marker(shape: PointShape, size: u32, border: Option<u32>) -> Marker {
    // Room for a wrong shape to stick out of its box.
    let n = size + 64;
    marker_on(n, marker_center(n), shape, size, border)
}

fn sizes() -> impl Iterator<Item = u32> {
    (0..=72).chain([99, 128, 255, 256, 511, 512])
}

#[test]
fn star_differs_from_the_other_filled_shapes() {
    for size in (3..=40).chain([64, 128]) {
        let star = marker(PointShape::Star, size, None).mask();
        for other in [PointShape::Circle, PointShape::Square, PointShape::Diamond] {
            let other_mask = marker(other, size, None).mask();
            assert_ne!(star, other_mask, "size {size}: star looks like {other:?}");
        }
    }
}

#[test]
fn star_stays_in_its_box_and_is_symmetric() {
    for size in sizes() {
        for border in [None, Some(0), Some(1), Some(2), Some(7), Some(u32::MAX)] {
            let m = marker(PointShape::Star, size, border);
            for (y, row) in m.rows.iter().enumerate() {
                let mirrored: Vec<_> = row.iter().rev().copied().collect();
                assert_eq!(*row, mirrored, "size {size} border {border:?} row {y}");
            }
            assert_eq!(m.mask().iter().any(|&p| p), size > 0, "size {size}");
        }
    }
}

#[test]
fn star_sizes_are_capped() {
    let n = 600;
    let at = marker_center(n);
    let capped = marker_on(n, at, PointShape::Star, 512, Some(3));
    let mut huge = Canvas::new(n);
    let area = huge.bounding_box();
    draw(PointShape::Star, u32::MAX, Some(3), area, &mut huge);
    assert!(capped.canvas.px == huge.px);
}

#[test]
fn star_has_five_tips() {
    for size in sizes().filter(|&s| s >= MIN_STAR) {
        let m = marker(PointShape::Star, size, None);
        let n = size as usize;
        let mid = (n - 1) / 2;

        // Tip 1: one narrow run in the middle of the top row.
        let top = m.runs(0);
        assert_eq!(top, [(mid, n - 1 - mid)], "size {size}: top row");

        // Tips 2 and 3: the widest row spans the box, in the upper half.
        let widths: Vec<usize> = (0..n)
            .map(|y| m.runs(y).iter().map(|r| r.1 - r.0 + 1).sum())
            .collect();
        let widest = widths.iter().position(|&w| w == n);
        let arms = widest.unwrap_or_else(|| panic!("size {size}: no full row"));
        assert!(arms > 0 && arms <= mid, "size {size}: arms in row {arms}");

        // Between tip 1 and the arms the star only gets wider.
        for y in 1..=arms {
            let (above, here) = (widths[y - 1], widths[y]);
            assert!(above <= here, "size {size}: row {y} narrows: {widths:?}");
        }
        // And it stays narrow down to the arms. The top edge of the arms
        // slopes by 62 / 2048 of the size (`STAR_VERTICES`), so the rows right
        // above the first full one are almost as wide as it on a large star
        // (488 of 512 pixels). Skip that edge, `ceil(size / 32)` rows: the row
        // above it is at most half the size. Measured for every size from 5 to
        // 512, the largest share is a third (size 6). Skipping one row less
        // gives up to 9 / 10, so the half would not hold.
        let neck = arms - 1 - n.div_ceil(32);
        assert!(
            2 * widths[neck] <= n,
            "size {size}: row {neck} above the arms is {} wide",
            widths[neck]
        );

        // Tips 4 and 5: two separate legs in the bottom row, not in the
        // corners, with an empty middle.
        let feet = m.runs(n - 1);
        assert_eq!(feet.len(), 2, "size {size}: bottom row {feet:?}");
        assert!(feet[0].0 > 0 && feet[0].1 < mid, "size {size}: {feet:?}");

        // One run above the crotch, two below, no gaps between rows.
        let runs: Vec<usize> = (0..n).map(|y| m.runs(y).len()).collect();
        let crotch = runs.iter().position(|&r| r == 2).unwrap();
        assert!(crotch > n / 2, "size {size}: crotch in row {crotch}");
        assert!(runs[..crotch].iter().all(|&r| r == 1), "size {size}");
        assert!(runs[crotch..].iter().all(|&r| r == 2), "size {size}");

        // The waist below the arms is much narrower than the arms.
        let waist = widths[arms..crotch].iter().min().unwrap();
        assert!(3 * waist <= 2 * n, "size {size}: waist {waist}");
    }
}

#[test]
fn tiny_star_fallback_is_pinned() {
    let want = [
        (1, " #\n"),
        (2, " # #\n # #\n"),
        (3, " . # .\n # # #\n # . #\n"),
        (4, " . # # .\n # # # #\n . # # .\n # . . #\n"),
    ];
    for (size, dump) in want {
        assert_eq!(marker(PointShape::Star, size, None).dump(), dump);
        // No room for the fill: all border colour.
        let bordered = marker(PointShape::Star, size, Some(1)).dump();
        assert_eq!(bordered, dump.replace('#', "o"));
    }
}

#[test]
fn star_is_drawn_as_solid_spans() {
    for size in sizes() {
        let plain_calls = marker(PointShape::Star, size, None).canvas.fill_solid;
        for border in [None, Some(1), Some(2), Some(7), Some(u32::MAX)] {
            let m = marker(PointShape::Star, size, border);
            // A border too wide to leave room for the fill costs no more than
            // the plain star: the same spans, once, in the border colour.
            // Measured: at most one call per row for sizes up to 5, and 1.71
            // per row above that (186 calls at size 109, where the two legs
            // are two calls); with fill and border, 1.70 (830 at size 489).
            if border.is_some_and(|w| size < w.saturating_mul(FILL_FACTOR)) {
                let got = m.canvas.fill_solid;
                assert_eq!(got, plain_calls, "size {size} {border:?}");
            }
            assert_eq!(m.canvas.draw_iter, 0, "size {size}");
            assert_eq!(m.canvas.fill_contiguous, 0, "size {size}");
            // Merged rows: at most one call per row (one more for the tiny
            // fallback), and as much again for the fill inside a border.
            let layers = if border.is_some() { 2 } else { 1 };
            let max = if size == 0 { 0 } else { layers * (size + 1) };
            let got = m.canvas.fill_solid;
            assert!(got <= max as usize, "size {size} {border:?}: {got} > {max}");
        }
    }
}

#[test]
fn star_border_follows_the_outline() {
    for size in sizes() {
        let plain = marker(PointShape::Star, size, None);
        // Width 0 changes nothing.
        let zero = marker(PointShape::Star, size, Some(0));
        assert!(zero.rows == plain.rows, "size {size}: border of width 0");
        assert_eq!(zero.canvas.fill_solid, plain.canvas.fill_solid);

        for width in [1, 2, 3, 5, 20, 512, u32::MAX] {
            let m = marker(PointShape::Star, size, Some(width));
            // Same outline as without a border.
            assert_eq!(m.mask(), plain.mask(), "size {size} width {width}");
            if size == 0 {
                continue;
            }
            assert!(m.count(BORDER) > 0, "size {size} width {width}");
            let shows_fill = size >= width.saturating_mul(FILL_FACTOR);
            assert_eq!(m.count(FILL) > 0, shows_fill, "size {size} width {width}");
            // The border is closed: no fill pixel touches the background.
            let n = size as usize;
            for y in 0..n {
                for x in (0..n).filter(|&x| m.rows[y][x] == Some(FILL)) {
                    let inner = x > 0 && y > 0 && x + 1 < n && y + 1 < n;
                    assert!(
                        inner
                            && m.set(x - 1, y)
                            && m.set(x + 1, y)
                            && m.set(x, y - 1)
                            && m.set(x, y + 1),
                        "size {size} width {width}: open border at ({x}, {y})"
                    );
                }
            }
        }
    }
}

#[test]
fn star_partly_off_the_target_does_not_panic() {
    // The same 60 x 60 viewport, moved so that the marker is cut by every
    // side of the 60 x 60 target.
    let n = 60;
    for (dx, dy) in [(-30, 0), (30, 0), (0, -30), (0, 30), (-30, -30), (30, 30)] {
        for size in [5, 11, 24, 512] {
            for border in [None, Some(1), Some(u32::MAX)] {
                let mut c = Canvas::new(n);
                let viewport = Rectangle::new(Point::new(dx, dy), Size::new(n, n));
                draw(PointShape::Star, size, border, viewport, &mut c);
                assert!(c.px.iter().flatten().count() > 0, "{dx} {dy} {size}");
                // The chart is clipped to the part of its viewport on the target.
                assert_eq!(c.outside, 0, "{dx} {dy} {size}");
            }
        }
    }
}

#[cfg(feature = "anti-aliasing")]
#[test]
fn star_ignores_anti_alias() {
    let draw_on = |shape, size, border, anti_alias| {
        let mut c = Canvas::new(size + 64);
        let area = c.bounding_box();
        draw_with(shape, size, border, anti_alias, area, &mut c);
        c
    };
    // The option does reach the chart: it changes a circle.
    let circle = draw_on(PointShape::Circle, 11, None, false);
    let smooth_circle = draw_on(PointShape::Circle, 11, None, true);
    assert!(circle.px != smooth_circle.px);

    for size in sizes() {
        for border in [None, Some(0), Some(1), Some(2), Some(7), Some(u32::MAX)] {
            let off = draw_on(PointShape::Star, size, border, false);
            let on = draw_on(PointShape::Star, size, border, true);
            let case = format!("size {size} border {border:?}");
            assert!(on.px == off.px, "{case}: pixels differ");
            assert_eq!(on.solids, off.solids, "{case}: fill_solid calls");
            assert_eq!(
                (on.fill_solid, on.fill_contiguous, on.draw_iter),
                (off.fill_solid, off.fill_contiguous, off.draw_iter),
                "{case}: draw calls"
            );
            assert_eq!(
                (on.written, on.outside),
                (off.written, off.outside),
                "{case}: pixels sent"
            );
        }
    }
}

/// Prints dumps and counts; nothing is pinned here.
#[test]
fn report() {
    for size in [3, 4, 5, 6, 7, 8, 9, 11, 12, 16, 24, 32] {
        for border in [None, Some(1), Some(2)] {
            let m = marker(PointShape::Star, size, border);
            println!("size {size} border {border:?}\n{}", m.dump());
        }
    }
    for size in [7, 11, 24] {
        for border in [None, Some(1)] {
            for shape in [PointShape::Circle, PointShape::Star] {
                let m = marker(shape, size, border);
                println!(
                    "{shape:?} size {size} border {border:?}: {} transactions \
                     ({} fill_solid, {} fill_contiguous, {} draw_iter), {} pixels written",
                    m.transactions(),
                    m.canvas.fill_solid,
                    m.canvas.fill_contiguous,
                    m.canvas.draw_iter,
                    m.canvas.written,
                );
            }
        }
    }
}
