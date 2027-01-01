//! The filled layers of the stacked line chart: the picture is pinned, and each
//! row of a filled segment is written once.
//!
//! On a display without a frame buffer every fill call sets up an address
//! window, so a segment (the quadrilateral between two neighbouring points and
//! the layer below) takes one horizontal span per row. Only where the top and
//! bottom edges cross can a row have two separate parts, which stay two spans.
//!
//! The picture hashes cover the pixels inside the viewport. They hold for every
//! math backend.

#![cfg(feature = "stacked-lines")]

use embedded_charts::{
    chart::{
        traits::{Chart, ChartConfig, Margins},
        AnimatedStackedLineChart, StackedData,
    },
    data::{point::Point2D, series::StaticDataSeries},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use std::collections::BTreeMap;

const COLORS: [Rgb565; 3] = [Rgb565::BLUE, Rgb565::RED, Rgb565::GREEN];

/// One horizontal fill: row, first and last column.
type Span = (i32, i32, i32);

/// Keeps every pixel and every fill call; `draw` then drops the pixels outside
/// the viewport.
#[derive(Default)]
struct Recorder {
    pixels: BTreeMap<(i32, i32), Rgb565>,
    /// The fills before each `draw_iter` call. The outline of a layer is drawn
    /// with `draw_iter` after its fills, so the first run of a layer holds the
    /// fills of all its segments.
    fills: Vec<Vec<Span>>,
    iter_calls: usize,
    iter_pixels: usize,
    solid_pixels: usize,
}

impl Recorder {
    fn solid_calls(&self) -> usize {
        self.fills.iter().map(Vec::len).sum()
    }

    /// Calls plus `draw_iter` pixels, as in `tests/chart_draw_call_counts.rs`.
    fn window_setups(&self) -> usize {
        self.solid_calls() + self.iter_calls + self.iter_pixels
    }

    fn total_pixels(&self) -> usize {
        self.solid_pixels + self.iter_pixels
    }

    /// Number of drawn pixels and FNV-1a over their positions and colours.
    fn picture(&self) -> (usize, u32) {
        let mut hash = 0x811c_9dc5u32;
        for (&(x, y), color) in &self.pixels {
            let raw = color.into_storage();
            for byte in x
                .to_le_bytes()
                .into_iter()
                .chain(y.to_le_bytes())
                .chain(raw.to_le_bytes())
            {
                hash = (hash ^ byte as u32).wrapping_mul(0x0100_0193);
            }
        }
        (self.pixels.len(), hash)
    }
}

/// Holds every viewport used here: the chart is clipped to the display.
impl Dimensions for Recorder {
    fn bounding_box(&self) -> Rectangle {
        Rectangle::new(Point::new(-200, -200), Size::new(600, 600))
    }
}

impl DrawTarget for Recorder {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.iter_calls += 1;
        self.fills.push(Vec::new());
        for Pixel(p, c) in pixels {
            self.iter_pixels += 1;
            self.pixels.insert((p.x, p.y), c);
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        assert_eq!(area.size.height, 1, "a fill is one row");
        let (x, y) = (area.top_left.x, area.top_left.y);
        let end = x + area.size.width as i32 - 1;
        if self.fills.is_empty() {
            self.fills.push(Vec::new());
        }
        self.fills.last_mut().unwrap().push((y, x, end));
        self.solid_pixels += area.size.width as usize;
        for column in x..=end {
            self.pixels.insert((column, y), color);
        }
        Ok(())
    }
}

fn viewport(x: i32, y: i32, width: u32, height: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(width, height))
}

/// Draw without margins and background, so that every fill is a layer's.
fn draw(layers: &[Vec<f32>], viewport: Rectangle) -> Recorder {
    let mut data = StackedData::<Point2D, 256>::new();
    for (i, values) in layers.iter().enumerate() {
        let mut series = StaticDataSeries::<Point2D, 256>::new();
        for (x, &y) in values.iter().enumerate() {
            series.push(Point2D::new(x as f32, y)).unwrap();
        }
        data.add_layer(series, "layer", COLORS[i]).unwrap();
    }
    let config = ChartConfig::<Rgb565> {
        margins: Margins {
            top: 0,
            right: 0,
            bottom: 0,
            left: 0,
        },
        background_color: None,
        ..ChartConfig::default()
    };
    let mut target = Recorder::default();
    AnimatedStackedLineChart::<Rgb565>::new()
        .draw(&data, &config, viewport, &mut target)
        .unwrap();
    target
        .pixels
        .retain(|&(x, y), _| viewport.contains(Point::new(x, y)));
    target
}

/// `layers` layers of `points` values from 3 to 28, up and down without a
/// short period. Whole numbers, so that no math function is involved.
fn waves(layers: usize, points: usize) -> Vec<Vec<f32>> {
    (0..layers)
        .map(|layer| {
            (0..points)
                .map(|i| (3 + (i * i * (layer + 3) + i * 7 + layer * 11) % 26) as f32)
                .collect()
        })
        .collect()
}

fn rows(layers: &[&[f32]]) -> Vec<Vec<f32>> {
    layers.iter().map(|values| values.to_vec()).collect()
}

/// The second layer is negative on the left and positive on the right, so its
/// top edge starts below its bottom edge and ends above it.
fn crossing() -> Vec<Vec<f32>> {
    rows(&[&[20.0, 10.0], &[-10.0, 10.0]])
}

struct Case {
    name: &'static str,
    layers: Vec<Vec<f32>>,
    viewport: Rectangle,
    /// Drawn pixels and picture hash.
    picture: (usize, u32),
}

fn cases() -> Vec<Case> {
    let full = viewport(0, 0, 320, 240);
    let small = viewport(0, 0, 101, 81);
    let case = |name, layers, viewport, picture| Case {
        name,
        layers,
        viewport,
        picture,
    };
    vec![
        case("1 layer, 2 points", waves(1, 2), full, (47679, 0xb0e9_6895)),
        case(
            "1 layer, 10 points",
            waves(1, 10),
            full,
            (47555, 0x8edd_03f9),
        ),
        case(
            "1 layer, 100 points",
            waves(1, 100),
            full,
            (59573, 0x68d9_2b16),
        ),
        case(
            "3 layers, 2 points",
            waves(3, 2),
            full,
            (71515, 0x2e85_34b0),
        ),
        case(
            "3 layers, 10 points",
            waves(3, 10),
            full,
            (61207, 0xb526_b2fd),
        ),
        case(
            "3 layers, 100 points",
            waves(3, 100),
            full,
            (54937, 0xe541_4c73),
        ),
        case(
            "steep segments",
            rows(&[
                &[0.0, 50.0, 0.0, 50.0, 1.0, 49.0],
                &[50.0, 0.0, 50.0, 0.0, 2.0, 50.0],
            ]),
            viewport(0, 0, 31, 200),
            (3311, 0x95dc_6f4d),
        ),
        case(
            "layers of zero height",
            rows(&[&[10.0, 30.0, 5.0], &[0.0; 3], &[5.0, 0.0, 10.0]]),
            small,
            (6241, 0x7b6b_94ac),
        ),
        case(
            "only zeros",
            rows(&[&[0.0; 4], &[0.0; 4]]),
            small,
            (202, 0x3e65_cca2),
        ),
        case(
            "negative layers",
            rows(&[
                &[20.0, 30.0, 25.0, 40.0],
                &[-5.0, -10.0, -30.0, -8.0],
                &[10.0, 4.0, 12.0, -6.0],
            ]),
            small,
            (6017, 0x6ded_e656),
        ),
        case("crossing edges", crossing(), small, (7278, 0xd04f_6564)),
        case(
            "crossing edges, several segments",
            rows(&[
                &[20.0, 10.0, 25.0, 5.0, 30.0],
                &[-10.0, 10.0, -20.0, 25.0, -7.0],
                &[4.0, -9.0, 15.0, -25.0, 3.0],
            ]),
            small,
            (6559, 0x52ba_6640),
        ),
        case(
            "offset viewport",
            waves(3, 10),
            viewport(37, 21, 120, 90),
            (8748, 0x112e_8d10),
        ),
        case(
            "negative coordinates",
            waves(3, 10),
            viewport(-75, -40, 120, 90),
            (8748, 0xf612_4593),
        ),
        case(
            "crossing edges at negative coordinates",
            crossing(),
            viewport(-130, -95, 101, 81),
            (7278, 0x9d11_81fa),
        ),
        case(
            "1 column",
            waves(3, 10),
            viewport(5, 5, 1, 60),
            (60, 0x54db_4ba5),
        ),
        case(
            "3 columns",
            waves(3, 10),
            viewport(5, 5, 3, 60),
            (179, 0xc345_6e8d),
        ),
        case(
            "1 row",
            waves(3, 10),
            viewport(5, 5, 60, 1),
            (60, 0xcdf8_ddb1),
        ),
    ]
}

#[test]
fn the_picture_is_unchanged() {
    let mut wrong = String::new();
    for case in cases() {
        let got = draw(&case.layers, case.viewport).picture();
        if got != case.picture {
            wrong += &format!("{}: ({}, {:#010x})\n", case.name, got.0, got.1);
        }
    }
    assert!(wrong.is_empty(), "drawn pixels and hash differ:\n{wrong}");
}

/// The fills of a chart with two points, one list per layer: with one segment
/// per layer, each list holds the fills of one quadrilateral.
fn quads(layers: &[Vec<f32>], viewport: Rectangle) -> Vec<Vec<Span>> {
    assert!(layers.iter().all(|values| values.len() == 2));
    let fills = draw(layers, viewport).fills;
    fills
        .into_iter()
        .filter(|spans| !spans.is_empty())
        .collect()
}

#[test]
fn a_filled_quad_uses_one_span_per_row() {
    let ordered: [&[&[f32]]; 6] = [
        &[&[10.0, 40.0]],
        &[&[40.0, 10.0]],
        &[&[25.0, 25.0]],
        &[&[10.0, 40.0], &[30.0, 5.0], &[7.0, 9.0]],
        &[&[0.0, 50.0], &[0.0, 50.0]],
        &[&[40.0, 30.0], &[-10.0, -25.0]],
    ];
    for layers in ordered {
        for (width, height) in [(101, 81), (7, 200), (300, 9)] {
            for spans in quads(&rows(layers), viewport(-20, 10, width, height)) {
                let mut seen: Vec<i32> = spans.iter().map(|span| span.0).collect();
                seen.sort_unstable();
                seen.dedup();
                assert_eq!(
                    spans.len(),
                    seen.len(),
                    "{layers:?} on {width}x{height}: a row is filled twice"
                );
            }
        }
    }
}

/// Two spans of a row are allowed only with unfilled pixels between them.
#[test]
fn crossing_edges_use_two_spans_only_around_a_gap() {
    let quads = quads(&crossing(), viewport(0, 0, 101, 81));
    let spans = &quads[0];
    let mut split_rows = 0;
    for (i, a) in spans.iter().enumerate() {
        for b in &spans[i + 1..] {
            if a.0 == b.0 {
                split_rows += 1;
                assert!(
                    a.2 + 1 < b.1 || b.2 + 1 < a.1,
                    "row {}: {a:?} and {b:?} make one span",
                    a.0
                );
            }
        }
    }
    assert!(split_rows > 0, "the example has rows with a gap");
}

/// Upper limits for the whole chart, three layers on 320x240.
#[test]
fn the_number_of_calls_is_limited() {
    for (points, max_calls, max_setups, max_pixels) in
        [(10, 2_891, 6_180, 66_278), (100, 26_724, 55_759, 103_167)]
    {
        let target = draw(&waves(3, points), viewport(0, 0, 320, 240));
        let calls = target.solid_calls() + target.iter_calls;
        let setups = target.window_setups();
        let pixels = target.total_pixels();
        eprintln!("{points} points: {calls} calls, {setups} window set-ups, {pixels} pixels");
        assert!(calls <= max_calls, "{points} points: {calls} calls");
        assert!(setups <= max_setups, "{points} points: {setups} set-ups");
        assert!(pixels <= max_pixels, "{points} points: {pixels} pixels");
    }
}
