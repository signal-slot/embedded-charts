//! Protocol rules that cargo-mutants found unchecked: `ok=` when a single
//! draw fails, `radius` given to `std`, and the profile rules that the two
//! built-in profiles never reach (a pie viewport taller than wide, a standard
//! set without one of the kinds). Expected values are from README.md.

use chart_bench::*;
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Point, Size},
    pixelcolor::BinaryColor,
    primitives::Rectangle,
    Pixel,
};

struct Out(Vec<u8>);

impl Sink for Out {
    fn write(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
}

fn run<D: BenchTarget<Color = BinaryColor>>(
    profile: &Profile<BinaryColor>,
    target: &mut D,
    cmd: &str,
) -> String {
    let mut out = Out(Vec::new());
    run_command(cmd.as_bytes(), profile, target, &mut NoProbe, &mut out);
    String::from_utf8(out.0).unwrap()
}

// ---- ok= ----

/// A panel whose bus fails during one draw, counted by `prepare` from 1.
struct FailsOnce {
    draw: u32,
    failing: u32,
}

impl OriginDimensions for FailsOnce {
    fn size(&self) -> Size {
        FRDM_MCXA153.size
    }
}

impl DrawTarget for FailsOnce {
    type Color = BinaryColor;
    type Error = &'static str;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<BinaryColor>>,
    {
        pixels.into_iter().for_each(drop);
        if self.draw == self.failing {
            Err("bus error")
        } else {
            Ok(())
        }
    }
}

impl BenchTarget for FailsOnce {
    fn prepare(&mut self, _viewport: Rectangle) {
        self.draw += 1;
    }
    fn fnv(&self) -> Option<u32> {
        None
    }
    fn lit(&self) -> Option<u32> {
        None
    }
}

/// `ok=1` only if every draw, timed and untimed, drew without error.
#[test]
fn one_failed_draw_gives_ok_0() {
    const REPS: u32 = 3;
    // The timed draws are 1..=REPS, the checksummed one is REPS + 1.
    let draws = REPS + 1;
    for kind in ["line", "bar", "pie"] {
        let cmd = format!("run kind={kind} reps={REPS}");
        for failing in 1..=draws + 1 {
            let mut target = FailsOnce { draw: 0, failing };
            let out = run(&FRDM_MCXA153, &mut target, &cmd);
            assert_eq!(target.draw, draws, "{cmd}: number of draws");
            // No draw has the number `draws + 1`: nothing fails.
            let ok = if failing <= draws { " ok=0 " } else { " ok=1 " };
            assert!(out.contains(ok), "{cmd}, draw {failing} fails: {out}");
            assert!(out.ends_with("\nEND\n"), "{out}");
        }
    }
}

// ---- std takes only reps ----

#[test]
fn std_refuses_radius() {
    for cmd in ["std radius=5", "std radius=0", "std reps=2 radius=28"] {
        assert_eq!(
            run(&FRDM_MCXA153, &mut FrameBuffer::new(), cmd),
            "ERR unknown parameter\nEND\n",
            "{cmd}"
        );
    }
}

// ---- profile rules ----

/// `max_radius` is half the smaller side of the pie viewport, also when that
/// is the width, and is the limit that `run` applies and `help` prints.
#[test]
fn a_portrait_pie_viewport_limits_the_radius_by_its_width() {
    for (w, h, max) in [(40, 60, 20), (41, 60, 20), (60, 40, 20), (50, 50, 25)] {
        let profile = Profile {
            pie_viewport: Rectangle::new(Point::zero(), Size::new(w, h)),
            ..FRDM_MCXA153
        };
        assert_eq!(profile.max_radius(), max, "{w}x{h}");
        let run = |cmd: &str| run(&profile, &mut FrameBuffer::new(), cmd);
        let at = run(&format!("run kind=pie radius={max}"));
        assert!(at.starts_with("RUN "), "{w}x{h}: {at}");
        assert_eq!(
            run(&format!("run kind=pie radius={}", max + 1)),
            "ERR radius out of range\nEND\n",
            "{w}x{h}"
        );
        let help = run("help");
        assert!(help.contains(&format!(" radius=1..{max} ")), "{help}");
    }
}

/// "If a kind is missing, the default is `n=1` and, for pie, `radius=1`."
#[test]
fn a_kind_missing_from_the_standard_set_has_the_documented_defaults() {
    let [line, bar, pie] = FRDM_MCXA153.standard;
    for (standard, kind, params) in [
        ([bar, pie, bar], "line", "name=line1 kind=line n=1 radius=0"),
        ([line, pie, line], "bar", "name=bar1 kind=bar n=1 radius=0"),
        (
            [line, bar, line],
            "pie",
            "name=pie1r1 kind=pie n=1 radius=1",
        ),
    ] {
        let profile = Profile {
            standard,
            ..FRDM_MCXA153
        };
        let out = run(
            &profile,
            &mut FrameBuffer::new(),
            &format!("run kind={kind}"),
        );
        let start = format!("RUN board=frdm-mcxa153 {params} reps=1 ");
        assert!(out.starts_with(&start), "{out}");
    }
}
