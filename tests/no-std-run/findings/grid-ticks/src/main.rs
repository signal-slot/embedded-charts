//! Draws an axis and then its grid through the public API, and compares the
//! pixel columns (or rows) of the tick marks with those of the grid lines.
//! See README.md.
//!
//! Exit status: 0 every grid line is there, 1 lines are missing as described in
//! the finding, 5 any other result.

use embedded_charts::{
    axes::{
        traits::Axis, AxisOrientation, AxisPosition, AxisStyle, LinearAxis, LinearTickGenerator,
        TickGenerator,
    },
    grid::{traits::GridOrientation, GridSystem, TickAlignedGrid, TickBasedGrid},
    style::LineStyle,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};
use std::process::ExitCode;

const W: usize = 360;
const H: usize = 360;
/// The area of the axis and the grid: 321 pixels in each direction.
const VIEW: Rectangle = Rectangle::new(Point::new(20, 20), Size::new(321, 321));

struct Frame(Vec<bool>);

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        Size::new(W as u32, H as u32)
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        for Pixel(p, _) in pixels {
            if (0..W as i32).contains(&p.x) && (0..H as i32).contains(&p.y) {
                self.0[p.y as usize * W + p.x as usize] = true;
            }
        }
        Ok(())
    }
}

impl Frame {
    fn new() -> Self {
        Self(vec![false; W * H])
    }

    /// Columns that are drawn in row `y`.
    fn columns(&self, y: i32) -> Vec<i32> {
        (0..W as i32)
            .filter(|&x| self.0[y as usize * W + x as usize])
            .collect()
    }

    /// Rows that are drawn in column `x`.
    fn rows(&self, x: i32) -> Vec<i32> {
        (0..H as i32)
            .filter(|&y| self.0[y as usize * W + x as usize])
            .collect()
    }
}

#[derive(Clone, Copy)]
enum Path {
    /// `GridSystem::draw_with_axes`
    System,
    /// `TickBasedGrid::draw_with_axis`
    TickBased,
    /// `LinearAxis::draw_grid_lines`
    AxisLines,
}

impl Path {
    fn name(self) -> &'static str {
        match self {
            Path::System => "GridSystem::draw_with_axes",
            Path::TickBased => "TickBasedGrid::draw_with_axis",
            Path::AxisLines => "LinearAxis::draw_grid_lines",
        }
    }

    /// Lines drawn at most without the patch.
    fn limit(self) -> usize {
        match self {
            Path::System => 10,
            Path::TickBased => 16,
            Path::AxisLines => 20,
        }
    }
}

struct Case {
    path: Path,
    /// Preferred major tick count of the axis (the default is 5).
    count: usize,
    /// Minor ticks between two major ticks, if any.
    minor: Option<usize>,
    max: f32,
}

const fn case(path: Path, count: usize, minor: Option<usize>, max: f32) -> Case {
    Case {
        path,
        count,
        minor,
        max,
    }
}

/// Every axis starts at 0.
const CASES: &[Case] = &[
    // Controls: exactly as many ticks as the limit
    case(Path::System, 10, None, 9.0),
    case(Path::TickBased, 16, None, 15.0),
    case(Path::AxisLines, 20, None, 19.0),
    // One tick more than the limit, or a default count with minor ticks
    case(Path::System, 11, None, 10.0),
    case(Path::System, 2, Some(9), 1.0),
    case(Path::System, 5, Some(2), 4.0),
    case(Path::TickBased, 17, None, 16.0),
    case(Path::TickBased, 5, Some(3), 4.0),
    // These ranges have their ticks only with ../tick-steps/tick-steps.patch
    case(Path::System, 5, Some(4), 1.0),
    case(Path::TickBased, 3, Some(7), 1.0),
    // More than 20 major ticks: only `fixed-point`, which takes a step above
    // about 32768 as at most 100000
    case(Path::AxisLines, 5, None, 2_000_000.0),
];

fn axis(case: &Case, orientation: AxisOrientation) -> LinearAxis<f32, Rgb565> {
    let position = match orientation {
        AxisOrientation::Horizontal => AxisPosition::Bottom,
        AxisOrientation::Vertical => AxisPosition::Left,
    };
    let mut generator = LinearTickGenerator::new(case.count);
    if let Some(ratio) = case.minor {
        generator = generator.with_minor_ticks(ratio);
    }
    LinearAxis::new(0.0, case.max, orientation, position)
        .with_tick_generator(generator)
        .with_style(AxisStyle::new().with_grid_lines(LineStyle::solid(Rgb565::BLACK)))
        .show_line(false)
        .show_labels(false)
        .show_grid(true)
}

/// Positions of the tick marks and of the grid lines, in pixels.
fn draw(case: &Case, orientation: AxisOrientation) -> (Vec<i32>, Vec<i32>) {
    let axis = axis(case, orientation);
    let mut ticks = Frame::new();
    axis.draw(VIEW, &mut ticks).unwrap();

    let mut grid = Frame::new();
    let vertical_axis = orientation == AxisOrientation::Vertical;
    match case.path {
        Path::System => {
            let (x, y) = if vertical_axis {
                (None, Some(&axis))
            } else {
                (Some(&axis), None)
            };
            GridSystem::<Rgb565>::new()
                .draw_with_axes(VIEW, x, y, &mut grid)
                .unwrap();
        }
        Path::TickBased => {
            let lines = TickBasedGrid::<f32, Rgb565>::new(if vertical_axis {
                GridOrientation::Horizontal
            } else {
                GridOrientation::Vertical
            });
            lines.draw_with_axis(VIEW, &axis, &mut grid).unwrap();
        }
        Path::AxisLines => axis.draw_grid_lines(VIEW, VIEW, &mut grid).unwrap(),
    }

    // Tick marks leave the area to the left or downwards; 2 pixels outside it
    // there is nothing else. Grid lines cross the whole area.
    let middle = VIEW.center();
    let (tick_positions, line_positions) = if vertical_axis {
        (ticks.rows(VIEW.top_left.x - 2), grid.rows(middle.x))
    } else {
        let below = VIEW.top_left.y + VIEW.size.height as i32 + 1;
        (ticks.columns(below), grid.columns(middle.y))
    };

    if let Path::TickBased = case.path {
        // The public positions must be those that are drawn
        let lines = TickBasedGrid::<f32, Rgb565>::horizontal();
        let mut positions: Vec<i32> = lines
            .calculate_tick_positions(VIEW, &axis)
            .iter()
            .copied()
            .collect();
        positions.sort_unstable();
        assert_eq!(positions, line_positions, "calculate_tick_positions");
    }

    (tick_positions, line_positions)
}

fn main() -> ExitCode {
    // Which library is this: are there ticks between 0 and 1?
    let tick_steps = LinearTickGenerator::new(5)
        .generate_ticks(0.0f32, 1.0, 32)
        .len()
        > 1;
    println!(
        "tick-steps.patch: {}",
        if tick_steps { "applied" } else { "not applied" }
    );
    println!(
        "{:<30} {:<28} {:<10} {:>5} {:>5}  result",
        "grid", "axis", "ticks from", "ticks", "lines"
    );

    let (mut missing_known, mut unexpected) = (0, 0);
    for case in CASES {
        for orientation in [AxisOrientation::Horizontal, AxisOrientation::Vertical] {
            let (ticks, lines) = draw(case, orientation);
            // The grid keeps the ticks of the lowest values: the left ones of a
            // horizontal axis, the lower ones of a vertical axis.
            let kept = ticks.len().min(case.path.limit());
            let lowest = if orientation == AxisOrientation::Vertical {
                ticks.get(ticks.len() - kept..)
            } else {
                ticks.get(..kept)
            };
            let subset = lines.iter().all(|line| ticks.contains(line));
            let result = if ticks.is_empty() {
                unexpected += 1;
                "UNEXPECTED: no ticks"
            } else if lines == ticks {
                "ok"
            } else if subset && ticks.len() > case.path.limit() && lines.len() == kept {
                missing_known += 1;
                // With minor ticks the limit is spent on major ticks first
                if case.minor.is_none() && lowest != Some(&lines[..]) {
                    unexpected += 1;
                    "UNEXPECTED: other lines are missing"
                } else {
                    "MISSING LINES"
                }
            } else {
                unexpected += 1;
                "UNEXPECTED"
            };
            println!(
                "{:<30} {:<28} {:<10} {:>5} {:>5}  {result}",
                case.path.name(),
                format!(
                    "0..{}, new({}){}",
                    case.max,
                    case.count,
                    case.minor
                        .map(|r| format!(" minor {r}"))
                        .unwrap_or_default()
                ),
                if orientation == AxisOrientation::Vertical {
                    "y axis"
                } else {
                    "x axis"
                },
                ticks.len(),
                lines.len(),
            );
        }
    }

    println!("{missing_known} drawings miss lines, {unexpected} are unexpected");
    if unexpected > 0 {
        ExitCode::from(5)
    } else if missing_known > 0 {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
