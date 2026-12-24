//! Board-independent part of the embedded-charts board measurements.
//!
//! The firmware of each board (hardware/frdm-mcxa153, hardware/m5stack-core-basic)
//! reads command lines, feeds them to [`run_command`] together with its own
//! draw target, a [`Probe`] for time and stack, and a byte [`Sink`], and this
//! crate prints the result lines. The host reference uses the same code with
//! [`NoProbe`], so a board run is checked by comparing lines.
//!
//! # Protocol
//!
//! Input: ASCII lines of at most [`MAX_LINE`] bytes ending in LF; CR is
//! ignored; tokens are separated by spaces; empty lines produce no output.
//!
//! - `list`: one `SCENARIO name=<name> kind=<k> n=<n> radius=<r>` line per
//!   standard scenario;
//! - `std [reps=<n>]`: one `RUN` line per standard scenario;
//! - `run kind=<line|bar|pie> [n=<count>] [radius=<r>] [reps=<n>]`: one `RUN`
//!   line; omitted parameters default to that kind's standard scenario;
//! - `help`: `INFO <text>` lines;
//! - anything else, or a parameter out of range: `ERR <reason>`.
//!
//! Every non-empty command ends with the line `END`. The boot banner
//! ([`write_banner`]) is `READY board=<board> backend=<BACKEND>`.
//!
//! The `RUN` line, every field always present:
//!
//! ```text
//! RUN board=<b> name=<name> kind=<k> n=<n> radius=<r> reps=<reps> ok=<0|1> cycles=<u64|-> us=<u64|-> stack=<u32|-> draw=<8 hex> fnv=<8 hex|-> lit=<u32|->
//! ```
//!
//! Lines are written with a trailing LF and without `core::fmt`.
#![cfg_attr(not(test), no_std)]
#![deny(missing_docs)]

mod frame;
mod hash;
mod out;
mod profile;
mod protocol;
mod run;
mod scenario;

pub use frame::{BenchTarget, FrameBuffer, NullTarget, FB_HEIGHT, FB_WIDTH};
pub use hash::{ColorCode, Fnv1a, HashTarget};
pub use out::{write_dec, write_hex8, Sink};
pub use profile::{Profile, FRDM_MCXA153, M5STACK_CORE_BASIC};
pub use protocol::{parse, Command, LineBuffer, Push, MAX_LINE};
pub use run::{
    handle_byte, run_command, write_banner, write_line_too_long, NoProbe, Probe, TimeUnit,
};
pub use scenario::{
    draw_bar, draw_line, draw_pie, draw_scenario, Kind, Scenario, MAX_REPS, MAX_SERIES, MAX_SLICES,
};

/// The math backend embedded-charts was built with, by the library's
/// precedence: floating-point > libm-math > fixed-point > cordic-math >
/// integer-math. A build-time choice (features of this crate).
///
/// Each named value also asserts, at compile time, that the library's
/// `Math::backend` returns that backend: a feature mapped to the wrong library
/// backend in Cargo.toml does not compile instead of printing a wrong name.
#[cfg(feature = "floating-point")]
pub const BACKEND: &str = {
    const _: fn() -> embedded_charts::math::FloatingPointBackend =
        embedded_charts::math::Math::backend;
    "floating-point"
};
/// The math backend embedded-charts was built with.
#[cfg(all(feature = "libm-math", not(feature = "floating-point")))]
pub const BACKEND: &str = {
    const _: fn() -> embedded_charts::math::LibmBackend = embedded_charts::math::Math::backend;
    "libm-math"
};
/// The math backend embedded-charts was built with.
#[cfg(all(
    feature = "fixed-point",
    not(any(feature = "floating-point", feature = "libm-math"))
))]
pub const BACKEND: &str = {
    const _: fn() -> embedded_charts::math::FixedPointBackend =
        embedded_charts::math::Math::backend;
    "fixed-point"
};
/// The math backend embedded-charts was built with.
#[cfg(all(
    feature = "cordic-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point"
    ))
))]
pub const BACKEND: &str = {
    const _: fn() -> embedded_charts::math::CordicBackend = embedded_charts::math::Math::backend;
    "cordic-math"
};
/// The math backend embedded-charts was built with.
#[cfg(all(
    feature = "integer-math",
    not(any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math"
    ))
))]
pub const BACKEND: &str = {
    const _: fn() -> embedded_charts::math::IntegerBackend = embedded_charts::math::Math::backend;
    "integer-math"
};
/// The math backend embedded-charts was built with: none selected (the
/// library then falls back to plain `f32`).
#[cfg(not(any(
    feature = "floating-point",
    feature = "libm-math",
    feature = "fixed-point",
    feature = "cordic-math",
    feature = "integer-math"
)))]
pub const BACKEND: &str = "none";
