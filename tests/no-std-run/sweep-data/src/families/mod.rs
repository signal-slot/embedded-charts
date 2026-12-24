//! What the sweep calls, one module per part of the library.

mod aggregation;
mod bounds;
mod ring;
mod scale;
mod streaming;

use crate::Family;

const fn family(name: &'static str, cases: u32, run: crate::families::Run) -> Family {
    Family { name, cases, run }
}

type Run =
    fn(&mut crate::input::Input, &mut crate::sum::Sum) -> embedded_charts::error::ChartResult<()>;

pub static ALL: &[Family] = &[
    family("ring", 120, ring::ring),
    family("mean", 60, aggregation::mean),
    family("median", 60, aggregation::median),
    family("min-max", 60, aggregation::min_max),
    family("first", 60, aggregation::first),
    family("last", 60, aggregation::last),
    family("max", 60, aggregation::max),
    family("min", 60, aggregation::min),
    family("group-stats", 60, aggregation::group_stats),
    family("lttb", 120, aggregation::lttb),
    family("uniform", 60, aggregation::uniform),
    family("stream-buffer", 60, streaming::buffer),
    family("pipeline", 60, streaming::pipeline),
    family("bounds", 120, bounds::bounds),
    family("log-scale", 180, scale::logarithmic),
    family("linear-scale", 120, scale::linear),
];
