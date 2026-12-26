//! Compares the ring buffer and the streaming buffer with simple models after
//! every operation. The sequences are those of the emulator comparison and
//! more of the same kind; see README.md.
//!
//! A failure prints the sequence's name, number and seed and the shortest list
//! of operations that a small shrink loop finds.

mod ring;
mod stream;

use std::collections::BTreeMap;
use std::fmt::Debug;
use sweep_ops::rng::Rng;
use sweep_ops::sum::canonical;

/// Sequences of each type. The first `sweep_ops::SEQUENCES` are the ones that
/// also run on the emulated processors.
const SEQUENCES: u32 = 10 * sweep_ops::SEQUENCES;

/// A number that an operation returned or the state shows.
#[derive(Clone, Copy, Debug)]
pub enum Num {
    Count(u64),
    F32(f32),
}

/// Every NaN is one value and both zeros are one value.
impl PartialEq for Num {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Num::Count(a), Num::Count(b)) => a == b,
            (Num::F32(a), Num::F32(b)) => canonical(*a) == canonical(*b),
            _ => false,
        }
    }
}

/// Everything that can be seen after an operation, by name.
#[derive(Default)]
pub struct Seen(Vec<(&'static str, Vec<Num>)>);

impl Seen {
    pub fn count(&mut self, name: &'static str, n: impl TryInto<u64, Error: Debug>) {
        let n = n.try_into().expect("a count fits in 64 bits");
        self.0.push((name, vec![Num::Count(n)]));
    }

    pub fn numbers(&mut self, name: &'static str, numbers: impl IntoIterator<Item = f32>) {
        let numbers = numbers.into_iter().map(Num::F32).collect();
        self.0.push((name, numbers));
    }

    pub fn points(
        &mut self,
        name: &'static str,
        points: impl IntoIterator<Item = embedded_charts::data::Point2D>,
    ) {
        self.numbers(name, points.into_iter().flat_map(|p| [p.x, p.y]));
    }

    /// The first thing that differs.
    fn difference(&self, model: &Self) -> Option<String> {
        assert_eq!(self.0.len(), model.0.len(), "both see the same things");
        let pairs = self.0.iter().zip(&model.0);
        pairs
            .into_iter()
            .find_map(|((name, library), (same, model))| {
                assert_eq!(name, same, "both see the same things");
                (library != model).then(|| format!("{name}: library {library:?}, model {model:?}"))
            })
    }
}

/// Where the library is known to do something else than its documentation says:
/// name of the finding and number of times. Both behaviours are accepted, so
/// that a fix does not break the test.
pub type Known = BTreeMap<&'static str, u32>;

/// The library object and its model side by side.
pub trait Pair {
    type Op: Copy + Debug;
    /// Does `op` on both and gives what each of them shows afterwards: first
    /// the library, then the model.
    fn step(&mut self, op: Self::Op, known: &mut Known) -> (Seen, Seen);
}

/// Index and text of the first difference.
fn first_difference<P: Pair>(
    mut pair: P,
    ops: &[P::Op],
    known: &mut Known,
) -> Option<(usize, String)> {
    ops.iter().enumerate().find_map(|(i, &op)| {
        let (library, model) = pair.step(op, known);
        Some((i, library.difference(&model)?))
    })
}

/// Leaves out operations as long as there is still a difference.
fn shrink<P: Pair>(new: &impl Fn() -> P, mut ops: Vec<P::Op>) -> (Vec<P::Op>, String) {
    let find = |ops: &[P::Op]| first_difference(new(), ops, &mut Known::new());
    let (last, mut text) = find(&ops).expect("the sequence has a difference");
    ops.truncate(last + 1);
    let mut size = ops.len();
    while size > 0 {
        let mut start = 0;
        while start < ops.len() {
            let mut fewer = ops.clone();
            fewer.drain(start..(start + size).min(ops.len()));
            match find(&fewer) {
                Some((last, new_text)) => {
                    fewer.truncate(last + 1);
                    (ops, text) = (fewer, new_text);
                }
                None => start += size,
            }
        }
        size /= 2;
    }
    (ops, text)
}

/// Runs one sequence. The error describes the shortened sequence.
fn check<P: Pair>(
    name: &str,
    number: u32,
    setup: &dyn Debug,
    new: impl Fn() -> P,
    mut next_op: impl FnMut(&mut Rng) -> P::Op,
    rng: &mut Rng,
    known: &mut Known,
) -> Result<(), String> {
    let ops: Vec<P::Op> = (0..rng.length()).map(|_| next_op(rng)).collect();
    if first_difference(new(), &ops, known).is_none() {
        return Ok(());
    }
    let (ops, text) = shrink(&new, ops);
    let mut report = format!("{name} {number}, seed {:016x}: {text}\n", rng.seed());
    report += &format!("  {setup:?}\n");
    for op in ops {
        report += &format!("  {op:?}\n");
    }
    Err(report)
}

/// All sequences of one type against the unchanged model.
fn check_all(name: &str, run: impl Fn(u32, &mut Known) -> Result<(), String>) {
    let mut known = Known::new();
    let failures: Vec<String> = (0..SEQUENCES)
        .filter_map(|number| run(number, &mut known).err())
        .collect();
    for (finding, times) in &known {
        println!("{name}: known finding '{finding}' seen {times} times");
    }
    assert!(
        failures.is_empty(),
        "{} of {SEQUENCES} sequences differ from the model. The first:\n{}",
        failures.len(),
        failures.iter().take(3).cloned().collect::<String>()
    );
}

/// Each changed model must differ in one of the sequences that the emulator
/// comparison runs too.
fn check_changes<C: Copy + Debug>(
    changes: &[C],
    run: impl Fn(u32, C, &mut Known) -> Result<(), String>,
) {
    for &change in changes {
        let mut different =
            (0..sweep_ops::SEQUENCES).filter(|&n| run(n, change, &mut Known::new()).is_err());
        assert!(different.next().is_some(), "{change:?} is not noticed");
        println!("{change:?}: noticed by {} sequences", 1 + different.count());
    }
}

#[test]
fn ring_buffer_follows_the_model() {
    check_all("ring", |number, known| ring::run(number, None, known));
}

#[test]
fn a_change_of_the_ring_buffer_model_is_noticed() {
    check_changes(ring::CHANGES, |number, change, known| {
        ring::run(number, Some(change), known)
    });
}

#[test]
fn streaming_buffer_follows_the_model() {
    check_all("stream-buffer", |number, known| {
        stream::run(number, None, known)
    });
}

#[test]
fn a_change_of_the_streaming_buffer_model_is_noticed() {
    check_changes(stream::CHANGES, |number, change, known| {
        stream::run(number, Some(change), known)
    });
}

/// The shrink loop itself: a model that miscounts writes needs one push.
#[test]
fn a_difference_is_reduced_to_the_operations_it_needs() {
    let report = (0..sweep_ops::SEQUENCES)
        .find_map(|n| ring::run(n, Some(ring::Change::Push), &mut Known::new()).err())
        .expect("noticed");
    assert_eq!(report.lines().count(), 3, "{report}");
    assert!(
        report.contains("seed ") && report.contains("  Push("),
        "{report}"
    );
}

#[derive(Default, PartialEq, Debug)]
struct Text(String);

impl std::fmt::Write for Text {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.0.push_str(s);
        Ok(())
    }
}

impl sweep_ops::Console for Text {
    fn flush(&mut self) -> std::fmt::Result {
        Ok(())
    }
}

/// Host builds with overflow checks: no operation of any type may panic. The
/// output has the form that check.sh expects.
#[test]
fn every_type_runs_on_the_host() {
    if cfg!(any(
        feature = "fault-type",
        feature = "fault-missing",
        feature = "fault-panic",
        feature = "fault-hang"
    )) {
        return;
    }
    let mut text = Text::default();
    sweep_ops::run(&mut text).unwrap();
    let mut again = Text::default();
    sweep_ops::run(&mut again).unwrap();
    assert_eq!(text, again);
    let cases = text.0.lines().filter(|l| l.starts_with("CASE ")).count();
    let types = sweep_ops::types::ALL.len();
    assert_eq!(cases, types * sweep_ops::SEQUENCES as usize);
    assert!(text.0.ends_with(&format!("END cases={cases}\n")));
}
