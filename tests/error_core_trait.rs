//! The error types implement `core::error::Error` in every feature set.

use core::error::Error;
use embedded_charts::error::{ChartError, DataError, LayoutError, RenderError};

#[test]
fn error_types_are_dyn_error() {
    let errors: [&dyn Error; 4] = [
        &ChartError::InsufficientData,
        &DataError::InvalidDataPoint,
        &LayoutError::InsufficientSpace,
        &RenderError::DrawingFailed,
    ];
    for e in errors {
        let _ = e.source();
    }
}

#[test]
fn chart_error_source() {
    let wrapped = ChartError::from(DataError::InvalidDataPoint);
    let e: &dyn Error = &wrapped;
    assert!(e.source().is_some());
    assert!((&ChartError::InsufficientData as &dyn Error)
        .source()
        .is_none());
}
