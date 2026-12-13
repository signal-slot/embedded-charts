//! Host tests of the run-time parameter limits and the standard sets, for
//! every board profile: the values at each limit run, the values just outside
//! are rejected with `ERR` and `END`, absurd numbers are rejected cleanly, the
//! largest pie radius stays inside the pie viewport, and `std` matches `list`.

use chart_bench::*;
use core::convert::Infallible;
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Point, Size},
    pixelcolor::{PixelColor, Rgb565},
    primitives::Rectangle,
    Pixel,
};

struct Out(Vec<u8>);

impl Sink for Out {
    fn write(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
}

/// Runs one command line on a profile and returns its output.
fn exec<C, D>(profile: &Profile<C>, target: &mut D, line: &str) -> String
where
    C: ColorCode + From<Rgb565> + 'static,
    D: BenchTarget<Color = C>,
{
    let mut out = Out(Vec::new());
    run_command(line.as_bytes(), profile, target, &mut NoProbe, &mut out);
    String::from_utf8(out.0).expect("output is ASCII")
}

fn mcxa(line: &str) -> String {
    exec(&FRDM_MCXA153, &mut FrameBuffer::new(), line)
}

fn core_basic(line: &str) -> String {
    exec(&M5STACK_CORE_BASIC, &mut NullTarget, line)
}

/// Runs a command line on one board and returns its output.
type Runner = fn(&str) -> String;

/// Every board profile, by name, with a runner on that board's target.
fn boards() -> [(&'static str, Runner); 2] {
    [
        (FRDM_MCXA153.board, mcxa as Runner),
        (M5STACK_CORE_BASIC.board, core_basic),
    ]
}

/// `(board, max_radius, standard set)` of every profile.
fn limits() -> [(&'static str, u32, [Scenario; 3]); 2] {
    [
        (
            FRDM_MCXA153.board,
            FRDM_MCXA153.max_radius(),
            FRDM_MCXA153.standard,
        ),
        (
            M5STACK_CORE_BASIC.board,
            M5STACK_CORE_BASIC.max_radius(),
            M5STACK_CORE_BASIC.standard,
        ),
    ]
}

fn lines(s: &str) -> Vec<&str> {
    assert!(s.ends_with('\n'), "output must end with LF: {s:?}");
    s.lines().collect()
}

fn field<'a>(line: &'a str, key: &str) -> &'a str {
    line.split(' ')
        .find_map(|t| t.strip_prefix(key).and_then(|t| t.strip_prefix('=')))
        .unwrap_or_else(|| panic!("no {key} in {line}"))
}

/// Asserts the output is exactly one `RUN` line with `ok=1` and the given
/// parameters, then `END`; returns the `RUN` line.
fn assert_run_ok(board: &str, cmd: &str, out: &str, kind: Kind, n: u32, radius: u32, reps: u32) {
    let l = lines(out);
    assert_eq!(l.len(), 2, "{board}: {cmd}: {out}");
    assert_eq!(l[1], "END", "{board}: {cmd}");
    let run = l[0];
    assert!(run.starts_with("RUN "), "{board}: {cmd}: {run}");
    assert_eq!(field(run, "board"), board, "{cmd}");
    assert_eq!(field(run, "kind"), kind.as_str(), "{board}: {cmd}");
    assert_eq!(field(run, "n"), n.to_string(), "{board}: {cmd}");
    assert_eq!(field(run, "radius"), radius.to_string(), "{board}: {cmd}");
    assert_eq!(field(run, "reps"), reps.to_string(), "{board}: {cmd}");
    assert_eq!(field(run, "ok"), "1", "{board}: {cmd}: {run}");
}

/// Asserts the output is exactly `ERR <reason>` and `END`.
fn assert_err(board: &str, cmd: &str, out: &str, reason: &str) {
    assert_eq!(
        out,
        format!("ERR {reason}\nEND\n"),
        "{board}: {cmd} must be rejected"
    );
}

// ---- smallest and largest allowed values ----

#[test]
fn smallest_and_largest_values_run_ok_on_every_profile() {
    for ((board, run), (_, max_radius, std)) in boards().into_iter().zip(limits()) {
        let def = |k: Kind| *std.iter().find(|s| s.kind == k).unwrap();
        // (command, kind, n, radius, reps)
        let mut cases = Vec::new();
        for kind in [Kind::Line, Kind::Bar] {
            let k = kind.as_str();
            for n in [1, MAX_SERIES] {
                cases.push((format!("run kind={k} n={n}"), kind, n, 0, 1));
            }
            // radius=0 is accepted for line and bar (so RUN parameters can be
            // sent back) and is the only radius they accept.
            cases.push((format!("run kind={k} radius=0"), kind, def(kind).n, 0, 1));
        }
        let pie = def(Kind::Pie);
        for n in [1, MAX_SLICES] {
            cases.push((format!("run kind=pie n={n}"), Kind::Pie, n, pie.radius, 1));
        }
        for r in [1, max_radius] {
            cases.push((format!("run kind=pie radius={r}"), Kind::Pie, pie.n, r, 1));
        }
        // Both pie limits at once.
        cases.push((
            format!("run kind=pie n={MAX_SLICES} radius={max_radius}"),
            Kind::Pie,
            MAX_SLICES,
            max_radius,
            1,
        ));
        cases.push(("run kind=pie n=1 radius=1".to_string(), Kind::Pie, 1, 1, 1));
        for reps in [1, MAX_REPS] {
            for kind in [Kind::Line, Kind::Bar, Kind::Pie] {
                let s = def(kind);
                cases.push((
                    format!("run kind={} reps={reps}", kind.as_str()),
                    kind,
                    s.n,
                    s.radius,
                    reps,
                ));
            }
        }
        for (cmd, kind, n, radius, reps) in cases {
            assert_run_ok(board, &cmd, &run(&cmd), kind, n, radius, reps);
        }

        // `std` at both repetition limits: three RUN lines, all ok.
        for reps in [1, MAX_REPS] {
            let cmd = format!("std reps={reps}");
            let out = run(&cmd);
            let l = lines(&out);
            assert_eq!(l.len(), 4, "{board}: {cmd}: {out}");
            assert_eq!(l[3], "END");
            for line in &l[..3] {
                assert!(line.starts_with("RUN "), "{board}: {line}");
                assert_eq!(field(line, "reps"), reps.to_string());
                assert_eq!(field(line, "ok"), "1", "{board}: {line}");
            }
        }
    }
}

#[test]
fn documented_limits_match_the_constants() {
    assert_eq!((MAX_SERIES, MAX_SLICES, MAX_REPS), (256, 16, 1000));
    for ((board, run), (_, max_radius, _)) in boards().into_iter().zip(limits()) {
        let help = run("help");
        let expected = format!(
            "INFO limits: line/bar n=1..{MAX_SERIES} pie n=1..{MAX_SLICES} \
             radius=1..{max_radius} reps=1..{MAX_REPS}"
        );
        assert!(
            lines(&help).contains(&expected.as_str()),
            "{board}: help lacks {expected:?}: {help}"
        );
    }
}

// ---- just outside the limits ----

#[test]
fn values_just_outside_the_limits_are_rejected_on_every_profile() {
    for ((board, run), (_, max_radius, _)) in boards().into_iter().zip(limits()) {
        let mut cases: Vec<(String, &str)> = Vec::new();
        for k in ["line", "bar"] {
            cases.push((format!("run kind={k} n=0"), "n out of range"));
            cases.push((
                format!("run kind={k} n={}", MAX_SERIES + 1),
                "n out of range",
            ));
            // The smallest non-zero radius is already outside for line/bar.
            cases.push((format!("run kind={k} radius=1"), "radius only for pie"));
        }
        cases.push(("run kind=pie n=0".into(), "n out of range"));
        cases.push((
            format!("run kind=pie n={}", MAX_SLICES + 1),
            "n out of range",
        ));
        cases.push(("run kind=pie radius=0".into(), "radius out of range"));
        cases.push((
            format!("run kind=pie radius={}", max_radius + 1),
            "radius out of range",
        ));
        for k in ["line", "bar", "pie"] {
            cases.push((format!("run kind={k} reps=0"), "reps out of range"));
            cases.push((
                format!("run kind={k} reps={}", MAX_REPS + 1),
                "reps out of range",
            ));
        }
        cases.push(("std reps=0".into(), "reps out of range"));
        cases.push((format!("std reps={}", MAX_REPS + 1), "reps out of range"));
        for (cmd, reason) in cases {
            assert_err(board, &cmd, &run(&cmd), reason);
        }
    }
}

// ---- zero and very large numbers ----

#[test]
fn zero_and_huge_numbers_are_rejected_cleanly_on_every_profile() {
    // The parser takes at most 9 digits, so every 9-digit value fits in a
    // u32 and is rejected by the range check; longer ones are "bad number"
    // before any arithmetic could overflow.
    let nine = "999999999";
    let u32_max = u32::MAX.to_string();
    let u64_max = u64::MAX.to_string();
    let wraps_to_one = (1u64 << 32 | 1).to_string(); // 4294967297
    let long = "9".repeat(60); // still within MAX_LINE with the command
    for (board, run) in boards() {
        let mut cases: Vec<(String, &str)> = Vec::new();
        for (key, kinds, range) in [
            ("n", &["line", "bar", "pie"][..], "n out of range"),
            ("radius", &["pie"][..], "radius out of range"),
            ("reps", &["line", "bar", "pie"][..], "reps out of range"),
        ] {
            for k in kinds {
                cases.push((format!("run kind={k} {key}=0"), range));
                cases.push((format!("run kind={k} {key}=000000000"), range));
                cases.push((format!("run kind={k} {key}={nine}"), range));
                for big in [&u32_max, &u64_max, &wraps_to_one, &long] {
                    cases.push((format!("run kind={k} {key}={big}"), "bad number"));
                }
                // Ten digits, even with a small value.
                cases.push((format!("run kind={k} {key}=0000000001"), "bad number"));
                cases.push((format!("run kind={k} {key}=+1"), "bad number"));
                cases.push((format!("run kind={k} {key}=-0"), "bad number"));
            }
        }
        // Large radii on line/bar: rejected whatever their value, but a
        // number too long to parse is still "bad number".
        cases.push((
            "run kind=line radius=999999999".into(),
            "radius only for pie",
        ));
        cases.push((format!("run kind=bar radius={u32_max}"), "bad number"));
        cases.push(("std reps=0".into(), "reps out of range"));
        cases.push((format!("std reps={nine}"), "reps out of range"));
        cases.push((format!("std reps={u32_max}"), "bad number"));
        cases.push((format!("std reps={u64_max}"), "bad number"));
        for (cmd, reason) in cases {
            assert!(cmd.len() <= MAX_LINE, "{cmd}");
            assert_err(board, &cmd, &run(&cmd), reason);
        }
    }
}

#[test]
fn a_number_longer_than_a_line_is_rejected_on_every_profile() {
    let input = format!("run kind=line n={}\nlist\n", "9".repeat(2 * MAX_LINE));
    let expected_list = |std: &[Scenario; 3]| {
        let mut s = String::new();
        for sc in std {
            let name = match sc.kind {
                Kind::Pie => format!("pie{}r{}", sc.n, sc.radius),
                k => format!("{}{}", k.as_str(), sc.n),
            };
            s += &format!(
                "SCENARIO name={name} kind={} n={} radius={}\n",
                sc.kind.as_str(),
                sc.n,
                sc.radius
            );
        }
        s + "END\n"
    };

    let mut buf = LineBuffer::new();
    let mut out = Out(Vec::new());
    let mut fb = FrameBuffer::new();
    for &b in input.as_bytes() {
        handle_byte(&mut buf, b, &FRDM_MCXA153, &mut fb, &mut NoProbe, &mut out);
    }
    assert_eq!(
        String::from_utf8(out.0).unwrap(),
        format!(
            "ERR line too long\nEND\n{}",
            expected_list(&FRDM_MCXA153.standard)
        )
    );

    let mut buf = LineBuffer::new();
    let mut out = Out(Vec::new());
    for &b in input.as_bytes() {
        handle_byte(
            &mut buf,
            b,
            &M5STACK_CORE_BASIC,
            &mut NullTarget,
            &mut NoProbe,
            &mut out,
        );
    }
    assert_eq!(
        String::from_utf8(out.0).unwrap(),
        format!(
            "ERR line too long\nEND\n{}",
            expected_list(&M5STACK_CORE_BASIC.standard)
        )
    );
}

// ---- the pie radius limit keeps the pie inside its viewport ----

/// A target that records every pixel it is sent (fills reach `draw_iter`
/// through the default `DrawTarget` methods). Its size is the frame, or a
/// larger area so that what a smaller frame would clip stays visible.
struct Recorder<C> {
    size: Size,
    pixels: Vec<Point>,
    _color: core::marker::PhantomData<C>,
}

impl<C> OriginDimensions for Recorder<C> {
    fn size(&self) -> Size {
        self.size
    }
}

impl<C: PixelColor> DrawTarget for Recorder<C> {
    type Color = C;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Infallible>
    where
        I: IntoIterator<Item = Pixel<C>>,
    {
        self.pixels.extend(pixels.into_iter().map(|Pixel(p, _)| p));
        Ok(())
    }
}

impl<C: PixelColor> BenchTarget for Recorder<C> {
    fn prepare(&mut self, _viewport: Rectangle) {
        self.pixels.clear();
    }
    fn fnv(&self) -> Option<u32> {
        None
    }
    fn lit(&self) -> Option<u32> {
        None
    }
}

/// Runs `cmd` on a recorder of `size` (the RUN line must say ok=1) and
/// returns the pixels of the last (hashed) draw that fall outside `area`,
/// and how many pixels it drew.
fn outside<C>(profile: &Profile<C>, size: Size, cmd: &str, area: Rectangle) -> (Vec<Point>, usize)
where
    C: ColorCode + From<Rgb565> + 'static,
{
    let mut rec = Recorder {
        size,
        pixels: Vec::new(),
        _color: core::marker::PhantomData,
    };
    let out = exec(profile, &mut rec, cmd);
    let l = lines(&out);
    assert_eq!(l.len(), 2, "{}: {cmd}: {out}", profile.board);
    assert_eq!(field(l[0], "ok"), "1", "{}: {cmd}", profile.board);
    let bad = rec
        .pixels
        .iter()
        .copied()
        .filter(|p| !area.contains(*p))
        .collect();
    (bad, rec.pixels.len())
}

/// Asserts that pies of radius `r` (1, 5 and the most slices) put every
/// pixel inside `area`, drawn on a recorder of `size`.
fn assert_pie_within<C>(profile: &Profile<C>, r: u32, size: Size, area: Rectangle, what: &str)
where
    C: ColorCode + From<Rgb565> + 'static,
{
    for n in [1, 5, MAX_SLICES] {
        let cmd = format!("run kind=pie n={n} radius={r}");
        let (bad, drawn) = outside(profile, size, &cmd, area);
        assert!(drawn > 0, "{}: {cmd} drew nothing", profile.board);
        assert!(
            bad.is_empty(),
            "{}: {cmd}: {} of {drawn} pixels outside the {what} {area:?}, e.g. {:?}",
            profile.board,
            bad.len(),
            &bad[..bad.len().min(8)]
        );
    }
}

/// Twice the frame: pixels past the right or bottom edge of the frame are
/// kept instead of clipped.
fn unclipped<C>(profile: &Profile<C>) -> Size {
    profile.size * 2
}

fn frame<C>(profile: &Profile<C>) -> Rectangle {
    Rectangle::new(Point::zero(), profile.size)
}

#[test]
fn pie_viewports_lie_inside_the_frame() {
    for (board, frame, vp) in [
        (
            FRDM_MCXA153.board,
            frame(&FRDM_MCXA153),
            FRDM_MCXA153.pie_viewport,
        ),
        (
            M5STACK_CORE_BASIC.board,
            frame(&M5STACK_CORE_BASIC),
            M5STACK_CORE_BASIC.pie_viewport,
        ),
    ] {
        assert!(
            frame.contains(vp.top_left) && frame.contains(vp.bottom_right().unwrap()),
            "{board}: pie viewport {vp:?} outside the frame {frame:?}"
        );
    }
}

/// Nothing is ever sent to the panel outside the frame, even at the largest
/// radius (what the frame would clip is checked below).
#[test]
fn largest_pie_radius_sends_nothing_outside_the_frame() {
    let p = &FRDM_MCXA153;
    assert_pie_within(p, p.max_radius(), p.size, frame(p), "frame");
    let p = &M5STACK_CORE_BASIC;
    assert_pie_within(p, p.max_radius(), p.size, frame(p), "frame");
}

/// One below the limit, the pie fits its viewport on every profile, even
/// where nothing would clip it.
#[test]
fn pie_one_below_the_radius_limit_stays_inside_the_viewport() {
    let p = &FRDM_MCXA153;
    assert_pie_within(
        p,
        p.max_radius() - 1,
        unclipped(p),
        p.pie_viewport,
        "pie viewport",
    );
    let p = &M5STACK_CORE_BASIC;
    assert_pie_within(
        p,
        p.max_radius() - 1,
        unclipped(p),
        p.pie_viewport,
        "pie viewport",
    );
}

// BUG (reported, src/ not changed by this item): `Profile::max_radius()` is
// half the smaller side of the pie viewport, but a pie of radius r covers
// 2r + 1 pixels (centre +- r), so at the limit it is one row taller than the
// viewport. On the FRDM-MCXA153 (128x64) the pie at radius 32 reaches row
// y = 64, past the frame, where a 128x64 target clips it; on the M5Stack Core
// Basic (148x108 at 164,124) the pie at radius 54 draws row y = 232, one row
// below the pie viewport. A limit of `(smaller side - 1) / 2` (31 and 53)
// keeps every pixel inside, as the test above shows. Run with
// `cargo test -- --ignored` to see these fail.
#[test]
#[ignore = "bug: Profile::max_radius() lets the pie overrun its viewport by one row"]
fn largest_pie_radius_stays_inside_the_viewport_frdm_mcxa153() {
    let p = &FRDM_MCXA153;
    assert_pie_within(
        p,
        p.max_radius(),
        unclipped(p),
        p.pie_viewport,
        "pie viewport",
    );
}

// Same bug as above, on the Core Basic.
#[test]
#[ignore = "bug: Profile::max_radius() lets the pie overrun its viewport by one row"]
fn largest_pie_radius_stays_inside_the_viewport_m5stack_core_basic() {
    let p = &M5STACK_CORE_BASIC;
    assert_pie_within(
        p,
        p.max_radius(),
        unclipped(p),
        p.pie_viewport,
        "pie viewport",
    );
}

#[test]
fn largest_pie_radius_sets_pixels_in_the_mcxa_frame_buffer() {
    let r = FRDM_MCXA153.max_radius();
    let out = mcxa(&format!("run kind=pie radius={r}"));
    let run = lines(&out)[0].to_string();
    assert_ne!(field(&run, "lit"), "0", "{run}");
    // The 1-bit buffer covers the whole frame the pie may use.
    assert_eq!(
        Size::new(FB_WIDTH as u32, FB_HEIGHT as u32),
        FRDM_MCXA153.size
    );
}

// ---- the standard set ----

fn parse_list(out: &str) -> Vec<(String, String, String, String)> {
    let l = lines(out);
    assert_eq!(l.last(), Some(&"END"));
    l[..l.len() - 1]
        .iter()
        .map(|line| {
            assert!(line.starts_with("SCENARIO "), "{line}");
            let keys: Vec<&str> = line
                .split(' ')
                .skip(1)
                .map(|t| t.split('=').next().unwrap())
                .collect();
            assert_eq!(keys, ["name", "kind", "n", "radius"], "{line}");
            (
                field(line, "name").to_string(),
                field(line, "kind").to_string(),
                field(line, "n").to_string(),
                field(line, "radius").to_string(),
            )
        })
        .collect()
}

#[test]
fn standard_set_is_stable_and_std_matches_list_on_every_profile() {
    for ((board, run), (_, _, std)) in boards().into_iter().zip(limits()) {
        // One scenario per kind, in the order line, bar, pie.
        assert_eq!(
            std.map(|s| s.kind),
            [Kind::Line, Kind::Bar, Kind::Pie],
            "{board}"
        );

        let list = run("list");
        let listed = parse_list(&list);
        assert_eq!(listed.len(), 3, "{board}: {list}");
        // `list` is stable from call to call.
        assert_eq!(run("list"), list, "{board}");
        // `list` prints the profile's standard set, in order.
        for ((name, kind, n, radius), s) in listed.iter().zip(&std) {
            assert_eq!(kind, s.kind.as_str(), "{board}");
            assert_eq!(n, &s.n.to_string(), "{board}");
            assert_eq!(radius, &s.radius.to_string(), "{board}");
            let expected_name = match s.kind {
                Kind::Pie => format!("pie{}r{}", s.n, s.radius),
                k => format!("{}{}", k.as_str(), s.n),
            };
            assert_eq!(name, &expected_name, "{board}");
        }

        // `std` prints one RUN line per listed scenario, in the same order,
        // with the same name and parameters, all ok, then END.
        let out = run("std");
        assert_eq!(run("std"), out, "{board}: std is deterministic");
        let l = lines(&out);
        assert_eq!(l.len(), listed.len() + 1, "{board}: {out}");
        assert_eq!(l[listed.len()], "END");
        for (line, (name, kind, n, radius)) in l.iter().zip(&listed) {
            assert!(line.starts_with("RUN "), "{board}: {line}");
            assert_eq!(field(line, "board"), board);
            assert_eq!(field(line, "name"), name, "{board}");
            assert_eq!(field(line, "kind"), kind, "{board}");
            assert_eq!(field(line, "n"), n, "{board}");
            assert_eq!(field(line, "radius"), radius, "{board}");
            assert_eq!(field(line, "reps"), "1", "{board}");
            assert_eq!(field(line, "ok"), "1", "{board}: {line}");

            // Sending a listed scenario back as `run` gives the same line.
            let cmd = format!("run kind={kind} n={n} radius={radius}");
            let single = run(&cmd);
            assert_eq!(single, format!("{line}\nEND\n"), "{board}: {cmd}");
            // So does `run kind=<k>` alone: its defaults are the standard set.
            assert_eq!(run(&format!("run kind={kind}")), single, "{board}");
        }

        // `std reps=<n>` changes only the reps field.
        let out3 = run("std reps=3");
        assert_eq!(out3.replace(" reps=3 ", " reps=1 "), out, "{board}");
    }
}

#[test]
fn standard_for_agrees_with_the_standard_set() {
    for (board, _, std) in limits() {
        for s in std {
            let got = match board {
                "frdm-mcxa153" => FRDM_MCXA153.standard_for(s.kind),
                _ => M5STACK_CORE_BASIC.standard_for(s.kind),
            };
            assert_eq!(got, s, "{board}");
            // Every standard scenario is within the run-time limits.
            let max_n = if s.kind == Kind::Pie {
                MAX_SLICES
            } else {
                MAX_SERIES
            };
            assert!((1..=max_n).contains(&s.n), "{board}: {s:?}");
        }
    }
    for s in FRDM_MCXA153.standard {
        if s.kind == Kind::Pie {
            assert!((1..=FRDM_MCXA153.max_radius()).contains(&s.radius));
        } else {
            assert_eq!(s.radius, 0);
        }
    }
    for s in M5STACK_CORE_BASIC.standard {
        if s.kind == Kind::Pie {
            assert!((1..=M5STACK_CORE_BASIC.max_radius()).contains(&s.radius));
        } else {
            assert_eq!(s.radius, 0);
        }
    }
}
