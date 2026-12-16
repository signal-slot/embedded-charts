//! Comprehensive tests for error types and error handling

use embedded_charts::error::{ChartError, DataError, LayoutError, RenderError};

#[test]
fn test_chart_error_display() {
    let errors = vec![
        (
            ChartError::InsufficientData,
            "Insufficient data to render the chart",
        ),
        (
            ChartError::InvalidRange,
            "Invalid range specified for axis or data",
        ),
        (ChartError::InvalidData, "Invalid data provided"),
        (
            ChartError::MemoryFull,
            "Memory allocation failed or buffer is full",
        ),
        (
            ChartError::RenderingError,
            "Error occurred during rendering",
        ),
        (
            ChartError::InvalidConfiguration,
            "Invalid configuration provided",
        ),
    ];

    for (error, expected_msg) in errors {
        assert_eq!(format!("{error}"), expected_msg);
    }
}

#[test]
fn test_chart_error_from_sub_errors() {
    // From DataError
    let data_err = DataError::BufferFull;
    let chart_err: ChartError = data_err.into();
    assert_eq!(chart_err, ChartError::DataError(data_err));

    // From LayoutError (lossy)
    let layout_err = LayoutError::InsufficientSpace;
    let chart_err: ChartError = layout_err.into();
    assert_eq!(chart_err, ChartError::InvalidConfiguration);

    // From RenderError (lossy)
    for render_err in [RenderError::DrawingFailed, RenderError::TextRenderingFailed] {
        let chart_err: ChartError = render_err.into();
        assert_eq!(chart_err, ChartError::RenderingError);
    }
}

#[test]
fn test_data_error_display() {
    let errors = vec![
        (DataError::InvalidDataPoint, "Invalid data point provided"),
        (DataError::BufferFull, "Buffer capacity exceeded"),
        (
            DataError::InsufficientData,
            "Insufficient data to perform operation",
        ),
    ];

    for (error, expected_msg) in errors {
        assert_eq!(format!("{error}"), expected_msg);
    }
}

#[test]
fn test_layout_error_display() {
    assert_eq!(
        format!("{}", LayoutError::InsufficientSpace),
        "Insufficient space for layout"
    );
}

#[test]
fn test_render_error_display() {
    let errors = vec![
        (RenderError::DrawingFailed, "Drawing operation failed"),
        (RenderError::TextRenderingFailed, "Text rendering failed"),
    ];

    for (error, expected_msg) in errors {
        assert_eq!(format!("{error}"), expected_msg);
    }
}

#[test]
fn test_error_debug_trait() {
    let chart_err = ChartError::InvalidData;
    let debug_str = format!("{chart_err:?}");
    assert!(debug_str.contains("InvalidData"));

    let data_err = DataError::BufferFull;
    let debug_str = format!("{data_err:?}");
    assert!(debug_str.contains("BufferFull"));

    let layout_err = LayoutError::InsufficientSpace;
    let debug_str = format!("{layout_err:?}");
    assert!(debug_str.contains("InsufficientSpace"));

    let render_err = RenderError::DrawingFailed;
    let debug_str = format!("{render_err:?}");
    assert!(debug_str.contains("DrawingFailed"));
}

#[test]
fn test_error_equality() {
    assert_eq!(ChartError::InvalidData, ChartError::InvalidData);
    assert_ne!(ChartError::InvalidData, ChartError::MemoryFull);

    assert_eq!(DataError::BufferFull, DataError::BufferFull);
    assert_ne!(DataError::BufferFull, DataError::InsufficientData);

    assert_eq!(
        LayoutError::InsufficientSpace,
        LayoutError::InsufficientSpace
    );

    assert_eq!(RenderError::DrawingFailed, RenderError::DrawingFailed);
    assert_ne!(RenderError::DrawingFailed, RenderError::TextRenderingFailed);
}

#[test]
fn test_error_copy_clone() {
    let chart_err = ChartError::InvalidData;
    let chart_copy = chart_err;
    assert_eq!(chart_copy, chart_err);

    let data_err = DataError::BufferFull;
    let data_copy = data_err;
    assert_eq!(data_copy, data_err);

    let layout_err = LayoutError::InsufficientSpace;
    let layout_copy = layout_err;
    assert_eq!(layout_copy, layout_err);

    let render_err = RenderError::DrawingFailed;
    let render_copy = render_err;
    assert_eq!(render_copy, render_err);
}

#[test]
fn test_error_sizes() {
    use core::mem::size_of;

    // No context data: the sub-errors are field-less enums.
    assert!(size_of::<DataError>() <= 1);
    assert!(size_of::<LayoutError>() <= 1);
    assert!(size_of::<RenderError>() <= 1);
    assert!(size_of::<ChartError>() <= 2);
    assert!(size_of::<embedded_charts::error::ChartResult<()>>() <= 2);
}

#[test]
fn test_chart_error_with_data_error_display() {
    let chart_err = ChartError::DataError(DataError::BufferFull);
    let display = format!("{chart_err}");
    assert!(display.contains("Data error:"));
    assert!(display.contains("Buffer capacity exceeded"));
}

#[test]
fn test_non_exhaustive_match_needs_wildcard() {
    // Outside the crate, every match on these enums needs a wildcard arm.
    fn describe(err: ChartError) -> &'static str {
        match err {
            ChartError::InsufficientData => "insufficient",
            ChartError::DataError(DataError::BufferFull) => "buffer full",
            _ => "other",
        }
    }

    assert_eq!(describe(ChartError::InsufficientData), "insufficient");
    assert_eq!(
        describe(ChartError::DataError(DataError::BufferFull)),
        "buffer full"
    );
    assert_eq!(describe(ChartError::MemoryFull), "other");
}

#[test]
#[cfg(feature = "std")]
fn test_std_error_trait() {
    use std::error::Error;

    let chart_err = ChartError::InvalidData;
    let _error_ref: &dyn Error = &chart_err;

    let data_err = DataError::BufferFull;
    let _error_ref: &dyn Error = &data_err;

    let layout_err = LayoutError::InsufficientSpace;
    let _error_ref: &dyn Error = &layout_err;

    let render_err = RenderError::DrawingFailed;
    let _error_ref: &dyn Error = &render_err;

    // source() returns the wrapped DataError
    let chart_err = ChartError::DataError(DataError::BufferFull);
    assert!(chart_err.source().is_some());

    let simple_err = ChartError::InvalidData;
    assert!(simple_err.source().is_none());
}

#[test]
fn test_result_type_aliases() {
    use embedded_charts::error::{ChartResult, DataResult, LayoutResult, RenderResult};

    let ok_result: ChartResult<i32> = Ok(42);
    assert_eq!(ok_result, Ok(42));

    let err_result: ChartResult<i32> = Err(ChartError::InvalidData);
    assert!(err_result.is_err());

    let data_result: DataResult<String> = Err(DataError::BufferFull);
    assert!(data_result.is_err());

    let layout_result: LayoutResult<f32> = Err(LayoutError::InsufficientSpace);
    assert!(layout_result.is_err());

    let render_result: RenderResult<()> = Err(RenderError::DrawingFailed);
    assert!(render_result.is_err());
}

#[test]
fn test_error_conversion_chain() {
    fn inner() -> Result<(), DataError> {
        Err(DataError::InsufficientData)
    }
    fn outer() -> Result<(), ChartError> {
        inner()?;
        Ok(())
    }

    assert_eq!(
        outer(),
        Err(ChartError::DataError(DataError::InsufficientData))
    );
}
