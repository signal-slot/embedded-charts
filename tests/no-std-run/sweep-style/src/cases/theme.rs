//! `style::themes`: the predefined themes and custom ones, as `Rgb565` and as
//! `Rgb888`, and a chart and a label drawn in their colours.

use super::{add_color, area, chart_data, color};
use crate::{Frame, Rng, Sum};
use embedded_charts::chart::traits::{Chart as _, ChartBuilder};
use embedded_charts::chart::LineChart;
use embedded_charts::render::{text::TextRenderer, ChartRenderer};
use embedded_charts::style::{ColorUtils, Theme};
use embedded_graphics::{
    geometry::Point,
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::{IntoStorage, Rgb565, Rgb888},
};

fn predefined<C>(index: u32) -> Theme<C>
where
    C: embedded_graphics::pixelcolor::PixelColor + From<Rgb565>,
{
    match index {
        0 => Theme::light(),
        1 => Theme::dark(),
        2 => Theme::vibrant(),
        3 => Theme::pastel(),
        4 => Theme::nature(),
        5 => Theme::ocean(),
        6 => Theme::sunset(),
        7 => Theme::cyberpunk(),
        8 => Theme::minimal(),
        _ => Theme::retro(),
    }
}

fn colors<C: embedded_graphics::pixelcolor::PixelColor>(t: &Theme<C>) -> [C; 9] {
    [
        t.background,
        t.primary,
        t.secondary,
        t.text,
        t.grid,
        t.accent,
        t.success,
        t.warning,
        t.error,
    ]
}

fn custom(rng: &mut Rng) -> Theme<Rgb565> {
    let mut theme = Theme::new(color(rng), color(rng), color(rng), color(rng), color(rng));
    if rng.flag() {
        theme = theme.with_accent(color(rng));
    }
    if rng.flag() {
        theme = theme.with_success(color(rng));
    }
    if rng.flag() {
        theme = theme.with_warning(color(rng));
    }
    if rng.flag() {
        theme = theme.with_error(color(rng));
    }
    theme
}

/// The first ten of every twenty cases take the predefined themes in turn.
pub fn theme(number: u32, rng: &mut Rng, frame: &mut Frame, sum: &mut Sum) -> bool {
    let index = number % 20;
    let theme: Theme<Rgb565> = if index < 10 {
        for c in colors(&predefined::<Rgb888>(index)) {
            sum.u32(c.into_storage());
        }
        predefined(index)
    } else {
        custom(rng)
    };
    for c in colors(&theme) {
        add_color(sum, c);
        add_color(sum, ColorUtils::contrasting_color(c));
    }

    let viewport = area(rng, 30, 20);
    let mut ok = ChartRenderer::clear_area(viewport, theme.background, frame).is_ok();
    let line = rng.pick(&colors(&theme));
    let Ok(chart) = LineChart::builder()
        .line_color(line)
        .line_width(rng.uint(1, 3))
        .background_color(theme.background)
        .build()
    else {
        return false;
    };
    ok &= chart
        .draw(&chart_data(rng), chart.config(), viewport, frame)
        .is_ok();
    let style = MonoTextStyle::new(&FONT_6X10, theme.text);
    ok &= TextRenderer::draw_text("Theme", Point::zero(), &style, frame).is_ok();
    ok
}
