//! One check per chart type.

use embedded_charts::chart::traits::{ChartConfig, Margins};
use embedded_graphics::pixelcolor::Rgb565;

use crate::{canvas::raw, oracle::MARGIN, Canvas, Report, Scratch};

mod axes;
mod cartesian;
mod round;
mod tiles;

/// A check draws on an empty canvas and reports what it measured.
pub type Check = fn(&mut Canvas, &mut Scratch) -> Report;

pub const CHECKS: &[(&str, Check)] = &[
    ("line", cartesian::line),
    ("smooth_line", cartesian::smooth_line),
    ("curve", cartesian::curve),
    ("bar", tiles::bar),
    ("stacked_bar", tiles::stacked_bar),
    ("stacked_line", cartesian::stacked_line),
    ("scatter", cartesian::scatter),
    ("gauge", round::gauge),
    ("gauge_needle", round::gauge_needle),
    ("heatmap", tiles::heatmap),
    ("box_plot", tiles::box_plot),
    ("error_bar", tiles::error_bar),
    ("pie", round::pie),
    ("donut", round::donut),
    ("axes_grid", axes::axes_grid),
    ("legend", axes::legend),
];

/// Distinct colours; none is black, `EMPTY` or the flood fill's mark.
pub(crate) const fn color(n: u8) -> Rgb565 {
    Rgb565::new(31 - n, 8 + 2 * n, 3 + n)
}

pub(crate) fn key(n: u8) -> u16 {
    raw(color(n))
}

pub(crate) fn margins() -> Margins {
    Margins::all(MARGIN as u32)
}

pub(crate) fn config() -> ChartConfig<Rgb565> {
    ChartConfig {
        margins: margins(),
        ..ChartConfig::default()
    }
}
