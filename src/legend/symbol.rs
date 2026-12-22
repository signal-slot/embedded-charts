//! Span-drawn legend symbols and marker rows, shared by all legend entry types.
//!
//! Integer geometry only, so every math backend draws the same pixels.

use crate::legend::clamp_i32;
use crate::legend::types::SymbolShape;
use embedded_graphics::{
    prelude::*,
    primitives::{Circle, PrimitiveStyle, Rectangle},
};

/// Below this size there is no room for an outline, so triangle, diamond,
/// star and cross are drawn as the square.
pub(crate) const MIN_SHAPED_SIZE: u32 = 5;

/// Up to two `(first, last)` column spans of one symbol row, left to right.
pub(crate) type Row = [Option<(i32, i32)>; 2];

/// Draws the filled `shape` of `size` pixels around `center`.
///
/// The symbol box is the square's: `size` x `size` with its top-left at
/// `center - size / 2`. The circle is left to `embedded-graphics`, whose box
/// for an even size lies one pixel right and down of that. The other shapes
/// are one `fill_solid` per run of equal rows and span.
///
/// The caller guarantees `is_drawable_coord(center)` and
/// `size <= MAX_SYMBOL_SIZE`.
// Out of line: inlined, its locals deepen the stack of the whole legend draw.
#[inline(never)]
pub(crate) fn draw_symbol<C, D>(
    shape: SymbolShape,
    center: Point,
    size: u32,
    color: C,
    target: &mut D,
) -> Result<(), D::Error>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    let style = PrimitiveStyle::with_fill(color);
    if shape == SymbolShape::Circle {
        return Circle::with_center(center, size)
            .into_styled(style)
            .draw(target);
    }

    let half = (size / 2) as i64;
    let origin = Point::new(
        clamp_i32(center.x as i64 - half),
        clamp_i32(center.y as i64 - half),
    );
    if shape == SymbolShape::Square || size < MIN_SHAPED_SIZE {
        return Rectangle::new(origin, Size::new(size, size))
            .into_styled(style)
            .draw(target);
    }

    let n = size as i32;
    fill_rows(origin, n, color, target, |y| symbol_row(shape, n, y))
}

/// Fills rows `0..n` below `origin` with the spans `row` returns, one
/// `fill_solid` per run of equal rows and span.
pub(crate) fn fill_rows<C, D, const K: usize>(
    origin: Point,
    n: i32,
    color: C,
    target: &mut D,
    row: impl Fn(i32) -> [Option<(i32, i32)>; K],
) -> Result<(), D::Error>
where
    C: PixelColor,
    D: DrawTarget<Color = C>,
{
    let mut run = [None; K];
    let mut run_start = 0;
    for y in 0..=n {
        let next = if y < n { row(y) } else { [None; K] };
        if next != run {
            for (first, last) in run.into_iter().flatten() {
                target.fill_solid(
                    &Rectangle::new(
                        origin + Point::new(first, run_start),
                        Size::new((last - first + 1) as u32, (y - run_start) as u32),
                    ),
                    color,
                )?;
            }
            run = next;
            run_start = y;
        }
    }
    Ok(())
}

/// Columns of row `y` covered by an `n` x `n` symbol.
pub(crate) fn symbol_row(shape: SymbolShape, n: i32, y: i32) -> Row {
    let inset = |i: i32| [Some((i, n - 1 - i)), None];
    match shape {
        // Apex at the top, full width at the bottom.
        SymbolShape::Triangle => inset((n - 1 - y) / 2),
        // Full width in the middle row (rows, for an even size).
        SymbolShape::Diamond => inset((n - 1) / 2 - y.min(n - 1 - y)),
        // An upright plus, like the scatter chart's `Cross` marker. The arms
        // are about a quarter wide, with the parity of `n` so they centre.
        SymbolShape::Cross => {
            let mut arm = (n / 4).max(1);
            arm += (n - arm) % 2;
            let i = (n - arm) / 2;
            if y >= i && y < i + arm {
                inset(0)
            } else {
                inset(i)
            }
        }
        SymbolShape::Star => star_row(n, y),
        // Drawn whole by `draw_symbol`.
        SymbolShape::Circle | SymbolShape::Square => inset(0),
    }
}

/// Outline of a five-pointed star, apex up, stretched to fill a 1024 x 1024
/// box; `x` is measured from the centre line. The inner radius is 0.45 of the
/// outer one (a regular star's 0.38 leaves very thin points at legend sizes).
const STAR: [(i32, i32); 10] = [
    (0, 0),
    (142, 360),
    (512, 391),
    (230, 645),
    (316, 1024),
    (0, 821),
    (-316, 1024),
    (-230, 645),
    (-512, 391),
    (-142, 360),
];

/// Scan line through the middle of row `y`, in 1/256 pixel units.
fn star_row(n: i32, y: i32) -> Row {
    const PX: i32 = 256;
    // Columns whose centre is up to 3/8 px outside the outline are filled
    // too, so the points survive at small sizes.
    const PAD: i32 = 3 * PX / 8;

    let scan = y * PX + PX / 2;
    let mut xs = [0i32; 4];
    let mut len = 0;
    for i in 0..STAR.len() {
        let mut a = STAR[i];
        let mut b = STAR[(i + 1) % STAR.len()];
        // Always interpolate downwards, so mirrored edges round alike.
        if a.1 > b.1 {
            core::mem::swap(&mut a, &mut b);
        }
        // `n <= MAX_SYMBOL_SIZE` keeps these products within `i32`.
        let (x0, y0) = (a.0 * n / 4, a.1 * n / 4);
        let (x1, y1) = (b.0 * n / 4, b.1 * n / 4);
        if y0 <= scan && scan < y1 && len < xs.len() {
            xs[len] = x0 + (x1 - x0) * (scan - y0) / (y1 - y0);
            len += 1;
        }
    }
    xs[..len].sort_unstable();

    // Column `c` has its centre at `c * PX + PX / 2 - n * PX / 2`.
    let zero = PX / 2 - n * PX / 2;
    let mut row: Row = [None; 2];
    for (slot, pair) in xs[..len].as_chunks::<2>().0.iter().enumerate() {
        let first = (pair[0] - PAD - zero + PX - 1).div_euclid(PX).max(0);
        let last = (pair[1] + PAD - zero).div_euclid(PX).min(n - 1);
        if first <= last {
            row[slot] = Some((first, last));
        }
    }
    // The padding can make the two legs touch.
    if let [Some(l), Some(r)] = row {
        if r.0 <= l.1 + 1 {
            row = [Some((l.0, r.1)), None];
        }
    }
    row
}
