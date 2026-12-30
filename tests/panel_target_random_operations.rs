//! A few thousand short random sequences of drawing operations, sent through
//! `PanelTarget` and directly to a plain display.
//!
//! The generator has a fixed seed, so every run makes the same sequences; a
//! failure prints the one at fault. The display is small and there are few
//! colours, so that operations often overlap, and many coordinates lie outside
//! the display. Checked for each sequence:
//!
//! - the frame after `finish` is the frame of direct drawing;
//! - `draw_iter` of the wrapped display is never called;
//! - dropping the wrapper without `finish` gives the same frame;
//! - the wrapper has the bounding box of the display.
//!
//! In a second test the display returns an error at its n-th call. The
//! operation or `finish` that made this call has to return that error. A call
//! made while dropping the wrapper has nobody to return it to, so there the
//! only requirement is that nothing panics.

use embedded_charts::dashboard::PanelTarget;
use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{PointsIter, Rectangle},
};
use std::{cell::RefCell, rc::Rc};

const SEED: u64 = 0x7061_6e65_6c31;
const CASES: u32 = 5000;

const W: u32 = 12;
const H: u32 = 9;

/// SplitMix64.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u32) -> u32 {
        (self.next() % u64::from(n)) as u32
    }

    /// A number in `low..=high`.
    fn between(&mut self, low: i32, high: i32) -> i32 {
        low + self.below((high - low + 1) as u32) as i32
    }

    fn one_in(&mut self, n: u32) -> bool {
        self.below(n) == 0
    }
}

/// The colours of the operations. `Black` is also what a new display shows.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Colour {
    Black,
    Red,
    Green,
}

impl Colour {
    fn random(random: &mut Random) -> Self {
        [Self::Black, Self::Red, Self::Green][random.below(3) as usize]
    }

    fn other(self) -> Self {
        match self {
            Self::Black => Self::Red,
            Self::Red => Self::Green,
            Self::Green => Self::Black,
        }
    }

    fn rgb(self) -> Rgb565 {
        match self {
            Self::Black => Rgb565::BLACK,
            Self::Red => Rgb565::RED,
            Self::Green => Rgb565::GREEN,
        }
    }
}

/// One `DrawTarget` call. Areas are `(x, y, width, height)`.
#[derive(Debug)]
enum Op {
    DrawIter(Vec<(i32, i32, Colour)>),
    FillSolid((i32, i32, u32, u32), Colour),
    FillContiguous((i32, i32, u32, u32), Vec<Colour>),
    Clear(Colour),
}

impl Op {
    fn apply<D: DrawTarget<Color = Rgb565>>(&self, target: &mut D) -> Result<(), D::Error> {
        let rectangle =
            |(x, y, width, height)| Rectangle::new(Point::new(x, y), Size::new(width, height));
        match self {
            Self::DrawIter(pixels) => target.draw_iter(
                pixels
                    .iter()
                    .map(|&(x, y, colour)| Pixel(Point::new(x, y), colour.rgb())),
            ),
            Self::FillSolid(area, colour) => target.fill_solid(&rectangle(*area), colour.rgb()),
            Self::FillContiguous(area, colours) => {
                target.fill_contiguous(&rectangle(*area), colours.iter().map(|c| c.rgb()))
            }
            Self::Clear(colour) => target.clear(colour.rgb()),
        }
    }
}

/// A display's bounding box and the operations drawn on it.
#[derive(Debug)]
struct Case {
    origin: (i32, i32),
    ops: Vec<Op>,
}

impl Case {
    fn random(random: &mut Random) -> Self {
        // Mostly a display at the origin, sometimes one that is not, so that
        // negative coordinates can be on the display too.
        let origin = if random.one_in(4) {
            (random.between(-5, 5), random.between(-5, 5))
        } else {
            (0, 0)
        };
        // Where the last pixel was, so that a later one can continue its run,
        // also from another `draw_iter` call or after a fill.
        let mut last = (origin.0, origin.1, Colour::Red);
        let ops = (0..random.between(1, 7))
            .map(|_| match random.below(12) {
                0 => Op::FillSolid(area(origin, random), Colour::random(random)),
                1 => {
                    let area = area(origin, random);
                    let size = area.2 * area.3;
                    let count = if random.one_in(2) {
                        size
                    } else {
                        random.below(size + 1)
                    };
                    let colours = (0..count).map(|_| Colour::random(random)).collect();
                    Op::FillContiguous(area, colours)
                }
                2 if random.one_in(2) => Op::Clear(Colour::random(random)),
                _ => Op::DrawIter(pixels(origin, &mut last, random)),
            })
            .collect();
        Self { origin, ops }
    }
}

/// An area that may be empty, overlap an edge or miss the display.
fn area(origin: (i32, i32), random: &mut Random) -> (i32, i32, u32, u32) {
    (
        origin.0 + random.between(-4, W as i32 + 1),
        origin.1 + random.between(-4, H as i32 + 1),
        random.below(8),
        random.below(6),
    )
}

/// The pixels of one `draw_iter` call: none, or a few pieces of the kinds that
/// a run joiner has to tell apart.
fn pixels(
    origin: (i32, i32),
    last: &mut (i32, i32, Colour),
    random: &mut Random,
) -> Vec<(i32, i32, Colour)> {
    let mut pixels = Vec::new();
    for _ in 0..random.below(5) {
        // Start next to the last pixel, on it, or anywhere.
        let (x, y, colour) = match random.below(6) {
            0 => (last.0 + 1, last.1, last.2),
            1 => (last.0, last.1 + 1, last.2),
            2 => *last,
            _ => (
                origin.0 + random.between(-3, W as i32 + 2),
                origin.1 + random.between(-3, H as i32 + 2),
                Colour::random(random),
            ),
        };
        let (dx, dy) = if random.one_in(2) { (1, 0) } else { (0, 1) };
        let length = random.between(2, 7);
        let at = |i: i32, colour| (x + i * dx, y + i * dy, colour);
        let run = (0..length).map(|i| at(i, colour));
        match random.below(10) {
            0 => pixels.push((x, y, colour)),
            1 | 2 => pixels.extend(run),
            // Right to left, or bottom to top.
            3 => pixels.extend(run.rev()),
            4 => {
                let gap = random.between(1, length - 1);
                let skip = random.between(1, 2);
                pixels.extend((0..length).map(|i| at(if i < gap { i } else { i + skip }, colour)));
            }
            5 => {
                // Each pixel once or twice, the second time maybe in another
                // colour.
                for i in 0..length {
                    pixels.push(at(i, colour));
                    if random.one_in(3) {
                        let again = if random.one_in(2) {
                            colour
                        } else {
                            colour.other()
                        };
                        pixels.push(at(i, again));
                    }
                }
            }
            6 => {
                let change = random.between(1, length - 1);
                pixels.extend(
                    (0..length).map(|i| at(i, if i < change { colour } else { colour.other() })),
                );
            }
            // A pixel far outside, possibly in another colour, inside a run.
            7 => {
                let cut = random.between(1, length - 1);
                let far = [i32::MIN, -1000, 1000, i32::MAX][random.below(4) as usize];
                let stray = if random.one_in(2) {
                    (far, y, Colour::random(random))
                } else {
                    (x, far, Colour::random(random))
                };
                pixels.extend((0..cut).map(|i| at(i, colour)));
                pixels.push(stray);
                pixels.extend((cut..length).map(|i| at(i, colour)));
            }
            // A 45 degree stroke, which has no run.
            8 => pixels.extend((0..length).map(|i| (x + i, y + i, colour))),
            // The same pixel again and again.
            _ => pixels.extend((0..length).map(|_| (x, y, colour))),
        }
        if let Some(&pixel) = pixels.last() {
            *last = pixel;
        }
    }
    pixels
}

/// A display that keeps its frame and counts its calls. Call number `fail_at`
/// (from 1) returns its number as the error and draws nothing, and so does
/// every later one if `stays_broken`.
struct Display {
    area: Rectangle,
    frame: Vec<Rgb565>,
    calls: u32,
    draw_iter_calls: u32,
    fail_at: Option<u32>,
    stays_broken: bool,
    /// The errors returned so far. Shared, to be read while the wrapper
    /// borrows the display.
    errors: Rc<RefCell<Vec<u32>>>,
}

impl Display {
    fn new(origin: (i32, i32)) -> Self {
        Self {
            area: Rectangle::new(Point::new(origin.0, origin.1), Size::new(W, H)),
            frame: vec![Rgb565::BLACK; (W * H) as usize],
            calls: 0,
            draw_iter_calls: 0,
            fail_at: None,
            stays_broken: false,
            errors: Rc::default(),
        }
    }

    fn call(&mut self) -> Result<(), u32> {
        self.calls += 1;
        match self.fail_at {
            Some(n) if self.calls == n || (self.stays_broken && self.calls > n) => {
                self.errors.borrow_mut().push(self.calls);
                Err(self.calls)
            }
            _ => Ok(()),
        }
    }

    fn set(&mut self, point: Point, colour: Rgb565) {
        if self.area.contains(point) {
            let p = point - self.area.top_left;
            self.frame[(p.y as u32 * W + p.x as u32) as usize] = colour;
        }
    }
}

impl Dimensions for Display {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl DrawTarget for Display {
    type Color = Rgb565;
    type Error = u32;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), u32>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.draw_iter_calls += 1;
        self.call()?;
        for Pixel(point, colour) in pixels {
            self.set(point, colour);
        }
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), u32>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        self.call()?;
        for (point, colour) in area.points().zip(colors) {
            self.set(point, colour);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), u32> {
        self.call()?;
        for point in area.points() {
            self.set(point, color);
        }
        Ok(())
    }

    fn clear(&mut self, color: Rgb565) -> Result<(), u32> {
        self.call()?;
        self.frame.fill(color);
        Ok(())
    }
}

/// Prints the case if the test panics, whether in a check here or in the
/// library.
struct PrintOnPanic<'a>(u32, &'a Case);

impl Drop for PrintOnPanic<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!(
                "seed {SEED:#x}, display {W}x{H}, failing case {}:\n{:?}",
                self.0, self.1
            );
        }
    }
}

#[test]
fn frames_match_direct_drawing() {
    let mut random = Random(SEED);
    for number in 0..CASES {
        let case = Case::random(&mut random);
        let _print = PrintOnPanic(number, &case);

        let mut direct = Display::new(case.origin);
        for op in &case.ops {
            op.apply(&mut direct).unwrap();
        }

        let mut finished = Display::new(case.origin);
        let mut target = PanelTarget::new(&mut finished);
        assert_eq!(target.bounding_box(), direct.bounding_box());
        for op in &case.ops {
            op.apply(&mut target).unwrap();
            assert_eq!(target.bounding_box(), direct.bounding_box());
        }
        target.finish().unwrap();

        let mut dropped = Display::new(case.origin);
        {
            let mut target = PanelTarget::new(&mut dropped);
            for op in &case.ops {
                op.apply(&mut target).unwrap();
            }
        }

        assert_eq!(finished.frame, direct.frame, "after finish");
        assert_eq!(dropped.frame, direct.frame, "after drop");
        assert_eq!(finished.draw_iter_calls, 0);
        assert_eq!(dropped.draw_iter_calls, 0);
    }
}

#[test]
fn display_errors_reach_the_caller() {
    let mut random = Random(SEED ^ 1);
    // How often the first error came from an operation and from `finish`, and
    // how often the failing call was made by dropping the wrapper.
    let (mut from_op, mut from_finish, mut in_drop) = (0, 0, 0);
    for number in 0..CASES {
        let case = Case::random(&mut random);
        let _print = PrintOnPanic(number, &case);

        // Count the display calls, to pick one of them. One more than there
        // are never fails.
        let mut counting = Display::new(case.origin);
        let mut target = PanelTarget::new(&mut counting);
        for op in &case.ops {
            op.apply(&mut target).unwrap();
        }
        target.finish().unwrap();
        let fail_at = 1 + random.below(counting.calls + 1);
        let stays_broken = random.one_in(2);
        let drop_it = random.one_in(3);
        // The caller may stop at the first error or carry on.
        let carry_on = random.one_in(2);

        let mut display = Display::new(case.origin);
        display.fail_at = Some(fail_at);
        display.stays_broken = stays_broken;
        let errors = Rc::clone(&display.errors);
        let context = format!("fail_at {fail_at}, stays_broken {stays_broken}");
        // What a step has to return, given the errors the display had
        // returned before it: the one it has returned since, if any.
        let expected = |before: usize| match errors.borrow()[before..] {
            [] => Ok(()),
            [error] => Err(error),
            ref more => panic!("{context}: calls went on after an error: {more:?}"),
        };

        let mut target = PanelTarget::new(&mut display);
        let mut op_failed = false;
        for (index, op) in case.ops.iter().enumerate() {
            let before = errors.borrow().len();
            let result = op.apply(&mut target);
            assert_eq!(result, expected(before), "{context}, operation {index}");
            if result.is_err() {
                op_failed = true;
                if !carry_on {
                    break;
                }
            }
        }
        let before = errors.borrow().len();
        let mut finish_failed = false;
        if drop_it {
            // The error of this call, if it fails, is discarded.
            drop(target);
        } else {
            let result = target.finish();
            assert_eq!(result, expected(before), "{context}, finish");
            finish_failed = result.is_err();
        }
        assert_eq!(display.draw_iter_calls, 0);

        if op_failed {
            from_op += 1;
        } else if finish_failed {
            from_finish += 1;
        } else if errors.borrow().len() > before {
            in_drop += 1;
        }
    }
    assert!(
        from_op > 100 && from_finish > 100 && in_drop > 100,
        "errors from operations {from_op}, from finish {from_finish}, in drop {in_drop}"
    );
}
