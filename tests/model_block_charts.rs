//! Heatmaps, box plots and error bars compared with a simple model of their
//! documented rules, on random data of everyday size.
//!
//! The robustness tests check that nothing panics or leaves the viewport; these
//! check that the picture is right: which colour every heatmap cell has and
//! where it lies, where the box, median line, whiskers and caps of a box plot
//! are, and where the error bar ends are.
//!
//! The three charts place everything with `f32` and integer arithmetic of their
//! own, so nothing here depends on the math backend.
//!
//! All generated numbers are integers times a power of two, up to about 1e6.
//! They and their sums are exact in `f32`, so the model and the chart cannot
//! disagree about the data itself, only about the pixel.
// Each of the three charts is an opt-in feature.
#![cfg(any(feature = "heatmap", feature = "box-plot", feature = "error-bars"))]

use embedded_charts::chart::traits::Margins;
use embedded_graphics::{pixelcolor::Rgb888, prelude::*, primitives::Rectangle};
use proptest::prelude::*;

/// Room kept around the viewport, so that a stray pixel is seen.
const BORDER: i32 = 16;

/// An in-memory display around one viewport; `None` is a pixel never drawn.
#[derive(Clone, PartialEq)]
struct Frame {
    area: Rectangle,
    pixels: Vec<Option<Rgb888>>,
}

impl Frame {
    fn around(viewport: Rectangle) -> Self {
        let area = Rectangle::new(
            viewport.top_left - Point::new(BORDER, BORDER),
            viewport.size + Size::new_equal(2 * BORDER as u32),
        );
        Self {
            area,
            pixels: vec![None; (area.size.width * area.size.height) as usize],
        }
    }

    fn index(&self, p: Point) -> usize {
        assert!(
            self.area.contains(p),
            "pixel {p:?} far outside the viewport"
        );
        let d = p - self.area.top_left;
        (d.y as u32 * self.area.size.width + d.x as u32) as usize
    }

    fn set(&mut self, p: Point, color: Rgb888) {
        let i = self.index(p);
        self.pixels[i] = Some(color);
    }

    fn get(&self, p: Point) -> Option<Rgb888> {
        self.pixels[self.index(p)]
    }

    // The box plot is measured instead of painted.
    #[cfg(any(feature = "heatmap", feature = "error-bars"))]
    /// Paints the part of `rect` that is inside `clip`.
    fn paint(&mut self, rect: Rectangle, clip: Rectangle, color: Rgb888) {
        for p in rect.intersection(&clip).points() {
            self.set(p, color);
        }
    }

    // The box plot is measured instead of painted.
    #[cfg(any(feature = "heatmap", feature = "error-bars"))]
    /// The first pixel that differs from `expected`, described.
    fn first_difference(&self, expected: &Frame) -> Option<String> {
        self.area.points().find_map(|p| {
            let (drawn, want) = (self.get(p), expected.get(p));
            (drawn != want).then(|| format!("at {p:?}: drawn {drawn:?}, expected {want:?}"))
        })
    }
}

impl Dimensions for Frame {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl DrawTarget for Frame {
    type Color = Rgb888;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb888>>,
    {
        for Pixel(p, color) in pixels {
            self.set(p, color);
        }
        Ok(())
    }
}

// The box plot is measured instead of painted.
#[cfg(any(feature = "heatmap", feature = "error-bars"))]
/// Rectangle from inclusive edges; empty if they are the wrong way round.
fn edges(x0: i32, y0: i32, x1: i32, y1: i32) -> Rectangle {
    let len = |a: i32, b: i32| (b - a + 1).max(0) as u32;
    Rectangle::new(Point::new(x0, y0), Size::new(len(x0, x1), len(y0, y1)))
}

/// The part of the viewport inside the margins: left, top, width, height.
fn plot(viewport: Rectangle, m: Margins) -> (i32, i32, i32, i32) {
    (
        viewport.top_left.x + m.left as i32,
        viewport.top_left.y + m.top as i32,
        viewport.size.width as i32 - (m.left + m.right) as i32,
        viewport.size.height as i32 - (m.top + m.bottom) as i32,
    )
}

/// Whole pixel offsets accepted for `v` on an axis that puts `min` on offset 0
/// and `max` on `len - 1`: the exact offset rounded towards zero or to the
/// nearest, each with a little room for `f32` error. A range without width
/// puts every value in the middle.
// Only the box plot and the error bars scale values to pixels.
#[cfg(any(feature = "box-plot", feature = "error-bars"))]
fn offsets(v: i32, min: i32, max: i32, len: i32) -> Vec<i32> {
    const EPS: f64 = 0.01;
    let o = if max > min {
        // Multiply first: an exact half then stays an exact half.
        f64::from(v - min) * f64::from(len - 1) / f64::from(max - min)
    } else {
        0.5 * f64::from(len - 1)
    };
    let mut v = vec![
        (o - EPS).trunc() as i32,
        (o + EPS).trunc() as i32,
        (o + 0.5 - EPS).floor() as i32,
        (o + 0.5 + EPS).floor() as i32,
    ];
    v.sort_unstable();
    v.dedup();
    v
}

/// Viewports from 64x48 to 320x240, not only at the origin.
fn viewport() -> impl Strategy<Value = Rectangle> {
    (-20i32..100, -20i32..100, 64u32..=320, 48u32..=240)
        .prop_map(|(x, y, w, h)| Rectangle::new(Point::new(x, y), Size::new(w, h)))
}

fn margins() -> impl Strategy<Value = Margins> {
    (0u32..=12, 0u32..=12, 0u32..=12, 0u32..=12).prop_map(|(t, r, b, l)| Margins::new(t, r, b, l))
}

/// The unit and the zero point of the values of one case.
fn scale() -> impl Strategy<Value = (f32, i32)> {
    (
        prop_oneof![Just(0.125f32), Just(1.0), Just(64.0), Just(256.0)],
        prop_oneof![Just(0i32), Just(1000), Just(-1500)],
    )
}

// The error bars need values and extents together and generate their own.
#[cfg(any(feature = "heatmap", feature = "box-plot"))]
/// Integers with few or many distinct values: few make equal values, values on
/// a colour stop and boxes one row high common.
fn steps(n: impl Into<proptest::collection::SizeRange>) -> impl Strategy<Value = Vec<i32>> {
    let n = n.into();
    prop_oneof![Just(4i32), Just(32), Just(2000)]
        .prop_flat_map(move |d| proptest::collection::vec(-d..=d, n.clone()))
}

// The heatmap is an opt-in feature.
#[cfg(feature = "heatmap")]
mod heatmap {
    use super::*;
    use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapData};

    const BACKGROUND: Rgb888 = Rgb888::new(1, 2, 3);
    const BORDER_COLOR: Rgb888 = Rgb888::new(4, 5, 6);
    const STOPS: usize = 8;

    fn color(i: usize) -> Rgb888 {
        Rgb888::new(10 + i as u8 * 30, 200 - i as u8 * 20, 90)
    }

    /// Stop positions as fractions, in the order the stops are given.
    #[derive(Debug, Clone)]
    enum Ramp {
        /// `from_colors` with this many colours: evenly spaced.
        Even(usize),
        /// `add_stop` with these positions in 64ths, in any order.
        Stops(Vec<i64>),
    }

    impl Ramp {
        fn build(&self) -> ColorRamp<Rgb888, STOPS> {
            match self {
                Ramp::Even(n) => {
                    let colors: Vec<_> = (0..*n).map(color).collect();
                    ColorRamp::from_colors(&colors).unwrap()
                }
                Ramp::Stops(positions) => {
                    let mut ramp = ColorRamp::new();
                    for (i, &p) in positions.iter().enumerate() {
                        ramp.add_stop(p as f32 / 64.0, color(i)).unwrap();
                    }
                    ramp
                }
            }
        }

        /// The colour of the last stop at or below `num / den`; of several at
        /// one position, the one added last. Below the first stop, the first
        /// colour.
        fn color_at(&self, num: i64, den: i64) -> Rgb888 {
            let mut stops: Vec<(i64, i64, usize)> = match self {
                Ramp::Even(n) => (0..*n)
                    .map(|i| (i as i64, (*n as i64 - 1).max(1), i))
                    .collect(),
                Ramp::Stops(p) => p.iter().enumerate().map(|(i, &p)| (p, 64, i)).collect(),
            };
            // A stable sort: equal positions stay in the order they were added.
            stops.sort_by_key(|&(p, q, _)| p * 840 / q);
            let at_or_below = stops.iter().rev().find(|&&(p, q, _)| p * den <= num * q);
            color(at_or_below.unwrap_or(&stops[0]).2)
        }
    }

    fn ramp() -> impl Strategy<Value = Ramp> {
        prop_oneof![
            (1usize..=STOPS).prop_map(Ramp::Even),
            proptest::collection::vec(prop_oneof![0i64..=64, Just(32)], 1..=STOPS)
                .prop_map(Ramp::Stops),
        ]
    }

    #[derive(Debug, Clone)]
    struct Case {
        viewport: Rectangle,
        margins: Margins,
        gap: u32,
        border: u32,
        ramp: Ramp,
        /// Fixed value range in steps; `None` takes the range of the data.
        range: Option<(i32, i32)>,
        values: Vec<i32>,
        scale: (f32, i32),
    }

    fn case() -> impl Strategy<Value = Case> {
        let range = proptest::option::of(
            (-40i32..=40, prop_oneof![Just(0i32), 1..=80, 1..=4000])
                .prop_map(|(lo, span)| (lo, lo + span)),
        );
        (
            viewport(),
            margins(),
            prop_oneof![Just(0u32), 1u32..4, 4u32..24],
            prop_oneof![Just(0u32), 1u32..4, 4u32..40],
            ramp(),
            range,
            steps(1..=48),
            scale(),
        )
            .prop_map(
                |(viewport, margins, gap, border, ramp, range, values, scale)| Case {
                    viewport,
                    margins,
                    gap,
                    border,
                    ramp,
                    range,
                    values,
                    scale,
                },
            )
    }

    fn check<const COLS: usize, const ROWS: usize>(c: &Case) -> Result<(), TestCaseError> {
        let value = |k: i32| (k + c.scale.1) as f32 * c.scale.0;
        let cell_value = |col: usize, row: usize| c.values[(row * COLS + col) % c.values.len()];
        let mut data = HeatmapData::<COLS, ROWS>::new();
        for row in 0..ROWS {
            for col in 0..COLS {
                data.set(col, row, value(cell_value(col, row))).unwrap();
            }
        }
        let mut builder = HeatmapChart::<Rgb888, STOPS>::builder()
            .ramp(c.ramp.build())
            .margins(c.margins)
            .cell_gap(c.gap)
            .background(BACKGROUND);
        if c.border > 0 {
            builder = builder.cell_border(BORDER_COLOR, c.border);
        }
        if let Some((lo, hi)) = c.range {
            builder = builder.value_range(value(lo), value(hi));
        }
        let chart = builder.build().unwrap();

        // Cells are equal, as large as fits, and `gap` apart, from the top
        // left corner of the plot area.
        let (left, top, width, height) = plot(c.viewport, c.margins);
        let gap = c.gap as i32;
        let cw = (width - gap * (COLS as i32 - 1)).max(0) / COLS as i32;
        let ch = (height - gap * (ROWS as i32 - 1)).max(0) / ROWS as i32;
        let fits = cw > 0 && ch > 0;
        prop_assert_eq!(
            chart.cell_size::<COLS, ROWS>(c.viewport),
            fits.then(|| Size::new(cw as u32, ch as u32))
        );

        let mut expected = Frame::around(c.viewport);
        expected.paint(c.viewport, c.viewport, BACKGROUND);
        if fits {
            let all = || (0..ROWS).flat_map(|r| (0..COLS).map(move |col| (col, r)));
            let (lo, hi) = c.range.unwrap_or_else(|| {
                (
                    all().map(|(col, r)| cell_value(col, r)).min().unwrap(),
                    all().map(|(col, r)| cell_value(col, r)).max().unwrap(),
                )
            });
            for (col, row) in all() {
                // A range without width puts every value in the middle.
                let (num, den) = if hi > lo {
                    let v = cell_value(col, row).clamp(lo, hi);
                    (i64::from(v - lo), i64::from(hi - lo))
                } else {
                    (1, 2)
                };
                let fill = c.ramp.color_at(num, den);
                let x = left + col as i32 * (cw + gap);
                let y = top + row as i32 * (ch + gap);
                let cell = edges(x, y, x + cw - 1, y + ch - 1);
                let b = c.border as i32;
                let inner = edges(x + b, y + b, x + cw - 1 - b, y + ch - 1 - b);
                if c.border > 0 {
                    expected.paint(cell, cell, BORDER_COLOR);
                    expected.paint(inner, cell, fill);
                } else {
                    expected.paint(cell, cell, fill);
                }
            }
        }

        let mut drawn = Frame::around(c.viewport);
        chart.draw(&data, c.viewport, &mut drawn).unwrap();
        prop_assert_eq!(drawn.first_difference(&expected), None);
        Ok(())
    }

    proptest! {
        #[test]
        fn cells_have_the_documented_place_and_colour(c in case(), shape in 0usize..6) {
            match shape {
                0 => check::<1, 1>(&c)?,
                1 => check::<3, 2>(&c)?,
                2 => check::<8, 6>(&c)?,
                3 => check::<16, 12>(&c)?,
                4 => check::<7, 1>(&c)?,
                _ => check::<1, 9>(&c)?,
            }
        }
    }
}

// The box plot is an opt-in feature.
#[cfg(feature = "box-plot")]
mod box_plot {
    use super::*;
    use embedded_charts::chart::{BoxPlotChart, BoxPlotData, BoxPlotStats};
    use embedded_graphics::pixelcolor::Rgb565;
    use std::collections::BTreeSet;

    // The builder needs `Rgb888: From<Rgb565>`; all colours are set below.
    const _: fn(Rgb565) -> Rgb888 = Rgb888::from;

    const BACKGROUND: Rgb888 = Rgb888::new(1, 2, 3);
    const BOX: Rgb888 = Rgb888::new(0, 0, 200);
    const MEDIAN: Rgb888 = Rgb888::new(200, 0, 0);
    const WHISKER: Rgb888 = Rgb888::new(0, 200, 0);

    #[derive(Debug, Clone)]
    struct Case {
        viewport: Rectangle,
        margins: Margins,
        /// `Ok` is a width in pixels, `Err` a fraction of the slot in 16ths.
        box_width: Result<u32, u32>,
        spacing: u32,
        /// Cap width; limited to the slot so that categories stay apart.
        cap: u32,
        /// Fixed value range in steps; `None` takes the range of the data.
        range: Option<(i32, i32)>,
        /// min, q1, median, q3, max of each category, in steps.
        stats: Vec<[i32; 5]>,
        scale: (f32, i32),
    }

    fn case() -> impl Strategy<Value = Case> {
        let stats = (1usize..=8).prop_flat_map(|n| steps(5 * n)).prop_map(|v| {
            v.as_chunks::<5>()
                .0
                .iter()
                .map(|&c| {
                    let mut s = c;
                    s.sort_unstable();
                    s
                })
                .collect::<Vec<_>>()
        });
        let range = proptest::option::of(
            (-40i32..=30, prop_oneof![1i32..=60, 1..=4000]).prop_map(|(lo, span)| (lo, lo + span)),
        );
        (
            viewport(),
            margins(),
            prop_oneof![
                (0u32..60).prop_map(Ok::<u32, u32>),
                (0u32..=16).prop_map(Err::<u32, u32>)
            ],
            0u32..8,
            prop_oneof![Just(0u32), 1u32..16, 16u32..60],
            range,
            stats,
            scale(),
        )
            .prop_map(
                |(viewport, margins, box_width, spacing, cap, range, stats, scale)| Case {
                    viewport,
                    margins,
                    box_width,
                    spacing,
                    cap,
                    range,
                    stats,
                    scale,
                },
            )
    }

    type Pixels = BTreeSet<(i32, i32)>;

    fn check(c: &Case) -> Result<(), TestCaseError> {
        let value = |k: i32| (k + c.scale.1) as f32 * c.scale.0;
        let (left, top, width, height) = plot(c.viewport, c.margins);
        let count = c.stats.len() as i32;
        let slot = width / count;
        let cap = (c.cap as i32).min(slot);

        let (lo, hi) = c.range.unwrap_or_else(|| {
            (
                c.stats.iter().map(|s| s[0]).min().unwrap(),
                c.stats.iter().map(|s| s[4]).max().unwrap(),
            )
        });
        // What a chart draws for data that is all one value is not documented.
        prop_assume!(lo < hi);
        // The rows that may show `v`, which must be inside the range.
        let rows = |v: i32| -> Vec<i32> {
            let o = offsets(v, lo, hi, height);
            o.iter().map(|o| top + height - 1 - o).collect()
        };

        let mut data = BoxPlotData::<8>::new();
        for s in &c.stats {
            let [a, b, m, d, e] = s.map(value);
            data.push(BoxPlotStats::new(a, b, m, d, e).unwrap())
                .unwrap();
        }
        let mut builder = BoxPlotChart::<Rgb888>::builder()
            .box_color(BOX)
            .median_color(MEDIAN)
            .whisker_color(WHISKER)
            .background_color(BACKGROUND)
            .margins(c.margins)
            .spacing(c.spacing)
            .cap_width(cap as u32);
        builder = match c.box_width {
            Ok(px) => builder.box_width_px(px),
            Err(sixteenths) => builder.box_width_fraction(sixteenths as f32 / 16.0),
        };
        if let Some((lo, hi)) = c.range {
            builder = builder.value_range(value(lo), value(hi));
        }
        let mut drawn = Frame::around(c.viewport);
        builder
            .build()
            .unwrap()
            .draw(&data, c.viewport, &mut drawn)
            .unwrap();

        // The background covers the viewport and nothing else.
        for p in drawn.area.points() {
            prop_assert_eq!(drawn.get(p).is_some(), c.viewport.contains(p), "{:?}", p);
        }

        let mut accounted = 0;
        for (i, &[min, q1, median, q3, max]) in c.stats.iter().enumerate() {
            let slot_left = left + i as i32 * slot;
            let (mut boxed, mut medians, mut whisker) =
                (Pixels::new(), Pixels::new(), Pixels::new());
            for x in slot_left..slot_left + slot {
                for y in top..top + height {
                    match drawn.get(Point::new(x, y)).unwrap() {
                        BACKGROUND => continue,
                        BOX => boxed.insert((x, y)),
                        MEDIAN => boxed.insert((x, y)) && medians.insert((x, y)),
                        WHISKER => whisker.insert((x, y)),
                        other => return Err(TestCaseError::fail(format!("colour {other:?}"))),
                    };
                    accounted += 1;
                }
            }

            // A category completely outside the range draws nothing.
            if max < lo || min > hi {
                prop_assert!(boxed.is_empty() && whisker.is_empty(), "box {i}");
                continue;
            }

            // The box, cut at the range.
            let mut box_rows = None;
            let mut box_columns = (0, 0);
            if q3 >= lo && q1 <= hi {
                prop_assert!(!boxed.is_empty(), "box {i} is missing");
                let x0 = boxed.iter().map(|p| p.0).min().unwrap();
                let x1 = boxed.iter().map(|p| p.0).max().unwrap();
                let y0 = boxed.iter().map(|p| p.1).min().unwrap();
                let y1 = boxed.iter().map(|p| p.1).max().unwrap();
                let w = x1 - x0 + 1;
                prop_assert_eq!(boxed.len() as i32, w * (y1 - y0 + 1), "box {} holes", i);
                prop_assert!(rows(q3.min(hi)).contains(&y0), "box {i} top {y0}");
                prop_assert!(rows(q1.max(lo)).contains(&y1), "box {i} bottom {y1}");
                let widest = (slot - c.spacing as i32).max(1);
                match c.box_width {
                    Ok(px) => prop_assert_eq!(w, (px as i32).clamp(1, widest), "box {} width", i),
                    Err(sixteenths) => {
                        let want = (f64::from(sixteenths) / 16.0 * f64::from(slot))
                            .clamp(1.0, f64::from(widest));
                        prop_assert!((f64::from(w) - want).abs() < 1.0, "box {i} width {w}");
                    }
                }
                let off_centre =
                    f64::from(x0 - slot_left) + f64::from(w) / 2.0 - f64::from(slot) / 2.0;
                prop_assert!(
                    off_centre.abs() <= 1.0,
                    "box {i} off centre by {off_centre}"
                );
                box_rows = Some((y0, y1));
                box_columns = (x0, x1);
            } else {
                prop_assert!(boxed.is_empty(), "box {i} outside the range");
            }

            // The median line: one row as wide as the box, if the median is in
            // the range and the box is not one row high.
            let one_row = box_rows.is_some_and(|(y0, y1)| y0 == y1);
            if median >= lo && median <= hi && !one_row {
                prop_assert!(!medians.is_empty(), "median {i} is missing");
                let y = medians.iter().next().unwrap().1;
                let line: Pixels = (box_columns.0..=box_columns.1).map(|x| (x, y)).collect();
                prop_assert_eq!(&medians, &line, "median {}", i);
                prop_assert!(rows(median).contains(&y), "median {i} row {y}");
            } else {
                prop_assert!(medians.is_empty(), "median {i} should not be drawn");
            }

            // Whiskers and caps. The column at the middle of the slot runs
            // without a gap from max to min, cut at the range.
            let drawn_at = |p: &(i32, i32)| boxed.contains(p) || whisker.contains(p);
            let middles = [slot_left + (slot - 1) / 2, slot_left + slot / 2];
            let column = |x: i32| -> Vec<i32> {
                (top..top + height).filter(|&y| drawn_at(&(x, y))).collect()
            };
            // Of the two middle columns of an even slot, take the one whose
            // caps and whisker match.
            let matches = |cx: i32| -> bool {
                let ys = column(cx);
                let (Some(&first), Some(&last)) = (ys.first(), ys.last()) else {
                    return false;
                };
                if ys.len() as i32 != last - first + 1
                    || !rows(max.min(hi)).contains(&first)
                    || !rows(min.max(lo)).contains(&last)
                {
                    return false;
                }
                [cx - cap / 2, cx - (cap - 1).max(0) / 2].iter().any(|&x0| {
                    let mut want: Pixels = (first..=last).map(|y| (cx, y)).collect();
                    for (v, y) in [(max, first), (min, last)] {
                        if v >= lo && v <= hi {
                            want.extend((x0..x0 + cap).map(|x| (x, y)));
                        }
                    }
                    want.retain(|p| !boxed.contains(p));
                    want == whisker
                })
            };
            prop_assert!(
                middles.iter().any(|&cx| matches(cx)),
                "box {i}: whiskers {whisker:?}; max rows {:?}, min rows {:?}",
                rows(max.min(hi)),
                rows(min.max(lo))
            );
        }

        // Nothing is drawn outside the slots.
        let total = c
            .viewport
            .points()
            .filter(|&p| drawn.get(p) != Some(BACKGROUND))
            .count();
        prop_assert_eq!(total, accounted);
        Ok(())
    }

    proptest! {
        #[test]
        fn boxes_medians_whiskers_and_caps_are_in_place(c in case()) {
            check(&c)?;
        }
    }
}

// The error bar renderer is an opt-in feature.
#[cfg(feature = "error-bars")]
mod error_bar {
    use super::*;
    use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
    use embedded_charts::data::{DataBounds, Point2D};

    const COLOR: Rgb888 = Rgb888::new(200, 100, 0);

    /// One point in steps: the value and the extents below and above it.
    #[derive(Debug, Clone, Copy)]
    struct Bar {
        x: i32,
        y: i32,
        y_error: (i32, i32),
        x_error: Option<(i32, i32)>,
    }

    #[derive(Debug, Clone)]
    struct Case {
        viewport: Rectangle,
        margins: Margins,
        /// Odd, so that the stroke lies evenly on both sides.
        line: u32,
        cap: u32,
        bars: Vec<Bar>,
        /// `[min_x, max_x, min_y, max_y]` in steps; `None` takes them from the
        /// data, errors included.
        bounds: Option<[i32; 4]>,
        scale: (f32, i32),
    }

    fn case() -> impl Strategy<Value = Case> {
        let bars = prop_oneof![Just(8i32), Just(100), Just(2000)].prop_flat_map(|d| {
            let pair = (0..=d, 0..=d);
            let bar = (-d..=d, -d..=d, pair.clone(), proptest::option::of(pair)).prop_map(
                |(x, y, y_error, x_error)| Bar {
                    x,
                    y,
                    y_error,
                    x_error,
                },
            );
            proptest::collection::vec(bar, 1..6)
        });
        // Given bounds may leave points and whisker ends outside.
        let axis = || (-60i32..=20, prop_oneof![1i32..=100, 1..=4000]);
        let bounds = proptest::option::of(
            (axis(), axis()).prop_map(|((x, w), (y, h))| [x, x + w, y, y + h]),
        );
        (
            viewport(),
            margins(),
            prop_oneof![Just(1u32), Just(3), Just(5)],
            0u32..12,
            bars,
            bounds,
            scale(),
        )
            .prop_map(|(viewport, margins, line, cap, bars, bounds, scale)| Case {
                viewport,
                margins,
                line,
                cap,
                bars,
                bounds,
                scale,
            })
    }

    /// Pixel positions of one bar: centre, whisker ends.
    #[derive(Debug, Clone, Copy)]
    struct Placed {
        x: i32,
        y: i32,
        top: i32,
        bottom: i32,
        left: i32,
        right: i32,
    }

    /// The picture of one bar placed at `p`.
    fn paint(c: &Case, bar: Bar, p: Placed, frame: &mut Frame) {
        let v = c.viewport;
        let (vx0, vy0) = (v.top_left.x, v.top_left.y);
        let vx1 = vx0 + v.size.width as i32 - 1;
        let vy1 = vy0 + v.size.height as i32 - 1;
        // A point whose centre is outside the viewport is skipped entirely.
        if !v.contains(Point::new(p.x, p.y)) {
            return;
        }
        let r = c.line as i32 / 2;
        let cap = c.cap as i32;
        // Caps are centred; an even one has its extra pixel left or above.
        let (before, after) = (cap / 2, (cap - 1) / 2);
        // The whisker is clipped to the viewport. If both ends then share a
        // pixel row, it is drawn like a zero-length `Line`: one column wide and
        // as tall as the stroke.
        let (top, bottom) = (p.top.max(vy0), p.bottom.min(vy1));
        let (side, above) = if top == bottom { (0, r) } else { (r, 0) };
        let whisker = edges(p.x - side, top - above, p.x + side, bottom + above);
        frame.paint(whisker, v, COLOR);
        for end in [p.top, p.bottom] {
            // No cap where the whisker is cut off.
            if cap > 0 && end >= vy0 && end <= vy1 {
                let across = edges(p.x - before, end - r, p.x + after, end + r);
                frame.paint(across, v, COLOR);
            }
        }
        if bar.x_error.is_some() {
            frame.paint(edges(p.left, p.y - r, p.right, p.y + r), v, COLOR);
            for end in [p.left, p.right] {
                if cap > 0 && end >= vx0 && end <= vx1 {
                    let across = edges(end - r, p.y - before, end + r, p.y + after);
                    frame.paint(across, v, COLOR);
                }
            }
        }
    }

    /// `[min_x, max_x, min_y, max_y]` of the values with their errors.
    fn data_bounds(bars: &[Bar]) -> [i32; 4] {
        let x = |b: &Bar| b.x_error.unwrap_or((0, 0));
        [
            bars.iter().map(|b| b.x - x(b).0).min().unwrap(),
            bars.iter().map(|b| b.x + x(b).1).max().unwrap(),
            bars.iter().map(|b| b.y - b.y_error.0).min().unwrap(),
            bars.iter().map(|b| b.y + b.y_error.1).max().unwrap(),
        ]
    }

    fn check(c: &Case) -> Result<(), TestCaseError> {
        let value = |k: i32| (k + c.scale.1) as f32 * c.scale.0;
        let extent = |k: i32| k as f32 * c.scale.0;
        let point = |b: &Bar| {
            let mut error = ErrorValue::asymmetric(extent(b.y_error.0), extent(b.y_error.1));
            if let Some((lo, hi)) = b.x_error {
                error = error.with_x_asymmetric(extent(lo), extent(hi));
            }
            ErrorPoint::new(Point2D::new(value(b.x), value(b.y)), error)
        };
        let [min_x, max_x, min_y, max_y] = c.bounds.unwrap_or_else(|| data_bounds(&c.bars));
        let bounds = DataBounds {
            min_x: value(min_x),
            max_x: value(max_x),
            min_y: value(min_y),
            max_y: value(max_y),
        };

        let mut all = ErrorBarData::<8>::new();
        for b in &c.bars {
            all.push(point(b)).unwrap();
        }
        let mut builder = ErrorBarRenderer::<Rgb888>::builder()
            .color(COLOR)
            .line_width(c.line)
            .cap_width(c.cap)
            .margins(c.margins);
        if c.bounds.is_some() {
            builder = builder.bounds(bounds);
        } else {
            let got = all.bounds().unwrap();
            prop_assert_eq!(
                (got.min_x, got.max_x, got.min_y, got.max_y),
                (bounds.min_x, bounds.max_x, bounds.min_y, bounds.max_y)
            );
        }
        let renderer = builder.build();

        // The minimum lies on the left or bottom pixel of the plot area and the
        // maximum on the right or top one. A range without width is drawn in
        // the middle.
        let (left, top, width, height) = plot(c.viewport, c.margins);
        let columns = |k: i32| -> Vec<i32> {
            let o = offsets(k, min_x, max_x, width);
            o.iter().map(|o| left + o).collect()
        };
        let rows = |k: i32| -> Vec<i32> {
            let o = offsets(k, min_y, max_y, height);
            o.iter().map(|o| top + height - 1 - o).collect()
        };

        // Each bar alone must be one of the pictures the rounding allows.
        let mut together = Frame::around(c.viewport);
        for b in &c.bars {
            let mut one = ErrorBarData::<8>::new();
            one.push(point(b)).unwrap();
            let mut drawn = Frame::around(c.viewport);
            renderer
                .draw_with_bounds(&one, c.viewport, &bounds, &mut drawn)
                .unwrap();

            let (xl, xh) = b.x_error.unwrap_or((0, 0));
            let choices = [
                columns(b.x),
                rows(b.y),
                rows(b.y + b.y_error.1),
                rows(b.y - b.y_error.0),
                columns(b.x - xl),
                columns(b.x + xh),
            ];
            let combinations: usize = choices.iter().map(Vec::len).product();
            let mut nearest = None;
            let found = (0..combinations).any(|mut i| {
                let [x, y, top, bottom, left, right] = choices.each_ref().map(|c| {
                    let v = c[i % c.len()];
                    i /= c.len();
                    v
                });
                let placed = Placed {
                    x,
                    y,
                    top,
                    bottom,
                    left,
                    right,
                };
                let mut expected = Frame::around(c.viewport);
                paint(c, *b, placed, &mut expected);
                let same = drawn == expected;
                nearest.get_or_insert((placed, expected));
                same
            });
            if !found {
                let (placed, expected) = nearest.unwrap();
                prop_assert!(
                    false,
                    "{b:?} as {placed:?}: {}",
                    drawn.first_difference(&expected).unwrap()
                );
            }
            for p in drawn.area.points() {
                if let Some(color) = drawn.get(p) {
                    together.set(p, color);
                }
            }
        }

        // Drawing all points at once, with the renderer's own bounds, gives the
        // same picture.
        let mut drawn = Frame::around(c.viewport);
        renderer.draw(&all, c.viewport, &mut drawn).unwrap();
        prop_assert_eq!(drawn.first_difference(&together), None);
        Ok(())
    }

    proptest! {
        #[test]
        fn whiskers_and_caps_end_at_the_values(c in case()) {
            check(&c)?;
        }
    }
}
