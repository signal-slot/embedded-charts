//! The code samples of `docs/STACK_GUIDE.md`.
//!
//! The guide's Rust blocks are copies of lines from this file;
//! `every_guide_block_is_tested_here` fails when a block differs. The other
//! tests run the samples on an in-memory frame buffer of 128x64 pixels and
//! check that they draw something. They do not measure stack use, and nothing
//! here was checked on a real display.

// Which helpers are used depends on the chart features.
#![allow(dead_code, unused_imports)]

use embedded_graphics::{
    pixelcolor::BinaryColor::{self, Off, On},
    prelude::*,
};

/// The lines of a text without indentation and blank lines, each between newlines.
fn normalized<'a>(lines: impl IntoIterator<Item = &'a str>) -> String {
    lines
        .into_iter()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .fold(String::from("\n"), |text, l| text + l + "\n")
}

/// Each Rust block of the guide has to be a run of whole lines of this file.
#[test]
fn every_guide_block_is_tested_here() {
    let this_file = normalized(include_str!("stack_guide.rs").lines());
    let mut lines = include_str!("../docs/STACK_GUIDE.md").lines().enumerate();
    let mut checked = 0;

    while let Some((index, line)) = lines.next() {
        if line.starts_with("```rust") {
            let block = lines.by_ref().map(|(_, l)| l).take_while(|l| *l != "```");
            let code = normalized(block);
            assert!(
                this_file.contains(&code),
                "the Rust block at line {} of docs/STACK_GUIDE.md differs from the code \
                 in tests/stack_guide.rs:{code}",
                index + 1
            );
            checked += 1;
        }
    }

    assert_eq!(checked, 2, "number of Rust blocks in docs/STACK_GUIDE.md");
}

/// A 128x64 one-bit frame buffer.
struct Fb([BinaryColor; 128 * 64]);

impl Fb {
    fn new() -> Self {
        Self([Off; 128 * 64])
    }

    fn lit(&self) -> usize {
        self.0.iter().filter(|&&c| c == On).count()
    }
}

impl OriginDimensions for Fb {
    fn size(&self) -> Size {
        Size::new(128, 64)
    }
}

impl DrawTarget for Fb {
    type Color = BinaryColor;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<BinaryColor>>,
    {
        for Pixel(p, c) in pixels {
            if (0..128).contains(&p.x) && (0..64).contains(&p.y) {
                self.0[(p.y * 128 + p.x) as usize] = c;
            }
        }
        Ok(())
    }
}

#[cfg(feature = "heatmap")]
mod heatmap {
    use super::*;
    use embedded_charts::chart::{ColorRamp, HeatmapChart, HeatmapData};
    use embedded_charts::error::ChartResult;

    // In a `static`: the values are not on the stack.
    static TEMPERATURES: HeatmapData<4, 2> =
        HeatmapData::from_rows([[18.0, 19.5, 21.0, 22.5], [20.0, 23.0, 26.0, 27.0]]);

    fn draw_temperatures<D>(display: &mut D) -> ChartResult<()>
    where
        D: DrawTarget<Color = BinaryColor>,
    {
        let ramp = ColorRamp::<BinaryColor, 8>::from_colors(&[BinaryColor::Off, BinaryColor::On])?;
        let chart = HeatmapChart::<BinaryColor>::builder().ramp(ramp).build()?;
        let area = display.bounding_box();
        chart.draw(&TEMPERATURES, area, display)
    }

    #[test]
    fn heatmap_from_a_static_draws() {
        let mut fb = Fb::new();
        draw_temperatures(&mut fb).unwrap();
        // The warm half of the values is lit, the cold half is not.
        assert!(fb.lit() > 0 && fb.lit() < 128 * 64);
    }
}

#[cfg(feature = "line")]
mod line {
    use super::*;
    use embedded_charts::chart::{Chart, ChartBuilder, LineChart};
    use embedded_charts::data::{DataSeries, Point2D, StaticDataSeries};
    use embedded_charts::error::ChartResult;

    type Series = StaticDataSeries<Point2D, 256>;

    // Fills the caller's series. It does not return one.
    fn fill(series: &mut Series, samples: &[f32]) -> ChartResult<()> {
        series.clear();
        for (i, &y) in samples.iter().enumerate() {
            series.push(Point2D::new(i as f32, y))?;
        }
        Ok(())
    }

    // Keep one `series` and one `chart` and pass them in for every frame.
    fn redraw<D>(
        display: &mut D,
        chart: &LineChart<BinaryColor>,
        series: &mut Series,
        samples: &[f32],
    ) -> ChartResult<()>
    where
        D: DrawTarget<Color = BinaryColor>,
    {
        fill(series, samples)?;
        let area = display.bounding_box();
        chart.draw(series, chart.config(), area, display)
    }

    #[test]
    fn line_chart_redraws_from_the_same_series() {
        let chart = LineChart::builder().line_color(On).build().unwrap();
        let mut series = Series::new();
        for samples in [[1.0, 3.0, 2.0], [3.0, 1.0, 4.0]] {
            let mut fb = Fb::new();
            redraw(&mut fb, &chart, &mut series, &samples).unwrap();
            assert!(fb.lit() > 0);
            assert_eq!(series.len(), samples.len());
        }
    }
}
