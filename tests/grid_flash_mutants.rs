//! `CustomGrid` keeps its lines in a private array with a length. A mutation
//! check of that storage found these cases without a test.
//!
//! Run per maths backend with
//! `cargo test --no-default-features --features <backend> --test grid_flash_mutants`.

use embedded_charts::error::DataError;
use embedded_charts::grid::{CustomGrid, Grid};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

fn positions(grid: &CustomGrid<Rgb565>) -> Vec<i32> {
    let viewport = Rectangle::new(Point::zero(), Size::new(320, 240));
    grid.calculate_positions(viewport).to_vec()
}

#[test]
fn a_full_grid_refuses_a_line_and_keeps_the_64_it_has() {
    let lines: Vec<i32> = (0..64).collect();
    let mut grid = CustomGrid::<Rgb565>::horizontal();
    for &line in &lines {
        assert_eq!(grid.add_line(line), Ok(()));
    }

    assert_eq!(grid.add_line(200), Err(DataError::BufferFull));
    assert_eq!(positions(&grid), lines);

    // The refused line takes no room: the grid fills up again as before.
    grid.clear_lines();
    assert_eq!(grid.add_line(200), Ok(()));
    assert_eq!(positions(&grid), [200]);
}

#[test]
fn debug_output_lists_only_the_lines_added() {
    let mut grid = CustomGrid::<Rgb565>::vertical().with_lines(&[3, 9, 27]);
    let output = format!("{grid:?}");
    assert!(output.contains("positions: [3, 9, 27],"), "{output}");

    grid.clear_lines();
    let output = format!("{grid:?}");
    assert!(output.contains("positions: [],"), "{output}");
}
