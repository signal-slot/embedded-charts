//! Small random box plots, compared pixel by pixel with a reference computed in
//! `f64` from the documentation, where they are made and moved to the limits of
//! `i32`.
//!
//! The documentation does not say which way a position halfway between two rows
//! is rounded, so a chart with a statistic that close to one is not used.
#![cfg(feature = "box-plot")]

use embedded_charts::chart::{BoxPlotChart, BoxPlotData, BoxPlotStats, BoxWidth, Margins};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const BACKGROUND: Rgb565 = Rgb565::YELLOW;
const BOX: Rgb565 = Rgb565::BLUE;
const MEDIAN: Rgb565 = Rgb565::RED;
const WHISKER: Rgb565 = Rgb565::GREEN;

const SEEDS: u64 = 4000;
const MAX: i64 = i32::MAX as i64;
/// Side of the display; more than any viewport drawn here.
const DISPLAY: i32 = 64;

/// SplitMix64.
struct Rng(u64);

impl Rng {
    /// A number in `0..n`.
    fn below(&mut self, n: u32) -> u32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % u64::from(n)) as u32
    }

    fn one_in(&mut self, n: u32) -> bool {
        self.below(n) == 0
    }
}

#[derive(Debug, Clone)]
struct Case {
    /// `[min, q1, median, q3, max]` of every category.
    stats: Vec<[f32; 5]>,
    range: Option<(f32, f32)>,
    width: BoxWidth,
    cap: u32,
    spacing: u32,
    /// Top, right, bottom, left.
    margins: [u32; 4],
    size: (u32, u32),
    background: bool,
}

impl Case {
    fn random(rng: &mut Rng) -> Self {
        let scale = [1.0, 0.25, 0.1, 1000.0][rng.below(4) as usize];
        let value = |rng: &mut Rng| (rng.below(41) as f32 - 20.0) * scale;
        let n = 1 + rng.below(5);
        let mut stats: Vec<[f32; 5]> = (0..n)
            .map(|_| {
                let mut s = [0.0; 5].map(|_: f32| value(rng));
                s.sort_by(f32::total_cmp);
                match rng.below(8) {
                    // A box of one value, and a category of one value.
                    0 => (s[1], s[3]) = (s[2], s[2]),
                    1 => s = [s[2]; 5],
                    // Outliers: whiskers far longer than the box.
                    2 => (s[0], s[4]) = (s[0] - 200.0 * scale, s[4] + 200.0 * scale),
                    _ => {}
                }
                s
            })
            .collect();
        // Statistics that are not finite, in all categories but one.
        let good = rng.below(n) as usize;
        for (i, s) in stats.iter_mut().enumerate() {
            if i != good && rng.one_in(10) {
                s[rng.below(5) as usize] = [f32::NAN, f32::INFINITY][rng.below(2) as usize];
            }
        }
        let range = rng.one_in(2).then(|| {
            let lo = value(rng);
            (lo, lo + (1 + rng.below(30)) as f32 * scale)
        });
        let width = if rng.one_in(2) {
            BoxWidth::Fixed(rng.below(14))
        } else {
            // Eighths are exact in `f32`.
            BoxWidth::Fraction(rng.below(9) as f32 / 8.0)
        };
        let margins = [0; 4].map(|_: u32| rng.below(4));
        let [top, right, bottom, left] = margins;
        // At least one column per category, or no plot area at all.
        let mut w = left + right + n + rng.below(40);
        let mut h = top + bottom + 1 + rng.below(32);
        if rng.one_in(30) {
            w = rng.below(left + right + 1);
        }
        if rng.one_in(30) {
            h = rng.below(top + bottom + 1);
        }
        Self {
            stats,
            range,
            width,
            cap: rng.below(16),
            spacing: rng.below(5),
            margins,
            size: (w, h),
            background: rng.one_in(2),
        }
    }

    /// The value range and the number of rows and columns of the plot area.
    fn plot(&self) -> (f64, f64, u32, u32) {
        let [top, right, bottom, left] = self.margins;
        let w = self.size.0.saturating_sub(left + right);
        let h = self.size.1.saturating_sub(top + bottom);
        let (lo, hi) = match self.range {
            Some((lo, hi)) => (f64::from(lo), f64::from(hi)),
            None => {
                let usable = self.stats.iter().filter(|s| is_usable(s));
                let lo = usable.clone().map(|s| s[0]).fold(f32::INFINITY, f32::min);
                let hi = usable.map(|s| s[4]).fold(f32::NEG_INFINITY, f32::max);
                // Data of one value lies on the lowest row.
                let hi = if hi > lo { hi } else { lo + 1.0 };
                (f64::from(lo), f64::from(hi))
            }
        };
        (lo, hi, w, h)
    }

    /// True if a statistic lies about halfway between two rows.
    fn has_a_tie(&self) -> bool {
        let (lo, hi, _, h) = self.plot();
        self.stats.iter().filter(|s| is_usable(s)).any(|s| {
            s.iter().any(|&v| {
                let t = ((f64::from(v) - lo) / (hi - lo)).clamp(0.0, 1.0);
                let row = t * f64::from(h.saturating_sub(1));
                (row.fract() - 0.5).abs() < 1e-3
            })
        })
    }

    /// The expected colours, row by row, of the viewport with its corner at
    /// `(x, y)`.
    fn expected(&self, (x, y): (i32, i32)) -> Vec<Option<Rgb565>> {
        let (vw, vh) = (i64::from(self.size.0), i64::from(self.size.1));
        let mut px = vec![None; (vw * vh) as usize];
        // Paints the columns and rows of a rectangle, relative to the viewport,
        // leaving out what no rectangle of embedded-graphics can hold.
        let mut paint = |cols: (i64, i64), rows: (i64, i64), color| {
            for row in rows.0.max(0)..rows.1.min(vh).min(MAX - i64::from(y)) {
                for col in cols.0.max(0)..cols.1.min(vw).min(MAX - i64::from(x)) {
                    px[(row * vw + col) as usize] = Some(color);
                }
            }
        };
        if self.background {
            paint((0, vw), (0, vh), BACKGROUND);
        }
        let (lo, hi, w, h) = self.plot();
        let [top, _, _, left] = self.margins.map(i64::from);
        // No plot area, or its last row lies past `i32::MAX`.
        if w == 0 || h == 0 || i64::from(y) + top + i64::from(h) - 1 > MAX {
            return px;
        }
        let row = |v: f32| {
            let t = ((f64::from(v) - lo) / (hi - lo)).clamp(0.0, 1.0);
            top + i64::from(h) - 1 - (t * f64::from(h - 1)).round() as i64
        };
        let inside = |v: f32| (lo..=hi).contains(&f64::from(v));
        // True if part of `a..=b` lies in the range.
        let visible = |a: f32, b: f32| f64::from(b) >= lo && f64::from(a) <= hi;

        let slot = w / self.stats.len() as u32;
        let box_w = match self.width {
            BoxWidth::Fixed(px) => px,
            BoxWidth::Fraction(f) => (f64::from(f) * f64::from(slot)).round() as u32,
        };
        let box_w = i64::from(box_w.min(slot.saturating_sub(self.spacing)).max(1));

        for (i, s) in self.stats.iter().enumerate() {
            let cx = left + i as i64 * i64::from(slot) + i64::from(slot / 2);
            if !is_usable(s) || i64::from(x) + cx > MAX {
                continue;
            }
            let [min, q1, median, q3, max] = *s;
            // Whiskers: the row at a box end is the box's, unless that end lies
            // beyond the range.
            if visible(q3, max) {
                let end = row(q3) + i64::from(f64::from(q3) < lo);
                paint((cx, cx + 1), (row(max), end), WHISKER);
            }
            if visible(min, q1) {
                let start = row(q1) + i64::from(f64::from(q1) <= hi);
                paint((cx, cx + 1), (start, row(min) + 1), WHISKER);
            }
            // Caps, cut at the sides of the plot area.
            let start = cx - i64::from(self.cap / 2);
            let cols = (
                start.max(left),
                (start + i64::from(self.cap)).min(left + i64::from(w)),
            );
            for v in [max, min] {
                if inside(v) {
                    paint(cols, (row(v), row(v) + 1), WHISKER);
                }
            }
            let cols = (cx - box_w / 2, cx - box_w / 2 + box_w);
            let has_box = visible(q1, q3);
            if has_box {
                paint(cols, (row(q3), row(q1) + 1), BOX);
            }
            // No median line over a box one row high.
            let hides = has_box && row(q3) == row(q1) && row(median) == row(q1);
            if inside(median) && !hides {
                paint(cols, (row(median), row(median) + 1), MEDIAN);
            }
        }
        px
    }

    /// The colours that `draw` leaves in the viewport with its corner at
    /// `(x, y)`, on a display that clips. Panics if it paints outside.
    fn drawn(&self, (x, y): (i32, i32)) -> Vec<Option<Rgb565>> {
        let [top, right, bottom, left] = self.margins;
        let mut builder = BoxPlotChart::builder()
            .box_color(BOX)
            .median_color(MEDIAN)
            .whisker_color(WHISKER)
            .cap_width(self.cap)
            .spacing(self.spacing)
            .margins(Margins::new(top, right, bottom, left));
        builder = match self.width {
            BoxWidth::Fixed(px) => builder.box_width_px(px),
            BoxWidth::Fraction(f) => builder.box_width_fraction(f),
        };
        if let Some((lo, hi)) = self.range {
            builder = builder.value_range(lo, hi);
        }
        if self.background {
            builder = builder.background_color(BACKGROUND);
        }
        let mut data = BoxPlotData::<5>::new();
        for &[min, q1, median, q3, max] in &self.stats {
            // Not `new`, which rejects statistics that are not finite.
            data.push(BoxPlotStats {
                min,
                q1,
                median,
                q3,
                max,
            })
            .unwrap();
        }
        let viewport = Rectangle::new(Point::new(x, y), Size::new(self.size.0, self.size.1));
        let corner = |v: i32| v.saturating_sub(4).min(i32::MAX - DISPLAY);
        let mut screen = Screen {
            area: Rectangle::new(
                Point::new(corner(x), corner(y)),
                Size::new_equal(DISPLAY as u32),
            ),
            viewport,
            px: vec![None; (self.size.0 * self.size.1) as usize],
        };
        builder
            .build()
            .unwrap()
            .draw(&data, viewport, &mut screen)
            .unwrap();
        screen.px
    }
}

fn is_usable(s: &[f32; 5]) -> bool {
    s.iter().all(|v| v.is_finite())
}

/// A display that, like many drivers, fills the part of a rectangle that lies on
/// it. It keeps the pixels of the viewport and refuses any other.
struct Screen {
    area: Rectangle,
    viewport: Rectangle,
    px: Vec<Option<Rgb565>>,
}

impl Dimensions for Screen {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl DrawTarget for Screen {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, _: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        panic!("a box plot only fills rectangles")
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        let (view, at) = (self.viewport, area.top_left);
        let x = i64::from(at.x) - i64::from(view.top_left.x);
        let y = i64::from(at.y) - i64::from(view.top_left.y);
        assert!(
            x >= 0
                && y >= 0
                && x + i64::from(area.size.width) <= i64::from(view.size.width)
                && y + i64::from(area.size.height) <= i64::from(view.size.height),
            "{area:?} is not inside {view:?}"
        );
        for p in area.intersection(&self.area).points() {
            let p = p - view.top_left;
            self.px[(p.y as u32 * view.size.width + p.x as u32) as usize] = Some(color);
        }
        Ok(())
    }
}

/// Prints the case if the thread panics while it is in use.
struct OnFailure<'a>(u64, &'a Case, (i32, i32));

impl Drop for OnFailure<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("seed {}, corner {:?}: {:#?}", self.0, self.2, self.1);
        }
    }
}

fn picture(px: &[Option<Rgb565>], width: u32) -> String {
    let letter = |c: &Option<Rgb565>| match *c {
        None => '.',
        Some(BOX) => 'B',
        Some(MEDIAN) => 'M',
        Some(WHISKER) => 'W',
        Some(_) => '-',
    };
    px.chunks(width.max(1) as usize)
        .map(|row| row.iter().map(letter).chain(['\n']).collect::<String>())
        .collect()
}

#[track_caller]
fn check(seed: u64, case: &Case, corner: (i32, i32)) {
    let _report = OnFailure(seed, case, corner);
    let (drawn, expected) = (case.drawn(corner), case.expected(corner));
    assert!(
        drawn == expected,
        "drawn:\n{}expected:\n{}",
        picture(&drawn, case.size.0),
        picture(&expected, case.size.0)
    );
}

#[test]
fn random_box_plots_look_as_documented() {
    let mut used = 0;
    for seed in 0..SEEDS {
        let mut rng = Rng(seed);
        let case = Case::random(&mut rng);
        if case.has_a_tie() {
            continue;
        }
        used += 1;
        let x = rng.below(41) as i32 - 20;
        let y = rng.below(41) as i32 - 20;
        check(seed, &case, (x, y));
        // Near the limits: from `i32::MIN` on, and so far towards `i32::MAX`
        // that none, part or all of the viewport lies before it.
        let near = |rng: &mut Rng, side: u32| match rng.below(3) {
            0 => i32::MIN + rng.below(3) as i32,
            1 => i32::MAX - side as i32 - rng.below(3) as i32,
            _ => i32::MAX - rng.below(side + 1) as i32,
        };
        for _ in 0..2 {
            let corner = (near(&mut rng, case.size.0), near(&mut rng, case.size.1));
            check(seed, &case, corner);
            check(seed, &case, (corner.0, y));
            check(seed, &case, (x, corner.1));
        }
    }
    // Ties must not use up the cases.
    assert!(used > SEEDS / 2, "only {used} of {SEEDS} cases used");
}
