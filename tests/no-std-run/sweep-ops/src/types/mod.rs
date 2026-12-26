//! The types that the sweep operates.

pub mod animate;
pub mod ring;
pub mod stream;
pub mod view;

use crate::Type;

/// `check.sh` has the same names and fails if one of them prints no lines.
pub static ALL: &[Type] = &[
    Type {
        name: "ring",
        run: ring::run,
    },
    Type {
        name: "stream-buffer",
        run: stream::run_buffer,
    },
    Type {
        name: "source",
        run: stream::run_source,
    },
    Type {
        name: "pipeline",
        run: stream::run_pipeline,
    },
    Type {
        name: "manager",
        run: stream::run_manager,
    },
    Type {
        name: "value-animator",
        run: animate::run_value,
    },
    Type {
        name: "multi-state",
        run: animate::run_multi_state,
    },
    Type {
        name: "stream-animator",
        run: animate::run_streaming,
    },
    Type {
        name: "time-based",
        run: animate::run_time_based,
    },
    Type {
        name: "viewport",
        run: view::run,
    },
];
