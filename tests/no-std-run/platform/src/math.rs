//! `fast_sqrt`, `fast_sin` and `fast_cos` against libm in `f64`.
//!
//! Every limit names the line of src/platform it comes from. Where there is
//! none, the group only reports the largest error.

use core::f32::consts::{FRAC_PI_2, PI};
use core::fmt;

use embedded_charts::platform::PlatformOptimized;

use crate::Report;

/// A stated error limit (the error must be below it) and where it is stated.
type Limit = Option<(f64, &'static str)>;

/// Which of the three functions, with its reference and its kind of error.
#[derive(Clone, Copy)]
enum Function {
    /// Relative error.
    Sqrt,
    /// Absolute error.
    Sin,
    /// Absolute error.
    Cos,
}

impl Function {
    fn name(self) -> &'static str {
        match self {
            Function::Sqrt => "sqrt",
            Function::Sin => "sin",
            Function::Cos => "cos",
        }
    }

    fn call<P: PlatformOptimized>(self, x: f32) -> f32 {
        match self {
            Function::Sqrt => P::fast_sqrt(x),
            Function::Sin => P::fast_sin(x),
            Function::Cos => P::fast_cos(x),
        }
    }

    fn error(self, x: f32, got: f32) -> f64 {
        // The reference takes the same rounded `f32` argument.
        let (want, relative) = match self {
            Function::Sqrt => (libm::sqrt(x as f64), true),
            Function::Sin => (libm::sin(x as f64), false),
            Function::Cos => (libm::cos(x as f64), false),
        };
        let mut error = libm::fabs(got as f64 - want);
        if relative && want != 0.0 {
            error /= want;
        }
        if error.is_nan() {
            f64::INFINITY
        } else {
            error
        }
    }
}

struct Group<P> {
    function: Function,
    cases: u32,
    worst: f64,
    at: f32,
    platform: core::marker::PhantomData<P>,
}

impl<P: PlatformOptimized> Group<P> {
    fn new(function: Function) -> Self {
        Group {
            function,
            cases: 0,
            worst: 0.0,
            at: 0.0,
            platform: core::marker::PhantomData,
        }
    }

    fn case(&mut self, x: f32) {
        #[allow(unused_mut)]
        let mut got = self.function.call::<P>(x);
        #[cfg(feature = "fault-accuracy")]
        if x == 1.0 {
            got += 0.25;
        }
        let error = self.function.error(x, got);
        if self.cases == 0 || error > self.worst {
            self.worst = error;
            self.at = x;
        }
        self.cases += 1;
    }

    fn end(self, range: &str, platform: &str, limit: Limit, report: &mut Report) {
        let ok = self.cases > 0 && limit.is_none_or(|(limit, _)| self.worst < limit);
        line!(
            "group {}.{range} platform={platform} cases={} worst={:.3e} at={:e} ({:#010x}) limit={} {}",
            self.function.name(),
            self.cases,
            self.worst,
            self.at,
            self.at.to_bits(),
            Shown(limit),
            if ok { "ok" } else { "FAIL" }
        );
        report.groups += 1;
    }
}

struct Shown(Limit);

impl fmt::Display for Shown {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Some((limit, source)) => write!(f, "{limit} [{source}]"),
            None => f.write_str("none"),
        }
    }
}

/// The limits that src/platform states for one platform.
struct Limits {
    /// Relative error of sqrt for normal positive input.
    sqrt_normal: Limit,
    /// Relative error of sqrt over the range of the host test.
    sqrt_test: Limit,
    /// The range of that test.
    sqrt_range: (f32, f32),
    /// sin on [0, π/2].
    sin_quadrant: Limit,
    /// sin and cos on [-4π, 4π], the range of the host tests.
    sin_test: Limit,
    cos_test: Limit,
    /// sin and cos within ±100 radians (and so also on [0, π/2]).
    sin_wide: Limit,
    cos_wide: Limit,
    /// Result that sqrt documents for NaN, +inf and -inf.
    sqrt_special: Option<(&'static str, &'static str, &'static str, &'static str)>,
    /// Where sin and cos document NaN for NaN and infinite input.
    trig_special: Option<&'static str>,
    /// Where 0 is stated for zero and negative input of sqrt.
    zero: Option<&'static str>,
    negative: Option<&'static str>,
}

const NONE: Limits = Limits {
    sqrt_normal: None,
    sqrt_test: None,
    sqrt_range: (0.01, 10000.0),
    sin_quadrant: None,
    sin_test: None,
    cos_test: None,
    sin_wide: None,
    cos_wide: None,
    sqrt_special: None,
    trig_special: None,
    zero: None,
    negative: None,
};

fn limits(platform: &str) -> Limits {
    // Both ARM types have the sqrt of `CortexM0Platform` (arm.rs:173).
    let arm = Limits {
        sqrt_normal: Some((0.0018, "arm.rs:29-30")),
        sqrt_range: (0.01, 10000.0),
        sqrt_special: Some(("NaN", "NaN", "0", "arm.rs:28-29")),
        zero: Some("arm.rs:28"),
        negative: Some("arm.rs:28"),
        ..NONE
    };
    match platform {
        "CortexM0Platform" => Limits {
            sqrt_test: Some((1e-3, "arm.rs:525,530")),
            sin_quadrant: Some((0.002, "arm.rs:60")),
            sin_test: Some((0.002, "arm.rs:509")),
            cos_test: Some((0.002, "arm.rs:513")),
            sin_wide: Some((0.002, "arm.rs:60")),
            cos_wide: Some((0.002, "arm.rs:60,84")),
            trig_special: Some("arm.rs:62-63,84"),
            ..arm
        },
        "CortexM4Platform" => Limits {
            sqrt_test: Some((1e-3, "arm.rs:525,534")),
            sin_quadrant: Some((0.0005, "arm.rs:181")),
            sin_test: Some((0.0005, "arm.rs:517")),
            cos_test: Some((0.0005, "arm.rs:521")),
            sin_wide: Some((0.0005, "arm.rs:181")),
            cos_wide: Some((0.0005, "arm.rs:181,209")),
            trig_special: Some("arm.rs:184,209"),
            ..arm
        },
        "RiscVPlatform" => Limits {
            sqrt_test: Some((1e-3, "riscv.rs:422")),
            sqrt_range: (1e-3, 10000.0),
            sin_quadrant: Some((0.005, "riscv.rs:65")),
            sin_test: Some((0.006, "riscv.rs:456")),
            cos_test: Some((0.006, "riscv.rs:457")),
            zero: Some("riscv.rs:430"),
            negative: Some("riscv.rs:431"),
            ..NONE
        },
        _ => NONE,
    }
}

/// `n + 1` evenly spaced values from `low` to `high`.
fn sweep(low: f32, high: f32, n: u32) -> impl Iterator<Item = f32> {
    (0..=n).map(move |i| low + (high - low) * (i as f32 / n as f32))
}

/// Multiples of π/2 up to `k`, each with its two neighbours in `f32`.
fn quarter_turns(k: i32) -> impl Iterator<Item = f32> {
    (-k..=k).flat_map(|k| {
        let x = k as f32 * FRAC_PI_2;
        let bits = x.to_bits();
        // Zero has no neighbour one bit down.
        let below = f32::from_bits(bits.saturating_sub(1));
        [below, x, f32::from_bits(bits + 1)]
    })
}

const SMALL: [f32; 10] = [
    0.0, -0.0, 1e-30, -1e-30, 1e-8, -1e-8, 1e-3, -1e-3, 1.0, -1.0,
];

fn trig<P: PlatformOptimized>(function: Function, platform: &str, report: &mut Report) {
    let limits = limits(platform);
    let (quadrant, test, wide) = match function {
        Function::Cos => (limits.cos_wide, limits.cos_test, limits.cos_wide),
        _ => (limits.sin_quadrant, limits.sin_test, limits.sin_wide),
    };

    let mut group = Group::<P>::new(function);
    sweep(0.0, FRAC_PI_2, 8000).for_each(|x| group.case(x));
    group.end("quadrant", platform, quadrant, report);

    let mut group = Group::<P>::new(function);
    SMALL.iter().for_each(|&x| group.case(x));
    quarter_turns(8).for_each(|x| {
        // The neighbour above 4π is outside the range of the tests.
        if x.abs() <= 4.0 * PI {
            group.case(x)
        }
    });
    sweep(-4.0 * PI, 4.0 * PI, 20000).for_each(|x| group.case(x));
    group.end("test", platform, test, report);

    let mut group = Group::<P>::new(function);
    quarter_turns(63).for_each(|x| group.case(x));
    sweep(-100.0, 100.0, 40000).for_each(|x| group.case(x));
    group.end("wide", platform, wide, report);

    // Large arguments: no limit is stated beyond ±100.
    let mut group = Group::<P>::new(function);
    for x in [101.0, 1e3, 1e4, 1e5, 1e6, 1e9, 1e20, f32::MAX] {
        group.case(x);
        group.case(-x);
    }
    group.end("far", platform, None, report);
}

fn sqrt<P: PlatformOptimized>(platform: &str, report: &mut Report) {
    let limits = limits(platform);

    // Every exponent of a normal number, 256 mantissas and the last one.
    let mut group = Group::<P>::new(Function::Sqrt);
    for exponent in 1..=254u32 {
        for step in 0..=256u32 {
            let mantissa = (step << 15).min(0x007f_ffff);
            group.case(f32::from_bits((exponent << 23) | mantissa));
        }
    }
    group.end("normal", platform, limits.sqrt_normal, report);

    let (low, high) = limits.sqrt_range;
    let mut group = Group::<P>::new(Function::Sqrt);
    sweep(low, high, 20000).for_each(|x| group.case(x));
    let mut x = low;
    while x <= high {
        group.case(x);
        x *= 1.001;
    }
    quarter_turns(8).for_each(|x| {
        if x >= low && x <= high {
            group.case(x)
        }
    });
    group.end("test", platform, limits.sqrt_test, report);

    // Subnormal input: documented as far off on ARM, no limit anywhere.
    let mut group = Group::<P>::new(Function::Sqrt);
    for bits in [1, 2, 100, 0x1000, 0x0010_0000, 0x0040_0000, 0x007f_ffff] {
        group.case(f32::from_bits(bits));
    }
    group.end("subnormal", platform, None, report);
}

/// Prints the result for one input; `false` if it is not the documented one.
fn value<P: PlatformOptimized>(
    function: Function,
    x: f32,
    want: Option<(&str, &'static str)>,
    platform: &str,
) -> bool {
    let got = function.call::<P>(x);
    let ok = match want {
        Some(("NaN", _)) => got.is_nan(),
        Some(_) => got == 0.0,
        None => true,
    };
    match want {
        Some((want, source)) => line!(
            "value {platform} {}({x:e}) = {got:e} ({:#010x}) documented={want} [{source}] {}",
            function.name(),
            got.to_bits(),
            if ok { "ok" } else { "FAIL" }
        ),
        None => line!(
            "value {platform} {}({x:e}) = {got:e} ({:#010x}) documented=nothing",
            function.name(),
            got.to_bits()
        ),
    }
    ok
}

/// Line of a group whose cases have documented results instead of an error.
fn values(name: &str, platform: &str, cases: u32, wrong: u32, judged: u32, report: &mut Report) {
    line!(
        "group {name} platform={platform} cases={cases} judged={judged} wrong={wrong} {}",
        if wrong == 0 && cases > 0 {
            "ok"
        } else {
            "FAIL"
        }
    );
    report.groups += 1;
}

fn special<P: PlatformOptimized>(platform: &str, report: &mut Report) {
    let limits = limits(platform);
    let zero = |source: Option<&'static str>| source.map(|source| ("0", source));

    for (name, inputs, source) in [
        ("sqrt.zero", &[0.0, -0.0][..], limits.zero),
        (
            "sqrt.negative",
            &[-1e-45, -1e-30, -1.0, -4.0, -1e30, f32::MIN][..],
            limits.negative,
        ),
    ] {
        let mut wrong = 0;
        for &x in inputs {
            wrong += !value::<P>(Function::Sqrt, x, zero(source), platform) as u32;
        }
        let cases = inputs.len() as u32;
        let judged = if source.is_some() { cases } else { 0 };
        values(name, platform, cases, wrong, judged, report);
    }

    let documented = limits.sqrt_special;
    let mut wrong = 0;
    for (x, want) in [
        (f32::NAN, documented.map(|d| (d.0, d.3))),
        (f32::INFINITY, documented.map(|d| (d.1, d.3))),
        (f32::NEG_INFINITY, documented.map(|d| (d.2, d.3))),
    ] {
        wrong += !value::<P>(Function::Sqrt, x, want, platform) as u32;
    }
    let judged = if documented.is_some() { 3 } else { 0 };
    values("sqrt.special", platform, 3, wrong, judged, report);

    for (name, function) in [
        ("sin.special", Function::Sin),
        ("cos.special", Function::Cos),
    ] {
        let want = limits.trig_special.map(|source| ("NaN", source));
        let mut wrong = 0;
        for x in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            wrong += !value::<P>(function, x, want, platform) as u32;
        }
        let judged = if want.is_some() { 3 } else { 0 };
        values(name, platform, 3, wrong, judged, report);
    }
}

pub fn run<P: PlatformOptimized>(platform: &str, report: &mut Report) {
    sqrt::<P>(platform, report);
    trig::<P>(Function::Sin, platform, report);
    trig::<P>(Function::Cos, platform, report);
    special::<P>(platform, report);
}
