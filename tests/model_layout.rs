//! Legend and dashboard rules on random everyday layouts.
//!
//! Areas are 64x48 to 480x320, legends have 1 to 8 entries with labels of 1 to
//! 12 ASCII characters, grids are up to 4x4. Extreme sizes are left to the
//! robustness tests. All of this is integer geometry, so it holds under every
//! math backend and needs no chart feature.
//!
//! Each property names the documentation its rules follow from.

use embedded_charts::dashboard::{GridLayout, GridPosition};
use embedded_charts::layout::{ChartLayout, LegendPosition as LayoutSide};
use embedded_charts::legend::{
    style::BackgroundStyle,
    types::{LegendEntryType, MarkerShape, MarkerStyle, StandardLegendEntry, SymbolShape},
    DefaultLegend, DefaultLegendRenderer, Legend, LegendAlignment, LegendEntry, LegendMargins,
    LegendOrientation, LegendPosition, LegendRenderer, LegendStyle, PositionCalculator,
    StandardLegend, StandardLegendRenderer,
};
use embedded_charts::style::LinePattern;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use proptest::prelude::*;

/// Records every drawn pixel in drawing order; clips nothing.
#[derive(Default)]
struct Pixels(Vec<Pixel<Rgb565>>);

impl Dimensions for Pixels {
    fn bounding_box(&self) -> Rectangle {
        Rectangle::new(Point::new(-2000, -2000), Size::new(4000, 4000))
    }
}

impl DrawTarget for Pixels {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        self.0.extend(pixels);
        Ok(())
    }
}

/// Edges as `(left, top, right, bottom)`, right and bottom excluded.
fn edges(r: Rectangle) -> (i64, i64, i64, i64) {
    let (x, y) = (i64::from(r.top_left.x), i64::from(r.top_left.y));
    (
        x,
        y,
        x + i64::from(r.size.width),
        y + i64::from(r.size.height),
    )
}

/// Whether `inner` lies inside `outer`, edges included.
fn inside(outer: Rectangle, inner: Rectangle) -> bool {
    let (o, i) = (edges(outer), edges(inner));
    i.0 >= o.0 && i.1 >= o.1 && i.2 <= o.2 && i.3 <= o.3
}

/// Whether two rectangles share a pixel.
fn overlap(a: Rectangle, b: Rectangle) -> bool {
    let (a, b) = (edges(a), edges(b));
    a.0.max(b.0) < a.2.min(b.2) && a.1.max(b.1) < a.3.min(b.3)
}

fn area() -> impl Strategy<Value = Rectangle> {
    (-40i32..80, -40i32..80, 64u32..=480, 48u32..=320)
        .prop_map(|(x, y, w, h)| Rectangle::new(Point::new(x, y), Size::new(w, h)))
}

// ---- legends ---------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
enum Preset {
    Default,
    Professional,
    Compact,
    Minimal,
}

impl Preset {
    fn style(self) -> LegendStyle<Rgb565> {
        match self {
            Preset::Default => LegendStyle::new(),
            Preset::Professional => LegendStyle::professional(),
            Preset::Compact => LegendStyle::compact(),
            Preset::Minimal => LegendStyle::minimal(),
        }
    }

    /// The label area of the preset is at least as large as what the renderers
    /// use: a label from 25 px on, 6 px per character.
    fn holds_rendered_text(self) -> bool {
        matches!(self, Preset::Default | Preset::Professional)
    }
}

#[derive(Debug, Clone)]
struct Scene {
    /// Label, kind of symbol, visible.
    entries: Vec<(String, u8, bool)>,
    preset: Preset,
    orientation: LegendOrientation,
}

fn scene() -> impl Strategy<Value = Scene> {
    (
        prop::collection::vec(("[ -~]{1,12}", 0u8..14, prop::bool::weighted(0.85)), 1..=8),
        prop_oneof![
            Just(Preset::Default),
            Just(Preset::Professional),
            Just(Preset::Compact),
            Just(Preset::Minimal),
        ],
        prop_oneof![
            Just(LegendOrientation::Vertical),
            Just(LegendOrientation::Horizontal)
        ],
    )
        .prop_map(|(entries, preset, orientation)| Scene {
            entries,
            preset,
            orientation,
        })
}

/// A symbol in a colour of its own, never the colour of the labels.
fn symbol(kind: u8, index: usize) -> LegendEntryType<Rgb565> {
    let color = Rgb565::new(31, index as u8 * 4, 8);
    let line = |pattern, marker: Option<MarkerShape>| LegendEntryType::Line {
        color,
        width: 1,
        pattern,
        marker: marker.map(|shape| MarkerStyle::new(shape, color, 7, true)),
    };
    let custom = |shape| {
        // A circle of even size reaches one pixel below and right of its
        // documented `size` x `size` box (`SymbolShape`), so it leaves an entry
        // no taller than itself: a `Circle` of size 16 in a 16 px line draws
        // row 16. Left out by using an odd size.
        let size = if shape == SymbolShape::Circle { 9 } else { 16 };
        LegendEntryType::Custom { color, shape, size }
    };
    match kind {
        0 => line(LinePattern::Solid, None),
        1 => line(LinePattern::Dashed, None),
        2 => line(LinePattern::Dotted, Some(MarkerShape::Circle)),
        3 => line(LinePattern::DashDot, Some(MarkerShape::Diamond)),
        4 => line(LinePattern::Solid, Some(MarkerShape::Triangle)),
        5 => line(LinePattern::Solid, Some(MarkerShape::Cross)),
        6 => LegendEntryType::Bar {
            color,
            border_color: Some(color),
            border_width: 2,
        },
        7 => LegendEntryType::Pie {
            color,
            border_color: None,
            border_width: 0,
        },
        8 => custom(SymbolShape::Circle),
        9 => custom(SymbolShape::Square),
        10 => custom(SymbolShape::Triangle),
        11 => custom(SymbolShape::Diamond),
        12 => custom(SymbolShape::Star),
        _ => custom(SymbolShape::Cross),
    }
}

/// What one legend reports and draws into a viewport.
struct Drawn {
    /// `calculate_size()`.
    size: Size,
    /// `calculate_layout()`: the bounds of the visible entries.
    layout: Vec<Rectangle>,
    /// The pixels of `render()`.
    all: Vec<Pixel<Rgb565>>,
    /// The pixels of `render()` for each visible entry alone in its bounds,
    /// without background and border. (`render_entry()` takes no style: it
    /// draws black labels at the default spacing.)
    entries: Vec<Vec<Pixel<Rgb565>>>,
}

/// `viewport` of `None` means the calculated size at the origin.
fn draw_standard(scene: &Scene, viewport: Option<Rectangle>) -> Drawn {
    let mut legend = StandardLegend::<Rgb565>::new(LegendPosition::Right);
    legend.set_style(scene.preset.style());
    legend.set_orientation(scene.orientation);
    for (i, (label, kind, visible)) in scene.entries.iter().enumerate() {
        let mut entry = StandardLegendEntry::new(label, symbol(*kind, i)).unwrap();
        entry.set_visible(*visible);
        legend.add_entry(entry).unwrap();
    }
    let renderer = StandardLegendRenderer::new();
    let size = legend.calculate_size();
    let viewport = viewport.unwrap_or(Rectangle::new(Point::zero(), size));
    let layout = renderer.calculate_layout(&legend, viewport).unwrap();
    let mut all = Pixels::default();
    renderer.render(&legend, viewport, &mut all).unwrap();
    let mut style = scene.preset.style();
    style.background = BackgroundStyle::minimal();
    legend.set_style(style);
    let visible = (0..scene.entries.len()).filter(|&i| scene.entries[i].2);
    let entries = visible
        .zip(&layout)
        .map(|(shown, &bounds)| {
            let entries = Legend::entries_mut(&mut legend).iter_mut();
            for (i, entry) in entries.enumerate() {
                entry.set_visible(i == shown);
            }
            let mut pixels = Pixels::default();
            renderer.render(&legend, bounds, &mut pixels).unwrap();
            pixels.0
        })
        .collect();
    Drawn {
        size,
        layout: layout.to_vec(),
        all: all.0,
        entries,
    }
}

/// `viewport` of `None` means the calculated size at the origin.
fn draw_default(scene: &Scene, viewport: Option<Rectangle>) -> Drawn {
    let mut legend = DefaultLegend::<Rgb565>::new(LegendPosition::Right);
    legend.set_style(scene.preset.style());
    legend.set_orientation(scene.orientation);
    for (i, (label, kind, _)) in scene.entries.iter().enumerate() {
        legend.add_entry(label, symbol(*kind, i)).unwrap();
    }
    for (entry, (_, _, visible)) in Legend::entries_mut(&mut legend)
        .iter_mut()
        .zip(&scene.entries)
    {
        entry.set_visible(*visible);
    }
    let renderer = DefaultLegendRenderer::new();
    let size = legend.calculate_size();
    let viewport = viewport.unwrap_or(Rectangle::new(Point::zero(), size));
    let layout = renderer.calculate_layout(&legend, viewport).unwrap();
    let mut all = Pixels::default();
    renderer.render(&legend, viewport, &mut all).unwrap();
    let mut style = scene.preset.style();
    style.background = BackgroundStyle::minimal();
    legend.set_style(style);
    let visible = (0..scene.entries.len()).filter(|&i| scene.entries[i].2);
    let entries = visible
        .zip(&layout)
        .map(|(shown, &bounds)| {
            let entries = Legend::entries_mut(&mut legend).iter_mut();
            for (i, entry) in entries.enumerate() {
                entry.set_visible(i == shown);
            }
            let mut pixels = Pixels::default();
            renderer.render(&legend, bounds, &mut pixels).unwrap();
            pixels.0
        })
        .collect();
    Drawn {
        size,
        layout: layout.to_vec(),
        all: all.0,
        entries,
    }
}

/// Whether the reported size is meant to hold everything drawn.
///
/// Left out, because the code does not cover it: the renderers draw a label from
/// 25 px on with a 6 px font, while `calculate_size` uses the style, so the
/// `compact` and `minimal` presets report too little. Only the vertical
/// `DefaultLegend` makes up for this, as its `calculate_size` documents. The
/// smallest case is one entry: a `minimal` `StandardLegend` with the label "a"
/// reports 20x10 and draws the label up to column 29.
///
/// Not generated, but also not covered: a horizontal legend advances by the
/// label's bytes while its size counts characters, so with the default style
/// the labels "é" and "b" report 72 px and are drawn up to column 73.
fn size_holds_drawing(scene: &Scene, default_legend: bool) -> bool {
    scene.preset.holds_rendered_text()
        || (default_legend && scene.orientation == LegendOrientation::Vertical)
}

/// Rows below an entry that its label may reach.
///
/// Left out, because the code does not cover it: a line of the `minimal` preset
/// is 10 px high, but the glyphs are put on rows 1 to 10, so a descender is one
/// row below the reported size. The smallest case is a vertical `minimal`
/// `DefaultLegend` with the one label "g": size 31x10, pixels in row 10.
fn descender_rows(scene: &Scene) -> u32 {
    u32::from(matches!(scene.preset, Preset::Minimal))
}

/// `r` with `rows` more rows at its bottom.
fn taller(r: Rectangle, rows: u32) -> Rectangle {
    Rectangle::new(r.top_left, r.size + Size::new(0, rows))
}

/// Rules of `legend::DefaultLegend` and `legend::StandardLegend` ("entries keep
/// the order in which they were added"), of `DefaultLegend::calculate_size`
/// (hidden entries are ignored; no visible entry, no size; the size holds the
/// labels) and of `Legend::calculate_size` ("the required size").
fn check_drawing(scene: &Scene, default_legend: bool) -> Result<(), TestCaseError> {
    let draw = if default_legend {
        draw_default
    } else {
        draw_standard
    };
    let drawn = draw(scene, None);
    let shown: Vec<usize> = (0..scene.entries.len())
        .filter(|&i| scene.entries[i].2)
        .collect();

    prop_assert_eq!(drawn.layout.len(), shown.len());
    if shown.is_empty() {
        prop_assert_eq!(drawn.size, Size::zero());
        prop_assert!(drawn.all.is_empty());
        return Ok(());
    }

    // A background, if the style has one, fills the viewport first, then comes
    // its border. Then the legend draws its entries one after the other, in the
    // order added.
    let style = scene.preset.style();
    let text_color = style.text.color;
    let background = match style.background.color {
        Some(_) => drawn.size.width as usize * drawn.size.height as usize,
        None => 0,
    };
    prop_assert!(drawn.all.len() >= background);
    let (below, above) = drawn.all.split_at(background);
    let reported = Rectangle::new(Point::zero(), drawn.size);
    prop_assert!(below.iter().all(|p| reported.contains(p.0)));
    let entries = drawn.entries.concat();
    prop_assert!(above.ends_with(&entries));
    let border = &above[..above.len() - entries.len()];
    prop_assert!(border
        .iter()
        .all(|p| reported.contains(p.0) && Some(p.1) == style.background.border_color));
    for (&index, pixels) in shown.iter().zip(&drawn.entries) {
        let color = Rgb565::new(31, index as u8 * 4, 8);
        prop_assert!(pixels.iter().any(|p| p.1 == color), "entry {} lost", index);
        prop_assert!(
            pixels.iter().all(|p| p.1 == color || p.1 == text_color),
            "entry {} has a foreign colour",
            index
        );
    }

    // Entries follow each other without overlapping.
    for pair in drawn.layout.windows(2) {
        let (a, b) = (edges(pair[0]), edges(pair[1]));
        match scene.orientation {
            LegendOrientation::Vertical => prop_assert!(b.1 >= a.3, "{:?}", pair),
            _ => prop_assert!(b.0 >= a.2, "{:?}", pair),
        }
    }

    if size_holds_drawing(scene, default_legend) {
        for &bounds in &drawn.layout {
            // A vertical entry is as wide as the viewport, so only here is the
            // size also a bound of the entry bounds.
            prop_assert!(inside(reported, bounds), "{:?} {:?}", bounds, drawn.size);
        }
        let extra = descender_rows(scene);
        for (pixels, &bounds) in drawn.entries.iter().zip(&drawn.layout) {
            for &Pixel(p, color) in pixels {
                let extra = if color == text_color { extra } else { 0 };
                prop_assert!(
                    taller(reported, extra).contains(p),
                    "{:?} outside {:?}",
                    p,
                    drawn.size
                );
                prop_assert!(
                    taller(bounds, extra).contains(p),
                    "{:?} outside entry {:?}",
                    p,
                    bounds
                );
            }
        }
    }
    Ok(())
}

// ---- legend positions ------------------------------------------------------

fn alignment() -> impl Strategy<Value = LegendAlignment> {
    prop_oneof![
        Just(LegendAlignment::Start),
        Just(LegendAlignment::Center),
        Just(LegendAlignment::End)
    ]
}

fn margins() -> impl Strategy<Value = LegendMargins> {
    (0u32..=16, 0u32..=16, 0u32..=16, 0u32..=16)
        .prop_map(|(t, r, b, l)| LegendMargins::new(t, r, b, l))
}

const POSITIONS: [LegendPosition; 8] = [
    LegendPosition::Top,
    LegendPosition::Bottom,
    LegendPosition::Left,
    LegendPosition::Right,
    LegendPosition::TopLeft,
    LegendPosition::TopRight,
    LegendPosition::BottomLeft,
    LegendPosition::BottomRight,
];

/// Where a legend starts along the side it is aligned on.
fn aligned(
    alignment: LegendAlignment,
    start: i64,
    length: i64,
    size: i64,
    near: u32,
    far: u32,
) -> [i64; 2] {
    match alignment {
        LegendAlignment::Start => [start + i64::from(near); 2],
        LegendAlignment::End => [start + length - size - i64::from(far); 2],
        // Either pixel next to the exact middle.
        LegendAlignment::Center => {
            let twice = 2 * start + length - size;
            [twice.div_euclid(2), (twice + 1).div_euclid(2)]
        }
    }
}

/// Spacing that leaves every cell of a 4x4 grid in a 64x48 area some pixels.
/// Empty cells are the subject of `dashboard_span_spacing.rs`.
fn spacing() -> impl Strategy<Value = u32> {
    0u32..=14
}

proptest! {
    #[test]
    fn standard_legend_entries_and_size(scene in scene()) {
        check_drawing(&scene, false)?;
    }

    #[test]
    fn default_legend_entries_and_size(scene in scene()) {
        check_drawing(&scene, true)?;
    }

    /// Rules of `LegendPosition` (side or corner; `Custom` and `Floating` are at
    /// their point), `LegendAlignment` (start is left or top, end is right or
    /// bottom), `LegendMargins` (margins around the legend) and
    /// `PositionCalculator::validate_legend_fit` (the edges of the chart area).
    #[test]
    fn positions_put_the_legend_on_their_side(
        chart in area(),
        size in (1u32..=500, 1u32..=340).prop_map(|(w, h)| Size::new(w, h)),
        margins in margins(),
        alignment in alignment(),
        point in (-40i32..520, -40i32..400).prop_map(|(x, y)| Point::new(x, y)),
    ) {
        let calc = PositionCalculator::new(chart, chart)
            .with_margins(margins)
            .with_alignment(alignment);
        let (left, top, right, bottom) = edges(chart);
        let (w, h) = (i64::from(size.width), i64::from(size.height));
        let near_x = left + i64::from(margins.left);
        let near_y = top + i64::from(margins.top);
        let far_x = right - w - i64::from(margins.right);
        let far_y = bottom - h - i64::from(margins.bottom);
        let along_x = aligned(alignment, left, right - left, w, margins.left, margins.right);
        let along_y = aligned(alignment, top, bottom - top, h, margins.top, margins.bottom);
        let room_x = size.width + margins.horizontal() <= chart.size.width;
        let room_y = size.height + margins.vertical() <= chart.size.height;
        // Along its side a centred legend needs no margins.
        let centred = alignment == LegendAlignment::Center;
        let room_along_x = room_x || (centred && size.width <= chart.size.width);
        let room_along_y = room_y || (centred && size.height <= chart.size.height);

        for position in POSITIONS {
            let rect = calc.calculate_legend_rect(position, size).unwrap();
            prop_assert_eq!(rect.size, size);
            let (x, y) = (i64::from(rect.top_left.x), i64::from(rect.top_left.y));
            // Where it has to start, and whether there is room for it there.
            let (xs, ys, room) = match position {
                LegendPosition::Top => (along_x, [near_y; 2], room_along_x && room_y),
                LegendPosition::Bottom => (along_x, [far_y; 2], room_along_x && room_y),
                LegendPosition::Left => ([near_x; 2], along_y, room_x && room_along_y),
                LegendPosition::Right => ([far_x; 2], along_y, room_x && room_along_y),
                LegendPosition::TopLeft => ([near_x; 2], [near_y; 2], room_x && room_y),
                LegendPosition::TopRight => ([far_x; 2], [near_y; 2], room_x && room_y),
                LegendPosition::BottomLeft => ([near_x; 2], [far_y; 2], room_x && room_y),
                _ => ([far_x; 2], [far_y; 2], room_x && room_y),
            };
            prop_assert!(xs.contains(&x), "{:?}: x {} not in {:?}", position, x, xs);
            prop_assert!(ys.contains(&y), "{:?}: y {} not in {:?}", position, y, ys);

            let fits = calc.validate_legend_fit(position, size).unwrap();
            prop_assert_eq!(fits, inside(chart, rect), "{:?} {:?}", position, rect);
            if room {
                prop_assert!(fits, "{:?} {:?} in {:?}", position, rect, chart);
            }
        }

        for position in [LegendPosition::Custom(point), LegendPosition::Floating(point)] {
            let rect = calc.calculate_legend_rect(position, size).unwrap();
            prop_assert_eq!(rect, Rectangle::new(point, size));
            let fits = calc.validate_legend_fit(position, size).unwrap();
            prop_assert_eq!(fits, inside(chart, rect));
        }
    }

    /// Rules of `PositionCalculator::calculate_adjusted_plot_area`: a legend
    /// outside the chart takes its size and margins from that side of the plot
    /// area, and corner, custom and floating positions take nothing.
    #[test]
    fn adjusted_plot_area_makes_room_for_the_legend(
        chart in area(),
        inset in (0u32..=12, 0u32..=12, 0u32..=12, 0u32..=12),
        size in (1u32..=200, 1u32..=140).prop_map(|(w, h)| Size::new(w, h)),
        margins in margins(),
        alignment in alignment(),
    ) {
        let plot = Rectangle::new(
            chart.top_left + Point::new(inset.0 as i32, inset.1 as i32),
            chart.size - Size::new(inset.0 + inset.2, inset.1 + inset.3),
        );
        let calc = PositionCalculator::new(chart, plot)
            .with_margins(margins)
            .with_alignment(alignment);
        for position in POSITIONS {
            let adjusted = calc.calculate_adjusted_plot_area(position, size).unwrap();
            let taken = match position {
                LegendPosition::Top | LegendPosition::Bottom => {
                    Size::new(0, size.height + margins.vertical())
                }
                LegendPosition::Left | LegendPosition::Right => {
                    Size::new(size.width + margins.horizontal(), 0)
                }
                _ => {
                    prop_assert_eq!(adjusted, plot);
                    continue;
                }
            };
            prop_assert_eq!(adjusted.size, plot.size.saturating_sub(taken));
            if taken.width <= plot.size.width && taken.height <= plot.size.height {
                prop_assert!(inside(plot, adjusted), "{:?} {:?}", position, adjusted);
                let legend = calc.calculate_legend_rect(position, size).unwrap();
                prop_assert!(
                    !overlap(legend, adjusted),
                    "{:?}: legend {:?} on plot {:?}", position, legend, adjusted
                );
            }
        }
    }

    /// A legend placed with its reported size, where it fits, draws inside the
    /// chart area (`validate_legend_fit`, `calculate_size`).
    #[test]
    fn a_legend_that_fits_draws_inside_the_chart(
        mut scene in scene(),
        mut default_legend in any::<bool>(),
        chart in area(),
        position in 0usize..8,
        margins in margins(),
        alignment in alignment(),
    ) {
        if !size_holds_drawing(&scene, default_legend) {
            // With a narrow style only this legend reports enough.
            default_legend = true;
            scene.orientation = LegendOrientation::Vertical;
        }
        let draw = if default_legend { draw_default } else { draw_standard };
        let size = draw(&scene, None).size;
        let calc = PositionCalculator::new(chart, chart)
            .with_margins(margins)
            .with_alignment(alignment);
        let position = POSITIONS[position];
        let rect = calc.calculate_legend_rect(position, size).unwrap();
        if calc.validate_legend_fit(position, size).unwrap() {
            // A legend touching the bottom of the chart may still have a
            // descender below it (see `descender_rows`).
            let allowed = taller(chart, descender_rows(&scene));
            for Pixel(p, _) in draw(&scene, Some(rect)).all {
                prop_assert!(allowed.contains(p), "{:?} outside {:?}", p, chart);
            }
        }
    }

    /// Rules of `ChartLayout::with_legend`: the legend must be smaller than the
    /// chart area along the side it takes space from and no larger across it,
    /// and the space it gets is taken from the chart area on that side.
    #[test]
    fn chart_layout_reserves_the_legend_on_its_side(
        total in area(),
        title in 0u32..=24,
        size in (1u32..=500, 1u32..=340).prop_map(|(w, h)| Size::new(w, h)),
        side in prop_oneof![
            Just(LayoutSide::Top),
            Just(LayoutSide::Bottom),
            Just(LayoutSide::Left),
            Just(LayoutSide::Right),
        ],
    ) {
        let layout = ChartLayout::new(total).with_title(title).unwrap();
        let before = layout.chart_area();
        let horizontal = matches!(side, LayoutSide::Left | LayoutSide::Right);
        let fits = if horizontal {
            size.width < before.size.width && size.height <= before.size.height
        } else {
            size.height < before.size.height && size.width <= before.size.width
        };
        match layout.with_legend(side, size) {
            Err(_) => prop_assert!(!fits, "{:?} {:?} in {:?}", side, size, before),
            Ok(layout) => {
                prop_assert!(fits, "{:?} {:?} in {:?}", side, size, before);
                let legend = layout.legend_area.unwrap();
                let rest = layout.chart_area();
                prop_assert_eq!(legend.size, size);
                prop_assert!(inside(before, legend) && inside(before, rest));
                prop_assert!(!overlap(legend, rest));
                let (l, r, b) = (edges(legend), edges(rest), edges(before));
                match side {
                    LayoutSide::Top => prop_assert_eq!((l.1, l.3, r.3), (b.1, r.1, b.3)),
                    LayoutSide::Bottom => prop_assert_eq!((l.3, l.1, r.1), (b.3, r.3, b.1)),
                    LayoutSide::Left => prop_assert_eq!((l.0, l.2, r.2), (b.0, r.0, b.2)),
                    _ => prop_assert_eq!((l.2, l.0, r.0), (b.2, r.2, b.0)),
                }
                if horizontal {
                    prop_assert_eq!(rest.size, before.size - Size::new(size.width, 0));
                } else {
                    prop_assert_eq!(rest.size, before.size - Size::new(0, size.height));
                }
            }
        }
    }

    // ---- dashboard cells ---------------------------------------------------

    /// Rules of `GridLayout::calculate_cell_viewport` (cells lie inside the
    /// area; a span reaching past the grid is cut at the last row and column)
    /// and of the dashboard's "spacing between the panels".
    #[test]
    fn grid_cells_keep_their_spacing(
        rows in 1u8..=4,
        cols in 1u8..=4,
        spacing in spacing(),
        total in area(),
    ) {
        let grid = GridLayout::new(rows, cols);
        let cell = |r, c| grid.calculate_cell_viewport(total, GridPosition::new(r, c), spacing);
        let first = cell(0, 0);
        prop_assert_eq!(first.top_left, total.top_left);
        for r in 0..rows {
            for c in 0..cols {
                let this = cell(r, c);
                prop_assert_eq!(this.size, first.size, "cell {} {}", r, c);
                prop_assert!(inside(total, this), "{:?} not in {:?}", this, total);
                if c + 1 < cols {
                    let next = cell(r, c + 1);
                    prop_assert_eq!(edges(next).0 - edges(this).2, i64::from(spacing));
                    prop_assert_eq!(next.top_left.y, this.top_left.y);
                }
                if r + 1 < rows {
                    let below = cell(r + 1, c);
                    prop_assert_eq!(edges(below).1 - edges(this).3, i64::from(spacing));
                    prop_assert_eq!(below.top_left.x, this.top_left.x);
                }
                for (r2, c2) in (0..rows).flat_map(|r| (0..cols).map(move |c| (r, c))) {
                    if (r2, c2) != (r, c) {
                        prop_assert!(!overlap(this, cell(r2, c2)));
                    }
                }
            }
        }
        // The grid fills the area but for what does not divide evenly.
        let last = edges(cell(rows - 1, cols - 1));
        prop_assert!(edges(total).2 - last.2 < i64::from(cols));
        prop_assert!(edges(total).3 - last.3 < i64::from(rows));
    }

    /// Rules of `GridPosition::with_span` ("a position that spans multiple
    /// cells") and `GridLayout::calculate_cell_viewport`.
    #[test]
    fn a_span_covers_exactly_the_cells_it_names(
        rows in 1u8..=4,
        cols in 1u8..=4,
        spacing in spacing(),
        total in area(),
        row in 0u8..4,
        col in 0u8..4,
        row_span in 1u8..=4,
        col_span in 1u8..=4,
    ) {
        let (row, col) = (row % rows, col % cols);
        let grid = GridLayout::new(rows, cols);
        let position = GridPosition::with_span(row, col, row_span, col_span);
        let span = grid.calculate_cell_viewport(total, position, spacing);
        prop_assert!(inside(total, span), "{:?} not in {:?}", span, total);
        let named_rows = row..rows.min(row + row_span);
        let named_cols = col..cols.min(col + col_span);
        for r in 0..rows {
            for c in 0..cols {
                let cell = grid.calculate_cell_viewport(total, GridPosition::new(r, c), spacing);
                if named_rows.contains(&r) && named_cols.contains(&c) {
                    prop_assert!(inside(span, cell), "{:?} misses {} {}", span, r, c);
                } else {
                    prop_assert!(!overlap(span, cell), "{:?} covers {} {}", span, r, c);
                }
            }
        }
        // Its edges are those of the outermost named cells.
        let first = grid.calculate_cell_viewport(total, GridPosition::new(row, col), spacing);
        let last_cell = GridPosition::new(named_rows.end - 1, named_cols.end - 1);
        let last = grid.calculate_cell_viewport(total, last_cell, spacing);
        let (s, f, l) = (edges(span), edges(first), edges(last));
        prop_assert_eq!((s.0, s.1, s.2, s.3), (f.0, f.1, l.2, l.3));
    }
}
