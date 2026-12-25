//! Scenarios that run the same way on the host and on an emulated no_std
//! processor, so that the two outputs can be compared line by line.
//!
//! A program (`src/bin/host.rs`, or an emulated image) owns a [`FrameBuffer`]
//! and a [`Sink`] and calls [`run_all`], which prints
//!
//! ```text
//! BEGIN backend=<name>
//! RUN name=<name> ok=<0|1> sum=<8 hex> lit=<n or ->
//! END count=<n>
//! ```
//!
//! with one `RUN` line per scenario, each written after the scenario returned.
//! Nothing here allocates, and the runner does not use `core::fmt`.
//!
//! Every scenario family has its own file in `src/scenarios/`. Adding a
//! scenario means adding an entry to that file's `SCENARIOS`; this file does
//! not change.
#![cfg_attr(not(test), no_std)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod frame;
mod hash;
mod out;
mod run;
pub mod scenarios;

pub use frame::{FrameBuffer, FB_HEIGHT, FB_WIDTH};
pub use hash::{DataSum, Fnv1a};
pub use out::{write_dec, write_hex8, Sink};
pub use run::{run_all, run_scenarios, Body, Scenario};

/// One file of `src/scenarios/`.
#[derive(Clone, Copy)]
pub struct Family {
    /// The module name.
    pub name: &'static str,
    /// The module's `SCENARIOS`.
    pub scenarios: &'static [Scenario],
}

/// Every scenario family of this build, in the order they run.
pub static FAMILIES: &[Family] = &[
    Family {
        name: "lines",
        scenarios: scenarios::lines::SCENARIOS,
    },
    Family {
        name: "bars",
        scenarios: scenarios::bars::SCENARIOS,
    },
    Family {
        name: "round",
        scenarios: scenarios::round::SCENARIOS,
    },
    Family {
        name: "axes",
        scenarios: scenarios::axes::SCENARIOS,
    },
    // The library's `anti-aliasing` feature forces the floating-point backend.
    #[cfg(feature = "floating-point")]
    Family {
        name: "aa",
        scenarios: scenarios::aa::SCENARIOS,
    },
    Family {
        name: "dashboard",
        scenarios: scenarios::dashboard::SCENARIOS,
    },
    Family {
        name: "data",
        scenarios: scenarios::data::SCENARIOS,
    },
    Family {
        name: "interact",
        scenarios: scenarios::interact::SCENARIOS,
    },
    Family {
        name: "library",
        scenarios: scenarios::library::SCENARIOS,
    },
];

/// Every scenario of this build, in the order they run.
pub fn all_scenarios() -> impl Iterator<Item = &'static Scenario> {
    FAMILIES.iter().flat_map(|f| f.scenarios)
}

#[cfg(not(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
)))]
compile_error!(
    "enable one maths backend: floating-point, libm-math, fixed-point, cordic-math or integer-math"
);

/// The active maths backend of embedded-charts, by the library's precedence:
/// floating-point > libm-math > fixed-point > cordic-math > integer-math.
pub const BACKEND: &str = if cfg!(feature = "floating-point") {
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

// The library must have selected the backend that `BACKEND` names. A wrong
// feature mapping in Cargo.toml would change the host and the target alike, so
// comparing their outputs cannot show it. These lines then do not compile.
#[cfg(feature = "floating-point")]
const _: fn() -> embedded_charts::math::FloatingPointBackend = embedded_charts::math::Math::backend;
#[cfg(all(feature = "libm-math", not(feature = "floating-point")))]
const _: fn() -> embedded_charts::math::LibmBackend = embedded_charts::math::Math::backend;
#[cfg(all(
    feature = "fixed-point",
    not(any(feature = "floating-point", feature = "libm-math"))
))]
const _: fn() -> embedded_charts::math::FixedPointBackend = embedded_charts::math::Math::backend;
#[cfg(all(
    feature = "cordic-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point"
    ))
))]
const _: fn() -> embedded_charts::math::CordicBackend = embedded_charts::math::Math::backend;
#[cfg(all(
    feature = "integer-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math"
    ))
))]
const _: fn() -> embedded_charts::math::IntegerBackend = embedded_charts::math::Math::backend;

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn names_are_unique_and_printable() {
        let mut seen = BTreeSet::new();
        for s in all_scenarios() {
            assert!(
                !s.name.is_empty()
                    && s.name
                        .bytes()
                        .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_')),
                "{:?}: compare.sh accepts only a-z, 0-9 and _",
                s.name
            );
            assert!(seen.insert(s.name), "{:?} is used twice", s.name);
        }
        assert!(!seen.is_empty());
    }

    /// A scenario that leaves the frame black or adds no value to the checksum
    /// would compare equal whatever the target does.
    #[test]
    fn every_scenario_succeeds_and_leaves_a_result() {
        for s in all_scenarios() {
            match s.body {
                Body::Draw(f) => {
                    let mut fb = FrameBuffer::new();
                    assert!(f(&mut fb), "{} failed", s.name);
                    assert!(fb.lit() > 0, "{} drew nothing", s.name);
                }
                Body::Data(f) => {
                    let mut sum = DataSum::new();
                    assert!(f(&mut sum), "{} failed", s.name);
                    assert!(sum.count() > 0, "{} added no value", s.name);
                }
            }
        }
    }

    #[test]
    fn two_runs_print_the_same() {
        let mut fb = FrameBuffer::new();
        let (mut a, mut b) = (Vec::new(), Vec::new());
        run_all(&mut fb, &mut a);
        run_all(&mut fb, &mut b);
        assert_eq!(a, b);
    }
}
