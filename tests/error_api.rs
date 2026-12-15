//! Pins the public behaviour of the error types in `embedded_charts::error`
//! and of `data::streaming::ErrorRecovery`: Display, From, Debug, Clone,
//! PartialEq and Copy. All enums are `#[non_exhaustive]`, so matches here
//! carry wildcard arms. No allocation is used (heapless / core::fmt::Write).

use core::fmt::{Debug, Display, Write};
use embedded_charts::data::{Point2D, StaticDataSeries};
use embedded_charts::error::{ChartError, DataError, LayoutError, RenderError};

fn assert_debug<T: Debug>() {}
fn assert_clone<T: Clone>() {}
fn assert_copy<T: Copy>() {}
fn assert_partial_eq<T: PartialEq>() {}
fn assert_eq_trait<T: Eq>() {}
fn assert_display<T: Display>() {}

fn render<T: Display>(value: &T) -> heapless::String<128> {
    let mut s = heapless::String::new();
    write!(s, "{value}").expect("message fits in 128 bytes");
    s
}

fn render_debug<T: Debug>(value: &T) -> heapless::String<128> {
    let mut s = heapless::String::new();
    write!(s, "{value:?}").expect("debug output fits in 128 bytes");
    s
}

const DATA_ERRORS: [DataError; 3] = [
    DataError::InvalidDataPoint,
    DataError::BufferFull,
    DataError::InsufficientData,
];

const LAYOUT_ERRORS: [LayoutError; 1] = [LayoutError::InsufficientSpace];

const RENDER_ERRORS: [RenderError; 2] =
    [RenderError::DrawingFailed, RenderError::TextRenderingFailed];

const CHART_ERRORS: [ChartError; 7] = [
    ChartError::InsufficientData,
    ChartError::InvalidRange,
    ChartError::InvalidData,
    ChartError::MemoryFull,
    ChartError::RenderingError,
    ChartError::InvalidConfiguration,
    ChartError::DataError(DataError::BufferFull),
];

#[test]
fn derived_traits_are_implemented() {
    assert_debug::<ChartError>();
    assert_clone::<ChartError>();
    assert_copy::<ChartError>();
    assert_partial_eq::<ChartError>();
    assert_eq_trait::<ChartError>();
    assert_display::<ChartError>();

    assert_debug::<DataError>();
    assert_clone::<DataError>();
    assert_copy::<DataError>();
    assert_partial_eq::<DataError>();
    assert_eq_trait::<DataError>();
    assert_display::<DataError>();

    assert_debug::<LayoutError>();
    assert_clone::<LayoutError>();
    assert_copy::<LayoutError>();
    assert_partial_eq::<LayoutError>();
    assert_eq_trait::<LayoutError>();
    assert_display::<LayoutError>();

    assert_debug::<RenderError>();
    assert_clone::<RenderError>();
    assert_copy::<RenderError>();
    assert_partial_eq::<RenderError>();
    assert_eq_trait::<RenderError>();
    assert_display::<RenderError>();
}

#[test]
fn display_is_non_empty_for_every_variant() {
    for e in DATA_ERRORS {
        assert!(!render(&e).is_empty(), "{e:?}");
    }
    for e in LAYOUT_ERRORS {
        assert!(!render(&e).is_empty(), "{e:?}");
    }
    for e in RENDER_ERRORS {
        assert!(!render(&e).is_empty(), "{e:?}");
    }
    for e in CHART_ERRORS {
        assert!(!render(&e).is_empty(), "{e:?}");
    }
}

#[test]
fn display_messages_are_distinct_per_type() {
    fn all_distinct<T: Display>(items: &[T]) {
        for (i, a) in items.iter().enumerate() {
            for b in &items[i + 1..] {
                assert_ne!(render(a), render(b));
            }
        }
    }
    all_distinct(&DATA_ERRORS);
    all_distinct(&RENDER_ERRORS);
    all_distinct(&CHART_ERRORS);
}

#[test]
fn chart_error_display_embeds_data_error_message() {
    for inner in DATA_ERRORS {
        let outer = render(&ChartError::DataError(inner));
        assert!(outer.contains(render(&inner).as_str()), "{outer}");
    }
}

#[test]
fn debug_names_the_variant() {
    assert_eq!(render_debug(&DataError::BufferFull).as_str(), "BufferFull");
    assert_eq!(
        render_debug(&LayoutError::InsufficientSpace).as_str(),
        "InsufficientSpace"
    );
    assert_eq!(
        render_debug(&RenderError::DrawingFailed).as_str(),
        "DrawingFailed"
    );
    assert_eq!(render_debug(&ChartError::MemoryFull).as_str(), "MemoryFull");
    assert_eq!(
        render_debug(&ChartError::DataError(DataError::BufferFull)).as_str(),
        "DataError(BufferFull)"
    );
}

#[test]
fn from_conversions_into_chart_error() {
    for d in DATA_ERRORS {
        assert_eq!(ChartError::from(d), ChartError::DataError(d));
        let via_into: ChartError = d.into();
        assert_eq!(via_into, ChartError::DataError(d));
    }
    for l in LAYOUT_ERRORS {
        assert_eq!(ChartError::from(l), ChartError::InvalidConfiguration);
    }
    for r in RENDER_ERRORS {
        assert_eq!(ChartError::from(r), ChartError::RenderingError);
    }
}

#[test]
fn question_mark_converts_each_error_type() {
    fn from_data() -> Result<(), ChartError> {
        Err(DataError::InsufficientData)?
    }
    fn from_layout() -> Result<(), ChartError> {
        Err(LayoutError::InsufficientSpace)?
    }
    fn from_render() -> Result<(), ChartError> {
        Err(RenderError::TextRenderingFailed)?
    }
    assert_eq!(
        from_data(),
        Err(ChartError::DataError(DataError::InsufficientData))
    );
    assert_eq!(from_layout(), Err(ChartError::InvalidConfiguration));
    assert_eq!(from_render(), Err(ChartError::RenderingError));
}

#[test]
fn buffer_full_comes_from_the_public_api() {
    let mut series = StaticDataSeries::<Point2D, 2>::new();
    series.push(Point2D::new(0.0, 0.0)).unwrap();
    series.push(Point2D::new(1.0, 1.0)).unwrap();
    let err = series.push(Point2D::new(2.0, 2.0)).unwrap_err();
    assert_eq!(err, DataError::BufferFull);
    assert_eq!(
        ChartError::from(err),
        ChartError::DataError(DataError::BufferFull)
    );
    // A wildcard arm is required because the enum is #[non_exhaustive].
    let text = match err {
        DataError::BufferFull => "full",
        _ => "other",
    };
    assert_eq!(text, "full");
}

#[test]
fn wildcard_matching_on_non_exhaustive_enums() {
    let class = |e: ChartError| match e {
        ChartError::DataError(_) => 1,
        ChartError::InsufficientData => 2,
        _ => 0,
    };
    assert_eq!(class(ChartError::DataError(DataError::BufferFull)), 1);
    assert_eq!(class(ChartError::InsufficientData), 2);
    assert_eq!(class(ChartError::MemoryFull), 0);
}

#[cfg(feature = "std")]
#[test]
fn std_error_impls_and_source() {
    use std::error::Error;
    fn assert_error<T: Error>() {}
    assert_error::<ChartError>();
    assert_error::<DataError>();
    assert_error::<LayoutError>();
    assert_error::<RenderError>();

    let wrapped = ChartError::DataError(DataError::BufferFull);
    let source = wrapped.source().expect("DataError variant has a source");
    assert_eq!(
        render_dyn(source).as_str(),
        render(&DataError::BufferFull).as_str()
    );
    assert!(ChartError::MemoryFull.source().is_none());
    assert!(DataError::BufferFull.source().is_none());

    fn render_dyn(e: &dyn Error) -> heapless::String<128> {
        let mut s = heapless::String::new();
        write!(s, "{e}").unwrap();
        s
    }
}

#[cfg(feature = "animations")]
mod error_recovery {
    use super::*;
    use embedded_charts::data::streaming::ErrorRecovery;

    const ALL: [ErrorRecovery; 3] = [
        ErrorRecovery::StopOnError,
        ErrorRecovery::ContinueOnError,
        ErrorRecovery::RetryOnError,
    ];

    #[test]
    fn derived_traits() {
        assert_debug::<ErrorRecovery>();
        assert_clone::<ErrorRecovery>();
        assert_copy::<ErrorRecovery>();
        assert_partial_eq::<ErrorRecovery>();
    }

    #[test]
    fn debug_and_equality() {
        let names = ["StopOnError", "ContinueOnError", "RetryOnError"];
        for (v, name) in ALL.iter().zip(names) {
            assert_eq!(render_debug(v).as_str(), name);
            let copy = *v;
            assert_eq!(copy, v.clone());
        }
        assert_ne!(ALL[0], ALL[1]);
        assert_ne!(ALL[1], ALL[2]);
    }

    #[test]
    fn wildcard_match_and_pipeline_default() {
        let label = |r: ErrorRecovery| match r {
            ErrorRecovery::StopOnError => "stop",
            _ => "other",
        };
        assert_eq!(label(ErrorRecovery::StopOnError), "stop");
        assert_eq!(label(ErrorRecovery::RetryOnError), "other");

        let cfg = embedded_charts::data::streaming::PipelineConfig::default();
        assert_eq!(cfg.error_recovery, ErrorRecovery::ContinueOnError);
    }
}
