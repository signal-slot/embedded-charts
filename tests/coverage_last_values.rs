//! `Default` implementations of styles, builders and providers that no other
//! test ran. Where a type has a `new` without arguments, `default()` must give
//! the same value; otherwise the expected values are spelled out here.

use embedded_charts::axes::{LabelStyle, TickStyle};
use embedded_charts::dashboard::GridLayout;
use embedded_charts::grid::GridBuilder;
use embedded_charts::legend::style::{Margins, Padding};
use embedded_charts::legend::{
    BackgroundStyle, CompactLegendBuilder, CustomLegendBuilder, SpacingStyle,
    StandardLegendBuilder, TextStyle,
};
use embedded_charts::style::FontConfig;
use embedded_charts::time::{ManualTimeProvider, TimeProvider};
use embedded_graphics::pixelcolor::{Rgb565, RgbColor};

/// For types without `PartialEq`: `Debug` shows every field.
macro_rules! assert_same {
    ($left:expr, $right:expr) => {
        assert_eq!(format!("{:?}", $left), format!("{:?}", $right))
    };
}

#[test]
fn a_default_tick_is_a_visible_black_line_of_4_pixels() {
    let style = TickStyle::<Rgb565>::default();
    assert_same!(style, TickStyle::new(Rgb565::BLACK, 4));
    assert_eq!(style.line.color, Rgb565::BLACK);
    assert_eq!(style.length, 4);
    assert!(style.visible);
}

#[test]
fn a_default_axis_label_is_visible_and_black() {
    let style = LabelStyle::<Rgb565>::default();
    assert_same!(style, LabelStyle::new(Rgb565::BLACK));
    assert_eq!(style.color, Rgb565::BLACK);
    assert!(style.visible);
}

#[test]
fn the_default_font_is_black_and_12_pixels() {
    let font = FontConfig::<Rgb565>::default();
    assert_eq!(font.color, Rgb565::BLACK);
    assert_eq!(font.size, 12);
}

#[test]
fn legend_padding_and_margins_default_to_4_and_2_on_every_side() {
    assert_eq!(Padding::default(), Padding::new(4, 4, 4, 4));
    assert_eq!(Margins::default(), Margins::new(2, 2, 2, 2));
}

#[test]
fn default_legend_styles_are_the_new_ones() {
    assert_same!(TextStyle::<Rgb565>::default(), TextStyle::<Rgb565>::new());
    assert_same!(
        BackgroundStyle::<Rgb565>::default(),
        BackgroundStyle::<Rgb565>::new()
    );
    assert_same!(SpacingStyle::default(), SpacingStyle::new());
}

#[test]
fn default_legend_builders_are_the_new_ones() {
    assert_same!(
        StandardLegendBuilder::<Rgb565>::default(),
        StandardLegendBuilder::<Rgb565>::new()
    );
    assert_same!(
        CompactLegendBuilder::<Rgb565>::default(),
        CompactLegendBuilder::<Rgb565>::new()
    );
    assert_same!(
        CustomLegendBuilder::<Rgb565>::default(),
        CustomLegendBuilder::<Rgb565>::new()
    );
}

#[test]
fn the_default_grid_builder_is_the_new_one() {
    assert_same!(
        GridBuilder::<Rgb565>::default(),
        GridBuilder::<Rgb565>::new()
    );
}

#[test]
fn the_default_dashboard_grid_is_2_by_2() {
    let layout = GridLayout::default();
    assert_eq!((layout.rows, layout.cols), (2, 2));
}

/// "Create a new manual time provider starting at time zero."
#[test]
fn a_default_manual_clock_starts_at_zero() {
    let mut clock = ManualTimeProvider::default();
    assert_eq!((clock.current_time_ms(), clock.current_time_us()), (0, 0));
    assert_eq!((clock.elapsed_ms(), clock.elapsed_us()), (0, 0));
    clock.advance_ms(5);
    assert_eq!((clock.elapsed_ms(), clock.elapsed_us()), (5, 5_000));
}

/// "Time starts at 0 when the provider is created."
#[cfg(feature = "std")]
#[test]
fn a_default_std_clock_starts_at_zero() {
    use embedded_charts::time::StdTimeProvider;

    let before = std::time::Instant::now();
    let mut clock = StdTimeProvider::default();
    let now_us = clock.current_time_us();
    let elapsed_us = clock.elapsed_us();
    let limit = before.elapsed().as_micros() as u64;
    assert!(now_us <= limit, "{now_us} us, {limit} us since creation");
    assert!(
        elapsed_us <= limit,
        "{elapsed_us} us, {limit} us since creation"
    );
}

/// `AnimationFrameRenderer::default` is documented in the source as 60 FPS:
/// one frame every 1000 / 60 = 16 whole milliseconds.
#[cfg(feature = "animations")]
#[test]
fn the_default_frame_renderer_runs_at_60_fps() {
    use embedded_charts::render::AnimationFrameRenderer;

    let mut renderer = AnimationFrameRenderer::default();
    assert_eq!(renderer.frame_rate(), 60);
    assert!(!renderer.update(100), "no time has passed yet");
    assert!(!renderer.update(115), "15 ms are less than a frame");
    assert!(renderer.update(116), "16 ms are a frame");
}

#[cfg(feature = "scatter")]
#[test]
fn default_bubbles_grow_linearly_from_4_to_20() {
    use embedded_charts::chart::{SizeMapping, SizeScaling};

    let mapping = SizeMapping::default();
    assert_eq!((mapping.min_size, mapping.max_size), (4, 20));
    assert_eq!(mapping.scaling, SizeScaling::Linear);
}
