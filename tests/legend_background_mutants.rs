//! A draw target that fails on any one fill of the legend's background or
//! border makes both renderers return `ChartError::RenderingError`.
//!
//! The entry is hidden, so the renderers draw the background and the border
//! and nothing else: no later label or symbol can report the error for them.
//! The target fails one call only and accepts the calls after it.

use embedded_charts::{
    error::ChartError,
    legend::{
        traits::{
            DefaultLegendRenderer, Legend, LegendEntry, LegendRenderer, StandardLegendRenderer,
        },
        types::StandardLegendEntry,
        DefaultLegend, LegendEntryType, LegendPosition, LegendStyle, StandardLegend,
    },
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const BACKGROUND: Rgb565 = Rgb565::new(28, 56, 28);
const BORDER: Rgb565 = Rgb565::new(8, 16, 8);

/// Fails the fill with the index `fail_at` and remembers its area.
struct FailOnce {
    fail_at: usize,
    fills: usize,
    failed: Option<Rectangle>,
}

impl OriginDimensions for FailOnce {
    fn size(&self) -> Size {
        Size::new(64, 48)
    }
}

impl DrawTarget for FailOnce {
    type Color = Rgb565;
    type Error = ();

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(&mut self, _: I) -> Result<(), ()> {
        panic!("the background and the border are solid fills");
    }

    fn fill_solid(&mut self, area: &Rectangle, _: Rgb565) -> Result<(), ()> {
        let index = self.fills;
        self.fills += 1;
        if index == self.fail_at {
            self.failed = Some(*area);
            return Err(());
        }
        Ok(())
    }
}

fn style(color: Option<Rgb565>, border: Option<Rgb565>, width: u32) -> LegendStyle<Rgb565> {
    let mut style = LegendStyle::<Rgb565>::new();
    style.background.color = color;
    style.background.border_color = border;
    style.background.border_width = width;
    style
}

fn bar() -> LegendEntryType<Rgb565> {
    LegendEntryType::Bar {
        color: Rgb565::RED,
        border_color: None,
        border_width: 0,
    }
}

type Render = fn(LegendStyle<Rgb565>, Rectangle, &mut FailOnce) -> Result<(), ChartError>;

fn render_default(
    style: LegendStyle<Rgb565>,
    viewport: Rectangle,
    target: &mut FailOnce,
) -> Result<(), ChartError> {
    let mut legend = DefaultLegend::<Rgb565>::new(LegendPosition::TopLeft);
    legend.add_entry("a", bar()).unwrap();
    legend.entries_mut()[0].set_visible(false);
    legend.set_style(style);
    DefaultLegendRenderer::new().render(&legend, viewport, target)
}

fn render_standard(
    style: LegendStyle<Rgb565>,
    viewport: Rectangle,
    target: &mut FailOnce,
) -> Result<(), ChartError> {
    let mut legend = StandardLegend::<Rgb565>::new(LegendPosition::TopLeft);
    let mut entry = StandardLegendEntry::new("a", bar()).unwrap();
    entry.set_visible(false);
    legend.add_entry(entry).unwrap();
    legend.set_style(style);
    StandardLegendRenderer::new().render(&legend, viewport, target)
}

const RENDERERS: [(&str, Render); 2] = [("default", render_default), ("standard", render_standard)];

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

/// Fails each fill in turn. Every failure must reach the caller, and the areas
/// that failed must be `areas`, so that each of them was tried.
fn every_failure_is_reported(
    style: &LegendStyle<Rgb565>,
    viewport: Rectangle,
    areas: &[Rectangle],
) {
    for (name, render) in RENDERERS {
        let mut failed = Vec::new();
        // One index past the last fill: nothing fails and the render succeeds.
        for fail_at in 0..=areas.len() {
            let mut target = FailOnce {
                fail_at,
                fills: 0,
                failed: None,
            };
            let result = render(style.clone(), viewport, &mut target);
            match target.failed {
                Some(area) => {
                    assert_eq!(
                        result,
                        Err(ChartError::RenderingError),
                        "{name} renderer, failed fill of {area:?}"
                    );
                    failed.push(area);
                }
                None => assert_eq!(result, Ok(()), "{name} renderer"),
            }
        }
        assert_eq!(failed.len(), areas.len(), "{name} renderer: {failed:?}");
        for area in areas {
            assert!(failed.contains(area), "{name} renderer: {area:?}");
        }
    }
}

#[test]
fn a_failed_background_fill_without_a_border_is_reported() {
    let viewport = rect(5, 3, 40, 20);
    every_failure_is_reported(&style(Some(BACKGROUND), None, 2), viewport, &[viewport]);
}

#[test]
fn a_failed_fill_inside_or_on_the_border_is_reported() {
    // A 2 px border of a 40x20 viewport at (5, 3).
    let areas = [
        rect(7, 5, 36, 16), // background
        rect(5, 3, 40, 2),  // top
        rect(5, 21, 40, 2), // bottom
        rect(5, 5, 2, 16),  // left
        rect(43, 5, 2, 16), // right
    ];
    every_failure_is_reported(
        &style(Some(BACKGROUND), Some(BORDER), 2),
        rect(5, 3, 40, 20),
        &areas,
    );
}

#[test]
fn a_failed_fill_of_a_covering_border_is_reported() {
    // Two borders of 10 px are as high as the viewport.
    let viewport = rect(5, 3, 40, 20);
    every_failure_is_reported(
        &style(Some(BACKGROUND), Some(BORDER), 10),
        viewport,
        &[viewport],
    );
}
