//! Entries that do not fit the viewport in the direction in which the entries
//! run (down for vertical, right for horizontal) are left out: `render` draws
//! nothing outside the viewport in that direction and `calculate_layout` returns
//! the rectangles of the drawn entries only.

use embedded_charts::error::ChartError;
use embedded_charts::legend::{
    traits::{DefaultLegendRenderer, Legend, LegendRenderer, StandardLegendRenderer},
    types::StandardLegendEntry,
    DefaultLegend, LegendEntry, LegendEntryType, LegendOrientation, LegendPosition, LegendStyle,
    StandardLegend,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const W: i32 = 1000;
const H: i32 = 400;
const ORIGIN: Point = Point::new(7, 5);

struct Fb(Vec<Rgb565>);

impl Fb {
    fn new() -> Self {
        Self(vec![Rgb565::BLACK; (W * H) as usize])
    }

    /// Every pixel that was drawn, with its colour.
    fn drawn(&self) -> impl Iterator<Item = (Point, Rgb565)> + '_ {
        (0..H)
            .flat_map(|y| (0..W).map(move |x| Point::new(x, y)))
            .map(|p| (p, self.0[(p.y * W + p.x) as usize]))
            .filter(|&(_, c)| c != Rgb565::BLACK)
    }
}

impl OriginDimensions for Fb {
    fn size(&self) -> Size {
        Size::new(W as u32, H as u32)
    }
}

impl DrawTarget for Fb {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, c) in pixels {
            if (0..W).contains(&p.x) && (0..H).contains(&p.y) {
                self.0[(p.y * W + p.x) as usize] = c;
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
enum Renderer {
    Default,
    Standard,
}

const RENDERERS: [Renderer; 2] = [Renderer::Default, Renderer::Standard];
const ORIENTATIONS: [LegendOrientation; 2] =
    [LegendOrientation::Vertical, LegendOrientation::Horizontal];

/// The symbol colour of entry `i`; the labels are white.
fn color(i: usize) -> Rgb565 {
    Rgb565::new(31, i as u8 * 2, 0)
}

struct Outcome {
    layout: Result<Vec<Rectangle>, ChartError>,
    fb: Fb,
    size: Size,
}

/// Lays out and draws a legend with one entry per element of `visible`, each
/// labelled "AB".
fn legend(
    renderer: Renderer,
    orientation: LegendOrientation,
    mut style: LegendStyle<Rgb565>,
    visible: &[bool],
    viewport: Rectangle,
) -> Outcome {
    style.text.color = Rgb565::WHITE;
    style.background.color = None;
    style.background.border_color = None;
    let bar = |i| LegendEntryType::Bar {
        color: color(i),
        border_color: None,
        border_width: 0,
    };
    let mut fb = Fb::new();
    let (layout, size) = match renderer {
        Renderer::Default => {
            let mut legend = DefaultLegend::<Rgb565>::new(LegendPosition::TopLeft);
            legend.set_style(style);
            legend.set_orientation(orientation);
            for (i, &v) in visible.iter().enumerate() {
                legend.add_entry("AB", bar(i)).unwrap();
                legend.entries_mut()[i].set_visible(v);
            }
            let r = DefaultLegendRenderer::new();
            r.render(&legend, viewport, &mut fb).unwrap();
            let layout = r.calculate_layout(&legend, viewport);
            (layout, legend.calculate_size())
        }
        Renderer::Standard => {
            let mut legend = StandardLegend::<Rgb565>::new(LegendPosition::TopLeft);
            legend.set_style(style);
            legend.set_orientation(orientation);
            for (i, &v) in visible.iter().enumerate() {
                let mut e = StandardLegendEntry::new("AB", bar(i)).unwrap();
                e.set_visible(v);
                legend.add_entry(e).unwrap();
            }
            let r = StandardLegendRenderer::new();
            r.render(&legend, viewport, &mut fb).unwrap();
            let layout = r.calculate_layout(&legend, viewport);
            (layout, Legend::calculate_size(&legend))
        }
    };
    Outcome {
        layout: layout.map(|l| l.iter().copied().collect()),
        fb,
        size,
    }
}

/// A viewport with `run` px in the running direction and plenty across it.
fn viewport(orientation: LegendOrientation, run: u32) -> Rectangle {
    let size = match orientation {
        LegendOrientation::Horizontal => Size::new(run, 40),
        _ => Size::new(100, run),
    };
    Rectangle::new(ORIGIN, size)
}

/// Extent of `n` entries labelled "AB" in the default style.
fn extent(orientation: LegendOrientation, n: u32) -> u32 {
    let entry = match orientation {
        LegendOrientation::Horizontal => 40,
        _ => 16,
    };
    n * entry + n.saturating_sub(1) * 4
}

/// Checks that exactly the entries `want` are drawn, inside the rectangles of
/// `calculate_layout`, and nothing outside the viewport in the running direction.
fn check(
    renderer: Renderer,
    orientation: LegendOrientation,
    visible: &[bool],
    run: u32,
    want: &[usize],
) {
    let vp = viewport(orientation, run);
    let out = legend(renderer, orientation, LegendStyle::default(), visible, vp);
    let what = format!("{renderer:?} {orientation:?} run {run}");
    for (p, _) in out.fb.drawn() {
        let (at, start) = match orientation {
            LegendOrientation::Horizontal => (p.x, ORIGIN.x),
            _ => (p.y, ORIGIN.y),
        };
        assert!(
            at >= start && (at - start) < run as i32,
            "{what}: pixel {p:?} is outside the viewport"
        );
    }
    let layout = out.layout.unwrap();
    assert_eq!(layout.len(), want.len(), "{what}: layout {layout:?}");
    for (p, c) in out.fb.drawn() {
        assert!(
            layout.iter().any(|r| r.contains(p)),
            "{what}: pixel {p:?} {c:?} is in no layout rectangle"
        );
    }
    for i in 0..visible.len() {
        let slot = want.iter().position(|&w| w == i);
        let symbol: Vec<Point> = out
            .fb
            .drawn()
            .filter(|&(_, c)| c == color(i))
            .map(|(p, _)| p)
            .collect();
        match slot {
            Some(slot) => {
                assert!(!symbol.is_empty(), "{what}: entry {i} is missing");
                assert!(
                    symbol.iter().all(|&p| layout[slot].contains(p)),
                    "{what}: entry {i} is not at {:?}",
                    layout[slot]
                );
            }
            None => assert!(symbol.is_empty(), "{what}: entry {i} is drawn"),
        }
    }
}

#[test]
fn entries_that_do_not_fit_are_left_out() {
    for renderer in RENDERERS {
        for orientation in ORIENTATIONS {
            // Two entries fit, with room for a part of the third.
            let run = extent(orientation, 2) + 10;
            check(renderer, orientation, &[true; 8], run, &[0, 1]);
        }
    }
}

#[test]
fn exact_fit_and_one_pixel_less() {
    for renderer in RENDERERS {
        for orientation in ORIENTATIONS {
            let run = extent(orientation, 4);
            check(renderer, orientation, &[true; 4], run, &[0, 1, 2, 3]);
            check(renderer, orientation, &[true; 4], run - 1, &[0, 1, 2]);
        }
    }
}

#[test]
fn a_first_entry_that_does_not_fit_is_left_out_too() {
    for renderer in RENDERERS {
        for orientation in ORIENTATIONS {
            let run = extent(orientation, 1);
            check(renderer, orientation, &[true; 3], run, &[0]);
            check(renderer, orientation, &[true; 3], run - 1, &[]);
        }
    }
}

#[test]
fn empty_viewport_draws_nothing() {
    for renderer in RENDERERS {
        for orientation in ORIENTATIONS {
            check(renderer, orientation, &[true; 3], 0, &[]);
            let vp = Rectangle::new(ORIGIN, Size::zero());
            let out = legend(
                renderer,
                orientation,
                LegendStyle::default(),
                &[true; 3],
                vp,
            );
            assert_eq!(out.fb.drawn().count(), 0, "{renderer:?} {orientation:?}");
            assert_eq!(out.layout.unwrap(), []);
        }
    }
}

#[test]
fn hidden_entries_take_no_room() {
    let visible = [false, true, false, true, true, false, true];
    for renderer in RENDERERS {
        for orientation in ORIENTATIONS {
            let run = extent(orientation, 3);
            check(renderer, orientation, &visible, run, &[1, 3, 4]);
            check(renderer, orientation, &visible, run - 1, &[1, 3]);
        }
    }
}

#[test]
fn calculate_layout_holds_eight_entries_that_fit() {
    for orientation in ORIENTATIONS {
        let renderer = Renderer::Standard;
        let all: Vec<usize> = (0..8).collect();
        check(
            renderer,
            orientation,
            &[true; 16],
            extent(orientation, 8),
            &all,
        );

        let vp = viewport(orientation, extent(orientation, 9));
        let out = legend(
            renderer,
            orientation,
            LegendStyle::default(),
            &[true; 16],
            vp,
        );
        assert_eq!(out.layout, Err(ChartError::InvalidConfiguration));
        assert!(out.fb.drawn().any(|(_, c)| c == color(8)));
        assert!(!out.fb.drawn().any(|(_, c)| c == color(9)));
    }
}

#[test]
fn a_viewport_of_calculate_size_draws_every_entry() {
    let styles = [
        LegendStyle::<Rgb565>::default(),
        LegendStyle::compact(),
        LegendStyle::professional(),
        LegendStyle::minimal(),
    ];
    for renderer in RENDERERS {
        for orientation in ORIENTATIONS {
            for style in &styles {
                let roomy = Rectangle::new(ORIGIN, Size::new(900, 300));
                let want = legend(renderer, orientation, style.clone(), &[true; 8], roomy);
                let tight = Rectangle::new(ORIGIN, want.size);
                let got = legend(renderer, orientation, style.clone(), &[true; 8], tight);
                assert!(
                    got.fb.0 == want.fb.0,
                    "{renderer:?} {orientation:?} {:?}",
                    want.size
                );
                assert_eq!(got.layout.unwrap().len(), 8);
            }
        }
    }
}
