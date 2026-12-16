//! Grammar and length of every line chart-bench prints.
//!
//! Runs every command the crate knows (list, help, single runs of each chart
//! kind with several parameters, the standard set, invalid commands, an
//! over-long line) on both board profiles and with probes of every time unit,
//! through the public `run_command` / `handle_byte` API into a capturing sink,
//! and checks each output line against the grammar documented in the crate
//! (src/lib.rs, "Protocol"):
//!
//! ```text
//! READY board=<board> backend=<BACKEND>
//! SCENARIO name=<name> kind=<k> n=<n> radius=<r>
//! RUN board=<b> name=<name> kind=<k> n=<n> radius=<r> reps=<reps> ok=<0|1>
//!     cycles=<u64|-> us=<u64|-> stack=<u32|-> draw=<8 hex> fnv=<8 hex|-> lit=<u32|->
//! INFO <text>
//! ERR <reason>
//! END
//! ```
//!
//! The documented grammar differs from the generic
//! `^(READY|RUN|LIST|ERR|END)( [a-z_]+=[^ ]+)*$`: the list lines are tagged
//! `SCENARIO`, `help` prints `INFO <text>`, and `ERR` carries a free-text
//! reason. The key=value lines (READY, SCENARIO, RUN, END) are checked against
//! the generic form as well as against their exact key lists.
//!
//! Line length: the crate states no bound on output lines (`MAX_LINE` = 80
//! bounds input lines only). The M5Stack Core Basic firmware does: its output
//! sink (hardware/m5stack-core-basic/src/main.rs, `Out`) holds one line plus
//! its LF in a 192-byte buffer and relies on no chart-bench line being longer,
//! so [`MAX_OUTPUT_LINE`] is 191. The generic default of 120 does not hold:
//! even the shortest RUN line (no probe) is 127 bytes, see the ignored
//! `lines_fit_the_default_bound_of_120`. `longest_output_line` prints the
//! longest line seen (`cargo test -- --nocapture`).

use chart_bench::*;

/// Bound on an output line, without its LF: the Core Basic firmware's
/// 192-byte line buffer, less the LF.
const MAX_OUTPUT_LINE: usize = 191;

/// The bound used when neither the crate nor the firmware states one.
const DEFAULT_OUTPUT_LINE: usize = 120;

const RUN_KEYS: [&str; 13] = [
    "board", "name", "kind", "n", "radius", "reps", "ok", "cycles", "us", "stack", "draw", "fnv",
    "lit",
];
const SCENARIO_KEYS: [&str; 4] = ["name", "kind", "n", "radius"];
const READY_KEYS: [&str; 2] = ["board", "backend"];
const BACKENDS: [&str; 6] = [
    "floating-point",
    "libm-math",
    "fixed-point",
    "cordic-math",
    "integer-math",
    "none",
];

struct Out(Vec<u8>);

impl Sink for Out {
    fn write(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
}

// ---- probes ----

/// A probe that reports the widest values the RUN line can carry (a time of
/// `u64::MAX`, a stack of `u32::MAX`), so the length bound is checked with the
/// widest possible fields.
struct WideProbe<const MICROS: bool>;

impl<const MICROS: bool> Probe for WideProbe<MICROS> {
    const TIME: TimeUnit = if MICROS {
        TimeUnit::Micros
    } else {
        TimeUnit::Cycles
    };
    fn start(&mut self) {}
    fn stop(&mut self) -> u64 {
        u64::MAX
    }
    fn stack_begin(&mut self) {}
    fn stack_end(&mut self) -> Option<u32> {
        Some(u32::MAX)
    }
}

/// A probe that measures time but not stack.
struct TimeOnlyProbe;

impl Probe for TimeOnlyProbe {
    const TIME: TimeUnit = TimeUnit::Cycles;
    fn start(&mut self) {}
    fn stop(&mut self) -> u64 {
        7
    }
    fn stack_begin(&mut self) {}
    fn stack_end(&mut self) -> Option<u32> {
        None
    }
}

/// Which probe a run used: decides what `cycles`, `us` and `stack` may be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ProbeKind {
    None,
    TimeOnly,
    Cycles,
    Micros,
}

const PROBES: [ProbeKind; 4] = [
    ProbeKind::None,
    ProbeKind::TimeOnly,
    ProbeKind::Cycles,
    ProbeKind::Micros,
];

// ---- boards ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Board {
    Mcxa,
    CoreBasic,
}

const BOARDS: [Board; 2] = [Board::Mcxa, Board::CoreBasic];

impl Board {
    fn name(self) -> &'static str {
        match self {
            Board::Mcxa => FRDM_MCXA153.board,
            Board::CoreBasic => M5STACK_CORE_BASIC.board,
        }
    }

    fn max_radius(self) -> u32 {
        match self {
            Board::Mcxa => FRDM_MCXA153.max_radius(),
            Board::CoreBasic => M5STACK_CORE_BASIC.max_radius(),
        }
    }

    fn standard(self) -> [Scenario; 3] {
        match self {
            Board::Mcxa => FRDM_MCXA153.standard,
            Board::CoreBasic => M5STACK_CORE_BASIC.standard,
        }
    }

    /// Whether the board's target keeps a frame (`fnv` and `lit` printed).
    fn keeps_frame(self) -> bool {
        self == Board::Mcxa
    }

    /// Runs one command line through `run_command`.
    fn run(self, line: &[u8], probe: ProbeKind) -> String {
        fn go<P: Probe>(board: Board, line: &[u8], probe: &mut P, out: &mut Out) {
            match board {
                Board::Mcxa => {
                    let mut fb = FrameBuffer::new();
                    run_command(line, &FRDM_MCXA153, &mut fb, probe, out);
                }
                Board::CoreBasic => {
                    run_command(line, &M5STACK_CORE_BASIC, &mut NullTarget, probe, out);
                }
            }
        }
        let mut out = Out(Vec::new());
        match probe {
            ProbeKind::None => go(self, line, &mut NoProbe, &mut out),
            ProbeKind::TimeOnly => go(self, line, &mut TimeOnlyProbe, &mut out),
            ProbeKind::Cycles => go(self, line, &mut WideProbe::<false>, &mut out),
            ProbeKind::Micros => go(self, line, &mut WideProbe::<true>, &mut out),
        }
        into_string(out.0)
    }

    /// Feeds a byte stream through `handle_byte`, as the firmware does.
    fn feed(self, bytes: &[u8]) -> String {
        let mut buf = LineBuffer::new();
        let mut out = Out(Vec::new());
        match self {
            Board::Mcxa => {
                let mut fb = FrameBuffer::new();
                for &b in bytes {
                    handle_byte(&mut buf, b, &FRDM_MCXA153, &mut fb, &mut NoProbe, &mut out);
                }
            }
            Board::CoreBasic => {
                for &b in bytes {
                    handle_byte(
                        &mut buf,
                        b,
                        &M5STACK_CORE_BASIC,
                        &mut NullTarget,
                        &mut NoProbe,
                        &mut out,
                    );
                }
            }
        }
        into_string(out.0)
    }

    fn banner(self) -> String {
        let mut out = Out(Vec::new());
        write_banner(self.name(), &mut out);
        into_string(out.0)
    }
}

fn into_string(bytes: Vec<u8>) -> String {
    // ASCII is checked line by line in `check_line`.
    String::from_utf8(bytes)
        .unwrap_or_else(|e| panic!("output is not UTF-8 (let alone ASCII): {e}"))
}

// ---- commands ----

/// What a command's output body (before END) must consist of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Expect {
    /// One SCENARIO line per standard scenario.
    List,
    /// One or more INFO lines.
    Help,
    /// One RUN line per standard scenario.
    Std,
    /// Exactly one RUN line.
    Run,
    /// Exactly one ERR line.
    Err,
}

/// Every command, valid and invalid, for a board (some limits depend on the
/// pie viewport).
fn commands(board: Board) -> Vec<(String, Expect)> {
    let r = board.max_radius();
    let mut c: Vec<(String, Expect)> = Vec::new();
    let mut add = |s: &str, e: Expect| c.push((s.to_string(), e));
    add("list", Expect::List);
    add("  list  ", Expect::List);
    add("help", Expect::Help);
    add("std", Expect::Std);
    add("std reps=2", Expect::Std);
    for cmd in [
        "run kind=line",
        "run kind=line n=1",
        "run kind=line n=2 reps=3",
        "run kind=line n=100",
        "run kind=line n=256",
        "run kind=line radius=0",
        "run kind=line n=1 reps=1000",
        "run kind=bar",
        "run kind=bar n=1",
        "run kind=bar n=6 reps=2",
        "run kind=bar n=256",
        "run kind=bar radius=0",
        "run kind=pie",
        "run kind=pie n=1",
        "run kind=pie n=1 radius=1",
        "run kind=pie n=3 radius=10",
        "run kind=pie n=16",
        "run reps=2 radius=5 n=4 kind=pie",
    ] {
        add(cmd, Expect::Run);
    }
    add(&format!("run kind=pie n=16 radius={r}"), Expect::Run);
    add(
        &format!("run kind=pie n=16 radius={r} reps=1000"),
        Expect::Run,
    );
    for cmd in [
        "bogus",
        "LIST",
        "list x",
        "help me",
        "std n=3",
        "std kind=line",
        "std reps=0",
        "std reps=1001",
        "run",
        "run n=3",
        "run kind=donut",
        "run kind=",
        "run kind=line kind=bar",
        "run kind=line n=3 n=4",
        "run kind=line n",
        "run kind=line n=x",
        "run kind=line n=",
        "run kind=line n=-1",
        "run kind=line n=99999999999",
        "run kind=line n=0",
        "run kind=line n=257",
        "run kind=bar n=257",
        "run kind=pie n=0",
        "run kind=pie n=17",
        "run kind=pie radius=0",
        "run kind=line radius=5",
        "run kind=line reps=0",
        "run kind=line reps=1001",
        "run kind=line foo=1",
        "run kind=l\u{ef}ne",
        "run kind=line\tn=3",
        "\u{1b}[A",
    ] {
        add(cmd, Expect::Err);
    }
    add(&format!("run kind=pie radius={}", r + 1), Expect::Err);
    c
}

// ---- grammar ----

fn is_dec(v: &str) -> bool {
    !v.is_empty()
        && v.bytes().all(|b| b.is_ascii_digit())
        && (v == "0" || !v.starts_with('0'))
        && v.parse::<u64>().is_ok()
}

fn dec_value(v: &str) -> Option<u64> {
    is_dec(v).then(|| v.parse().unwrap())
}

fn is_dec_or_dash(v: &str) -> bool {
    v == "-" || is_dec(v)
}

fn is_hex8(v: &str) -> bool {
    v.len() == 8 && v.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// `[a-z_]+`
fn is_key(k: &str) -> bool {
    !k.is_empty() && k.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
}

/// The generic form `^TAG( [a-z_]+=[^ ]+)*$`, hand-written: returns the
/// key/value pairs.
fn key_values<'a>(line: &'a str, tag: &str) -> Result<Vec<(&'a str, &'a str)>, String> {
    let rest = line
        .strip_prefix(tag)
        .ok_or_else(|| format!("does not start with {tag}"))?;
    if rest.is_empty() {
        return Ok(Vec::new());
    }
    let rest = rest
        .strip_prefix(' ')
        .ok_or_else(|| format!("no space after {tag}"))?;
    rest.split(' ')
        .map(|tok| {
            let (k, v) = tok
                .split_once('=')
                .ok_or_else(|| format!("token {tok:?} is not key=value"))?;
            if !is_key(k) {
                return Err(format!("bad key {k:?}"));
            }
            // `[^ ]+`; also no second `=` so the value is unambiguous.
            if v.is_empty() || v.contains(' ') || v.contains('=') {
                return Err(format!("bad value {v:?} of {k}"));
            }
            Ok((k, v))
        })
        .collect()
}

/// Checks the keys: exactly `expected`, in that order, none repeated.
fn check_keys(kv: &[(&str, &str)], expected: &[&str]) -> Result<(), String> {
    let keys: Vec<&str> = kv.iter().map(|(k, _)| *k).collect();
    for (i, k) in keys.iter().enumerate() {
        if keys[..i].contains(k) {
            return Err(format!("key {k} repeated"));
        }
    }
    if keys != expected {
        return Err(format!("keys {keys:?}, expected {expected:?}"));
    }
    Ok(())
}

/// Checks `name=`, `kind=`, `n=`, `radius=` against each other.
fn check_scenario_fields(name: &str, kind: &str, n: &str, radius: &str) -> Result<(), String> {
    if !matches!(kind, "line" | "bar" | "pie") {
        return Err(format!("kind {kind:?}"));
    }
    let n_v = dec_value(n).ok_or_else(|| format!("n {n:?}"))?;
    let r_v = dec_value(radius).ok_or_else(|| format!("radius {radius:?}"))?;
    let max_n = if kind == "pie" {
        MAX_SLICES
    } else {
        MAX_SERIES
    };
    if n_v < 1 || n_v > u64::from(max_n) {
        return Err(format!("n {n_v} out of 1..={max_n}"));
    }
    let expected_name = if kind == "pie" {
        if r_v == 0 {
            return Err("pie radius 0".into());
        }
        format!("pie{n}r{radius}")
    } else {
        if r_v != 0 {
            return Err(format!("{kind} radius {r_v}"));
        }
        format!("{kind}{n}")
    };
    if name != expected_name {
        return Err(format!("name {name:?}, expected {expected_name:?}"));
    }
    Ok(())
}

/// Checks one line (without LF) printed on `board` with `probe`.
fn check_line(line: &str, board: Board, probe: ProbeKind) -> Result<(), String> {
    if let Some(b) = line.bytes().find(|b| !(0x20..=0x7e).contains(b)) {
        return Err(format!("byte {b:#04x} is not printable ASCII"));
    }
    if line.len() > MAX_OUTPUT_LINE {
        return Err(format!("{} bytes > {MAX_OUTPUT_LINE}", line.len()));
    }
    if line.is_empty() || line.starts_with(' ') || line.ends_with(' ') || line.contains("  ") {
        return Err("empty, or stray spaces".into());
    }
    let tag = line.split(' ').next().unwrap();
    match tag {
        "END" => {
            if line != "END" {
                return Err("END with arguments".into());
            }
        }
        "READY" => {
            let kv = key_values(line, tag)?;
            check_keys(&kv, &READY_KEYS)?;
            if kv[0].1 != board.name() {
                return Err(format!("board {}", kv[0].1));
            }
            if kv[1].1 != BACKEND || !BACKENDS.contains(&kv[1].1) {
                return Err(format!("backend {}", kv[1].1));
            }
        }
        "SCENARIO" => {
            let kv = key_values(line, tag)?;
            check_keys(&kv, &SCENARIO_KEYS)?;
            check_scenario_fields(kv[0].1, kv[1].1, kv[2].1, kv[3].1)?;
        }
        "RUN" => {
            let kv = key_values(line, tag)?;
            check_keys(&kv, &RUN_KEYS)?;
            let f = |k: &str| kv.iter().find(|(key, _)| *key == k).unwrap().1;
            if f("board") != board.name() {
                return Err(format!("board {}", f("board")));
            }
            check_scenario_fields(f("name"), f("kind"), f("n"), f("radius"))?;
            match dec_value(f("reps")) {
                Some(r) if (1..=u64::from(MAX_REPS)).contains(&r) => {}
                _ => return Err(format!("reps {}", f("reps"))),
            }
            if !matches!(f("ok"), "0" | "1") {
                return Err(format!("ok {}", f("ok")));
            }
            for k in ["cycles", "us", "stack", "lit"] {
                if !is_dec_or_dash(f(k)) {
                    return Err(format!("{k} {}", f(k)));
                }
            }
            let (cycles, us) = (f("cycles") != "-", f("us") != "-");
            let want = match probe {
                ProbeKind::None => (false, false),
                ProbeKind::TimeOnly | ProbeKind::Cycles => (true, false),
                ProbeKind::Micros => (false, true),
            };
            if (cycles, us) != want {
                return Err(format!("cycles/us do not match the {probe:?} probe"));
            }
            let stack = matches!(probe, ProbeKind::Cycles | ProbeKind::Micros);
            if (f("stack") != "-") != stack {
                return Err(format!("stack {} with the {probe:?} probe", f("stack")));
            }
            if f("stack") != "-" && f("stack").parse::<u64>().unwrap() > u64::from(u32::MAX) {
                return Err("stack beyond u32".into());
            }
            if !is_hex8(f("draw")) {
                return Err(format!(
                    "draw {:?} is not 8 lowercase hex digits",
                    f("draw")
                ));
            }
            if board.keeps_frame() {
                if !is_hex8(f("fnv")) {
                    return Err(format!("fnv {:?} is not 8 lowercase hex digits", f("fnv")));
                }
                match dec_value(f("lit")) {
                    Some(l) if l <= (FB_WIDTH * FB_HEIGHT) as u64 => {}
                    _ => return Err(format!("lit {}", f("lit"))),
                }
            } else if f("fnv") != "-" || f("lit") != "-" {
                return Err("fnv/lit on a board without a frame".into());
            }
        }
        "ERR" => {
            // `ERR <reason>`: lowercase words separated by single spaces.
            let reason = line.get(4..).unwrap_or("");
            if reason.is_empty()
                || !reason
                    .split(' ')
                    .all(|w| !w.is_empty() && w.bytes().all(|b| b.is_ascii_lowercase()))
            {
                return Err(format!("reason {reason:?}"));
            }
        }
        "INFO" => {
            if line.len() <= 5 {
                return Err("INFO without text".into());
            }
        }
        _ => return Err(format!("unknown tag {tag:?}")),
    }
    Ok(())
}

/// Splits an output into lines; it must be LF-terminated and contain no CR.
fn split_lines(out: &str) -> Vec<&str> {
    assert!(out.ends_with('\n'), "output must end with LF: {out:?}");
    assert!(!out.contains('\r'), "output must not contain CR: {out:?}");
    out[..out.len() - 1].split('\n').collect()
}

fn tag(line: &str) -> &str {
    line.split(' ').next().unwrap()
}

/// Checks a command's whole output: every line, exactly one END at the end,
/// and the body expected for the command.
fn check_output(out: &str, board: Board, probe: ProbeKind, cmd: &str, expect: Expect) {
    let ctx = format!("{board:?} {probe:?} {cmd:?}");
    let lines = split_lines(out);
    for line in &lines {
        if let Err(e) = check_line(line, board, probe) {
            panic!("{ctx}: {e}: {line:?}");
        }
    }
    assert_eq!(lines.last(), Some(&"END"), "{ctx}: {out}");
    assert_eq!(
        lines.iter().filter(|l| **l == "END").count(),
        1,
        "{ctx}: {out}"
    );
    let body = &lines[..lines.len() - 1];
    let tags: Vec<&str> = body.iter().map(|l| tag(l)).collect();
    match expect {
        Expect::List | Expect::Std => {
            let (t, k) = if expect == Expect::List {
                ("SCENARIO", "name=")
            } else {
                ("RUN", " name=")
            };
            assert_eq!(tags, [t; 3], "{ctx}: {out}");
            for (line, s) in body.iter().zip(board.standard()) {
                let mut name = format!("{}{}", s.kind.as_str(), s.n);
                if s.kind == Kind::Pie {
                    name += &format!("r{}", s.radius);
                }
                assert!(line.contains(&format!("{k}{name} ")), "{ctx}: {line}");
            }
        }
        Expect::Help => {
            assert!(!tags.is_empty(), "{ctx}");
            assert!(tags.iter().all(|t| *t == "INFO"), "{ctx}: {out}");
        }
        Expect::Run => assert_eq!(tags, ["RUN"], "{ctx}: {out}"),
        Expect::Err => assert_eq!(tags, ["ERR"], "{ctx}: {out}"),
    }
}

/// Every line printed by every command on every board with every probe, and
/// the banners: (context, line).
fn every_line() -> Vec<(String, String)> {
    let mut all = Vec::new();
    for board in BOARDS {
        for l in split_lines(&board.banner()) {
            all.push((format!("{board:?} banner"), l.to_string()));
        }
        for probe in PROBES {
            for (cmd, _) in commands(board) {
                let out = board.run(cmd.as_bytes(), probe);
                for l in split_lines(&out) {
                    all.push((format!("{board:?} {probe:?} {cmd:?}"), l.to_string()));
                }
            }
        }
    }
    all
}

// ---- tests ----

#[test]
fn every_command_output_follows_the_grammar_and_ends_in_one_end() {
    for board in BOARDS {
        for probe in PROBES {
            for (cmd, expect) in commands(board) {
                let out = board.run(cmd.as_bytes(), probe);
                check_output(&out, board, probe, &cmd, expect);
            }
        }
    }
}

#[test]
fn banner_follows_the_grammar() {
    for board in BOARDS {
        let out = board.banner();
        let lines = split_lines(&out);
        assert_eq!(lines.len(), 1, "{out}");
        assert_eq!(tag(lines[0]), "READY");
        check_line(lines[0], board, ProbeKind::None).unwrap();
    }
}

#[test]
fn empty_commands_print_nothing() {
    for board in BOARDS {
        for cmd in ["", " ", "    "] {
            assert_eq!(board.run(cmd.as_bytes(), ProbeKind::None), "", "{cmd:?}");
        }
    }
}

#[test]
fn byte_stream_gives_one_end_per_command() {
    // All commands in one stream, as the host script sends them: LF or CRLF
    // endings, empty lines in between, and one line longer than MAX_LINE.
    for board in BOARDS {
        let cmds = commands(board);
        let mut stream = Vec::new();
        let mut expected = Vec::new();
        for (i, (cmd, expect)) in cmds.iter().enumerate() {
            stream.extend_from_slice(cmd.as_bytes());
            stream.extend_from_slice(if i % 2 == 0 { b"\n" } else { b"\r\n" });
            if i % 5 == 0 {
                stream.extend_from_slice(b"\r\n  \n");
            }
            expected.push((cmd.clone(), *expect));
        }
        stream.extend_from_slice(&[b'x'; MAX_LINE + 1]);
        stream.push(b'\n');
        expected.push(("x".repeat(MAX_LINE + 1), Expect::Err));

        let out = board.feed(&stream);
        let lines = split_lines(&out);
        let mut blocks: Vec<Vec<&str>> = vec![Vec::new()];
        for l in lines {
            blocks.last_mut().unwrap().push(l);
            if l == "END" {
                blocks.push(Vec::new());
            }
        }
        assert_eq!(blocks.pop(), Some(Vec::new()), "output ends after END");
        assert_eq!(blocks.len(), expected.len(), "one END per command");
        for (block, (cmd, expect)) in blocks.iter().zip(&expected) {
            let mut text = block.join("\n");
            text.push('\n');
            check_output(&text, board, ProbeKind::None, cmd, *expect);
        }
        assert_eq!(
            blocks.last().unwrap(),
            &["ERR line too long", "END"],
            "over-long line"
        );
    }
}

#[test]
fn grammar_checker_rejects_bad_lines() {
    // The checker itself: lines it must refuse.
    let mcxa = |l: &str| check_line(l, Board::Mcxa, ProbeKind::None);
    let good = "RUN board=frdm-mcxa153 name=pie5r28 kind=pie n=5 radius=28 reps=1 ok=1 \
                cycles=- us=- stack=- draw=0123abcd fnv=89abcdef lit=42";
    mcxa(good).unwrap();
    for bad in [
        good.replace("draw=0123abcd", "draw=0123ABCD"),
        good.replace("draw=0123abcd", "draw=123abcd"),
        good.replace("fnv=89abcdef", "fnv=-"),
        good.replace(" lit=42", " lit=42 lit=42"),
        good.replace("kind=pie n=5", "n=5 kind=pie"),
        good.replace("name=pie5r28", "name=pie5r27"),
        good.replace("reps=1 ", "reps=01 "),
        good.replace("reps=1 ", "reps=1001 "),
        good.replace("cycles=-", "cycles=5"),
        good.replace("ok=1", "ok=2"),
        good.replace(' ', "  "),
        format!("{good} "),
        format!("{good}\r"),
        "RUN".to_string(),
        "LIST name=line32".to_string(),
        "END x".to_string(),
        "ERR Bad".to_string(),
        "ERR".to_string(),
        "SCENARIO name=line32 kind=line n=32".to_string(),
        "READY board=m5stack-core-basic backend=floating-point".to_string(),
        "x".repeat(MAX_OUTPUT_LINE + 1),
    ] {
        assert!(mcxa(&bad).is_err(), "accepted {bad:?}");
    }
    let cb = "RUN board=m5stack-core-basic name=bar6 kind=bar n=6 radius=0 reps=1 ok=1 \
              cycles=- us=- stack=- draw=0123abcd fnv=- lit=-";
    check_line(cb, Board::CoreBasic, ProbeKind::None).unwrap();
    assert!(check_line(cb, Board::Mcxa, ProbeKind::None).is_err());
}

#[test]
fn longest_output_line() {
    let all = every_line();
    let (ctx, longest) = all.iter().max_by_key(|(_, l)| l.len()).unwrap();
    // Shown with `cargo test -- --nocapture`.
    println!(
        "longest output line: {} bytes (bound {MAX_OUTPUT_LINE}), from {ctx}:\n{longest}",
        longest.len()
    );
    for (ctx, l) in &all {
        assert!(l.len() <= MAX_OUTPUT_LINE, "{ctx}: {} bytes: {l}", l.len());
    }
}

// Fails: every RUN line is longer than 120 bytes (127 for the shortest, with
// no probe), and neither the crate nor the firmware asks for 120; the bound
// the firmware does state (191) is checked by every test above. Kept to show
// the gap if a shorter line format is ever wanted.
#[test]
#[ignore = "RUN lines are 127 bytes and more; the stated bound is 191"]
fn lines_fit_the_default_bound_of_120() {
    for (ctx, l) in every_line() {
        assert!(
            l.len() <= DEFAULT_OUTPUT_LINE,
            "{ctx}: {} bytes: {l}",
            l.len()
        );
    }
}
