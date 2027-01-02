//! Draw calls of the gauge, heatmap, box plot, error bar and legend options
//! that the other draw-call tests leave at their defaults.
//!
//! Every case requires that no pixel arrives through
//! `DrawTarget::draw_iter` (a window set-up per pixel on a panel without a
//! frame buffer), that each of the case's colours is filled at least once, and
//! that the number of fills (`fill_solid` and `fill_contiguous` calls) is at
//! most a bound. The fills of legend labels are counted apart; they have a
//! colour, [`TEXT`], that nothing else uses.
//!
//! Each bound is the count at the time it was written, the largest over the
//! five math backends. They are upper bounds: a change that needs fewer fills
//! passes. Run with `--nocapture` for the counts.

use embedded_charts::{
    legend::{
        style::{BackgroundStyle, TextStyle},
        traits::{DefaultLegendRenderer, LegendRenderer},
        types::{LegendEntryType, MarkerShape, MarkerStyle, SymbolShape},
        DefaultLegend, LegendBuilder, LegendOrientation, LegendPosition, LegendStyle,
        StandardLegendBuilder, StandardLegendRenderer,
    },
    style::LinePattern,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// The label colour.
const TEXT: Rgb565 = Rgb565::new(1, 2, 3);

/// Counts calls and remembers the colours filled; draws nothing.
#[derive(Default)]
struct Recorder {
    /// Pixels through `draw_iter`.
    iter_pixels: usize,
    /// `fill_solid` calls of the label colour.
    text_fills: usize,
    /// `fill_solid` calls of any other colour.
    fill_solid: usize,
    fill_contiguous: usize,
    /// Colours of the fills that reached the target.
    colors: Vec<Rgb565>,
}

impl Recorder {
    fn saw(&mut self, color: Rgb565) {
        if !self.colors.contains(&color) {
            self.colors.push(color);
        }
    }
}

impl OriginDimensions for Recorder {
    fn size(&self) -> Size {
        Size::new(320, 240)
    }
}

impl DrawTarget for Recorder {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.iter_pixels += pixels.into_iter().count();
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Rgb565>,
    {
        self.fill_contiguous += 1;
        let visible = self.bounding_box();
        for (point, color) in area.points().zip(colors) {
            if visible.contains(point) {
                self.saw(color);
            }
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        if color == TEXT {
            self.text_fills += 1;
        } else {
            self.fill_solid += 1;
        }
        if !area.intersection(&self.bounding_box()).is_zero_sized() {
            self.saw(color);
        }
        Ok(())
    }
}

/// Require no pixel through `draw_iter`, a fill of each of `colors`
/// (those of the shapes of the case) and at most `max_fills` fills.
#[track_caller]
fn check(name: &str, r: &Recorder, colors: &[Rgb565], max_fills: usize) {
    let fills = r.fill_solid + r.fill_contiguous;
    eprintln!(
        "{name}: fills {fills} (fill_solid {}, fill_contiguous {}), bound {max_fills}",
        r.fill_solid, r.fill_contiguous,
    );
    assert_eq!(r.iter_pixels, 0, "{name}: pixels through draw_iter");
    assert!(!colors.is_empty(), "{name}: no colour to look for");
    for color in colors {
        assert!(r.colors.contains(color), "{name}: nothing in {color:?}");
    }
    assert!(
        fills <= max_fills,
        "{name}: {fills} fills above the bound {max_fills}"
    );
}

#[cfg(any(
    feature = "gauge",
    feature = "heatmap",
    feature = "box-plot",
    feature = "error-bars"
))]
fn screen() -> Rectangle {
    Rectangle::new(Point::zero(), Size::new(320, 240))
}

// ---------------------------------------------------------------- gauge

#[cfg(feature = "gauge")]
mod gauge {
    use super::*;
    use embedded_charts::{
        chart::{
            traits::{Chart, ChartConfig, Margins},
            GaugeChart, GaugeChartBuilder, GaugeType, NeedleShape,
        },
        data::{point::Point2D, series::StaticDataSeries},
    };

    /// [`super::check`], without the fill bound in a build without a math
    /// backend: there the gauge draws the exact ring, which takes more fills
    /// (`gauge_backends_draw_calls.rs` pins them).
    #[track_caller]
    fn check(name: &str, r: &Recorder, colors: &[Rgb565], max_fills: usize) {
        let backend = cfg!(any(
            feature = "floating-point",
            feature = "libm-math",
            feature = "fixed-point",
            feature = "cordic-math",
            feature = "integer-math"
        ));
        super::check(
            name,
            r,
            colors,
            if backend { max_fills } else { usize::MAX },
        );
    }

    const NEEDLE: Rgb565 = Rgb565::MAGENTA;
    const BACKGROUND: Rgb565 = Rgb565::WHITE;
    /// Background arc and hub of the default style.
    const ARC: Rgb565 = Rgb565::CSS_GRAY;
    const HUB: Rgb565 = Rgb565::BLACK;
    const DEFAULT_ZONES: [Rgb565; 3] = [Rgb565::GREEN, Rgb565::YELLOW, Rgb565::RED];
    const EIGHT_ZONES: [Rgb565; 8] = [
        Rgb565::GREEN,
        Rgb565::YELLOW,
        Rgb565::RED,
        Rgb565::BLUE,
        Rgb565::CYAN,
        Rgb565::CSS_ORANGE,
        Rgb565::CSS_PURPLE,
        Rgb565::CSS_BROWN,
    ];

    const CUSTOM: GaugeType = GaugeType::Custom {
        start_angle: -200.0,
        end_angle: 40.0,
    };

    fn builder() -> GaugeChartBuilder<Rgb565> {
        GaugeChart::builder()
            .radius(100)
            .needle_style(NeedleShape::Arrow, NEEDLE, 0.8, 2)
    }

    fn draw(builder: GaugeChartBuilder<Rgb565>, config: &ChartConfig<Rgb565>) -> Recorder {
        let mut data = StaticDataSeries::<Point2D, 1>::new();
        data.push(Point2D::new(0.0, 65.0)).unwrap();
        let mut r = Recorder::default();
        builder
            .build()
            .unwrap()
            .draw(&data, config, screen(), &mut r)
            .unwrap();
        r
    }

    /// Each gauge type without zones and with 8.
    #[test]
    fn types_and_zones() {
        for (name, gauge_type, max_plain, max_zoned) in [
            ("semicircle", GaugeType::Semicircle, 184, 208),
            ("three-quarter", GaugeType::ThreeQuarter, 260, 288),
            ("full circle", GaugeType::FullCircle, 316, 333),
            ("custom sweep", CUSTOM, 240, 272),
        ] {
            let plain = builder().gauge_type(gauge_type).clear_threshold_zones();
            check(
                &format!("gauge {name}, no zones"),
                &draw(plain, &ChartConfig::default()),
                &[ARC, NEEDLE, HUB],
                max_plain,
            );

            let mut zoned = builder().gauge_type(gauge_type).clear_threshold_zones();
            for (i, color) in EIGHT_ZONES.into_iter().enumerate() {
                let start = i as f32 * 12.5;
                zoned = zoned.add_threshold_zone(start, start + 12.5, color);
            }
            let mut colors = EIGHT_ZONES.to_vec();
            colors.extend([NEEDLE, HUB]);
            check(
                &format!("gauge {name}, 8 zones"),
                &draw(zoned, &ChartConfig::default()),
                &colors,
                max_zoned,
            );
        }
    }

    #[test]
    fn needle_shapes_and_widths() {
        for (shape, width, max_fills) in [
            (NeedleShape::Line, 1, 187),
            (NeedleShape::Line, 2, 187),
            (NeedleShape::Line, 7, 212),
            (NeedleShape::Arrow, 1, 191),
            (NeedleShape::Arrow, 2, 189),
            (NeedleShape::Arrow, 7, 211),
            (NeedleShape::Pointer, 1, 191),
            (NeedleShape::Pointer, 2, 189),
            (NeedleShape::Pointer, 7, 211),
        ] {
            let gauge = builder().needle_style(shape, NEEDLE, 0.8, width);
            let mut colors = DEFAULT_ZONES.to_vec();
            colors.extend([NEEDLE, HUB]);
            check(
                &format!("gauge needle {shape:?} width {width}"),
                &draw(gauge, &ChartConfig::default()),
                &colors,
                max_fills,
            );
        }
    }

    #[test]
    fn background_and_margins() {
        let background = ChartConfig {
            background_color: Some(BACKGROUND),
            ..ChartConfig::default()
        };
        let margins = ChartConfig {
            margins: Margins {
                top: 40,
                right: 5,
                bottom: 0,
                left: 30,
            },
            ..ChartConfig::default()
        };
        let mut both = margins.clone();
        both.background_color = Some(BACKGROUND);

        let mut colors = DEFAULT_ZONES.to_vec();
        colors.extend([NEEDLE, HUB]);
        check("gauge margins", &draw(builder(), &margins), &colors, 184);
        colors.push(BACKGROUND);
        check(
            "gauge background",
            &draw(builder(), &background),
            &colors,
            190,
        );
        check(
            "gauge background and margins",
            &draw(builder(), &both),
            &colors,
            185,
        );
    }
}

// -------------------------------------------------------------- heatmap

#[cfg(feature = "heatmap")]
mod heatmap {
    use super::*;
    use embedded_charts::chart::{
        traits::Margins, ColorRamp, HeatmapChart, HeatmapChartBuilder, HeatmapData,
    };

    const CELLS: [Rgb565; 3] = [Rgb565::BLUE, Rgb565::GREEN, Rgb565::RED];
    const BORDER: Rgb565 = Rgb565::WHITE;
    const BACKGROUND: Rgb565 = Rgb565::CSS_GRAY;

    fn builder() -> HeatmapChartBuilder<Rgb565> {
        HeatmapChart::builder().ramp(ColorRamp::from_colors(&CELLS).unwrap())
    }

    /// An 8 x 4 grid; with `missing`, every third cell is NaN.
    fn draw(builder: HeatmapChartBuilder<Rgb565>, missing: bool) -> Recorder {
        let mut data = HeatmapData::<8, 4>::new();
        for row in 0..4 {
            for col in 0..8 {
                let value = if missing && (row * 8 + col) % 3 == 0 {
                    f32::NAN
                } else {
                    (col * 4 + row) as f32
                };
                data.set(col, row, value).unwrap();
            }
        }
        let mut r = Recorder::default();
        builder
            .build()
            .unwrap()
            .draw(&data, screen(), &mut r)
            .unwrap();
        r
    }

    #[test]
    fn options() {
        let plain = CELLS.to_vec();
        let with = |extra: &[Rgb565]| [&CELLS[..], extra].concat();
        for (name, chart, missing, colors, max_fills) in [
            ("gap", builder().cell_gap(3), false, plain.clone(), 32),
            (
                "border 1",
                builder().cell_border(BORDER, 1),
                false,
                with(&[BORDER]),
                160,
            ),
            (
                "border 3",
                builder().cell_border(BORDER, 3),
                false,
                with(&[BORDER]),
                160,
            ),
            // Without a gap the cells cover the whole background, so it is not
            // painted; the next case and "all of them" below see its colour.
            (
                "background",
                builder().background(BACKGROUND),
                false,
                plain.clone(),
                32,
            ),
            // Filled only where no cell is drawn: here, the NaN cells.
            (
                "background, NaN cells",
                builder().background(BACKGROUND),
                true,
                with(&[BACKGROUND]),
                32,
            ),
            (
                "margins",
                builder().margins(Margins::all(17)),
                false,
                plain.clone(),
                32,
            ),
            ("NaN cells", builder(), true, plain, 21),
            (
                "all of them",
                builder()
                    .cell_gap(3)
                    .cell_border(BORDER, 3)
                    .background(BACKGROUND)
                    .margins(Margins::all(17)),
                true,
                with(&[BORDER, BACKGROUND]),
                // 105 for the cells and borders; 4 margins, 10 gaps and 11 NaN
                // cells in the background.
                130,
            ),
        ] {
            check(
                &format!("heatmap {name}"),
                &draw(chart, missing),
                &colors,
                max_fills,
            );
        }
    }
}

// ------------------------------------------------------------- box plot

#[cfg(feature = "box-plot")]
mod box_plot {
    use super::*;
    use embedded_charts::chart::{
        traits::Margins, BoxPlotChart, BoxPlotChartBuilder, BoxPlotData, BoxPlotStats,
    };

    const BOX: Rgb565 = Rgb565::BLUE;
    const MEDIAN: Rgb565 = Rgb565::RED;
    const WHISKER: Rgb565 = Rgb565::GREEN;
    const BACKGROUND: Rgb565 = Rgb565::CSS_GRAY;

    fn builder() -> BoxPlotChartBuilder<Rgb565> {
        BoxPlotChart::builder()
            .box_color(BOX)
            .median_color(MEDIAN)
            .whisker_color(WHISKER)
    }

    fn draw(builder: BoxPlotChartBuilder<Rgb565>) -> Recorder {
        let mut data = BoxPlotData::<8>::new();
        for i in 0..5 {
            let o = i as f32 * 2.0;
            data.push(BoxPlotStats::new(1.0 + o, 3.0 + o, 5.0 + o, 7.0 + o, 10.0 + o).unwrap())
                .unwrap();
        }
        let mut r = Recorder::default();
        builder
            .build()
            .unwrap()
            .draw(&data, screen(), &mut r)
            .unwrap();
        r
    }

    #[test]
    fn options() {
        let shapes = [BOX, MEDIAN, WHISKER];
        for (name, chart, max_fills) in [
            ("no caps", builder().cap_width(0), 20),
            ("wide caps", builder().cap_width(200), 30),
            ("fixed box width", builder().box_width_px(9), 30),
            // Cuts whiskers, boxes, caps and median lines of the outer boxes.
            ("clipping range", builder().value_range(6.0, 12.0), 18),
            ("margins", builder().margins(Margins::all(33)), 30),
        ] {
            check(
                &format!("box plot {name}"),
                &draw(chart),
                &shapes,
                max_fills,
            );
        }
        let with_background = [BOX, MEDIAN, WHISKER, BACKGROUND];
        for (name, chart, max_fills) in [
            ("background", builder().background_color(BACKGROUND), 31),
            (
                "background and margins",
                builder()
                    .background_color(BACKGROUND)
                    .margins(Margins::all(33)),
                31,
            ),
        ] {
            check(
                &format!("box plot {name}"),
                &draw(chart),
                &with_background,
                max_fills,
            );
        }
    }
}

// ------------------------------------------------------------ error bars

#[cfg(feature = "error-bars")]
mod error_bars {
    use super::*;
    use embedded_charts::{
        chart::{ErrorBarData, ErrorBarRenderer, ErrorPoint, ErrorValue},
        data::point::Point2D,
    };

    const BAR: Rgb565 = Rgb565::WHITE;

    /// Draw 8 points with the error `error`.
    fn draw(error: ErrorValue, line_width: u32, cap_width: u32) -> Recorder {
        let mut data = ErrorBarData::<8>::new();
        for i in 0..8 {
            let x = i as f32;
            let y = 20.0 + (i % 4) as f32 * 5.0;
            data.push(ErrorPoint::new(Point2D::new(x, y), error))
                .unwrap();
        }
        let mut r = Recorder::default();
        ErrorBarRenderer::builder()
            .color(BAR)
            .line_width(line_width)
            .cap_width(cap_width)
            .build()
            .draw(&data, screen(), &mut r)
            .unwrap();
        r
    }

    #[test]
    fn widths_and_caps() {
        let y = ErrorValue::symmetric(3.0);
        let xy = y.with_x(0.3);
        // (line width, cap width, bound for y errors, for x and y errors)
        for (width, cap, max_y, max_xy) in [
            (1, 0, 8, 16),
            (1, 1, 24, 48),
            (1, 9, 24, 48),
            (2, 0, 8, 16),
            (2, 1, 24, 48),
            (2, 9, 24, 48),
            (5, 0, 8, 16),
            (5, 1, 24, 48),
            (5, 9, 24, 48),
        ] {
            for (name, error, max_fills) in [("y", y, max_y), ("x+y", xy, max_xy)] {
                check(
                    &format!("error bars {name}, width {width}, cap {cap}"),
                    &draw(error, width, cap),
                    &[BAR],
                    max_fills,
                );
            }
        }
    }

    #[test]
    fn asymmetric_and_zero_errors() {
        let asymmetric = ErrorValue::asymmetric(1.0, 4.0);
        let zero = ErrorValue::symmetric(0.0);
        for (name, error, max_fills) in [
            ("asymmetric y", asymmetric, 24),
            ("asymmetric x+y", asymmetric.with_x_asymmetric(0.1, 0.4), 48),
            ("zero y", zero, 24),
            ("zero x+y", zero.with_x(0.0), 48),
        ] {
            check(
                &format!("error bars {name}"),
                &draw(error, 1, 5),
                &[BAR],
                max_fills,
            );
        }
    }
}

// --------------------------------------------------------------- legends

/// Colour of the symbol (the line, box or custom symbol) of a legend entry.
const SYMBOL: Rgb565 = Rgb565::RED;
/// Colour of the marker or of the box border.
const DETAIL: Rgb565 = Rgb565::GREEN;
const LEGEND_BACKGROUND: Rgb565 = Rgb565::CSS_GRAY;
const LEGEND_BORDER: Rgb565 = Rgb565::WHITE;

/// Render `entries` with both legends in both orientations and check each
/// against `max_fills`.
#[track_caller]
fn check_legends(
    name: &str,
    entries: &[LegendEntryType<Rgb565>],
    background: BackgroundStyle<Rgb565>,
    colors: &[Rgb565],
    max_fills: usize,
) {
    let style = LegendStyle::<Rgb565>::new()
        .with_text(TextStyle::new().with_color(TEXT))
        .with_background(background);
    let viewport = Rectangle::new(Point::new(4, 4), Size::new(300, 200));
    for orientation in [LegendOrientation::Vertical, LegendOrientation::Horizontal] {
        let mut builder = StandardLegendBuilder::<Rgb565>::new()
            .orientation(orientation)
            .style(style.clone());
        let mut default = DefaultLegend::<Rgb565>::new(LegendPosition::Right);
        default.set_orientation(orientation);
        default.set_style(style.clone());
        for entry in entries {
            builder = builder.add_entry("ab", entry.clone()).unwrap();
            default.add_entry("ab", entry.clone()).unwrap();
        }
        let standard = builder.build().unwrap();

        let mut r = Recorder::default();
        let renderer = StandardLegendRenderer::new();
        // The renderers leave out entries that do not fit, without an error.
        let layout = renderer.calculate_layout(&standard, viewport).unwrap();
        assert_eq!(layout.len(), entries.len(), "{name}: entries left out");
        renderer.render(&standard, viewport, &mut r).unwrap();
        assert!(r.text_fills > 0, "{name}: no label");
        check(
            &format!("StandardLegend {orientation:?} {name}"),
            &r,
            colors,
            max_fills,
        );

        let mut r = Recorder::default();
        let renderer = DefaultLegendRenderer::new();
        let layout = renderer.calculate_layout(&default, viewport).unwrap();
        assert_eq!(layout.len(), entries.len(), "{name}: entries left out");
        renderer.render(&default, viewport, &mut r).unwrap();
        assert!(r.text_fills > 0, "{name}: no label");
        check(
            &format!("DefaultLegend {orientation:?} {name}"),
            &r,
            colors,
            max_fills,
        );
    }
}

fn line(pattern: LinePattern, marker: Option<MarkerStyle<Rgb565>>) -> LegendEntryType<Rgb565> {
    LegendEntryType::Line {
        color: SYMBOL,
        width: 2,
        pattern,
        marker,
    }
}

#[test]
fn legend_line_patterns() {
    for (pattern, max_fills) in [
        (LinePattern::Solid, 1),
        (LinePattern::Dashed, 3),
        (LinePattern::Dotted, 6),
        (LinePattern::DashDot, 4),
        (LinePattern::Custom, 1),
    ] {
        check_legends(
            &format!("line {pattern:?}"),
            &[line(pattern, None)],
            BackgroundStyle::new(),
            &[SYMBOL],
            max_fills,
        );
    }
}

#[test]
fn legend_bar_and_pie_entries() {
    let bar = |border_color, border_width| LegendEntryType::Bar {
        color: SYMBOL,
        border_color,
        border_width,
    };
    let pie = |border_color, border_width| LegendEntryType::Pie {
        color: SYMBOL,
        border_color,
        border_width,
    };
    let bordered = [SYMBOL, DETAIL];
    for (name, entry, colors, max_fills) in [
        ("bar", bar(None, 0), &bordered[..1], 1),
        ("bar with border", bar(Some(DETAIL), 2), &bordered[..], 5),
        ("pie", pie(None, 0), &bordered[..1], 1),
        ("pie with border", pie(Some(DETAIL), 2), &bordered[..], 5),
    ] {
        check_legends(name, &[entry], BackgroundStyle::new(), colors, max_fills);
    }
}

#[test]
fn legend_custom_symbols() {
    // (shape, bound at size 9, bound at size 12)
    for (shape, max_odd, max_even) in [
        (SymbolShape::Circle, 9, 12),
        (SymbolShape::Square, 1, 1),
        (SymbolShape::Triangle, 5, 6),
        (SymbolShape::Diamond, 9, 11),
        (SymbolShape::Star, 9, 10),
        (SymbolShape::Cross, 3, 3),
    ] {
        for (size, max_fills) in [(9, max_odd), (12, max_even)] {
            let entry = LegendEntryType::Custom {
                color: SYMBOL,
                shape,
                size,
            };
            check_legends(
                &format!("custom {shape:?} size {size}"),
                &[entry],
                BackgroundStyle::new(),
                &[SYMBOL],
                max_fills,
            );
        }
    }
}

#[test]
fn legend_markers() {
    // (shape, bound filled, bound outlined), both with the entry's line.
    for (shape, max_filled, max_outlined) in [
        (MarkerShape::Circle, 10, 17),
        (MarkerShape::Square, 2, 5),
        (MarkerShape::Triangle, 6, 11),
        (MarkerShape::Diamond, 10, 17),
        (MarkerShape::Cross, 16, 29),
        (MarkerShape::Plus, 4, 13),
    ] {
        for (filled, max_fills) in [(true, max_filled), (false, max_outlined)] {
            let marker = MarkerStyle::new(shape, DETAIL, 9, filled);
            let fill = if filled { "filled" } else { "outlined" };
            check_legends(
                &format!("marker {shape:?} {fill}"),
                &[line(LinePattern::Solid, Some(marker))],
                BackgroundStyle::new(),
                &[SYMBOL, DETAIL],
                max_fills,
            );
        }
    }
}

#[test]
fn legend_background_and_border() {
    let entries = [
        line(LinePattern::Solid, None),
        LegendEntryType::Bar {
            color: SYMBOL,
            border_color: None,
            border_width: 0,
        },
    ];
    let background = BackgroundStyle::new().with_color(Some(LEGEND_BACKGROUND));
    let border = BackgroundStyle::new()
        .with_border_color(Some(LEGEND_BORDER))
        .with_border_width(2);
    let both = background
        .clone()
        .with_border_color(Some(LEGEND_BORDER))
        .with_border_width(2);
    for (name, style, colors, max_fills) in [
        (
            "background",
            background,
            &[SYMBOL, LEGEND_BACKGROUND][..],
            3,
        ),
        ("border", border, &[SYMBOL, LEGEND_BORDER][..], 6),
        (
            "background and border",
            both,
            &[SYMBOL, LEGEND_BACKGROUND, LEGEND_BORDER][..],
            7,
        ),
    ] {
        check_legends(name, &entries, style, colors, max_fills);
    }
}
