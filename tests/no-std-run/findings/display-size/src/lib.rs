//! Draws each chart type on a display of a given size and measures how far
//! the picture is from the places computed in `f64`.
//!
//! `no_std` and without an allocator, so that the host program and the image
//! for QEMU mps2-an385 run the same checks.
#![no_std]

pub mod canvas;
pub mod checks;
pub mod oracle;

pub use canvas::{Call, Canvas, CALLS};

/// The maths backend the library uses in this build.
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

/// A position may differ by this much on each axis from the `f64` place.
pub const POINT_TOLERANCE: f64 = 1.0;
/// A pixel of the wrong colour may lie this far from the ideal edge.
pub const EDGE_TOLERANCE: f64 = 1.5;
/// Allowance for the rounding of the `f32` input values themselves.
pub const SLACK: f64 = 0.01;

/// What a check measured.
#[derive(Clone, Copy)]
pub struct Report {
    /// Largest distance in pixels from the ideal place.
    pub err: f64,
    pub tolerance: f64,
    /// Something is missing or extra, so that there is no distance to give.
    pub fault: Option<&'static str>,
}

impl Report {
    pub fn new(tolerance: f64) -> Self {
        Report {
            err: 0.0,
            tolerance,
            fault: None,
        }
    }

    pub fn add(&mut self, err: f64) {
        if err > self.err {
            self.err = err;
        }
    }

    pub fn require(&mut self, ok: bool, fault: &'static str) {
        if !ok && self.fault.is_none() {
            self.fault = Some(fault);
        }
    }

    pub fn right(&self) -> bool {
        self.fault.is_none() && self.err <= self.tolerance + SLACK
    }

    /// The line for one chart and size.
    pub fn write(
        &self,
        out: &mut impl core::fmt::Write,
        chart: &str,
        (w, h): (u32, u32),
    ) -> core::fmt::Result {
        writeln!(
            out,
            "RESULT backend={BACKEND} chart={chart} size={w}x{h} verdict={} err={:.3} tol={} fault={}",
            if self.right() { "right" } else { "WRONG" },
            self.err,
            self.tolerance,
            self.fault.unwrap_or("-"),
        )
    }
}

/// Memory a check needs besides the canvas.
pub struct Scratch<'a> {
    /// For following a curve; a few thousand entries are enough.
    pub stack: &'a mut [u32],
}
