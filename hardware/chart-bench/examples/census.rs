//! DrawTarget call census: how many calls and pixels each scenario sends to
//! its target, rendered on the host through chart-bench's scenario API.
//!
//! ```text
//! cargo run -q --manifest-path hardware/chart-bench/Cargo.toml --example census -- <frdm-mcxa153|m5stack-core-basic>
//! ```
//!
//! The profile's standard set, then line, bar and pie at their minimum
//! (`n=1`, pie `radius=1`) and maximum (`MAX_SERIES`, `MAX_SLICES` and the
//! profile's largest radius) parameters, are drawn once each into a counting
//! target of the profile's frame size and colour type that forwards nothing.
//! One line per scenario, then `END`:
//!
//! ```text
//! CENSUS scn=<name> kind=<k> n=<n> radius=<r> draw_iter=<calls> px=<pixels>
//!   px_min=<n> px_avg=<n> px_max=<n> fill=<calls> fill_px=<n> contig=<calls>
//!   clear=<calls> outside=<pixels>
//! ```
//!
//! `draw_iter` is the number of `draw_iter` calls (pixel runs) and `px` the
//! pixels they carried; `px_min`/`px_avg`/`px_max` are per call (avg rounded
//! down, all 0 without calls). `fill` counts `fill_solid` calls and `fill_px`
//! their area, `contig` counts `fill_contiguous` calls and `clear` counts
//! `clear` calls. `outside` is the pixels of draw_iter runs and fills that
//! fall outside the frame. The counting target overrides every one of these
//! methods, so none is turned into another by a default implementation.
//!
//! Reading against a measured time: the Core Basic draws through mipidsi
//! 0.10, where every `draw_iter` run and every fill is one SPI transaction
//! with its own address window and command overhead, and each pixel of a run
//! costs two bytes on the bus. So the microseconds of a `RUN` line grow with
//! `draw_iter + fill + contig + clear` (fixed cost per call) plus `px` and
//! `fill_px` (per-pixel cost); a scenario with many calls and few pixels is
//! dominated by call overhead, one with few calls and many pixels by bus
//! time. Counts depend on the math backend and the library commit, like the
//! checksums: compare them with a build from the same commit.

use chart_bench::{
    draw_scenario, ColorCode, Kind, Profile, Scenario, Sink, FRDM_MCXA153, M5STACK_CORE_BASIC,
    MAX_SERIES, MAX_SLICES,
};
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Size},
    pixelcolor::{PixelColor, Rgb565},
    primitives::Rectangle,
    Pixel,
};
use std::convert::Infallible;

/// The boards the census runs for.
pub const BOARDS: [&str; 2] = ["frdm-mcxa153", "m5stack-core-basic"];

#[derive(Default)]
struct Census {
    draw_iter: u64,
    px: u64,
    px_min: u64,
    px_max: u64,
    fill: u64,
    fill_px: u64,
    contig: u64,
    clear: u64,
    outside: u64,
}

struct Counter<C> {
    size: Size,
    c: Census,
    _color: std::marker::PhantomData<C>,
}

impl<C> Counter<C> {
    fn new(size: Size) -> Self {
        Self {
            size,
            c: Census::default(),
            _color: std::marker::PhantomData,
        }
    }

    /// Area of `area` outside the frame.
    fn outside(&self, area: &Rectangle) -> u64 {
        let total = u64::from(area.size.width) * u64::from(area.size.height);
        let inside = area.intersection(&Rectangle::new(Default::default(), self.size));
        total - u64::from(inside.size.width) * u64::from(inside.size.height)
    }
}

impl<C> OriginDimensions for Counter<C> {
    fn size(&self) -> Size {
        self.size
    }
}

impl<C: PixelColor> DrawTarget for Counter<C> {
    type Color = C;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<C>>,
    {
        let bounds = Rectangle::new(Default::default(), self.size);
        let mut n = 0u64;
        for Pixel(p, _) in pixels {
            n += 1;
            if !bounds.contains(p) {
                self.c.outside += 1;
            }
        }
        let c = &mut self.c;
        c.px_min = if c.draw_iter == 0 { n } else { c.px_min.min(n) };
        c.px_max = c.px_max.max(n);
        c.draw_iter += 1;
        c.px += n;
        Ok(())
    }

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = C>,
    {
        self.c.contig += 1;
        self.c.outside += self.outside(area);
        colors.into_iter().for_each(drop);
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, _color: C) -> Result<(), Self::Error> {
        self.c.fill += 1;
        self.c.fill_px += u64::from(area.size.width) * u64::from(area.size.height);
        self.c.outside += self.outside(area);
        Ok(())
    }

    fn clear(&mut self, _color: C) -> Result<(), Self::Error> {
        self.c.clear += 1;
        Ok(())
    }
}

struct Text(String);

impl Sink for Text {
    fn write(&mut self, bytes: &[u8]) {
        self.0.push_str(&String::from_utf8_lossy(bytes));
    }
}

fn scenarios<C>(p: &Profile<C>) -> Vec<Scenario> {
    let mut v = p.standard.to_vec();
    let min = |kind, radius| Scenario { kind, n: 1, radius };
    v.push(min(Kind::Line, 0));
    v.push(min(Kind::Bar, 0));
    v.push(min(Kind::Pie, 1));
    let max = |kind, n, radius| Scenario { kind, n, radius };
    v.push(max(Kind::Line, MAX_SERIES, 0));
    v.push(max(Kind::Bar, MAX_SERIES, 0));
    v.push(max(Kind::Pie, MAX_SLICES, p.max_radius()));
    v
}

fn census<C>(p: &Profile<C>) -> Vec<String>
where
    C: PixelColor + ColorCode + From<Rgb565> + 'static,
{
    let mut lines = Vec::new();
    for s in scenarios(p) {
        let mut t = Counter::<C>::new(p.size);
        let ok = draw_scenario(p, &s, &mut t);
        let mut name = Text(String::new());
        s.write_name(&mut name);
        let c = &t.c;
        let avg = c.px.checked_div(c.draw_iter).unwrap_or(0);
        lines.push(format!(
            "CENSUS scn={} kind={} n={} radius={} draw_iter={} px={} px_min={} px_avg={} \
             px_max={} fill={} fill_px={} contig={} clear={} outside={}{}",
            name.0,
            s.kind.as_str(),
            s.n,
            s.radius,
            c.draw_iter,
            c.px,
            c.px_min,
            avg,
            c.px_max,
            c.fill,
            c.fill_px,
            c.contig,
            c.clear,
            c.outside,
            if ok { "" } else { " ok=0" },
        ));
    }
    lines.push("END".into());
    lines
}

/// The census lines of `board`, `END` last; `None` for an unknown board.
pub fn render(board: &str) -> Option<Vec<String>> {
    match board {
        "frdm-mcxa153" => Some(census(&FRDM_MCXA153)),
        "m5stack-core-basic" => Some(census(&M5STACK_CORE_BASIC)),
        _ => None,
    }
}

fn main() {
    let board = std::env::args().nth(1).unwrap_or_default();
    match render(&board) {
        Some(lines) => lines.iter().for_each(|l| println!("{l}")),
        None => {
            eprintln!("usage: census <{}>", BOARDS.join("|"));
            std::process::exit(2);
        }
    }
}
