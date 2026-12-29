//! `push` mixed with `push_point` keeps overwrites cheap and the bounds as
//! documented, and `moving_average` gives the right infinity.
//!
//! Nothing here depends on the math backend.

use core::mem::{offset_of, ManuallyDrop};
use embedded_charts::data::{Point2D, PointRingBuffer};

const INF: f32 = f32::INFINITY;
const MAX: f32 = f32::MAX;

#[derive(Clone, Copy)]
enum Op {
    Push(f32),
    PushPoint(f32),
}

fn apply<const N: usize>(buffer: &mut PointRingBuffer<N>, op: Op) {
    match op {
        Op::Push(v) => buffer.push(Point2D::new(v, v)),
        Op::PushPoint(v) => buffer.push_point(Point2D::new(v, v)),
    }
    .unwrap();
}

/// Write `y` to a stored point without the buffer noticing.
fn plant<const N: usize>(buffer: &mut PointRingBuffer<N>, slot: usize, y: f32) {
    let start = core::ptr::from_ref(buffer) as usize;
    let point = core::ptr::from_ref(buffer.iter().nth(slot).unwrap()) as usize;
    let offset = point - start + offset_of!(Point2D, y);
    // SAFETY: the address is that of an `f32` inside `buffer`, which is
    // borrowed mutably, and the pointer is made from that borrow.
    unsafe {
        core::ptr::from_mut(buffer)
            .cast::<u8>()
            .add(offset)
            .cast::<f32>()
            .write(y);
    }
}

/// Apply `op` to the full buffer and return how many of the points that were
/// stored before and stay stored it looked at (all of them: `N - 1`).
///
/// A point was looked at if the bounds take in a huge value planted there.
fn visits<const N: usize>(buffer: &mut PointRingBuffer<N>, op: Op) -> usize {
    const PLANTED: f32 = 1.0e30;
    let evicted = core::ptr::from_ref(buffer.peek().unwrap());
    let evicted = buffer.iter().position(|p| core::ptr::eq(p, evicted));
    let seen = (0..N)
        .filter(|&slot| Some(slot) != evicted)
        .filter(|&slot| {
            // SAFETY: the buffer owns nothing outside itself, and the copy is
            // never dropped.
            let mut copy = ManuallyDrop::new(unsafe { core::ptr::read(buffer) });
            plant(&mut copy, slot, PLANTED);
            apply(&mut copy, op);
            copy.bounds().unwrap().max_y == PLANTED
        })
        .count();
    apply(buffer, op);
    seen
}

/// The average of [`visits`] per `push_point` and per overwrite of any kind,
/// in a buffer that is full and has settled.
fn average_visits<const N: usize>(op: impl Fn(usize) -> Op) -> (f32, f32) {
    let mut buffer = PointRingBuffer::<N>::new();
    for i in 0..3 * N {
        apply(&mut buffer, op(i));
    }
    let (mut by_point, mut points, mut all) = (0, 0, 0);
    for i in 3 * N..5 * N {
        let seen = visits(&mut buffer, op(i));
        all += seen;
        if matches!(op(i), Op::PushPoint(_)) {
            by_point += seen;
            points += 1;
        }
    }
    (by_point as f32 / points as f32, all as f32 / (2 * N) as f32)
}

/// `push` of an inner point and `push_point` on a bound in turn.
fn in_turn(i: usize) -> Op {
    match i % 4 {
        0 => Op::PushPoint(0.0),
        2 => Op::PushPoint(1.0),
        _ => Op::Push(0.5),
    }
}

fn check_visits<const N: usize>() {
    // The documented average.
    let expected = (2.0 * N as f32).sqrt();
    for (name, (per_point, per_overwrite)) in [
        (
            "push_point only",
            average_visits::<N>(|i| Op::PushPoint(i as f32)),
        ),
        ("in turn with push", average_visits::<N>(in_turn)),
        (
            "one push in 16",
            average_visits::<N>(|i| match i % 16 {
                15 => Op::Push(0.5),
                _ => Op::PushPoint((i % 2) as f32),
            }),
        ),
    ] {
        println!("N = {N}, {name}: {per_point} per push_point, {per_overwrite} per overwrite");
        assert!(per_overwrite <= expected * 1.1, "N = {N}, {name}");
        assert!(per_point <= expected * 2.0, "N = {N}, {name}");
    }
}

#[test]
fn overwrites_stay_cheap_when_push_is_mixed_in() {
    check_visits::<64>();
    check_visits::<256>();
}

/// The bounds that the documentation of `bounds` describes, with every rescan
/// done over all points. `x` and `y` of a point are the same here.
#[derive(Default)]
struct Model {
    stored: Vec<f32>,
    bounds: Option<(f32, f32)>,
}

impl Model {
    fn extend(bounds: Option<(f32, f32)>, v: f32) -> Option<(f32, f32)> {
        let (min, max) = bounds.unwrap_or((v, v));
        Some((min.min(v), max.max(v)))
    }

    /// Remove the oldest point; whether the bounds were computed again.
    fn remove(&mut self) -> bool {
        let removed = self.stored.remove(0);
        let on_a_bound = self
            .bounds
            .is_some_and(|(min, max)| removed == min || removed == max);
        if on_a_bound {
            self.bounds = self.stored.iter().fold(None, |b, &v| Self::extend(b, v));
        }
        on_a_bound
    }

    fn apply(&mut self, op: Op, capacity: usize) {
        let (Op::Push(v) | Op::PushPoint(v)) = op;
        self.stored.push(v);
        let rescanned = self.stored.len() > capacity && self.remove();
        if matches!(op, Op::PushPoint(_)) && !rescanned {
            self.bounds = Self::extend(self.bounds, v);
        }
    }
}

fn compare_with_model<const N: usize>() {
    let mut state = 1u32;
    let mut below = move |n: u32| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 16) % n
    };
    let mut buffer = PointRingBuffer::<N>::new();
    let mut model = Model::default();
    for step in 0..20_000 {
        // Long stretches without `pop`, in which the buffer stays full.
        if step / 500 % 2 == 1 && below(4) == 0 {
            if buffer.pop().is_some() {
                model.remove();
            }
        } else {
            let v = below(20) as f32 - 10.0;
            let op = match below(2) {
                0 => Op::Push(v),
                _ => Op::PushPoint(v),
            };
            apply(&mut buffer, op);
            model.apply(op, N);
        }
        let got = buffer.bounds().map(|b| {
            assert_eq!((b.min_x, b.max_x), (b.min_y, b.max_y));
            (b.min_x, b.max_x)
        });
        assert_eq!(got, model.bounds, "N = {N}, step {step}");
    }
}

#[test]
fn mixed_pushes_give_the_documented_bounds() {
    compare_with_model::<1>();
    compare_with_model::<2>();
    compare_with_model::<3>();
    compare_with_model::<8>();
    compare_with_model::<33>();
    compare_with_model::<100>();
}

/// The average of `values`, which wrap around the end of the storage. `y` is
/// given the opposite values and must give the opposite result.
fn average(values: &[f32]) -> f32 {
    let mut buffer = PointRingBuffer::<8>::new();
    for _ in 0..11 {
        buffer.push(Point2D::new(7.5, -7.5)).unwrap();
    }
    for &v in values {
        buffer.push(Point2D::new(v, -v)).unwrap();
    }
    let got = buffer.moving_average(values.len()).unwrap();
    assert!(
        got.x == -got.y || (got.x.is_nan() && got.y.is_nan()),
        "{values:?}: {got:?}"
    );
    got.x
}

/// Finite values cannot outweigh an infinity, however large their sum is.
#[test]
fn one_infinity_decides_the_average() {
    for values in [
        &[MAX, MAX, -INF][..],
        &[-INF, MAX, MAX],
        &[MAX, -INF, MAX, -INF, MAX],
        &[3.0e38, 3.0e38, 3.0e38, -INF],
        &[1.0, -INF],
        &[-INF],
    ] {
        assert_eq!(average(values), -INF, "{values:?}");
    }
}

#[test]
fn nan_or_both_infinities_average_to_nan() {
    for values in [
        &[INF, -INF][..],
        &[MAX, INF, MAX, -INF],
        &[f32::NAN, 1.0],
        &[INF, f32::NAN],
        &[f32::NAN, INF, INF],
        // A NaN whose bits are next to those of infinity.
        &[INF, INF, f32::from_bits(0x7F80_0001)],
        &[f32::NAN],
    ] {
        assert!(average(values).is_nan(), "{values:?}");
    }
}
