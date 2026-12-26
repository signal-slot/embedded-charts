//! Searches, per chart and data shape, for the last right and the first wrong
//! magnitude `Y` of the y values, with the maths backend of this build. The
//! method is described in README.md.
//!
//! Output, one line per chart and shape:
//! `chart|shape|library result|f32 alone|source line|why the first wrong value is wrong`

mod charts;

use charts::{Case, CASES, FAULT};
use core::sync::atomic::Ordering;

const BACKEND: &str = if cfg!(feature = "floating-point") {
    "floating-point"
} else if cfg!(feature = "libm-math") {
    "libm-math"
} else if cfg!(feature = "fixed-point") {
    "fixed-point"
} else if cfg!(feature = "cordic-math") {
    "cordic-math"
} else {
    "integer-math"
};

/// The fixed span of the second data shape: values `Y - SPAN ..= Y + SPAN`.
pub const SPAN: f64 = 50.0;
/// The search ends here (`f32::MAX` is about 3.4e38).
const CAP: f64 = 1e37;

#[derive(Clone, Copy, PartialEq)]
pub enum Shape {
    /// Values from 0 up to `Y`.
    FromZero,
    /// Values `Y +- SPAN`.
    Around,
}

impl Shape {
    pub fn name(self) -> &'static str {
        match self {
            Shape::FromZero => "0..Y",
            Shape::Around => "Y±50",
        }
    }

    /// The smallest `Y` searched.
    fn start(self) -> f64 {
        match self {
            Shape::FromZero => 10.0,
            Shape::Around => 100.0,
        }
    }
}

/// The next magnitude of the search grid.
fn step(y: f64) -> f64 {
    let ratio = if y < 1e7 { 1.002 } else { 1.05 };
    (y * ratio).floor().max(y + 1.0)
}

enum Outcome {
    /// Right at every magnitude of the grid.
    NoLimit,
    /// Right at `last`, wrong at `first`; every grid value up to `last` was right.
    Limit { last: f64, first: f64, why: String },
    /// Wrong at the smallest magnitude; the value is the number of grid points
    /// that are right all the same.
    WrongAtStart { why: String, right: usize },
}

fn search(shape: Shape, judge: impl Fn(f64) -> Result<(), String>) -> Outcome {
    let mut y = shape.start();
    if let Err(why) = judge(y) {
        let mut right = 0;
        while y <= CAP {
            right += usize::from(judge(y).is_ok());
            y = step(y);
        }
        return Outcome::WrongAtStart { why, right };
    }
    let mut last = y;
    loop {
        y = step(y);
        if y > CAP {
            return Outcome::NoLimit;
        }
        match judge(y) {
            Ok(()) => last = y,
            Err(mut why) => {
                let mut first = y;
                // Bisect down to neighbouring integers (or to 1e-12 relative).
                while first - last > 1.0 && (first - last) > first * 1e-12 {
                    let mid = ((first + last) / 2.0).floor();
                    match judge(mid) {
                        Ok(()) => last = mid,
                        Err(w) => {
                            first = mid;
                            why = w;
                        }
                    }
                }
                return Outcome::Limit { last, first, why };
            }
        }
    }
}

/// An integer as it is, above 1e12 in short scientific form.
fn number(y: f64) -> String {
    if y < 1e12 {
        format!("{y:.0}")
    } else {
        format!("{y:.7e}")
    }
}

fn cell(outcome: &Outcome) -> String {
    match outcome {
        Outcome::NoLimit => "none".into(),
        Outcome::Limit { last, first, .. } => format!("{} / {}", number(*last), number(*first)),
        Outcome::WrongAtStart { right: 0, .. } => "never right".into(),
        Outcome::WrongAtStart { .. } => "wrong from the start".into(),
    }
}

fn line(case: &Case, shape: Shape) -> String {
    let library = search(shape, |y| {
        std::panic::catch_unwind(|| (case.judge)(shape, y))
            .unwrap_or_else(|_| Err("the library panicked".into()))
    });
    // The same expectation computed from the values as `f32` holds them, with
    // no library code involved.
    let f32_alone = search(shape, |y| (case.judge_f32)(shape, y));
    let (why, source) = match &library {
        Outcome::NoLimit => (String::new(), ""),
        Outcome::Limit { why, .. } | Outcome::WrongAtStart { why, .. } => {
            (why.clone(), source(case.name, shape))
        }
    };
    format!(
        "{}|{}|{}|{}|{source}|{why}",
        case.name,
        shape.name(),
        cell(&library),
        cell(&f32_alone)
    )
}

/// Where the limit of a cell comes from, as `file:line` in the library's `src/`.
/// `None` for a cell without a limit.
fn source(chart: &str, shape: Shape) -> &'static str {
    let fixed = cfg!(all(
        feature = "fixed-point",
        not(any(feature = "floating-point", feature = "libm-math"))
    ));
    let integer = BACKEND == "integer-math";
    match (chart, shape) {
        // `saturating_from_num` into `I16F16`.
        ("line" | "smoothed line" | "curve", _) if fixed => "math/mod.rs:307",
        // `(self * 1000.0) as i32`.
        ("line" | "smoothed line" | "curve", _) if integer => "math/mod.rs:319",
        // The decade of the tick step is taken from a saturated `Number`.
        ("y axis ticks and labels", Shape::FromZero) if fixed || integer => "axes/traits.rs:207",
        // The label is `*self as i32`.
        ("y axis ticks and labels", Shape::FromZero) => "axes/traits.rs:250",
        // The ends of a bar are `f32` sums.
        ("error bars", Shape::Around) => "chart/error_bar.rs:447",
        // `Point2D::y` and every other value is an `f32`.
        _ => "data/point.rs:28",
    }
}

/// Every judge must accept the charts at an ordinary magnitude and refuse them
/// when one value they are given is off.
fn self_test() -> bool {
    let mut passed = true;
    for case in CASES {
        for shape in [Shape::FromZero, Shape::Around] {
            // Around a small Y the fault is many pixels for every chart; a
            // bar axis or a pie cannot show it around a large one.
            let y = match shape {
                Shape::FromZero => 1000.0,
                Shape::Around => 100.0,
            };
            for fault in [false, true] {
                FAULT.store(fault, Ordering::Relaxed);
                let verdict = (case.judge)(shape, y);
                if verdict.is_err() != fault {
                    println!(
                        "self-test FAILED: {} {} fault={fault}: {verdict:?}",
                        case.name,
                        shape.name()
                    );
                    passed = false;
                }
            }
        }
    }
    FAULT.store(false, Ordering::Relaxed);
    passed
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--self-test") {
        if !self_test() {
            std::process::exit(1);
        }
        println!("self-test passed: {BACKEND}");
        return;
    }
    std::panic::set_hook(Box::new(|_| {}));
    println!("backend|{BACKEND}");
    let only: Vec<String> = std::env::args().skip(1).collect();
    for case in CASES {
        if !only.is_empty() && !only.iter().any(|o| o == case.name) {
            continue;
        }
        for shape in [Shape::FromZero, Shape::Around] {
            println!("{}", line(case, shape));
        }
    }
}
