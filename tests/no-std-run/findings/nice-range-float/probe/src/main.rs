//! Counts the unusable results of `calculate_nice_range` by class of input, and
//! shows what a chart does with them. Run with `../run.sh`.
//!
//! `nice-range-probe counts` or `nice-range-probe effect`.

use embedded_charts::axes::range::{calculate_nice_range, presets, RangeCalculationConfig};

mod effect;

type Preset = fn() -> RangeCalculationConfig;
const PRESETS: [Preset; 5] = [
    presets::standard,
    presets::tight,
    presets::loose,
    presets::time_series,
    presets::percentage,
];
const NAMES: [&str; 5] = ["standard", "tight", "loose", "time_series", "percentage"];

/// The numbers of `tests/no-std-run/extreme/src/inputs.rs`.
const EXTREME: [f32; 12] = [
    f32::NAN,
    f32::INFINITY,
    f32::NEG_INFINITY,
    f32::MAX,
    f32::MIN,
    f32::from_bits(1),
    -f32::from_bits(1),
    f32::from_bits(0x007F_FFFF),
    -f32::from_bits(0x007F_FFFF),
    0.0,
    -0.0,
    5.0,
];

/// Why a result for finite data is unusable, the worst reason first.
fn fault(min: f32, max: f32, (lo, hi): (f32, f32)) -> Option<usize> {
    if !lo.is_finite() || !hi.is_finite() {
        return Some(0);
    }
    if lo >= hi {
        return Some(1);
    }
    // Room for the rounding of `lo + ticks * step`, computed in `f64`.
    let (low, high) = (f64::from(min.min(max)), f64::from(min.max(max)));
    let slack = 1e-5 * (high - low).max(high.abs());
    (f64::from(lo) - low > slack || high - f64::from(hi) > slack).then_some(2)
}

#[derive(Default)]
struct Tally {
    calls: usize,
    bad: [usize; 3],
    example: Option<String>,
}

impl Tally {
    fn add(&mut self, min: f32, max: f32, preset: usize) {
        let got = calculate_nice_range(min, max, PRESETS[preset]());
        self.calls += 1;
        let why = if min.is_finite() && max.is_finite() {
            fault(min, max, got)
        } else {
            // No finite range holds infinite data: ask only for a usable one.
            if !got.0.is_finite() || !got.1.is_finite() {
                Some(0)
            } else {
                (got.0 >= got.1).then_some(1)
            }
        };
        if let Some(why) = why {
            self.bad[why] += 1;
            self.example.get_or_insert_with(|| {
                format!(
                    "{min:e}..{max:e} {} -> {:e}..{:e}",
                    NAMES[preset], got.0, got.1
                )
            });
        }
    }

    fn print(&self, class: &str) {
        let [non_finite, empty, cuts] = self.bad;
        println!(
            "{class:<34} calls {:>8}  bad {:>7}  (non-finite {non_finite}, empty {empty}, cuts data {cuts})  {}",
            self.calls,
            non_finite + empty + cuts,
            self.example.as_deref().unwrap_or("")
        );
    }
}

fn pairs<'a>(values: &'a [f32]) -> impl Iterator<Item = (f32, f32)> + 'a {
    values
        .iter()
        .flat_map(move |&a| values.iter().map(move |&b| (a, b)))
}

fn tally(class: &str, inputs: impl Iterator<Item = (f32, f32)>) {
    let mut t = Tally::default();
    for (min, max) in inputs {
        for preset in 0..PRESETS.len() {
            t.add(min, max, preset);
        }
    }
    t.print(class);
}

fn counts() {
    // The cases that `extreme/` leaves out on the other backends: min < max.
    let ordered = || pairs(&EXTREME).filter(|(a, b)| a < b);
    let finite = |&(a, b): &(f32, f32)| a.is_finite() && b.is_finite();
    for (class, want_finite) in [
        ("extreme set, finite", true),
        ("extreme set, infinite end", false),
    ] {
        let mut t = Tally::default();
        let (mut upper_nan, mut upper_inf, mut upper_other) = (0, 0, 0);
        for (min, max) in ordered().filter(|p| finite(p) == want_finite) {
            for (preset, config) in PRESETS.iter().enumerate() {
                t.add(min, max, preset);
                let (_, hi) = calculate_nice_range(min, max, config());
                if hi.is_nan() {
                    upper_nan += 1;
                } else if hi.is_infinite() {
                    upper_inf += 1;
                } else if hi < max {
                    upper_other += 1;
                }
            }
        }
        t.print(class);
        println!("{:<34} upper limit: NaN {upper_nan}, infinite {upper_inf}, finite but below max {upper_other}", "");
    }

    // Ordinary data: every scale from 1e-4 to 1e9.
    let ordinary = (-4..=9).flat_map(|e| {
        let s = 10f32.powi(e);
        (-20..=20).flat_map(move |low| {
            (1..=20).map(move |w| (low as f32 * s * 0.7, (low + w) as f32 * s * 0.7))
        })
    });
    tally("finite, ordinary, min < max", ordinary);

    let mut edges = vec![0.0];
    for v in [
        f32::from_bits(1),
        f32::from_bits(0x007F_FFFF),
        f32::MIN_POSITIVE,
        1e-38,
        1e-37,
        1e-20,
        1e-4,
        1.0,
        5.0,
        100.0,
        1e9,
        1e30,
        1e37,
        1e38,
        3e38,
        f32::MAX,
    ] {
        edges.extend([v, -v]);
    }
    tally(
        "finite, edge values, min < max",
        pairs(&edges).filter(|(a, b)| a < b),
    );
    tally(
        "finite, edge values, min == max",
        pairs(&edges).filter(|(a, b)| a == b),
    );
    tally(
        "finite, edge values, min > max",
        pairs(&edges).filter(|(a, b)| a > b),
    );

    // Random bit patterns (xorshift, fixed seed), split by magnitude.
    let mut state = 0x2545_F491u32;
    let mut next = move || loop {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        let v = f32::from_bits(state);
        if v.is_finite() {
            break v;
        }
    };
    let random: Vec<(f32, f32)> = (0..200_000).map(|_| (next(), next())).collect();
    // A limit this large can overflow; a width this small has no step.
    let near_end = |&(a, b): &(f32, f32)| {
        a.abs().max(b.abs()) > 1e37 || (f64::from(b) - f64::from(a)).abs() < 1e-36
    };
    tally(
        "finite, random, magnitude <= 1e37",
        random.iter().copied().filter(|p| !near_end(p)),
    );
    tally(
        "finite, random, near the f32 ends",
        random.iter().copied().filter(|p| near_end(p)),
    );

    let with_inf = [
        f32::NEG_INFINITY,
        f32::MIN,
        -5.0,
        0.0,
        5.0,
        f32::MAX,
        f32::INFINITY,
    ];
    let infinite = || pairs(&with_inf).filter(|(a, b)| a.is_infinite() || b.is_infinite());
    tally("infinite end, min < max", infinite().filter(|(a, b)| a < b));
    tally(
        "infinite end, min == max",
        infinite().filter(|(a, b)| a == b),
    );
    tally("infinite end, min > max", infinite().filter(|(a, b)| a > b));
    let with_nan = [f32::NAN, f32::NEG_INFINITY, -5.0, 0.0, 5.0, f32::INFINITY];
    tally(
        "a NaN end",
        pairs(&with_nan).filter(|(a, b)| a.is_nan() || b.is_nan()),
    );
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("counts") => counts(),
        Some("effect") => effect::run(),
        _ => {
            eprintln!("usage: nice-range-probe counts|effect");
            std::process::exit(2);
        }
    }
}
