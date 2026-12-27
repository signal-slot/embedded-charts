//! What the programs of this finding share. `measure` runs [`ops`], `same` runs
//! [`same`]; each prints the same lines on the host and in an emulated image,
//! apart from the stack and instruction counts, which only an image has.
#![cfg_attr(target_os = "none", no_std)]

pub mod frame;
pub mod ops;
pub mod platform;
pub mod same;

/// Prints the maths backend that the library uses.
///
/// # Errors
///
/// Only those of `out`.
pub fn print_backend(out: &mut impl core::fmt::Write) -> core::fmt::Result {
    fn name<T>(_: T) -> &'static str {
        core::any::type_name::<T>()
    }
    let full = name(embedded_charts::math::Math::backend());
    writeln!(out, "BACKEND {}", full.rsplit("::").next().unwrap_or(full))
}
