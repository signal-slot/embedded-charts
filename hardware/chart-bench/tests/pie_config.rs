//! `draw_pie` passes a written-out config instead of `chart.config()`, so that
//! the firmware image does not link the title drawing (see
//! `Scenario::pie_config`). It must stay equal to what the builder produces:
//! this test fails when a builder default of the library changes.

use chart_bench::{Profile, Scenario, FRDM_MCXA153, M5STACK_CORE_BASIC};
use embedded_charts::prelude::*;
use embedded_graphics::pixelcolor::Rgb565;

fn assert_equals_builder_config<C>(profile: &Profile<C>)
where
    C: PixelColor + From<Rgb565> + core::fmt::Debug + 'static,
{
    // Built as `draw_pie` builds it.
    let chart = PieChart::builder()
        .radius(28)
        .colors(profile.pie_colors)
        .build()
        .unwrap();

    // No `..`: a field added to `ChartConfig` must be compared here too.
    let ChartConfig {
        title,
        background_color,
        margins,
        show_grid,
        grid_color,
    } = Scenario::pie_config::<C>();
    let built = chart.config();
    assert_eq!(title, &built.title, "title");
    assert_eq!(
        background_color, &built.background_color,
        "background_color"
    );
    assert_eq!(margins, &built.margins, "margins");
    assert_eq!(show_grid, &built.show_grid, "show_grid");
    assert_eq!(grid_color, &built.grid_color, "grid_color");
}

#[test]
fn pie_config_equals_the_builder_config_on_the_frdm_board() {
    assert_equals_builder_config(&FRDM_MCXA153);
}

#[test]
fn pie_config_equals_the_builder_config_on_the_m5stack() {
    assert_equals_builder_config(&M5STACK_CORE_BASIC);
}
