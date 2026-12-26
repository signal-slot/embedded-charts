//! Compares every function of `Math` with `f64` results of the exact value the
//! backend received. See README.md.
//!
//! Prints `LINE` with the largest errors of each function, `REST` with those of
//! its ordinary results and `FAULT` for each kind of result that is not ordinary
//! error. `check.sh` compares the `FAULT` lines with README.md.
//!
//! `--examples` draws the charts that show a fault instead.
//! `--inject FUNCTION=FAULT` spoils one result, for `check.sh --self-test`.

#[cfg(not(any(
    all(
        feature = "floating-point",
        not(feature = "libm-math"),
        not(feature = "fixed-point"),
        not(feature = "integer-math"),
        not(feature = "cordic-math")
    ),
    all(
        feature = "libm-math",
        not(feature = "floating-point"),
        not(feature = "fixed-point"),
        not(feature = "integer-math"),
        not(feature = "cordic-math")
    ),
    all(
        feature = "fixed-point",
        not(feature = "floating-point"),
        not(feature = "libm-math"),
        not(feature = "integer-math"),
        not(feature = "cordic-math")
    ),
    all(
        feature = "integer-math",
        not(feature = "floating-point"),
        not(feature = "libm-math"),
        not(feature = "fixed-point"),
        not(feature = "cordic-math")
    ),
    all(
        feature = "cordic-math",
        not(feature = "floating-point"),
        not(feature = "libm-math"),
        not(feature = "fixed-point"),
        not(feature = "integer-math")
    ),
)))]
compile_error!("enable exactly one maths backend");

mod examples;
mod number;

use embedded_charts::math::{Math, Number};
use number::{exact, held, inputs, show, Group, LIMITS};
use std::collections::{BTreeMap, BTreeSet};
use std::panic::catch_unwind;

const F32: bool = LIMITS.step == 0.0;
/// Relative rounding error of an `f32` operation, with a little room.
const ULP: f64 = 1.2e-7;

/// How a function is called.
enum Call {
    One(fn(Number) -> Number, fn(f64) -> f64),
    Two(fn(Number, Number) -> Number, fn(f64, f64) -> f64),
}

/// What a result may differ by, from the inputs and the exact result.
type Allowed = fn(f64, f64, f64) -> f64;

struct Function {
    name: &'static str,
    call: Call,
    allowed: Allowed,
}

fn steps(n: f64) -> f64 {
    n * LIMITS.step
}

fn exactly(_: f64, _: f64, _: f64) -> f64 {
    0.0
}

fn sqrt_allowed(_: f64, _: f64, want: f64) -> f64 {
    // The smallest result of micromath is 8.1e-20, also for 0.
    steps(1.0) + want * LIMITS.sqrt + if F32 { 1.0e-19 } else { 0.0 }
}

fn pow_allowed(x: f64, y: f64, want: f64) -> f64 {
    if !F32 {
        return steps(1.0) + want.abs() * 1.0e-7 * (1.0 + y.abs());
    }
    let whole = y == y.floor();
    // micromath takes a fractional power as exp(y * ln(x)).
    let log = if LIMITS.sqrt > 0.01 && !whole {
        LIMITS.log
    } else {
        0.0
    };
    let relative = (y.abs() * (log + ULP)).exp_m1() + 1.0e-6 * (1.0 + (y * x.abs().ln()).abs());
    want.abs() * relative + f64::from(f32::from_bits(4))
}

fn log_allowed(_: f64, _: f64, want: f64) -> f64 {
    LIMITS.log + if F32 { want.abs() * 2.0 * ULP } else { 0.0 }
}

/// Allowed error of `sin`, `cos` and `tan` beyond `Limits::angle`, where the
/// documentation says that results have no meaning.
const MEANINGLESS: f64 = f64::INFINITY;

fn trig_allowed(x: f64, _: f64, _: f64) -> f64 {
    if x.abs() > LIMITS.angle {
        MEANINGLESS
    } else if LIMITS.angle < f64::MAX {
        // `wrap_angle_q28` says its turns add up to less than 0.001 at the end.
        LIMITS.trig + 0.001 * x.abs() / LIMITS.angle
    } else {
        LIMITS.trig
    }
}

fn tan_allowed(x: f64, _: f64, want: f64) -> f64 {
    if x.abs() > LIMITS.angle {
        return MEANINGLESS;
    }
    if LIMITS.tan_band == 0.0 {
        return want.abs() * 1.0e-6 + f64::from(f32::from_bits(1));
    }
    // The error of a quotient of an inexact sine and an inexact cosine.
    let trig = trig_allowed(x, 0.0, 0.0);
    let room = (x.cos().abs() - trig).max(trig / 10.0);
    trig * (1.0 + want.abs()) / room + steps(1.0) + 2.0 / 65_536.0
}

fn angle_unit_allowed(_: f64, _: f64, want: f64) -> f64 {
    if F32 {
        // The factor, the product and its rounding.
        want.abs() * 1.5 * ULP + f64::from(f32::from_bits(1))
    } else {
        steps(1.0)
    }
}

fn atan2_allowed(_: f64, _: f64, _: f64) -> f64 {
    LIMITS.atan2
}

fn functions() -> Vec<Function> {
    let one = |name, call, exact, allowed| Function {
        name,
        call: Call::One(call, exact),
        allowed,
    };
    let two = |name, call, exact, allowed| Function {
        name,
        call: Call::Two(call, exact),
        allowed,
    };
    vec![
        one("sqrt", Math::sqrt, f64::sqrt, sqrt_allowed),
        one("abs", Math::abs, f64::abs, exactly),
        two("min", Math::min, f64::min, exactly),
        two("max", Math::max, f64::max, exactly),
        one("floor", Math::floor, f64::floor, exactly),
        one("ceil", Math::ceil, f64::ceil, exactly),
        two("pow", Math::pow, f64::powf, pow_allowed),
        one("ln", Math::ln, f64::ln, log_allowed),
        one("log10", Math::log10, f64::log10, log_allowed),
        one("sin", Math::sin, f64::sin, trig_allowed),
        one("cos", Math::cos, f64::cos, trig_allowed),
        one("tan", Math::tan, f64::tan, tan_allowed),
        one(
            "to_radians",
            Math::to_radians,
            f64::to_radians,
            angle_unit_allowed,
        ),
        one(
            "to_degrees",
            Math::to_degrees,
            f64::to_degrees,
            angle_unit_allowed,
        ),
        two("atan2", Math::atan2, f64::atan2, atan2_allowed),
    ]
}

/// Whether `got` is what the backend's documentation or comments put in place of
/// the exact result `want`.
fn stands_in(name: &str, got: f64, want: f64) -> bool {
    if LIMITS.tan_band == 0.0 {
        return false; // micromath and libm document none
    }
    match name {
        "sqrt" => want.is_nan() && got == 0.0,
        "pow" if want.is_nan() => got == 0.0,
        "pow" if want.is_infinite() => got == held(want),
        // Documented by CordicBackend: 0 below about 1e-38.
        "pow" => F32 && got == 0.0 && want.abs() < 1.2e-38,
        "ln" | "log10" => !want.is_finite() && got == -100.0,
        "tan" => LIMITS.tan_band_documented && cut_tan(name, got, want) && got * want > 0.0,
        _ => false,
    }
}

/// `tan` next to a right angle, where it is cut to +-100.
fn cut_tan(name: &str, got: f64, want: f64) -> bool {
    name == "tan" && LIMITS.tan_band != 0.0 && got.abs() == 100.0 && want.abs() > 90.0
}

enum Verdict {
    /// Nothing to measure: both are NaN, or a documented stand-in, or an angle
    /// too large to have a meaning.
    Undefined,
    /// Within what the documentation or the number format implies.
    Ordinary,
    /// `large`: too far off, or infinite. `undefined`: some other value than the
    /// stand-in where no finite result exists. `nan`, `sign`, `panic`: as named.
    Fault(&'static str),
}

fn judge(name: &str, got: f64, want: f64, allowed: f64) -> Verdict {
    let limited = held(want);
    // Even then a sine must be one.
    let meaningless = allowed == MEANINGLESS && (name == "tan" || got.abs() < 1.001);
    if got.is_nan() && want.is_nan() || stands_in(name, got, want) || meaningless {
        Verdict::Undefined
    } else if got == want || got == limited && want.is_finite() {
        Verdict::Ordinary
    } else if !want.is_finite() {
        Verdict::Fault("undefined")
    } else if got.is_nan() {
        Verdict::Fault("nan")
    } else if cut_tan(name, got, want) {
        Verdict::Fault(if got * want < 0.0 { "sign" } else { "large" })
    } else if allowed < MEANINGLESS && (got - limited).abs() <= allowed {
        Verdict::Ordinary
    } else if got * want < 0.0 {
        Verdict::Fault("sign")
    } else {
        Verdict::Fault("large")
    }
}

/// The largest of some numbers and the call that gave it.
#[derive(Default)]
struct Largest(Option<(f64, String)>);

impl Largest {
    fn add(&mut self, value: f64, at: &dyn Fn() -> String) {
        // NaN: no number is an answer, or the result is none.
        let value = if value.is_nan() { f64::INFINITY } else { value };
        if self.0.as_ref().is_none_or(|(largest, _)| value > *largest) {
            self.0 = Some((value, at()));
        }
    }

    fn value(&self) -> String {
        match &self.0 {
            Some((value, _)) => format!("{value:.2e}"),
            None => "-".into(),
        }
    }

    /// The call; `-` without an error.
    fn at(&self) -> &str {
        match &self.0 {
            Some((value, at)) if *value > 0.0 => at,
            _ => "-",
        }
    }
}

/// The largest errors of one kind. Each has its own call: the largest absolute
/// error is often a small relative one, and neither need be the furthest beyond
/// what is allowed.
#[derive(Default)]
struct Worst {
    absolute: Largest,
    /// Only of calls whose exact result is not 0.
    relative: Largest,
    /// Error over allowed error.
    share: Largest,
    count: u32,
    groups: BTreeSet<Group>,
}

impl Worst {
    fn add(&mut self, got: f64, want: f64, allowed: f64, group: Group, at: &dyn Fn() -> String) {
        let over = |error: f64, by: f64| if error == 0.0 { 0.0 } else { error / by };
        let absolute = if got == want { 0.0 } else { (got - want).abs() };
        self.count += 1;
        self.groups.insert(group);
        self.absolute.add(absolute, at);
        if want != 0.0 {
            self.relative.add(over(absolute, want.abs()), at);
        }
        self.share.add(over(absolute, allowed), at);
    }

    /// The fields end in `; ` because calls contain spaces and commas.
    fn show(&self) -> String {
        let (absolute, relative, share) = (&self.absolute, &self.relative, &self.share);
        format!(
            "abs={} rel={} share={}; abs at {}; rel at {}; share at {}",
            absolute.value(),
            relative.value(),
            share.value(),
            absolute.at(),
            relative.at(),
            share.at()
        )
    }
}

/// Calls the function with every input and prints its lines.
fn check(function: &Function, inject: Option<&str>) {
    let name = function.name;
    let mut calls = 0;
    let mut all = Worst::default();
    let mut ordinary = Worst::default();
    let mut faults = BTreeMap::<&str, Worst>::new();

    let mut judge_call = |result: Option<Number>, want: f64, (x, y), group, args: String| {
        calls += 1;
        let limited = held(want);
        let Some(result) = result else {
            let at = || format!("{name}({args}) panics, should be {limited:?}");
            for worst in [&mut all, faults.entry("panic").or_default()] {
                worst.add(f64::NAN, limited, 1.0, group, &at);
            }
            return;
        };
        let got = match inject {
            Some("nan") if calls == 1 => f64::NAN,
            Some("large") if calls == 1 => exact(result) * 2.0 + 1.0,
            _ => exact(result),
        };
        let allowed = (function.allowed)(x, y, want);
        let at = || format!("{name}({args}) = {got:?}, should be {limited:?}");
        let (worst, limited) = match judge(name, got, want, allowed) {
            Verdict::Undefined => return,
            Verdict::Ordinary => (&mut ordinary, limited),
            Verdict::Fault(kind) => (
                faults.entry(kind).or_default(),
                if want.is_finite() { limited } else { want },
            ),
        };
        for worst in [&mut all, worst] {
            worst.add(got, limited, allowed, group, &at);
        }
    };

    let inputs = inputs();
    match function.call {
        Call::One(call, reference) => {
            for &(x, group) in &inputs {
                let result = catch_unwind(|| match inject {
                    Some("panic") => panic!("injected"),
                    _ => call(x),
                });
                let v = exact(x);
                judge_call(result.ok(), reference(v), (v, 0.0), group, show(x));
            }
        }
        Call::Two(call, reference) => {
            for &(x, group_x) in &inputs {
                for &(y, group_y) in &inputs {
                    let result = catch_unwind(|| call(x, y)).ok();
                    let (v, w) = (exact(x), exact(y));
                    let args = format!("{}, {}", show(x), show(y));
                    judge_call(result, reference(v, w), (v, w), group_x.max(group_y), args);
                }
            }
        }
    }

    let bad: u32 = faults.values().map(|w| w.count).sum();
    println!(
        "LINE {} {name} calls={calls} faults={bad} {}",
        LIMITS.name,
        all.show()
    );
    println!("REST {} {name} {}", LIMITS.name, ordinary.show());
    for (kind, worst) in &faults {
        let groups: Vec<_> = worst.groups.iter().map(|g| g.name()).collect();
        let (groups, count) = (groups.join(","), worst.count);
        println!(
            "FAULT {} {name} {kind} {groups} count={count} {}",
            LIMITS.name,
            worst.show()
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let inject = match args[..] {
        [] => None,
        ["--examples"] => return examples::show(),
        ["--inject", fault] => Some(fault.split_once('=').expect("FUNCTION=FAULT")),
        _ => panic!("unknown arguments: {args:?}"),
    };
    let backend = std::any::type_name_of_val(&Math::backend());
    println!(
        "BACKEND {} {}",
        LIMITS.name,
        backend.rsplit(':').next().unwrap_or_default()
    );
    // A panic is a result here; its message would only be noise.
    std::panic::set_hook(Box::new(|_| {}));
    let functions = functions();
    for function in &functions {
        let fault = inject.filter(|(name, _)| *name == function.name);
        if fault.is_none_or(|(_, kind)| kind != "missing") {
            check(function, fault.map(|(_, kind)| kind));
        }
    }
    println!("END {}", functions.len());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The call furthest beyond its allowance has neither the largest absolute
    /// nor the largest relative error here.
    #[test]
    fn each_largest_error_has_its_own_call() {
        let mut worst = Worst::default();
        for (got, want, allowed, at) in [
            (1.5, 1.0, 0.01, "share"),
            (1100.0, 1000.0, 50.0, "absolute"),
            (0.003, 0.001, 0.001, "relative"),
        ] {
            worst.add(got, want, allowed, Group::Chart, &|| at.into());
        }
        assert_eq!(
            worst.show(),
            "abs=1.00e2 rel=2.00e0 share=5.00e1; \
             abs at absolute; rel at relative; share at share"
        );
    }

    #[test]
    fn a_result_without_an_exact_number_is_infinitely_wrong() {
        let mut worst = Worst::default();
        worst.add(0.5, 0.0, 1.0, Group::Zero, &|| "zero".into());
        assert_eq!(worst.relative.value(), "-");
        worst.add(f64::NAN, 1.0, 1.0, Group::Chart, &|| "nan".into());
        assert_eq!(
            (worst.absolute.value().as_str(), worst.relative.at()),
            ("inf", "nan")
        );
    }
}
