//! Box plot with a fixed value range: values outside it are clipped, never
//! drawn as if they lay on the edge.
//!
//! The viewport is 11 rows high with range `0..10` and no margins, so value `v`
//! lands on row `10 - v`. `B` box, `M` median, `W` whisker or cap.

#![cfg(feature = "box-plot")]

use embedded_charts::chart::traits::Margins;
use embedded_charts::chart::{BoxPlotChart, BoxPlotData, BoxPlotStats};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const SLOT: usize = 11;
const ROWS: usize = 11;

const BOX: Rgb565 = Rgb565::BLUE;
const MEDIAN: Rgb565 = Rgb565::RED;
const WHISKER: Rgb565 = Rgb565::GREEN;

/// Character frame that counts its `fill_solid` calls.
struct Frame {
    w: usize,
    px: Vec<char>,
    calls: usize,
}

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        Size::new(self.w as u32, ROWS as u32)
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        _: I,
    ) -> Result<(), Self::Error> {
        panic!("the box plot only fills rectangles");
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb565) -> Result<(), Self::Error> {
        self.calls += 1;
        let c = match color {
            BOX => 'B',
            MEDIAN => 'M',
            _ => 'W',
        };
        // Nothing may be asked for outside the plot, so no clipping here.
        for p in area.points() {
            assert!(p.x >= 0 && (p.x as usize) < self.w, "x of {p:?}");
            assert!(p.y >= 0 && (p.y as usize) < ROWS, "y of {p:?}");
            self.px[p.y as usize * self.w + p.x as usize] = c;
        }
        Ok(())
    }
}

/// Render `[min, q1, median, q3, max]` categories, one 11 px slot each.
fn render(categories: &[[f32; 5]], cap: u32) -> (Vec<String>, usize) {
    let mut data = BoxPlotData::<4>::new();
    for &[min, q1, median, q3, max] in categories {
        data.push(BoxPlotStats::new(min, q1, median, q3, max).unwrap())
            .unwrap();
    }
    let chart = BoxPlotChart::<Rgb565>::builder()
        .box_color(BOX)
        .median_color(MEDIAN)
        .whisker_color(WHISKER)
        .box_width_px(5)
        .cap_width(cap)
        .spacing(0)
        .value_range(0.0, 10.0)
        .margins(Margins::all(0))
        .build()
        .unwrap();
    let w = SLOT * categories.len();
    let mut f = Frame {
        w,
        px: vec!['.'; w * ROWS],
        calls: 0,
    };
    let size = f.size();
    chart
        .draw(&data, Rectangle::new(Point::zero(), size), &mut f)
        .unwrap();
    (
        f.px.chunks(w).map(|r| r.iter().collect()).collect(),
        f.calls,
    )
}

#[track_caller]
fn assert_one(stats: [f32; 5], cap: u32, expected: [&str; ROWS]) {
    assert_eq!(render(&[stats], cap).0, expected, "{stats:?}");
}

const E: &str = "...........";
const CAP: &str = "....WWW....";
const STEM: &str = ".....W.....";
const BX: &str = "...BBBBB...";
const MED: &str = "...MMMMM...";

#[test]
fn maximum_above_cuts_the_whisker_and_drops_the_cap() {
    assert_one(
        [1.0, 3.0, 5.0, 7.0, 50.0],
        3,
        [STEM, STEM, STEM, BX, BX, MED, BX, BX, STEM, CAP, E],
    );
}

#[test]
fn minimum_below_cuts_the_whisker_and_drops_the_cap() {
    assert_one(
        [-50.0, 3.0, 5.0, 7.0, 9.0],
        3,
        [E, CAP, STEM, BX, BX, MED, BX, BX, STEM, STEM, STEM],
    );
}

#[test]
fn median_above_is_not_drawn_and_the_box_is_cut() {
    assert_one(
        [1.0, 8.0, 12.0, 14.0, 15.0],
        3,
        [BX, BX, BX, STEM, STEM, STEM, STEM, STEM, STEM, CAP, E],
    );
}

#[test]
fn median_below_is_not_drawn_and_the_box_is_cut() {
    assert_one(
        [-9.0, -5.0, -2.0, 4.0, 6.0],
        3,
        [E, E, E, E, CAP, STEM, BX, BX, BX, BX, BX],
    );
}

#[test]
fn box_cut_on_both_sides() {
    assert_one(
        [-5.0, -2.0, 5.0, 12.0, 15.0],
        // Wider than the box, so that a cap drawn on the edge would show.
        7,
        [BX, BX, BX, BX, BX, MED, BX, BX, BX, BX, BX],
    );
}

#[test]
fn box_below_the_range_leaves_the_upper_whisker_down_to_the_edge() {
    let stats = [-9.0, -7.0, -6.0, -4.0, 3.0];
    assert_one(stats, 3, [E, E, E, E, E, E, E, CAP, STEM, STEM, STEM]);
}

#[test]
fn box_above_the_range_leaves_the_lower_whisker_up_to_the_edge() {
    let stats = [7.0, 14.0, 16.0, 17.0, 19.0];
    assert_one(stats, 3, [STEM, STEM, STEM, CAP, E, E, E, E, E, E, E]);
}

#[test]
fn category_completely_outside_draws_nothing() {
    for stats in [
        [20.0, 21.0, 22.0, 23.0, 24.0],
        [-24.0, -23.0, -22.0, -21.0, -20.0],
    ] {
        let (rows, calls) = render(&[stats], 3);
        assert_eq!(rows, [E; ROWS], "{stats:?}");
        assert_eq!(calls, 0, "{stats:?}");
    }
}

#[test]
fn category_completely_outside_keeps_its_slot() {
    let inside = [1.0, 3.0, 5.0, 7.0, 9.0];
    let above = [20.0, 21.0, 22.0, 23.0, 24.0];
    let below = [-24.0, -23.0, -22.0, -21.0, -20.0];
    let (rows, calls) = render(&[above, inside, below], 3);
    let (alone, alone_calls) = render(&[inside], 3);
    for (row, one) in rows.iter().zip(&alone) {
        assert_eq!(*row, format!("{E}{one}{E}"));
    }
    assert_eq!(calls, alone_calls);
}

#[test]
fn values_on_the_limits_are_inside() {
    // Caps and box edges on both limits.
    assert_one(
        [0.0, 0.0, 5.0, 10.0, 10.0],
        3,
        [BX, BX, BX, BX, BX, MED, BX, BX, BX, BX, BX],
    );
    // Median on either limit.
    assert_one(
        [0.0, 0.0, 10.0, 10.0, 10.0],
        3,
        [MED, BX, BX, BX, BX, BX, BX, BX, BX, BX, BX],
    );
    assert_one(
        [0.0, 0.0, 0.0, 10.0, 10.0],
        3,
        [BX, BX, BX, BX, BX, BX, BX, BX, BX, BX, MED],
    );
    // Only the maximum (or minimum) reaches the range: its cap is drawn.
    assert_one(
        [-5.0, -4.0, -3.0, -2.0, 0.0],
        3,
        [E, E, E, E, E, E, E, E, E, E, CAP],
    );
    assert_one(
        [10.0, 12.0, 13.0, 14.0, 15.0],
        3,
        [CAP, E, E, E, E, E, E, E, E, E, E],
    );
    // Without caps the whisker end is still there.
    assert_one(
        [-5.0, -4.0, -3.0, -2.0, 0.0],
        0,
        [E, E, E, E, E, E, E, E, E, E, STEM],
    );
    assert_one(
        [10.0, 12.0, 13.0, 14.0, 15.0],
        0,
        [STEM, E, E, E, E, E, E, E, E, E, E],
    );
}
