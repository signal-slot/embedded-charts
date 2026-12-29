//! The scenario families, one file each. Every file exports `SCENARIOS`, which
//! [`FAMILIES`](crate::FAMILIES) joins.

#[cfg(feature = "floating-point")]
pub mod aa;
pub mod axes;
pub mod bars;
pub mod dashboard;
pub mod data;
pub mod interact;
pub mod library;
pub mod lines;
pub mod round;
