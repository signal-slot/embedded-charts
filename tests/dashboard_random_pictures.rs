//! Random dashboards, compared pixel by pixel with the same charts drawn
//! directly into panels computed here from the documented layout rules.
//!
//! The dashboard only computes panel rectangles. Each case asks it for them in
//! one of four ways (`SimpleDashboard::get_all_viewports`,
//! `DashboardLayout::calculate_viewports`, `GridLayout::calculate_viewports`
//! and the single-cell functions), checks them against the reference, draws a
//! gauge, heatmap, error bars or bars into each of them on one frame, and the
//! same charts into the reference rectangles on a second frame. The frames must
//! be equal, and no pixel outside the panels may change.
//!
//! ```text
//! cargo test --no-default-features \
//!     --features "<backend>,gauge,heatmap,error-bars,bar" \
//!     --test dashboard_random_pictures
//! ```
//!
//! A gauge is only put into a panel that holds it; in a smaller one it may
//! draw past the panel, and a heatmap takes its place.

#![cfg(all(
    feature = "gauge",
    feature = "heatmap",
    feature = "error-bars",
    feature = "bar",
    any(
        feature = "floating-point",
        feature = "libm-math",
        feature = "fixed-point",
        feature = "cordic-math",
        feature = "integer-math"
    )
))]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartBuilder, ChartConfig, Margins},
        BarChart, ColorRamp, ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue, GaugeChart,
        GaugeType, HeatmapChart, HeatmapData, NeedleShape,
    },
    dashboard::{DashboardLayout, GridLayout, GridPosition, LayoutPreset, SimpleDashboard},
    data::{Point2D, StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const SEED: u64 = 0x6461_7368_626f_6172;
const CASES: u64 = 1500;
/// `MAX_DASHBOARD_CHARTS`, as documented.
const MOST_PANELS: usize = 16;
/// How far the frame reaches past the display, to catch stray pixels.
const BORDER: i32 = 16;

/// SplitMix64.
struct Random(u64);

impl Random {
    /// 0 to `n - 1`.
    fn below(&mut self, n: u32) -> u32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % u64::from(n)) as u32
    }

    fn one_in(&mut self, n: u32) -> bool {
        self.below(n) == 0
    }
}

/// How the dashboard is asked for its panels.
#[derive(Debug, Clone)]
enum Panels {
    /// `SimpleDashboard::get_all_viewports`: the first cells, row by row.
    All(usize),
    /// `DashboardLayout::calculate_viewports`, likewise.
    Layout(usize),
    /// `GridLayout::calculate_viewports`: positions and spans inside the grid.
    Listed(Vec<GridPosition>),
    /// `SimpleDashboard::get_viewport` and
    /// `GridLayout::calculate_cell_viewport`: any position and span.
    Single(Vec<GridPosition>),
}

#[derive(Debug, Clone)]
enum Panel {
    Gauge {
        gauge_type: GaugeType,
        value: u32,
        shape: NeedleShape,
        length_percent: u32,
        width: u32,
        /// Pixels the radius is short of the largest that fits.
        smaller: u32,
        background: bool,
    },
    Heatmap {
        cells: [u32; 12],
        gap: u32,
        border: Option<u32>,
        margins: [u32; 4],
        background: bool,
    },
    ErrorBars {
        /// Value and error of each point.
        points: Vec<(u32, u32)>,
        line_width: u32,
        cap_width: u32,
        margins: [u32; 4],
    },
    Bars {
        values: Vec<u32>,
        margins: [u32; 4],
        background: bool,
    },
}

#[derive(Debug, Clone)]
struct Case {
    display: Size,
    /// The area given to the dashboard, inside the display.
    total: Rectangle,
    /// As set in the grid; zero counts as one.
    rows: u8,
    cols: u8,
    spacing: u32,
    panels: Panels,
    /// One per panel.
    charts: Vec<Panel>,
}

fn margins(random: &mut Random) -> [u32; 4] {
    if random.one_in(2) {
        [0; 4]
    } else {
        [0; 4].map(|_: u32| random.below(5))
    }
}

impl Panel {
    fn random(random: &mut Random) -> Self {
        match random.below(5) {
            0 | 4 => Panel::Gauge {
                gauge_type: [
                    GaugeType::Semicircle,
                    GaugeType::ThreeQuarter,
                    GaugeType::FullCircle,
                ][random.below(3) as usize],
                value: random.below(101),
                shape: [NeedleShape::Line, NeedleShape::Arrow, NeedleShape::Pointer]
                    [random.below(3) as usize],
                length_percent: random.below(101),
                width: 1 + random.below(4),
                smaller: if random.one_in(2) {
                    0
                } else {
                    random.below(12)
                },
                background: random.one_in(2),
            },
            1 => Self::heatmap(random),
            2 => Panel::ErrorBars {
                points: (0..1 + random.below(6))
                    .map(|_| (random.below(50), random.below(12)))
                    .collect(),
                line_width: 1 + random.below(3),
                cap_width: random.below(9),
                margins: margins(random),
            },
            _ => Panel::Bars {
                values: (0..1 + random.below(6)).map(|_| random.below(50)).collect(),
                margins: margins(random),
                background: random.one_in(2),
            },
        }
    }

    fn heatmap(random: &mut Random) -> Self {
        Panel::Heatmap {
            cells: [0; 12].map(|_: u32| random.below(100)),
            gap: random.below(3),
            border: random.one_in(3).then(|| 1 + random.below(2)),
            margins: margins(random),
            background: random.one_in(2),
        }
    }
}

/// A position inside a `rows` by `cols` grid, often reaching the last row or
/// column.
fn inside(random: &mut Random, rows: u8, cols: u8) -> GridPosition {
    let mut axis = |cells: u8| {
        let start = random.below(u32::from(cells)) as u8;
        let left = cells - start;
        let span = match random.below(8) {
            0 => 0,
            1..=3 => left,
            _ => 1 + random.below(u32::from(left)) as u8,
        };
        (start, span)
    };
    let (row, row_span) = axis(rows);
    let (col, col_span) = axis(cols);
    let mut p = GridPosition::new(row, col);
    p.row_span = row_span;
    p.col_span = col_span;
    p
}

/// Any position: also outside the grid, and spans past its end.
fn anywhere(random: &mut Random, rows: u8, cols: u8) -> GridPosition {
    let mut p = inside(random, rows, cols);
    match random.below(8) {
        0 => p.row = rows + random.below(3) as u8,
        1 => p.col = cols + random.below(3) as u8,
        2 => p.row = 255,
        3 => p.row_span = [rows + 1, 255][random.below(2) as usize],
        4 => p.col_span = [cols + 1, 255][random.below(2) as usize],
        _ => {}
    }
    p
}

impl Case {
    fn random(random: &mut Random) -> Self {
        let display = match random.below(6) {
            // Small displays.
            0 => Size::new(1 + random.below(24), 1 + random.below(24)),
            1 => Size::new(128, 64),
            // Room for a gauge in every panel of a small grid.
            2 => Size::new(320, 240),
            _ => Size::new(32 + random.below(209), 32 + random.below(169)),
        };
        let total = if random.one_in(3) {
            let x = random.below(display.width);
            let y = random.below(display.height);
            Rectangle::new(
                Point::new(x as i32, y as i32),
                Size::new(
                    random.below(display.width - x + 1),
                    random.below(display.height - y + 1),
                ),
            )
        } else {
            Rectangle::new(Point::zero(), display)
        };
        let cells = |random: &mut Random| match random.below(12) {
            0 => 0,
            1 => 5 + random.below(4) as u8,
            2..=4 => 1,
            _ => 2 + random.below(3) as u8,
        };
        let (rows, cols) = (cells(random), cells(random));
        let spacing = match random.below(12) {
            0 | 1 => 0,
            // More than the area has room for.
            2 => 40 + random.below(300),
            3 => [1 << 30, i32::MAX as u32, u32::MAX][random.below(3) as usize],
            _ => 1 + random.below(8),
        };
        let (r, c) = (rows.max(1), cols.max(1));
        let most = (usize::from(r) * usize::from(c)).min(MOST_PANELS);
        let count = |random: &mut Random| match random.below(3) {
            0 => most,
            _ => random.below(most as u32 + 1) as usize,
        };
        let panels = match random.below(4) {
            0 => Panels::All(count(random)),
            1 => Panels::Layout(count(random)),
            kind => {
                // Few panels, so that large ones are not all painted over.
                let n = 1 + random.below(4);
                if kind == 2 {
                    Panels::Listed((0..n).map(|_| inside(random, r, c)).collect())
                } else {
                    Panels::Single((0..n).map(|_| anywhere(random, r, c)).collect())
                }
            }
        };
        let n = match &panels {
            Panels::All(n) | Panels::Layout(n) => *n,
            Panels::Listed(p) | Panels::Single(p) => p.len(),
        };
        let charts = (0..n).map(|_| Panel::random(random)).collect();
        Self {
            display,
            total,
            rows,
            cols,
            spacing,
            panels,
            charts,
        }
    }

    /// The grid's rows and columns.
    fn grid(&self) -> (u8, u8) {
        (self.rows.max(1), self.cols.max(1))
    }

    /// The documented rectangle of a position.
    fn cell(&self, p: GridPosition) -> Rectangle {
        let (rows, cols) = self.grid();
        if p.row >= rows || p.col >= cols {
            return Rectangle::new(self.total.top_left, Size::zero());
        }
        let spacing = i128::from(self.spacing);
        // Offset and length along one axis.
        let axis = |origin: i32, length: u32, cells: u8, start: u8, span: u8| {
            let cells = i128::from(cells);
            let start = i128::from(start);
            let cell = (i128::from(length) - spacing * (cells - 1)).max(0) / cells;
            let span = i128::from(span).min(cells - start);
            let size = if cell == 0 || span == 0 {
                0
            } else {
                cell * span + spacing * (span - 1)
            };
            let at = (i128::from(origin) + start * (cell + spacing)).min(i128::from(i32::MAX));
            (at as i32, size.min(i128::from(u32::MAX)) as u32)
        };
        let (x, width) = axis(
            self.total.top_left.x,
            self.total.size.width,
            cols,
            p.col,
            p.col_span,
        );
        let (y, height) = axis(
            self.total.top_left.y,
            self.total.size.height,
            rows,
            p.row,
            p.row_span,
        );
        Rectangle::new(Point::new(x, y), Size::new(width, height))
    }

    fn expected_panels(&self) -> Vec<Rectangle> {
        let (_, cols) = self.grid();
        match &self.panels {
            Panels::All(n) | Panels::Layout(n) => (0..*n)
                .map(|i| {
                    let cols = usize::from(cols);
                    self.cell(GridPosition::new((i / cols) as u8, (i % cols) as u8))
                })
                .collect(),
            Panels::Listed(p) | Panels::Single(p) => p.iter().map(|&p| self.cell(p)).collect(),
        }
    }

    /// The rectangles the library gives.
    fn library_panels(&self) -> Vec<Rectangle> {
        let mut grid = GridLayout::new(self.rows, self.cols);
        // `new` raises zero to one; the fields may hold zero.
        grid.rows = self.rows;
        grid.cols = self.cols;
        let dashboard = SimpleDashboard::new(self.rows, self.cols, self.spacing);
        match &self.panels {
            Panels::All(n) => dashboard
                .get_all_viewports::<MOST_PANELS>(self.total, *n)
                .unwrap()
                .to_vec(),
            Panels::Layout(n) => {
                let preset = match (self.rows, self.cols) {
                    (1, 1) => Some(LayoutPreset::Single),
                    (1, 2) => Some(LayoutPreset::SideBySide),
                    (2, 1) => Some(LayoutPreset::Stacked),
                    (2, 2) => Some(LayoutPreset::Quadrants),
                    (1, 3) => Some(LayoutPreset::ThreeColumns),
                    (3, 1) => Some(LayoutPreset::ThreeRows),
                    (3, 3) => Some(LayoutPreset::Grid3x3),
                    (4, 4) => Some(LayoutPreset::Grid4x4),
                    _ => None,
                };
                preset
                    .map_or(DashboardLayout::Grid(grid), LayoutPreset::to_layout)
                    .calculate_viewports(self.total, *n, self.spacing)
                    .unwrap()
                    .to_vec()
            }
            Panels::Listed(p) => grid
                .calculate_viewports::<MOST_PANELS>(self.total, p, self.spacing)
                .unwrap()
                .to_vec(),
            Panels::Single(p) => p
                .iter()
                .map(|&p| {
                    let a = grid.calculate_cell_viewport(self.total, p, self.spacing);
                    let b = dashboard.get_viewport(p, self.total);
                    assert_eq!(a, b, "the single-cell functions differ for {p:?}");
                    a
                })
                .collect(),
        }
    }
}

/// The radius of a gauge that stays inside `size`, if there is one: the gauge
/// has margins of 10, and its ring, arrow head and needle width reach a few
/// pixels past the radius (more with the coarser backends).
fn gauge_radius(size: Size, width: u32) -> Option<u32> {
    let half = size.width.min(size.height) / 2;
    let radius = half.checked_sub(10 + 4 + width + 5)?.min(100);
    (radius >= 8).then_some(radius)
}

fn to_margins([top, right, bottom, left]: [u32; 4]) -> Margins {
    Margins::new(top, right, bottom, left)
}

/// Draws `panel` into `viewport`. `colour` differs from panel to panel. Returns
/// whether a gauge was drawn.
fn draw_panel(panel: &Panel, colour: Rgb565, viewport: Rectangle, frame: &mut Frame) -> bool {
    let background = Rgb565::new(4, 8, 12);
    match panel {
        Panel::Gauge {
            gauge_type,
            value,
            shape,
            length_percent,
            width,
            smaller,
            background: filled,
        } => {
            let Some(largest) = gauge_radius(viewport.size, *width) else {
                let stand_in = Panel::heatmap(&mut Random(u64::from(*value)));
                draw_panel(&stand_in, colour, viewport, frame);
                return false;
            };
            let chart = GaugeChart::<Rgb565>::builder()
                .gauge_type(*gauge_type)
                .value_range(0.0, 100.0)
                .radius(largest.saturating_sub(*smaller).max(8))
                .needle_style(*shape, colour, *length_percent as f32 / 100.0, *width)
                .build()
                .unwrap();
            let mut config: ChartConfig<Rgb565> = chart.config().clone();
            if *filled {
                config.background_color = Some(background);
            }
            let mut data = StaticDataSeries::<Point2D, 1>::new();
            data.push(Point2D::new(0.0, *value as f32)).unwrap();
            chart.draw(&data, &config, viewport, frame).unwrap();
            return true;
        }
        Panel::Heatmap {
            cells,
            gap,
            border,
            margins,
            background: filled,
        } => {
            let mut data = HeatmapData::<4, 3>::new();
            for (i, &v) in cells.iter().enumerate() {
                data.set(i % 4, i / 4, v as f32).unwrap();
            }
            let mut builder = HeatmapChart::<Rgb565>::builder()
                .ramp(ColorRamp::from_colors(&[Rgb565::BLUE, colour, Rgb565::RED]).unwrap())
                .cell_gap(*gap)
                .margins(to_margins(*margins));
            if let Some(width) = border {
                builder = builder.cell_border(colour, *width);
            }
            if *filled {
                builder = builder.background(background);
            }
            builder
                .build()
                .unwrap()
                .draw(&data, viewport, frame)
                .unwrap();
        }
        Panel::ErrorBars {
            points,
            line_width,
            cap_width,
            margins,
        } => {
            let mut data = ErrorBarData::<6>::new();
            for (i, &(value, error)) in points.iter().enumerate() {
                let point = Point2D::new(i as f32, value as f32);
                data.push(ErrorPoint::new(point, ErrorValue::symmetric(error as f32)))
                    .unwrap();
            }
            ErrorBarRenderer::builder()
                .color(colour)
                .line_width(*line_width)
                .cap_width(*cap_width)
                .margins(to_margins(*margins))
                .build()
                .draw(&data, viewport, frame)
                .unwrap();
        }
        Panel::Bars {
            values,
            margins,
            background: filled,
        } => {
            let mut builder = BarChart::builder().colors(&[colour]);
            if *filled {
                builder = builder.background_color(background);
            }
            let chart = builder.build().unwrap();
            let mut data = StaticDataSeries::<Point2D, 256>::new();
            for (i, &v) in values.iter().enumerate() {
                data.push(Point2D::new(i as f32, v as f32)).unwrap();
            }
            let mut config: ChartConfig<Rgb565> = chart.config().clone();
            config.margins = to_margins(*margins);
            chart.draw(&data, &config, viewport, frame).unwrap();
        }
    }
    false
}

/// The display and a border around it. `None` is a pixel nothing has drawn.
struct Frame {
    display: Size,
    pixels: Vec<Option<Rgb565>>,
    /// The first pixel drawn past the border.
    stray: Option<Point>,
}

impl Frame {
    fn new(display: Size) -> Self {
        let area = Self::area(display);
        Self {
            display,
            pixels: vec![None; (area.size.width * area.size.height) as usize],
            stray: None,
        }
    }

    fn area(display: Size) -> Rectangle {
        Rectangle::new(
            Point::new(-BORDER, -BORDER),
            display + Size::new_equal(2 * BORDER as u32),
        )
    }

    /// The point of the pixel at `index`.
    fn point(&self, index: usize) -> Point {
        let area = Self::area(self.display);
        let width = area.size.width as usize;
        area.top_left + Point::new((index % width) as i32, (index / width) as i32)
    }

    fn set(&mut self, p: Point, colour: Rgb565) {
        let area = Self::area(self.display);
        if area.contains(p) {
            let at = p - area.top_left;
            self.pixels[(at.y as u32 * area.size.width + at.x as u32) as usize] = Some(colour);
        } else {
            self.stray.get_or_insert(p);
        }
    }
}

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        self.display
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, colour) in pixels {
            self.set(p, colour);
        }
        Ok(())
    }
}

/// What a run of cases has exercised.
#[derive(Default)]
struct Seen {
    /// Panels in which each chart drew: gauge, heatmap, error bars, bars.
    charts: [u32; 4],
    small_display: u32,
    single_cell: u32,
    span_to_the_end: u32,
    no_room: u32,
}

fn check(number: u64, case: &Case, seen: &mut Seen) {
    let expected = case.expected_panels();
    let library = case.library_panels();
    assert_eq!(library, expected, "case {number}: panels of {case:#?}");

    let mut through = Frame::new(case.display);
    let mut direct = Frame::new(case.display);
    for (i, panel) in case.charts.iter().enumerate() {
        let colour = Rgb565::new(31 - i as u8, 20 + 2 * i as u8, i as u8);
        let gauge = draw_panel(panel, colour, library[i], &mut through);
        draw_panel(panel, colour, expected[i], &mut direct);

        // Alone, to see whether this chart draws at all.
        let mut alone = Frame::new(case.display);
        draw_panel(panel, colour, expected[i], &mut alone);
        if alone.pixels.iter().any(Option::is_some) {
            let kind = match panel {
                Panel::Gauge { .. } if gauge => 0,
                Panel::Gauge { .. } | Panel::Heatmap { .. } => 1,
                Panel::ErrorBars { .. } => 2,
                Panel::Bars { .. } => 3,
            };
            seen.charts[kind] += 1;
        }
    }

    let differs = through
        .pixels
        .iter()
        .zip(&direct.pixels)
        .position(|(a, b)| a != b);
    if let Some(i) = differs {
        panic!(
            "case {number}: pixel {:?} is {:?} through the dashboard and {:?} \
             drawn directly, panels {expected:?}, {case:#?}",
            through.point(i),
            through.pixels[i],
            direct.pixels[i],
        );
    }
    let outside = through.pixels.iter().enumerate().find_map(|(i, c)| {
        let p = through.point(i);
        (c.is_some() && !expected.iter().any(|r| r.contains(p))).then_some((p, *c))
    });
    assert_eq!(
        (outside, through.stray),
        (None, None),
        "case {number}: drawn outside the panels {expected:?}, {case:#?}"
    );

    let (rows, cols) = case.grid();
    seen.small_display += u32::from(case.display.width <= 24 && case.display.height <= 24);
    seen.single_cell += u32::from(rows == 1 && cols == 1);
    if let Panels::Listed(p) | Panels::Single(p) = &case.panels {
        seen.span_to_the_end += u32::from(p.iter().any(|p| {
            (p.row_span > 1 && u16::from(p.row) + u16::from(p.row_span) >= u16::from(rows))
                || (p.col_span > 1 && u16::from(p.col) + u16::from(p.col_span) >= u16::from(cols))
        }));
    }
    let gaps = |cells: u8| u64::from(case.spacing) * u64::from(cells - 1);
    seen.no_room += u32::from(
        gaps(cols) > u64::from(case.total.size.width)
            || gaps(rows) > u64::from(case.total.size.height),
    );
}

/// Prints the case if drawing it panics.
struct OnFailure<'a>(u64, &'a Case);

impl Drop for OnFailure<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("case {}: {:#?}", self.0, self.1);
        }
    }
}

#[test]
fn random_dashboards_look_like_charts_drawn_into_their_panels() {
    let mut seen = Seen::default();
    for number in 0..CASES {
        let case = Case::random(&mut Random(SEED.wrapping_add(number << 32)));
        let _report = OnFailure(number, &case);
        check(number, &case, &mut seen);
    }
    // The cases reach what they are meant to.
    assert!(seen.charts.iter().all(|&n| n > 100), "{:?}", seen.charts);
    assert!(seen.small_display > 50);
    assert!(seen.single_cell > 50);
    assert!(seen.span_to_the_end > 100);
    assert!(seen.no_room > 100);
}
