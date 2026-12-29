//! Random error bar charts against a reference that works the pictures out in
//! `f64` from the documentation of `ErrorBarRenderer`.
//!
//! Every chart comes from a seed, which a failure prints with the chart. There
//! are two kinds. In an exact chart every value, sum and position is a whole
//! number of `f32` steps and pixels, on a linear scale of any size, so every
//! rectangle must be the expected one. In a rounded chart an end may be 1.01
//! pixels from its exact place.
#![cfg(feature = "error-bars")]

use embedded_charts::chart::traits::Margins;
use embedded_charts::chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue};
use embedded_charts::data::{DataBounds, Point2D};
use embedded_graphics::{pixelcolor::BinaryColor, prelude::*, primitives::Rectangle};

const CHARTS: u64 = 20_000;
const POINTS: usize = 8;

/// SplitMix64.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// `lo..=hi`
    fn int(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % (hi - lo + 1) as u64) as i64
    }

    /// `lo..hi`
    fn real(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn one_in(&mut self, n: i64) -> bool {
        self.int(1, n) == 1
    }

    fn pick<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.int(0, of.len() as i64 - 1) as usize]
    }
}

/// Settings of one chart. `bounds` is `min_x, max_x, min_y, max_y`; without
/// them the renderer takes those of the data.
#[derive(Debug)]
struct Chart {
    exact: bool,
    points: Vec<ErrorPoint>,
    bounds: Option<[f32; 4]>,
    size: (u32, u32),
    /// `top, right, bottom, left`
    margins: [u32; 4],
    line_width: u32,
    cap_width: u32,
}

/// The values of one axis of an exact chart: `base + k * step`.
#[derive(Clone, Copy)]
struct Scale {
    base: f64,
    step: f64,
}

impl Scale {
    fn random(random: &mut Random) -> Self {
        let power = |n: i32| 2.0_f64.powi(n);
        // The range is `base..base + 64 * step`. It is wider than `f32::MAX` in
        // the last case, and narrow for its values where `base` is not 0.
        if random.one_in(6) {
            return Self {
                base: -power(127),
                step: power(122),
            };
        }
        let step = random.pick(&[1.0, 0.25, power(-100), power(100), power(-20)]);
        let base = random.pick(&[0.0, 0.0, power(20), -power(20)]) * step;
        Self { base, step }
    }

    fn value(self, k: i64) -> f32 {
        (self.base + k as f64 * self.step) as f32
    }

    fn extent(self, k: i64) -> f32 {
        (k as f64 * self.step) as f32
    }
}

/// What the public fields allow besides a proper extent.
fn odd_extent(random: &mut Random, extent: f32) -> f32 {
    if random.one_in(12) {
        random.pick(&[f32::INFINITY, f32::NAN, -1.0, 0.0])
    } else {
        extent
    }
}

/// A symmetric or asymmetric y error, without an x error or with either kind.
fn error(random: &mut Random, mut y: [f32; 2], x: Option<[f32; 2]>) -> ErrorValue {
    if random.one_in(3) {
        y[1] = y[0];
    }
    let y = y.map(|e| odd_extent(random, e));
    let x = x.map(|mut x| {
        if random.one_in(3) {
            x[1] = x[0];
        }
        let x = x.map(|e| odd_extent(random, e));
        (x[0], x[1])
    });
    ErrorValue {
        y_minus: y[0],
        y_plus: y[1],
        x,
    }
}

/// Margins, and a viewport with a plot area of `plot` pixels.
fn frame(random: &mut Random, plot: (u32, u32)) -> ([u32; 4], (u32, u32)) {
    let m = [(); 4].map(|_| random.pick(&[0, 0, 1, 3, 10, 40]));
    let mut size = (plot.0 + m[1] + m[3], plot.1 + m[0] + m[2]);
    if random.one_in(30) {
        // No plot area.
        size.0 = random.int(0, i64::from(m[1] + m[3])) as u32;
    }
    (m, size)
}

fn exact_chart(random: &mut Random) -> (Vec<ErrorPoint>, Option<[f32; 4]>, (u32, u32)) {
    let (sx, sy) = (Scale::random(random), Scale::random(random));
    let automatic = random.one_in(2);
    let mut points = Vec::new();
    if automatic {
        // These two fix the bounds of the data at 0..64.
        for k in [0, 64] {
            let point = Point2D::new(sx.value(k), sy.value(k));
            points.push(ErrorPoint::new(point, ErrorValue::symmetric(0.0)));
        }
    }
    for _ in 0..random.int(1, POINTS as i64 - 2) {
        // Outside 0..64 too, but not beyond `f32` on the widest scale.
        let value = |random: &mut Random, s: Scale| {
            if automatic || s.base < -1e38 {
                random.int(0, 64)
            } else {
                random.int(-24, 88)
            }
        };
        let (x, y) = (value(random, sx), value(random, sy));
        // With automatic bounds every end stays within 0..64.
        let extents = |random: &mut Random, v: i64, s: Scale| {
            let (low, high) = if automatic { (v, 64 - v) } else { (48, 48) };
            [low, high].map(|most| s.extent(random.int(0, most.min(48))))
        };
        let ey = extents(random, y, sy);
        let ex = extents(random, x, sx);
        let ex = (!random.one_in(3)).then_some(ex);
        let mut error = error(random, ey, ex);
        if automatic {
            // A copy of one side onto the other could leave the range.
            let fit = |e: f32, v: i64, s: Scale| {
                if e.is_finite() {
                    e.min(s.extent(v))
                } else {
                    e
                }
            };
            error.y_minus = fit(error.y_minus, y, sy);
            error.y_plus = fit(error.y_plus, 64 - y, sy);
            error.x = error
                .x
                .map(|(lo, hi)| (fit(lo, x, sx), fit(hi, 64 - x, sx)));
        }
        let point = Point2D::new(sx.value(x), sy.value(y));
        points.push(ErrorPoint::new(point, error));
    }
    let bounds = (!automatic).then(|| {
        let mut side = |s: Scale| {
            let (lo, hi) = (s.value(0), s.value(64));
            if random.one_in(12) {
                random.pick(&[(lo, lo), (hi, lo)])
            } else {
                (lo, hi)
            }
        };
        let ((x0, x1), (y0, y1)) = (side(sx), side(sy));
        [x0, x1, y0, y1]
    });
    // `64 * n + 1` pixels put every `k` on a whole pixel.
    let plot = |random: &mut Random| random.pick(&[1, 65, 65, 129, 193]);
    (points, bounds, (plot(random), plot(random)))
}

fn rounded_chart(random: &mut Random) -> (Vec<ErrorPoint>, Option<[f32; 4]>, (u32, u32)) {
    // Centre and width of an axis: ordinary, narrow and wide ones.
    const AXES: [(f64, f64); 12] = [
        (5.0, 10.0),
        (0.3, 0.7),
        (-40.0, 250.0),
        (20.0, 2.0e-4),
        (-20.0, 5.0e-4),
        (1000.0, 1.0e-2),
        (1.0e6, 7.0),
        (0.0, 1.0e-20),
        (0.0, 1.0e30),
        (0.0, 4.0e37),
        (1.0e20, 3.0e19),
        (-7.0, 3.0e-3),
    ];
    let (ax, ay) = (random.pick(&AXES), random.pick(&AXES));
    let value = |random: &mut Random, (centre, width): (f64, f64)| {
        (centre + width * random.real(-0.7, 0.7)) as f32
    };
    let mut points = Vec::new();
    for _ in 0..random.int(1, POINTS as i64) {
        let mut x = value(random, ax);
        let mut y = value(random, ay);
        if random.one_in(25) {
            x = random.pick(&[f32::NAN, f32::INFINITY]);
        }
        if random.one_in(25) {
            y = random.pick(&[f32::NAN, f32::NEG_INFINITY]);
        }
        let extents = |random: &mut Random, width: f64| {
            [(); 2].map(|_| (width * random.real(0.0, 0.4)) as f32)
        };
        let ey = extents(random, ay.1);
        let ex = extents(random, ax.1);
        let ex = (!random.one_in(3)).then_some(ex);
        points.push(ErrorPoint::new(Point2D::new(x, y), error(random, ey, ex)));
    }
    let bounds = (!random.one_in(2)).then(|| {
        let side = |(centre, width): (f64, f64)| {
            ((centre - width / 2.0) as f32, (centre + width / 2.0) as f32)
        };
        let ((x0, x1), (y0, y1)) = (side(ax), side(ay));
        let mut bounds = [x0, x1, y0, y1];
        if random.one_in(40) {
            bounds[random.int(0, 3) as usize] = random.pick(&[f32::NAN, f32::INFINITY]);
        }
        bounds
    });
    let plot = |random: &mut Random| {
        if random.one_in(20) {
            1
        } else {
            random.int(2, 240) as u32
        }
    };
    (points, bounds, (plot(random), plot(random)))
}

fn chart(random: &mut Random) -> Chart {
    let exact = random.one_in(2);
    let (points, bounds, plot) = if exact {
        exact_chart(random)
    } else {
        rounded_chart(random)
    };
    let (margins, size) = frame(random, plot);
    Chart {
        exact,
        points,
        bounds,
        size,
        margins,
        line_width: random.pick(&[0, 1, 1, 1, 2, 3, 4, 8, 5000]),
        cap_width: random.pick(&[0, 1, 2, 3, 4, 5, 6, 9, 30, u32::MAX]),
    }
}

/// A display at `window` that fills the part of a rectangle that lies on it, as
/// many drivers do.
struct Display {
    window: Rectangle,
    fills: Vec<Rectangle>,
}

impl Dimensions for Display {
    fn bounding_box(&self) -> Rectangle {
        self.window
    }
}

impl DrawTarget for Display {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<BinaryColor>>>(
        &mut self,
        _: I,
    ) -> Result<(), Self::Error> {
        panic!("whiskers and caps are rectangles");
    }

    fn fill_solid(&mut self, area: &Rectangle, _: BinaryColor) -> Result<(), Self::Error> {
        // Panics if the driver cannot work out the visible part.
        let _ = area.intersection(&self.window);
        self.fills.push(*area);
        Ok(())
    }
}

/// First and last column and row: `[x0, y0, x1, y1]`.
type Corners = [i64; 4];

fn corners(r: &Rectangle) -> Corners {
    let (x, y) = (i64::from(r.top_left.x), i64::from(r.top_left.y));
    [
        x,
        y,
        x + i64::from(r.size.width) - 1,
        y + i64::from(r.size.height) - 1,
    ]
}

/// Draws the chart with its viewport at `(x, y)` and returns the fills, which
/// all lie inside the viewport.
fn draw(chart: &Chart, x: i32, y: i32) -> Vec<Corners> {
    let mut data = ErrorBarData::<POINTS>::new();
    for p in &chart.points {
        data.push(*p).unwrap();
    }
    let [top, right, bottom, left] = chart.margins;
    let renderer = ErrorBarRenderer::builder()
        .color(BinaryColor::On)
        .line_width(chart.line_width)
        .cap_width(chart.cap_width)
        .margins(Margins {
            top,
            right,
            bottom,
            left,
        });
    let renderer = match chart.bounds {
        Some([min_x, max_x, min_y, max_y]) => renderer.bounds(DataBounds {
            min_x,
            max_x,
            min_y,
            max_y,
        }),
        None => renderer,
    }
    .build();
    let (width, height) = chart.size;
    let viewport = Rectangle::new(Point::new(x, y), Size::new(width, height));
    let on_screen = |v: i32, len: u32| v.min(i32::MAX - len as i32);
    let mut display = Display {
        window: Rectangle::new(
            Point::new(on_screen(x, width), on_screen(y, height)),
            viewport.size,
        ),
        fills: Vec::new(),
    };
    renderer.draw(&data, viewport, &mut display).unwrap();

    let fills: Vec<Corners> = display.fills.iter().map(corners).collect();
    let [vx0, vy0, vx1, vy1] = corners(&viewport);
    for f in &fills {
        assert!(
            f[0] >= vx0 && f[1] >= vy0 && f[2] <= vx1 && f[3] <= vy1,
            "{f:?} leaves the viewport"
        );
        assert!(f[0] <= f[2] && f[1] <= f[3], "empty fill {f:?}");
    }
    fills
}

/// The first and last position something may have.
#[derive(Debug, Clone, Copy)]
struct Span(i64, i64);

impl Span {
    fn at(v: i64) -> Self {
        Self(v, v)
    }

    fn add(self, d: i64) -> Self {
        Self(self.0 + d, self.1 + d)
    }

    fn at_least(self, v: i64) -> Self {
        Self(self.0.max(v), self.1.max(v))
    }

    fn at_most(self, v: i64) -> Self {
        Self(self.0.min(v), self.1.min(v))
    }

    fn holds(self, v: i64) -> bool {
        self.0 <= v && v <= self.1
    }

    /// Whether it is inside `lo..=hi`: surely, and possibly.
    fn inside(self, lo: i64, hi: i64) -> (bool, bool) {
        (self.0 >= lo && self.1 <= hi, self.1 >= lo && self.0 <= hi)
    }
}

/// One expected rectangle, `[x0, y0, x1, y1]`, in one of two forms, which may be
/// missing where rounding decides.
#[derive(Debug)]
struct Element {
    forms: Vec<[Span; 4]>,
    optional: bool,
}

impl Element {
    fn matches(&self, fill: &Corners) -> bool {
        self.forms
            .iter()
            .any(|form| form.iter().zip(fill).all(|(s, &v)| s.holds(v)))
    }
}

/// One axis: its range, its plot length and whether the range is that of the
/// data.
struct Axis {
    lo: f64,
    hi: f64,
    len: i64,
    own: bool,
}

impl Axis {
    /// Offset of a value from the lower bound in pixels.
    fn offset(&self, v: f64, exact: bool) -> Span {
        let empty = self.hi <= self.lo;
        let place = if empty {
            0.5
        } else {
            (v - self.lo) / (self.hi - self.lo)
        };
        let want = place * (self.len - 1) as f64;
        // The outermost ends of the data lie on the edges.
        let edge = self.own && (v == self.lo || v == self.hi);
        if exact || edge || empty || self.len == 1 {
            Span::at(want as i64)
        } else {
            Span((want - 1.01).ceil() as i64, (want + 1.01).floor() as i64)
        }
    }
}

/// The rectangles of the chart with its viewport at (0, 0), in drawing order:
/// per point the y whisker, its top and bottom cap, the x whisker and its left
/// and right cap.
fn expected(chart: &Chart) -> Vec<Element> {
    let [top, right, bottom, left] = chart.margins.map(i64::from);
    let (width, height) = (i64::from(chart.size.0), i64::from(chart.size.1));
    let (plot_w, plot_h) = (width - left - right, height - top - bottom);
    let mut out = Vec::new();
    let not_finite = |b: [f32; 4]| b.iter().any(|v| !v.is_finite());
    if plot_w <= 0 || plot_h <= 0 || chart.line_width == 0 || chart.bounds.is_some_and(not_finite) {
        return out;
    }
    let shown: Vec<&ErrorPoint> = chart
        .points
        .iter()
        .filter(|p| p.point.x.is_finite() && p.point.y.is_finite())
        .collect();
    // NaN and negative extents count as 0.
    let mag = |e: f32| if e > 0.0 { f64::from(e) } else { 0.0 };
    let extents = |p: &ErrorPoint| {
        let x = p.error.x.map(|(lo, hi)| [mag(lo), mag(hi)]);
        ([mag(p.error.y_minus), mag(p.error.y_plus)], x)
    };
    // Given bounds, or those of the data: exact, without infinite extents. Given
    // bounds that equal those of the data, rounded to `f32`, stand for them.
    let axis = |in_y: bool, len: i64| {
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for p in &shown {
            let (ey, ex) = extents(p);
            let (v, e) = if in_y {
                (p.point.y, ey)
            } else {
                (p.point.x, ex.unwrap_or([0.0; 2]))
            };
            let finite = |e: f64| if e.is_finite() { e } else { 0.0 };
            lo = lo.min(f64::from(v) - finite(e[0]));
            hi = hi.max(f64::from(v) + finite(e[1]));
        }
        if let Some(b) = chart.bounds {
            let i = if in_y { 2 } else { 0 };
            if (b[i], b[i + 1]) != (lo as f32, hi as f32) {
                return Axis {
                    lo: b[i].into(),
                    hi: b[i + 1].into(),
                    len,
                    own: false,
                };
            }
        }
        // The bounds are `f32`: an error below their steps can leave them
        // empty, and every value is then drawn in the middle.
        if hi as f32 <= lo as f32 {
            hi = lo;
        }
        Axis {
            lo,
            hi,
            len,
            own: true,
        }
    };
    let (ax, ay) = (axis(false, plot_w), axis(true, plot_h));

    let (last_x, last_y) = (width - 1, height - 1);
    let w = i64::from(chart.line_width.min(4096));
    let before = i64::from(chart.cap_width / 2);
    let after = i64::from(chart.cap_width.saturating_sub(1) / 2);
    let clip = |[x0, y0, x1, y1]: [Span; 4]| {
        [
            x0.at_least(0),
            y0.at_least(0),
            x1.at_most(last_x),
            y1.at_most(last_y),
        ]
    };
    // A styled `Line` of `embedded-graphics`, drawn rightwards or downwards.
    let across =
        |x0: Span, x1: Span, y: Span| clip([x0, y.add(-(w / 2)), x1, y.add(w - 1 - w / 2)]);
    let down = |x: Span, y0: Span, y1: Span| {
        clip([x.add(-((w - 1) / 2)), y0, x.add(w - 1 - (w - 1) / 2), y1])
    };

    for p in &shown {
        let x_at = |v: f64| {
            // An infinite end runs to the viewport edge, except where all
            // values share a pixel.
            if v.is_infinite() && ax.hi > ax.lo && plot_w > 1 {
                Span::at(if v > 0.0 { last_x + 1 } else { -1 })
            } else {
                let v = if v.is_finite() { v } else { ax.lo };
                ax.offset(v, chart.exact).add(left)
            }
        };
        let y_at = |v: f64| {
            if v.is_infinite() && ay.hi > ay.lo && plot_h > 1 {
                Span::at(if v > 0.0 { -1 } else { last_y + 1 })
            } else {
                let v = if v.is_finite() { v } else { ay.lo };
                let off = ay.offset(v, chart.exact);
                let base = top + plot_h - 1;
                Span(base - off.1, base - off.0)
            }
        };
        let (x, y) = (f64::from(p.point.x), f64::from(p.point.y));
        let (cx, cy) = (x_at(x), y_at(y));
        let (sure_x, may_x) = cx.inside(0, last_x);
        let (sure_y, may_y) = cy.inside(0, last_y);
        if !(may_x && may_y) {
            continue;
        }
        let point_optional = !(sure_x && sure_y);
        let mut push = |forms: Vec<[Span; 4]>, optional: bool| {
            let possible = |f: &[Span; 4]| f[0].0 <= f[2].1 && f[1].0 <= f[3].1;
            let sure = |f: &[Span; 4]| f[0].1 <= f[2].0 && f[1].1 <= f[3].0;
            let forms: Vec<_> = forms.into_iter().filter(possible).collect();
            if !forms.is_empty() {
                let optional = optional || point_optional || !forms.iter().any(sure);
                out.push(Element { forms, optional });
            }
        };

        let (ey, ex) = extents(p);
        let (y_top, y_bottom) = (y_at(y + ey[1]), y_at(y - ey[0]));
        let (ty, by) = (y_top.at_least(0), y_bottom.at_most(last_y));
        let mut forms = Vec::new();
        // A line of one pixel counts as horizontal.
        if ty.0 <= by.1 && by.0 <= ty.1 {
            forms.push(across(cx, cx, Span(ty.0.max(by.0), ty.1.min(by.1))));
        }
        if ty.0 < by.1 {
            forms.push(down(cx, ty, by));
        }
        push(forms, false);
        if chart.cap_width > 0 {
            for end in [y_top, y_bottom] {
                let (sure, may) = end.inside(0, last_y);
                if may {
                    let cap = across(cx.add(-before), cx.add(after), end);
                    push(vec![cap], !sure);
                }
            }
        }
        if let Some(ex) = ex {
            let (l, r) = (x_at(x - ex[0]), x_at(x + ex[1]));
            push(vec![across(l, r, cy)], false);
            if chart.cap_width > 0 {
                for end in [l, r] {
                    let (sure, may) = end.inside(0, last_x);
                    if may {
                        let cap = down(end, cy.add(-before), cy.add(after));
                        push(vec![cap], !sure);
                    }
                }
            }
        }
    }
    out
}

/// Whether the fills are the elements in order, leaving out only optional ones.
fn matching(elements: &[Element], fills: &[Corners]) -> bool {
    // `done[n]`: the elements so far can make the first `n` fills.
    let mut done = vec![false; fills.len() + 1];
    done[0] = true;
    for element in elements {
        for n in (0..=fills.len()).rev() {
            done[n] = (done[n] && element.optional)
                || (n > 0 && done[n - 1] && element.matches(&fills[n - 1]));
        }
    }
    done[fills.len()]
}

/// Prints the chart if a check or the library panics.
struct Report<'a>(u64, &'a Chart);

impl Drop for Report<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("seed {}: {:#?}", self.0, self.1);
        }
    }
}

fn for_charts(mut check: impl FnMut(&Chart, &mut Random)) {
    for seed in 0..CHARTS {
        let mut random = Random(seed);
        let chart = chart(&mut random);
        let _report = Report(seed, &chart);
        check(&chart, &mut random);
    }
}

#[test]
fn random_charts_look_as_documented() {
    let (mut exact, mut rounded) = (0, 0);
    for_charts(|chart, _| {
        let fills = draw(chart, 0, 0);
        let elements = expected(chart);
        assert!(
            matching(&elements, &fills),
            "drawn [x0, y0, x1, y1]: {fills:?}\nexpected: {elements:#?}"
        );
        if chart.exact {
            exact += fills.len();
        } else {
            rounded += fills.len();
        }
    });
    assert!(
        exact > 10_000 && rounded > 10_000,
        "too little drawn: {exact} exact and {rounded} rounded fills"
    );
}

/// A chart moved to the first or over the last coordinates makes the same
/// fills, moved, without what lies past the last one.
#[test]
fn random_charts_moved_to_the_i32_limits_look_the_same() {
    let mut moved_fills = 0;
    for_charts(|chart, random| {
        let near = draw(chart, 0, 0);
        let mut place = |len: u32| {
            if random.one_in(2) {
                i32::MIN + random.int(0, 3) as i32
            } else {
                i32::MAX - random.int(0, i64::from(len) + 3) as i32
            }
        };
        let (x, y) = (place(chart.size.0), place(chart.size.1));
        let (dx, dy) = (i64::from(x), i64::from(y));
        // Rectangles end before `i32::MAX`.
        let last = i64::from(i32::MAX) - 1;
        let want: Vec<Corners> = near
            .iter()
            .map(|f| {
                [
                    f[0] + dx,
                    f[1] + dy,
                    (f[2] + dx).min(last),
                    (f[3] + dy).min(last),
                ]
            })
            .filter(|f| f[0] <= f[2] && f[1] <= f[3])
            .collect();
        let far = draw(chart, x, y);
        assert_eq!(far, want, "moved to ({x}, {y})");
        moved_fills += far.len();
    });
    assert!(moved_fills > 5_000, "only {moved_fills} fills");
}
