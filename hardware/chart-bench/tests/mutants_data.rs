//! The scenario data, checked against the formulas in README.md ("The
//! scenario data is fixed"): every `RUN` line's checksums must be those of a
//! chart that this file builds from its own copy of the data. Found missing
//! by cargo-mutants: a changed line or pie data formula passed all tests,
//! because they compared `draw_scenario` only with itself.
//!
//! The expected checksums come from the same build of the library, so a
//! change of its drawing code does not break these tests.

use chart_bench::*;
use embedded_charts::prelude::*;
use embedded_graphics::{draw_target::DrawTarget, pixelcolor::Rgb565};

struct Out(Vec<u8>);

impl Sink for Out {
    fn write(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
}

type Series = StaticDataSeries<Point2D, 256>;

fn series(points: impl Iterator<Item = (u16, f32)>) -> Series {
    let mut data = Series::new();
    for (x, y) in points {
        data.push(Point2D::new(f32::from(x), y)).unwrap();
    }
    data
}

/// Point `i` is `(i, ((i*7) % 23) + 0.5*i)`. Counted in halves and by
/// stepping the remainder, so that no operator is shared with the crate.
fn line_data(n: u16) -> Series {
    let mut remainder = 0u16;
    series((0..n).map(|i| {
        let halves = 2 * remainder + i;
        remainder += 7;
        if remainder >= 23 {
            remainder -= 23;
        }
        (i, f32::from(halves) / 2.0)
    }))
}

/// Bar `i` is `(i, [30,50,20,60,40,55][i % 6])`.
fn bar_data(n: u16) -> Series {
    let cycle = [30.0, 50.0, 20.0, 60.0, 40.0, 55.0];
    series((0..n).zip(cycle.into_iter().cycle()))
}

/// Slice `i` is `(i + 1, [30,25,20,15,10][i % 5])`.
fn pie_data(n: u16) -> Series {
    let cycle = [30.0, 25.0, 20.0, 15.0, 10.0];
    series((1..=n).zip(cycle.into_iter().cycle()))
}

/// Draws the documented scenario without the crate's `draw_*` functions.
fn draw_documented<C, D>(p: &Profile<C>, kind: Kind, n: u16, radius: u32, target: &mut D)
where
    C: ColorCode + From<Rgb565> + 'static,
    D: DrawTarget<Color = C>,
{
    let drawn = match kind {
        Kind::Line => {
            let chart = LineChart::builder()
                .line_color(p.line_color)
                .build()
                .unwrap();
            chart.draw(&line_data(n), chart.config(), p.line_viewport, target)
        }
        Kind::Bar => {
            let chart = BarChart::builder()
                .bar_width(BarWidth::Fixed(p.bar_width))
                .colors(p.bar_colors)
                .build()
                .unwrap();
            chart.draw(&bar_data(n), chart.config(), p.bar_viewport, target)
        }
        Kind::Pie => {
            let chart = PieChart::builder()
                .radius(radius)
                .colors(p.pie_colors)
                .build()
                .unwrap();
            chart.draw(&pie_data(n), chart.config(), p.pie_viewport, target)
        }
    };
    assert!(drawn.is_ok(), "{} {kind:?} n={n}", p.board);
}

/// Runs the scenario as a command and compares the checksum fields of its
/// `RUN` line with those of the documented chart.
fn check<C, D>(p: &Profile<C>, target: &mut D, kind: Kind, n: u16, radius: u32)
where
    C: ColorCode + From<Rgb565> + 'static,
    D: BenchTarget<Color = C>,
{
    target.prepare(p.viewport(kind));
    let mut hashed = HashTarget::new(&mut *target);
    draw_documented(p, kind, n, radius, &mut hashed);
    let draw = hashed.hash();
    let fnv = target.fnv().map_or("-".into(), |f| format!("{f:08x}"));
    let lit = target.lit().map_or("-".into(), |l| l.to_string());
    let expected =
        format!(" ok=1 cycles=- us=- stack=- draw={draw:08x} fnv={fnv} lit={lit}\nEND\n");

    let cmd = format!("run kind={} n={n} radius={radius}", kind.as_str());
    let mut out = Out(Vec::new());
    run_command(cmd.as_bytes(), p, target, &mut NoProbe, &mut out);
    let got = String::from_utf8(out.0).unwrap();
    assert!(
        got.starts_with("RUN ") && got.ends_with(&expected),
        "{}: {cmd}\n got: {got}want: ...{expected}",
        p.board
    );
}

/// The smallest counts that use a second and third point, both sides of the
/// first wrap of each data cycle (23, 6 and 5), the standard sets and the
/// largest counts.
fn check_board<C, D>(p: &Profile<C>, target: &mut D)
where
    C: ColorCode + From<Rgb565> + 'static,
    D: BenchTarget<Color = C>,
{
    for n in [2, 3, 4, 5, 23, 24, 32, 48, 256] {
        check(p, target, Kind::Line, n, 0);
    }
    for n in [1, 2, 6, 7, 256] {
        check(p, target, Kind::Bar, n, 0);
    }
    for n in [1, 2, 5, 6, 16] {
        for radius in [20, p.standard_for(Kind::Pie).radius] {
            check(p, target, Kind::Pie, n, radius);
        }
    }
}

#[test]
fn the_documented_data_is_drawn_on_the_frdm_mcxa153() {
    check_board(&FRDM_MCXA153, &mut FrameBuffer::new());
}

#[test]
fn the_documented_data_is_drawn_on_the_core_basic() {
    check_board(&M5STACK_CORE_BASIC, &mut NullTarget);
}
