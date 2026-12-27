//! Random sequences of all the operations that change a `RingBuffer`, compared
//! after every step with a model that keeps the points in a `Vec`: length,
//! order, bounds and moving average, in every overflow mode.
//!
//! The seeds are fixed. A failure prints the seed, the step and the operation.
//! Nothing here depends on the math backend.

use embedded_charts::data::{OverflowMode, Point2D, PointRingBuffer, RingBufferConfig};

const SEQUENCES: u64 = 60;
const STEPS: usize = 150;

/// SplitMix64
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % n as u64) as usize
    }
}

/// One coordinate. Each sequence keeps to one kind of value per axis, so that
/// NaN and the infinities do not hide everything else.
fn value(rng: &mut Rng, kind: usize, step: usize) -> f32 {
    const ZEROS: [f32; 4] = [-0.0, 0.0, -1.0, 1.0];
    const LARGE: [f32; 6] = [f32::MAX, f32::MIN, 3.0e38, -3.0e38, 1.0, -0.0];
    const TINY: [f32; 6] = [1.0e-45, -1.0e-45, f32::MIN_POSITIVE, -7.0e-39, 0.0, -0.0];
    const NOT_FINITE: [f32; 6] = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::MAX,
        -0.0,
        2.5,
    ];
    match kind {
        0 => [-0.0, 0.0][rng.below(2)],
        1 => ZEROS[rng.below(ZEROS.len())],
        2 => LARGE[rng.below(LARGE.len())],
        3 => TINY[rng.below(TINY.len())],
        4 => NOT_FINITE[rng.below(NOT_FINITE.len())],
        // Ordinary readings with fractions
        5 => (rng.below(20_001) as f32 - 10_000.0) / 97.0,
        // Rising, like sample times
        6 => step as f32 * 0.25,
        // Falling
        _ => -(step as f32),
    }
}

#[derive(Debug)]
enum Op {
    Push(Point2D),
    PushPoint(Point2D),
    Extend(Vec<Point2D>),
    Pop,
    Clear,
}

/// What `RingBuffer` documents, on a `Vec` in time order.
struct Model {
    points: Vec<Point2D>,
    /// Slot of the oldest point, which gives the storage order
    oldest_slot: usize,
    /// min_x, max_x, min_y, max_y
    bounds: Option<[f32; 4]>,
    capacity: usize,
    mode: OverflowMode,
    track_bounds: bool,
}

/// The bounds of `points`: NaN is ignored unless there is no number at all, and
/// a zero is `+0.0`.
fn bounds_of(points: &[Point2D]) -> [f32; 4] {
    let limit = |coordinate: fn(&Point2D) -> f32, pick: fn(f32, f32) -> f32| {
        let numbers = points.iter().map(coordinate).filter(|v| !v.is_nan());
        numbers.reduce(pick).map_or(f32::NAN, |v| v + 0.0)
    };
    [
        limit(|p| p.x, f32::min),
        limit(|p| p.x, f32::max),
        limit(|p| p.y, f32::min),
        limit(|p| p.y, f32::max),
    ]
}

/// Equality in which NaN equals NaN.
fn same(a: f32, b: f32) -> bool {
    a == b || (a.is_nan() && b.is_nan())
}

impl Model {
    /// After `removed` left: recompute the bounds if it lay on one of them.
    fn removed(&mut self, removed: Point2D) -> bool {
        let coordinates = [removed.x, removed.x, removed.y, removed.y];
        let on_a_bound = self
            .bounds
            .is_some_and(|b| b.into_iter().zip(coordinates).any(|(a, c)| same(a, c)));
        if on_a_bound {
            self.bounds = Some(bounds_of(&self.points));
        }
        on_a_bound
    }

    /// Whether the point was accepted.
    fn push(&mut self, point: Point2D, extends_bounds: bool) -> bool {
        let full = self.points.len() == self.capacity;
        if self.capacity == 0 || (full && self.mode == OverflowMode::Reject) {
            return false;
        }
        self.points.push(point);
        let mut rescanned = false;
        if full {
            let evicted = self.points.remove(0);
            self.oldest_slot = (self.oldest_slot + 1) % self.capacity;
            rescanned = self.removed(evicted);
        }
        if extends_bounds && self.track_bounds && !rescanned {
            self.bounds = Some(match self.bounds {
                Some([min_x, max_x, min_y, max_y]) => bounds_of(&[
                    Point2D::new(min_x, min_y),
                    Point2D::new(max_x, max_y),
                    point,
                ]),
                None => bounds_of(&[point]),
            });
        }
        true
    }

    fn pop(&mut self) -> Option<Point2D> {
        if self.points.is_empty() {
            return None;
        }
        let point = self.points.remove(0);
        self.oldest_slot = 0;
        if self.points.is_empty() {
            self.bounds = None;
        } else {
            self.removed(point);
        }
        Some(point)
    }

    fn clear(&mut self) {
        self.points.clear();
        self.oldest_slot = 0;
        self.bounds = None;
    }
}

/// Points as bits, so that `-0.0` differs from `0.0` and NaN equals itself.
fn bits<'a>(points: impl IntoIterator<Item = &'a Point2D>) -> Vec<[u32; 2]> {
    points
        .into_iter()
        .map(|p| [p.x.to_bits(), p.y.to_bits()])
        .collect()
}

/// Compare one coordinate of a moving average with its window.
fn check_average(got: f32, window: &[f32]) {
    let infinity = |sign: f32| window.contains(&(sign * f32::INFINITY));
    if window.iter().any(|v| v.is_nan()) || (infinity(1.0) && infinity(-1.0)) {
        assert!(got.is_nan(), "{got:e} for {window:?}");
    } else if infinity(1.0) || infinity(-1.0) {
        let sign = if infinity(1.0) { 1.0 } else { -1.0 };
        assert_eq!(got, sign * f32::INFINITY, "{window:?}");
    } else if window.iter().all(|v| v.to_bits() == window[0].to_bits()) {
        // Equal values give that value, the sign of a zero included.
        assert_eq!(got.to_bits(), window[0].to_bits(), "{got:e} for {window:?}");
    } else {
        let values = window.iter().map(|&v| f64::from(v));
        let mean = values.clone().sum::<f64>() / window.len() as f64;
        let low = values.clone().fold(f64::INFINITY, f64::min);
        let high = values.clone().fold(f64::NEG_INFINITY, f64::max);
        // One `f32` step of the largest value, or the smallest `f32`.
        let size = low.abs().max(high.abs());
        let tolerance = size * f64::from(f32::EPSILON) + f64::from(f32::from_bits(1));
        let got = f64::from(got);
        assert!(low <= got && got <= high, "{got:e} outside {window:?}");
        assert!(
            (got - mean).abs() <= tolerance,
            "{got:e}, f64 {mean:e} for {window:?}"
        );
    }
}

fn check<const N: usize>(buffer: &PointRingBuffer<N>, model: &Model, rng: &mut Rng) {
    let points = &model.points;
    let len = points.len();
    assert_eq!(buffer.len(), len, "length");
    assert_eq!(buffer.is_empty(), len == 0, "is_empty");
    assert_eq!(buffer.is_full(), len == N, "is_full");

    let in_time_order = bits(points);
    assert_eq!(
        bits(buffer.iter_chronological()),
        in_time_order,
        "time order"
    );
    let mut in_storage_order = in_time_order.clone();
    in_storage_order.rotate_right(model.oldest_slot);
    assert_eq!(bits(buffer.iter()), in_storage_order, "storage order");
    assert_eq!(bits(buffer.peek()), bits(points.first()), "peek");
    assert_eq!(bits(buffer.peek_newest()), bits(points.last()), "newest");

    let bounds = buffer
        .bounds()
        .map(|b| [b.min_x, b.max_x, b.min_y, b.max_y]);
    // A limit is never `-0.0`, so only NaN needs more than the bits.
    let limits =
        |b: Option<[f32; 4]>| b.map(|b| b.map(|v| if v.is_nan() { u32::MAX } else { v.to_bits() }));
    assert_eq!(
        limits(bounds),
        limits(model.bounds),
        "bounds {bounds:?}, model {:?}",
        model.bounds
    );

    // The whole buffer and one other window, which may be empty or too long.
    for window in [N, rng.below(len + 3)] {
        let newest = &points[len - window.min(len)..];
        assert_eq!(
            bits(buffer.recent(window)),
            bits(newest),
            "recent({window})"
        );
        let average = buffer.moving_average(window);
        assert_eq!(
            average.is_none(),
            newest.is_empty(),
            "moving_average({window})"
        );
        if let Some(average) = average {
            let x: Vec<f32> = newest.iter().map(|p| p.x).collect();
            let y: Vec<f32> = newest.iter().map(|p| p.y).collect();
            check_average(average.x, &x);
            check_average(average.y, &y);
        }
    }
}

/// Says where a failed assertion, or a panic of the library, happened.
struct Context<'a> {
    capacity: usize,
    mode: OverflowMode,
    seed: u64,
    step: usize,
    op: &'a Op,
}

impl Drop for Context<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!(
                "failed with capacity {}, {:?}, seed {}, step {}, {:?}",
                self.capacity, self.mode, self.seed, self.step, self.op
            );
        }
    }
}

fn run<const N: usize>() {
    for mode in [
        OverflowMode::Overwrite,
        OverflowMode::Reject,
        OverflowMode::Callback,
    ] {
        for seed in 0..SEQUENCES {
            let mut rng = Rng(seed);
            let kinds = [rng.below(8), rng.below(8)];
            let track_bounds = rng.below(8) != 0;
            // Percent of the steps: without `pop` the buffer stays full.
            let pops = [0, 5, 30][rng.below(3)];
            // Some sequences use `push_point` only, whose bounds are exact.
            let only_push_point = rng.below(3) == 0;

            let config = RingBufferConfig::new()
                .with_overflow_mode(mode)
                .with_track_bounds(track_bounds);
            let mut buffer = PointRingBuffer::<N>::with_config(config);
            let mut model = Model {
                points: Vec::new(),
                oldest_slot: 0,
                bounds: None,
                capacity: N,
                mode,
                track_bounds,
            };

            for step in 0..STEPS {
                let point = |rng: &mut Rng| {
                    Point2D::new(value(rng, kinds[0], step), value(rng, kinds[1], step))
                };
                let op = match rng.below(100) {
                    n if n < pops => Op::Pop,
                    99 => Op::Clear,
                    _ if only_push_point => Op::PushPoint(point(&mut rng)),
                    n if n < 40 => Op::Push(point(&mut rng)),
                    n if n < 45 => {
                        let count = rng.below(N + 3);
                        Op::Extend((0..count).map(|_| point(&mut rng)).collect())
                    }
                    _ => Op::PushPoint(point(&mut rng)),
                };
                let _context = Context {
                    capacity: N,
                    mode,
                    seed,
                    step,
                    op: &op,
                };
                match &op {
                    Op::Push(p) => {
                        assert_eq!(buffer.push(*p).is_ok(), model.push(*p, false), "push");
                    }
                    Op::PushPoint(p) => {
                        let accepted = buffer.push_point(*p).is_ok();
                        assert_eq!(accepted, model.push(*p, true), "push_point");
                    }
                    Op::Extend(points) => {
                        // A refused point ends it: the buffer stays full.
                        let accepted = points.iter().take_while(|p| model.push(**p, false));
                        let accepted = accepted.count();
                        assert_eq!(
                            buffer.extend(points.iter().copied()).ok(),
                            Some(accepted),
                            "extend"
                        );
                    }
                    Op::Pop => {
                        assert_eq!(bits(&buffer.pop()), bits(&model.pop()), "pop");
                    }
                    Op::Clear => {
                        buffer.clear();
                        model.clear();
                    }
                }
                check(&buffer, &model, &mut rng);
            }
        }
    }
}

#[test]
fn random_operations_agree_with_a_vec() {
    run::<0>();
    run::<1>();
    run::<2>();
    run::<3>();
    run::<7>();
    run::<32>();
}
