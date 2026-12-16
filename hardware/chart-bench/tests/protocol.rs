//! Host tests of the command protocol, the RUN/END lines and the checksums.

use chart_bench::*;
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{Dimensions, Point, Size},
    pixelcolor::{BinaryColor, Rgb565, RgbColor},
    primitives::Rectangle,
    Pixel,
};

struct Out(Vec<u8>);

impl Sink for Out {
    fn write(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
}

fn mcxa(line: &str) -> String {
    let mut fb = FrameBuffer::new();
    let mut out = Out(Vec::new());
    run_command(
        line.as_bytes(),
        &FRDM_MCXA153,
        &mut fb,
        &mut NoProbe,
        &mut out,
    );
    String::from_utf8(out.0).unwrap()
}

fn core_basic(line: &str) -> String {
    let mut out = Out(Vec::new());
    run_command(
        line.as_bytes(),
        &M5STACK_CORE_BASIC,
        &mut NullTarget,
        &mut NoProbe,
        &mut out,
    );
    String::from_utf8(out.0).unwrap()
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

fn run_ok(cmd: &str) -> Command {
    parse(cmd.as_bytes(), &FRDM_MCXA153).unwrap().unwrap()
}

fn run_err(cmd: &str) -> &'static str {
    parse(cmd.as_bytes(), &FRDM_MCXA153).unwrap_err()
}

fn sc(kind: Kind, n: u32, radius: u32) -> Scenario {
    Scenario { kind, n, radius }
}

// ---- parsing ----

#[test]
fn parses_every_command() {
    assert_eq!(run_ok("list"), Command::List);
    assert_eq!(run_ok("help"), Command::Help);
    assert_eq!(run_ok("std"), Command::Std { reps: 1 });
    assert_eq!(run_ok("std reps=10"), Command::Std { reps: 10 });
    assert_eq!(
        run_ok("run kind=line n=100 reps=3"),
        Command::Run {
            scenario: sc(Kind::Line, 100, 0),
            reps: 3
        }
    );
    assert_eq!(
        run_ok("run reps=2 radius=10 n=3 kind=pie"),
        Command::Run {
            scenario: sc(Kind::Pie, 3, 10),
            reps: 2
        }
    );
    // Extra spaces between tokens are allowed.
    assert_eq!(
        run_ok("  run   kind=bar  n=7 "),
        Command::Run {
            scenario: sc(Kind::Bar, 7, 0),
            reps: 1
        }
    );
}

#[test]
fn empty_lines_are_ignored() {
    assert_eq!(parse(b"", &FRDM_MCXA153), Ok(None));
    assert_eq!(parse(b"   ", &FRDM_MCXA153), Ok(None));
    assert_eq!(mcxa(""), "");
    assert_eq!(mcxa("  "), "");
}

#[test]
fn defaults_come_from_the_standard_scenario() {
    for (kind, n, r) in [(Kind::Line, 32, 0), (Kind::Bar, 6, 0), (Kind::Pie, 5, 28)] {
        let cmd = format!("run kind={}", kind.as_str());
        assert_eq!(
            run_ok(&cmd),
            Command::Run {
                scenario: sc(kind, n, r),
                reps: 1
            }
        );
    }
    let p = |s: &str| parse(s.as_bytes(), &M5STACK_CORE_BASIC).unwrap().unwrap();
    assert_eq!(
        p("run kind=line"),
        Command::Run {
            scenario: sc(Kind::Line, 48, 0),
            reps: 1
        }
    );
    assert_eq!(
        p("run kind=pie n=3"),
        Command::Run {
            scenario: sc(Kind::Pie, 3, 50),
            reps: 1
        }
    );
    assert_eq!(
        p("run kind=pie radius=20"),
        Command::Run {
            scenario: sc(Kind::Pie, 5, 20),
            reps: 1
        }
    );
}

#[test]
fn limits() {
    for ok in [
        "run kind=line n=1",
        "run kind=line n=256",
        "run kind=bar n=256",
        "run kind=pie n=16",
        "run kind=pie radius=1",
        "run kind=pie radius=32",
        "run kind=line reps=1000",
        "std reps=1",
        "run kind=bar radius=0",
    ] {
        assert!(parse(ok.as_bytes(), &FRDM_MCXA153).is_ok(), "{ok}");
    }
    assert_eq!(run_err("run kind=line n=0"), "n out of range");
    assert_eq!(run_err("run kind=line n=257"), "n out of range");
    assert_eq!(run_err("run kind=bar n=257"), "n out of range");
    assert_eq!(run_err("run kind=pie n=17"), "n out of range");
    assert_eq!(run_err("run kind=pie n=0"), "n out of range");
    assert_eq!(run_err("run kind=pie radius=0"), "radius out of range");
    assert_eq!(run_err("run kind=pie radius=33"), "radius out of range");
    assert_eq!(run_err("run kind=line reps=0"), "reps out of range");
    assert_eq!(run_err("run kind=line reps=1001"), "reps out of range");
    assert_eq!(run_err("std reps=0"), "reps out of range");
    assert_eq!(run_err("run kind=line radius=5"), "radius only for pie");
    // The Core Basic pie viewport is 148x108: radius up to 54.
    assert!(parse(b"run kind=pie radius=54", &M5STACK_CORE_BASIC).is_ok());
    assert_eq!(
        parse(b"run kind=pie radius=55", &M5STACK_CORE_BASIC),
        Err("radius out of range")
    );
    assert_eq!(FRDM_MCXA153.max_radius(), 32);
    assert_eq!(M5STACK_CORE_BASIC.max_radius(), 54);
}

#[test]
fn parse_errors() {
    assert_eq!(run_err("frobnicate"), "unknown command");
    assert_eq!(run_err("LIST"), "unknown command");
    assert_eq!(run_err("list x"), "unexpected argument");
    assert_eq!(run_err("help me"), "unexpected argument");
    assert_eq!(run_err("run"), "missing kind");
    assert_eq!(run_err("run n=3"), "missing kind");
    assert_eq!(run_err("run kind=donut"), "unknown kind");
    assert_eq!(run_err("run kind="), "unknown kind");
    assert_eq!(run_err("run kind=line kind=bar"), "duplicate parameter");
    assert_eq!(run_err("run kind=line n=3 n=4"), "duplicate parameter");
    assert_eq!(run_err("run kind=line n=x"), "bad number");
    assert_eq!(run_err("run kind=line n="), "bad number");
    assert_eq!(run_err("run kind=line n=-1"), "bad number");
    assert_eq!(run_err("run kind=line n=99999999999"), "bad number");
    assert_eq!(run_err("run kind=line foo=1"), "unknown parameter");
    assert_eq!(run_err("run kind=line n"), "bad parameter");
    assert_eq!(run_err("std n=3"), "unknown parameter");
    assert_eq!(run_err("std kind=line"), "unknown parameter");
}

// ---- line buffer ----

fn feed(buf: &mut LineBuffer, bytes: &[u8]) -> Vec<Result<Vec<u8>, ()>> {
    let mut got = Vec::new();
    for &b in bytes {
        match buf.push(b) {
            Push::Pending => {}
            Push::Line(l) => got.push(Ok(l.to_vec())),
            Push::TooLong => got.push(Err(())),
        }
    }
    got
}

#[test]
fn line_buffer() {
    let mut buf = LineBuffer::new();
    assert_eq!(feed(&mut buf, b"list\r\nhe"), vec![Ok(b"list".to_vec())]);
    assert_eq!(
        feed(&mut buf, b"lp\n\n"),
        vec![Ok(b"help".to_vec()), Ok(Vec::new())]
    );
    let exact = [b'a'; MAX_LINE];
    let mut input = exact.to_vec();
    input.push(b'\n');
    assert_eq!(feed(&mut buf, &input), vec![Ok(exact.to_vec())]);
    let mut long = vec![b'a'; MAX_LINE + 1];
    long.extend_from_slice(b"\r\nstd\n");
    assert_eq!(feed(&mut buf, &long), vec![Err(()), Ok(b"std".to_vec())]);
}

#[test]
fn handle_byte_answers_overlong_lines() {
    let mut buf = LineBuffer::new();
    let mut fb = FrameBuffer::new();
    let mut out = Out(Vec::new());
    let mut input = vec![b'x'; 100];
    input.extend_from_slice(b"\nlist\r\n");
    for b in input {
        handle_byte(&mut buf, b, &FRDM_MCXA153, &mut fb, &mut NoProbe, &mut out);
    }
    let s = String::from_utf8(out.0).unwrap();
    assert_eq!(
        lines(&s),
        [
            "ERR line too long",
            "END",
            "SCENARIO name=line32 kind=line n=32 radius=0",
            "SCENARIO name=bar6 kind=bar n=6 radius=0",
            "SCENARIO name=pie5r28 kind=pie n=5 radius=28",
            "END",
        ]
    );
}

// ---- output ----

#[test]
fn end_after_every_command() {
    for cmd in [
        "list",
        "help",
        "std",
        "run kind=pie n=2 radius=5",
        "bogus",
        "run kind=line n=0",
        "std reps=0",
    ] {
        for out in [mcxa(cmd), core_basic(cmd)] {
            let l = lines(&out);
            assert_eq!(l.last(), Some(&"END"), "{cmd}");
            assert_eq!(l.iter().filter(|l| **l == "END").count(), 1, "{cmd}");
        }
    }
    assert_eq!(mcxa("bogus"), "ERR unknown command\nEND\n");
    assert_eq!(mcxa("run kind=line n=0"), "ERR n out of range\nEND\n");
}

#[test]
fn list_and_help() {
    assert_eq!(
        lines(&core_basic("list")),
        [
            "SCENARIO name=line48 kind=line n=48 radius=0",
            "SCENARIO name=bar6 kind=bar n=6 radius=0",
            "SCENARIO name=pie5r50 kind=pie n=5 radius=50",
            "END",
        ]
    );
    let help = mcxa("help");
    let l = lines(&help);
    assert!(l.len() >= 2);
    assert!(l[..l.len() - 1].iter().all(|l| l.starts_with("INFO ")));
    assert!(help.contains("radius=1..32"));
}

#[test]
fn banner() {
    let mut out = Out(Vec::new());
    write_banner("frdm-mcxa153", &mut out);
    assert_eq!(
        String::from_utf8(out.0).unwrap(),
        format!("READY board=frdm-mcxa153 backend={BACKEND}\n")
    );
    #[cfg(feature = "floating-point")]
    assert_eq!(BACKEND, "floating-point");
}

/// A probe that returns fixed times and stack sizes in turn.
struct FakeProbe<const MICROS: bool> {
    times: Vec<u64>,
    stacks: Vec<u32>,
    calls: Vec<&'static str>,
}

impl<const MICROS: bool> Probe for FakeProbe<MICROS> {
    const TIME: TimeUnit = if MICROS {
        TimeUnit::Micros
    } else {
        TimeUnit::Cycles
    };
    fn start(&mut self) {
        self.calls.push("start");
    }
    fn stop(&mut self) -> u64 {
        self.calls.push("stop");
        self.times.remove(0)
    }
    fn stack_begin(&mut self) {
        self.calls.push("stack_begin");
    }
    fn stack_end(&mut self) -> Option<u32> {
        self.calls.push("stack_end");
        Some(self.stacks.remove(0))
    }
}

/// The expected draw checksum, frame checksum and lit count of a scenario,
/// computed outside run_command.
fn reference_mcxa(s: Scenario) -> (u32, u32, u32) {
    let mut fb = FrameBuffer::new();
    let mut h = HashTarget::new(&mut fb);
    assert!(draw_scenario(&FRDM_MCXA153, &s, &mut h));
    let draw = h.hash();
    (draw, fb.fnv(), fb.lit())
}

#[test]
fn exact_run_line_cycles() {
    let mut probe = FakeProbe::<false> {
        times: vec![100, 200, 301],
        stacks: vec![512, 2048, 1024],
        calls: Vec::new(),
    };
    let mut fb = FrameBuffer::new();
    let mut out = Out(Vec::new());
    run_command(
        b"run kind=pie n=5 radius=20 reps=3",
        &FRDM_MCXA153,
        &mut fb,
        &mut probe,
        &mut out,
    );
    let (draw, fnv, lit) = reference_mcxa(sc(Kind::Pie, 5, 20));
    assert!(lit > 0);
    assert_eq!(
        String::from_utf8(out.0).unwrap(),
        format!(
            "RUN board=frdm-mcxa153 name=pie5r20 kind=pie n=5 radius=20 reps=3 ok=1 \
             cycles=200 us=- stack=2048 draw={draw:08x} fnv={fnv:08x} lit={lit}\nEND\n"
        )
    );
    assert_eq!(
        probe.calls,
        ["stack_begin", "start", "stop", "stack_end"].repeat(3)
    );
}

#[test]
fn exact_run_line_micros() {
    let mut probe = FakeProbe::<true> {
        times: vec![45000],
        stacks: vec![0],
        calls: Vec::new(),
    };
    let mut out = Out(Vec::new());
    run_command(
        b"run kind=bar",
        &M5STACK_CORE_BASIC,
        &mut NullTarget,
        &mut probe,
        &mut out,
    );
    let mut null = NullTarget;
    let mut h = HashTarget::new(&mut null);
    assert!(draw_scenario(
        &M5STACK_CORE_BASIC,
        &sc(Kind::Bar, 6, 0),
        &mut h
    ));
    let draw = h.hash();
    assert_eq!(
        String::from_utf8(out.0).unwrap(),
        format!(
            "RUN board=m5stack-core-basic name=bar6 kind=bar n=6 radius=0 reps=1 ok=1 \
             cycles=- us=45000 stack=0 draw={draw:08x} fnv=- lit=-\nEND\n"
        )
    );
}

#[test]
fn std_on_both_profiles() {
    let check = |out: &str, board: &str, names: [&str; 3]| {
        let l = lines(out);
        assert_eq!(l.len(), 4, "{out}");
        assert_eq!(l[3], "END");
        for (line, name) in l[..3].iter().zip(names) {
            assert!(line.starts_with("RUN "), "{line}");
            assert_eq!(field(line, "board"), board);
            assert_eq!(field(line, "name"), name);
            assert_eq!(field(line, "ok"), "1", "{line}");
            assert_eq!(field(line, "reps"), "1");
            assert_eq!(field(line, "cycles"), "-");
            assert_eq!(field(line, "us"), "-");
            assert_eq!(field(line, "stack"), "-");
            assert_eq!(field(line, "draw").len(), 8);
            let keys: Vec<&str> = line
                .split(' ')
                .skip(1)
                .map(|t| t.split('=').next().unwrap())
                .collect();
            assert_eq!(
                keys,
                [
                    "board", "name", "kind", "n", "radius", "reps", "ok", "cycles", "us", "stack",
                    "draw", "fnv", "lit"
                ]
            );
        }
    };
    let out = mcxa("std");
    check(&out, "frdm-mcxa153", ["line32", "bar6", "pie5r28"]);
    for line in &lines(&out)[..3] {
        assert_eq!(field(line, "fnv").len(), 8);
        assert_ne!(field(line, "lit"), "0", "{line}");
    }
    let out = core_basic("std reps=2");
    let l = lines(&out);
    check(
        &out.replace("reps=2", "reps=1"),
        "m5stack-core-basic",
        ["line48", "bar6", "pie5r50"],
    );
    for line in &l[..3] {
        assert_eq!(field(line, "fnv"), "-");
        assert_eq!(field(line, "lit"), "-");
    }
}

#[test]
fn runs_are_deterministic_and_reps_do_not_change_the_frame() {
    let a = mcxa("std");
    let b = mcxa("std reps=3");
    assert_eq!(a, b.replace("reps=3", "reps=1"));
    let (draw, fnv, lit) = reference_mcxa(sc(Kind::Line, 32, 0));
    let line = lines(&a)[0].to_string();
    assert_eq!(field(&line, "draw"), format!("{draw:08x}"));
    assert_eq!(field(&line, "fnv"), format!("{fnv:08x}"));
    assert_eq!(field(&line, "lit"), lit.to_string());
}

#[test]
fn scenarios_at_the_limits_run() {
    // Results may be ok=0 (the library may refuse), but every command
    // prints one RUN line and END.
    for cmd in [
        "run kind=line n=1",
        "run kind=line n=256",
        "run kind=bar n=1",
        "run kind=bar n=256",
        "run kind=pie n=1 radius=1",
        "run kind=pie n=16 radius=32",
    ] {
        let out = mcxa(cmd);
        let l = lines(&out);
        assert_eq!(l.len(), 2, "{out}");
        assert!(l[0].starts_with("RUN "));
    }
}

// ---- checksums ----

#[test]
fn draw_stream_checksum_of_a_known_sequence() {
    // Bytes hashed (64):
    //   'P' 01000000 02000000 01000000
    //   'S' 03000000 04000000 05000000 06000000 01000000
    //   'C' 00000000 00000000 02000000 01000000 01000000 00000000
    //   'K' 00000000
    // FNV-1a 32 of these bytes, computed by hand (by an independent script):
    const EXPECTED: u32 = 0xbfc0_3b47;
    let mut fb = FrameBuffer::new();
    let mut h = HashTarget::new(&mut fb);
    h.draw_iter([Pixel(Point::new(1, 2), BinaryColor::On)])
        .unwrap();
    h.fill_solid(
        &Rectangle::new(Point::new(3, 4), Size::new(5, 6)),
        BinaryColor::On,
    )
    .unwrap();
    h.fill_contiguous(
        &Rectangle::new(Point::new(0, 0), Size::new(2, 1)),
        [BinaryColor::On, BinaryColor::Off],
    )
    .unwrap();
    // Before the clear the inner target has received everything.
    assert_eq!(h.inner().lit(), 1 + 30 + 1);
    h.clear(BinaryColor::Off).unwrap();
    assert_eq!(h.hash(), EXPECTED);
    assert_eq!(fb.lit(), 0);

    // Same encoding, written out, through the public hasher.
    let mut f = Fnv1a::new();
    f.byte(b'P');
    f.i32(1);
    f.i32(2);
    f.u32(1);
    f.byte(b'S');
    for v in [3, 4, 5, 6, 1] {
        f.u32(v);
    }
    f.byte(b'C');
    for v in [0, 0, 2, 1, 1, 0] {
        f.u32(v);
    }
    f.byte(b'K');
    f.u32(0);
    assert_eq!(f.value(), EXPECTED);
}

#[test]
fn draw_stream_checksum_rgb565() {
    // 'P' ffffffff 07000000 00f80000 'K' ffff0000 -> 0xdc079393
    let mut null = NullTarget;
    let mut h = HashTarget::new(&mut null);
    h.draw_iter([Pixel(Point::new(-1, 7), Rgb565::RED)])
        .unwrap();
    h.clear(Rgb565::WHITE).unwrap();
    assert_eq!(h.hash(), 0xdc07_9393);
    assert_eq!(
        h.bounding_box(),
        Rectangle::new(Point::zero(), Size::new(320, 240))
    );
    assert_eq!(Fnv1a::new().value(), 0x811c_9dc5);
}

#[test]
fn frame_buffer_fnv_and_lit() {
    let mut fb = FrameBuffer::new();
    // FNV-1a of 1024 zero bytes.
    assert_eq!(fb.fnv(), 0x1f11_6dc5);
    assert_eq!(fb.lit(), 0);
    fb.draw_iter([
        Pixel(Point::new(0, 0), BinaryColor::On),
        Pixel(Point::new(127, 63), BinaryColor::On),
    ])
    .unwrap();
    // Bytes 0 and 1023 set to 0x01 and 0x80.
    assert_eq!(fb.fnv(), 0x1552_1444);
    assert_eq!(fb.lit(), 2);
    assert_eq!(BenchTarget::fnv(&fb), Some(0x1552_1444));
    assert_eq!(BenchTarget::lit(&fb), Some(2));
    BenchTarget::prepare(&mut fb, Rectangle::zero());
    assert_eq!(fb.lit(), 0);
}
