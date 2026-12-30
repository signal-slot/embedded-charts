//! Draw calls of the circle legend symbols and circle line markers.
//!
//! On a display without a frame buffer every `fill_solid` costs an address
//! window, so neighbouring rows with equal spans must be one rectangle. The
//! pixels are compared with the styled `Circle` in the unit tests of
//! `src/legend`; here the calls are bounded.

use embedded_charts::{
    legend::{
        traits::{DefaultLegendRenderer, LegendRenderer},
        types::{MarkerShape, MarkerStyle, SymbolShape},
        DefaultLegend, LegendEntryType, LegendPosition,
    },
    style::LinePattern,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const CIRCLE: Rgb565 = Rgb565::GREEN;
const LINE: Rgb565 = Rgb565::RED;

/// Counts the calls that draw the circle's colour.
#[derive(Default)]
struct Calls {
    solid: usize,
    other: usize,
}

impl OriginDimensions for Calls {
    fn size(&self) -> Size {
        Size::new(120, 60)
    }
}

impl DrawTarget for Calls {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        if pixels.into_iter().any(|Pixel(_, c)| c == CIRCLE) {
            self.other += 1;
        }
        Ok(())
    }

    fn fill_contiguous<I: IntoIterator<Item = Rgb565>>(
        &mut self,
        _area: &Rectangle,
        colors: I,
    ) -> Result<(), Self::Error> {
        if colors.into_iter().any(|c| c == CIRCLE) {
            self.other += 1;
        }
        Ok(())
    }

    fn fill_solid(&mut self, _area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        if color == CIRCLE {
            self.solid += 1;
        }
        Ok(())
    }
}

/// The `fill_solid` calls of the circle of a one-entry legend, with room for a
/// symbol of `size` pixels.
fn circle_fills(size: u32, entry_type: LegendEntryType<Rgb565>) -> usize {
    let mut legend = DefaultLegend::<Rgb565>::new(LegendPosition::TopRight);
    let mut style = legend.style().clone();
    style.spacing.symbol_width = size.max(20);
    style.text.line_height = size;
    style.background.color = None;
    style.background.border_color = None;
    legend.set_style(style);
    legend.add_entry("a", entry_type).unwrap();

    let mut calls = Calls::default();
    let viewport = Rectangle::new(Point::zero(), Size::new(100, 40));
    DefaultLegendRenderer::new()
        .render(&legend, viewport, &mut calls)
        .unwrap();
    assert_eq!(calls.other, 0);
    assert!(calls.solid > 0);
    calls.solid
}

fn custom_symbol(size: u32) -> LegendEntryType<Rgb565> {
    LegendEntryType::Custom {
        color: CIRCLE,
        shape: SymbolShape::Circle,
        size,
    }
}

fn line_marker(size: u32, filled: bool) -> LegendEntryType<Rgb565> {
    LegendEntryType::Line {
        color: LINE,
        width: 1,
        pattern: LinePattern::Solid,
        marker: Some(MarkerStyle::new(MarkerShape::Circle, CIRCLE, size, filled)),
    }
}

fn assert_at_most(size: u32, entry_type: LegendEntryType<Rgb565>, max: usize) {
    let calls = circle_fills(size, entry_type.clone());
    println!("{size} px {entry_type:?}: {calls} fill_solid calls");
    assert!(calls <= max, "{size} px: {calls} calls, at most {max}");
}

#[test]
fn filled_custom_symbol() {
    assert_at_most(12, custom_symbol(12), 7);
    assert_at_most(20, custom_symbol(20), 11);
}

#[test]
fn filled_marker() {
    assert_at_most(12, line_marker(12, true), 7);
    assert_at_most(20, line_marker(20, true), 11);
}

#[test]
fn outlined_marker() {
    assert_at_most(12, line_marker(12, false), 12);
    assert_at_most(20, line_marker(20, false), 24);
}
