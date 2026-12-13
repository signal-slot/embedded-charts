//! Host tests of the firmware input loop: bytes fed one at a time through
//! [`handle_byte`], as the boards do with their RTT down channel or UART.
//!
//! tests/protocol.rs covers the parser, the line buffer on its own and the
//! exact RUN lines; this file covers what happens to a byte stream: lines
//! split across feeds, line endings, blank and padded lines, overlong lines
//! and the recovery after them, errors, and the one `END` per command.

use chart_bench::*;

/// Collects the output into a `String`.
#[derive(Default)]
struct StringSink(String);

impl Sink for StringSink {
    fn write(&mut self, bytes: &[u8]) {
        self.0
            .push_str(core::str::from_utf8(bytes).expect("output is ASCII"));
    }
}

/// A deterministic probe: every timed draw takes `time` units and uses
/// `stack` bytes; counts its calls so tests can see that draws happened.
struct TestProbe<const MICROS: bool> {
    time: u64,
    stack: u32,
    started: u32,
    stopped: u32,
}

impl<const MICROS: bool> TestProbe<MICROS> {
    fn new(time: u64, stack: u32) -> Self {
        Self {
            time,
            stack,
            started: 0,
            stopped: 0,
        }
    }
}

impl<const MICROS: bool> Probe for TestProbe<MICROS> {
    const TIME: TimeUnit = if MICROS {
        TimeUnit::Micros
    } else {
        TimeUnit::Cycles
    };
    fn start(&mut self) {
        self.started += 1;
    }
    fn stop(&mut self) -> u64 {
        self.stopped += 1;
        self.time
    }
    fn stack_begin(&mut self) {}
    fn stack_end(&mut self) -> Option<u32> {
        Some(self.stack)
    }
}

/// One FRDM-MCXA153 firmware session: line buffer, frame buffer, probe and
/// output that persist across feeds, like the board's main loop.
struct Mcxa {
    buf: LineBuffer,
    fb: FrameBuffer,
    probe: TestProbe<false>,
    out: StringSink,
}

impl Mcxa {
    fn new() -> Self {
        Self {
            buf: LineBuffer::new(),
            fb: FrameBuffer::new(),
            probe: TestProbe::new(1234, 512),
            out: StringSink::default(),
        }
    }

    /// Feeds `bytes` one at a time.
    fn feed(&mut self, bytes: &[u8]) {
        for &b in bytes {
            handle_byte(
                &mut self.buf,
                b,
                &FRDM_MCXA153,
                &mut self.fb,
                &mut self.probe,
                &mut self.out,
            );
        }
    }

    /// Output written so far; clears it.
    fn take(&mut self) -> String {
        core::mem::take(&mut self.out.0)
    }
}

/// One M5Stack Core Basic session (the panel replaced by a `NullTarget`).
struct CoreBasic {
    buf: LineBuffer,
    probe: TestProbe<true>,
    out: StringSink,
}

impl CoreBasic {
    fn new() -> Self {
        Self {
            buf: LineBuffer::new(),
            probe: TestProbe::new(45_000, 2048),
            out: StringSink::default(),
        }
    }

    fn feed(&mut self, bytes: &[u8]) {
        for &b in bytes {
            handle_byte(
                &mut self.buf,
                b,
                &M5STACK_CORE_BASIC,
                &mut NullTarget,
                &mut self.probe,
                &mut self.out,
            );
        }
    }

    fn take(&mut self) -> String {
        core::mem::take(&mut self.out.0)
    }
}

/// The answer to one command given straight to `run_command` on a fresh
/// FRDM-MCXA153 session: what the input loop must reproduce.
fn mcxa_direct(line: &str) -> String {
    let mut fb = FrameBuffer::new();
    let mut out = StringSink::default();
    run_command(
        line.as_bytes(),
        &FRDM_MCXA153,
        &mut fb,
        &mut TestProbe::<false>::new(1234, 512),
        &mut out,
    );
    out.0
}

fn lines(s: &str) -> Vec<&str> {
    assert!(s.is_empty() || s.ends_with('\n'), "unterminated: {s:?}");
    s.lines().collect()
}

fn ends(s: &str) -> usize {
    lines(s).iter().filter(|l| **l == "END").count()
}

const TOO_LONG: &str = "ERR line too long\nEND\n";

// ---- lines split across feeds ----

#[test]
fn a_command_split_at_every_byte_gives_the_same_answer() {
    for cmd in ["list", "help", "std", "run kind=pie n=3 radius=9 reps=2"] {
        let expected = mcxa_direct(cmd);
        let mut line = cmd.as_bytes().to_vec();
        line.push(b'\n');
        // Two feeds, split at every position (including empty first/last).
        for split in 0..=line.len() {
            let mut s = Mcxa::new();
            s.feed(&line[..split]);
            if split < line.len() {
                assert_eq!(s.take(), "", "{cmd:?} split at {split}: early output");
            }
            s.feed(&line[split..]);
            assert_eq!(s.take(), expected, "{cmd:?} split at {split}");
        }
        // One feed per byte; nothing is written before the LF.
        let mut s = Mcxa::new();
        for (i, b) in line.iter().enumerate() {
            s.feed(&[*b]);
            if i + 1 < line.len() {
                assert_eq!(s.out.0, "", "{cmd:?}: output before LF");
            }
        }
        assert_eq!(s.take(), expected, "{cmd:?} byte by byte");
    }
}

#[test]
fn split_lines_on_the_core_basic() {
    let mut s = CoreBasic::new();
    s.feed(b"li");
    s.feed(b"s");
    assert_eq!(s.take(), "");
    s.feed(b"t\nru");
    assert_eq!(
        lines(&s.take()),
        [
            "SCENARIO name=line48 kind=line n=48 radius=0",
            "SCENARIO name=bar6 kind=bar n=6 radius=0",
            "SCENARIO name=pie5r50 kind=pie n=5 radius=50",
            "END",
        ]
    );
    s.feed(b"n kind=b");
    s.feed(b"ar\r");
    assert_eq!(s.take(), "");
    s.feed(b"\n");
    let out = s.take();
    let l = lines(&out);
    assert_eq!(l.len(), 2, "{out}");
    assert!(
        l[0].starts_with("RUN board=m5stack-core-basic name=bar6 kind=bar n=6 radius=0 reps=1 ok=1 cycles=- us=45000 stack=2048 draw="),
        "{out}"
    );
    assert!(l[0].ends_with(" fnv=- lit=-"), "{out}");
    assert_eq!(l[1], "END");
}

#[test]
fn several_commands_in_one_feed() {
    let mut s = Mcxa::new();
    s.feed(b"help\nlist\nrun kind=line n=4\n");
    let expected = mcxa_direct("help") + &mcxa_direct("list") + &mcxa_direct("run kind=line n=4");
    assert_eq!(s.take(), expected);
    assert_eq!(s.probe.started, 1);
}

// ---- line endings ----

#[test]
fn lf_and_crlf_endings_give_the_same_answer() {
    let expected = mcxa_direct("list");
    for input in [&b"list\n"[..], b"list\r\n"] {
        let mut s = Mcxa::new();
        s.feed(input);
        assert_eq!(s.take(), expected, "{input:?}");
    }
    // Mixed endings in one stream.
    let mut s = Mcxa::new();
    s.feed(b"list\r\nhelp\nlist\r\n");
    assert_eq!(
        s.take(),
        mcxa_direct("list") + &mcxa_direct("help") + &mcxa_direct("list")
    );
}

#[test]
fn cr_alone_does_not_end_a_line() {
    // The protocol: LF ends a line, CR is dropped wherever it is. A CR-only
    // line ending (what many serial terminals send for Enter) therefore runs
    // nothing until an LF arrives; the CR-separated words are then one line.
    let mut s = Mcxa::new();
    s.feed(b"list\r");
    assert_eq!(s.take(), "");
    s.feed(b"\r\r");
    assert_eq!(s.take(), "");
    s.feed(b"\n");
    assert_eq!(s.take(), mcxa_direct("list"));

    s.feed(b"list\rhelp\r\n");
    assert_eq!(s.take(), mcxa_direct("listhelp"));
    assert_eq!(mcxa_direct("listhelp"), "ERR unknown command\nEND\n");
}

#[test]
fn cr_inside_a_line_is_dropped() {
    let mut s = Mcxa::new();
    s.feed(b"\rl\ri\rs\rt\r\n");
    assert_eq!(s.take(), mcxa_direct("list"));
    s.feed(b"run kind=pie\r n=\r2\r\n");
    assert_eq!(s.take(), mcxa_direct("run kind=pie n=2"));
}

#[test]
fn cr_does_not_count_towards_the_line_length() {
    // MAX_LINE characters with a CR after each one still fit.
    let mut input = Vec::new();
    input.extend_from_slice(b"list");
    for _ in 4..MAX_LINE {
        input.extend_from_slice(b"\r ");
    }
    input.extend_from_slice(b"\r\n");
    let mut s = Mcxa::new();
    s.feed(&input);
    assert_eq!(s.take(), mcxa_direct("list"));
}

// ---- empty lines and spaces ----

#[test]
fn empty_and_blank_lines_write_nothing() {
    let mut s = Mcxa::new();
    s.feed(b"\n\r\n\n   \n \t\n");
    // A tab is not a separator: that line is an unknown command.
    assert_eq!(s.take(), "ERR unknown command\nEND\n");
    s.feed(b"\n\n\r\n     \r\n");
    assert_eq!(s.take(), "");
    // A line of MAX_LINE spaces is still blank.
    let mut blank = vec![b' '; MAX_LINE];
    blank.push(b'\n');
    s.feed(&blank);
    assert_eq!(s.take(), "");
    assert_eq!(s.probe.started, 0);
    // The session still works.
    s.feed(b"list\n");
    assert_eq!(s.take(), mcxa_direct("list"));
}

#[test]
fn leading_and_trailing_spaces_are_ignored() {
    for (padded, plain) in [
        ("   list", "list"),
        ("list   ", "list"),
        ("  help  ", "help"),
        ("  std reps=2 ", "std reps=2"),
        (" run  kind=bar   n=3  ", "run kind=bar n=3"),
    ] {
        for ending in ["\n", "\r\n"] {
            let mut s = Mcxa::new();
            s.feed(format!("{padded}{ending}").as_bytes());
            assert_eq!(s.take(), mcxa_direct(plain), "{padded:?}{ending:?}");
        }
    }
}

// ---- overlong lines ----

#[test]
fn line_of_exactly_max_line_bytes_is_accepted() {
    // `list` padded with spaces to exactly MAX_LINE bytes.
    let mut line = format!("{:<width$}", "list", width = MAX_LINE).into_bytes();
    assert_eq!(line.len(), MAX_LINE);
    line.push(b'\n');
    let mut s = Mcxa::new();
    s.feed(&line);
    assert_eq!(s.take(), mcxa_direct("list"));
}

#[test]
fn overlong_line_gives_err_end_then_the_next_command_works() {
    for extra in [1, 2, 50, 1000] {
        for ending in [&b"\n"[..], b"\r\n"] {
            // A line that starts as a valid command and runs past the buffer.
            let mut long = format!("{:<width$}", "list", width = MAX_LINE + extra).into_bytes();
            long.extend_from_slice(ending);
            let mut s = Mcxa::new();
            s.feed(&long);
            assert_eq!(s.take(), TOO_LONG, "extra {extra}");
            assert_eq!(s.probe.started, 0, "nothing ran");
            s.feed(b"run kind=line n=4\n");
            assert_eq!(s.take(), mcxa_direct("run kind=line n=4"), "extra {extra}");
        }
    }
}

#[test]
fn overlong_line_split_across_feeds_answers_once_at_the_lf() {
    let mut s = Mcxa::new();
    for _ in 0..10 {
        s.feed(&[b'x'; 33]);
        assert_eq!(s.take(), "", "no answer before the LF");
    }
    s.feed(b"\r");
    assert_eq!(s.take(), "");
    s.feed(b"\n");
    assert_eq!(s.take(), TOO_LONG);
    // The rejected bytes do not leak into the next line.
    s.feed(b"help\n");
    assert_eq!(s.take(), mcxa_direct("help"));
}

#[test]
fn consecutive_overlong_lines_each_get_one_answer() {
    let mut long = vec![b'y'; MAX_LINE + 1];
    long.push(b'\n');
    let mut s = Mcxa::new();
    s.feed(&long);
    s.feed(&long);
    s.feed(b"\n"); // an empty line between does not answer
    s.feed(&long);
    assert_eq!(s.take(), TOO_LONG.repeat(3));
    s.feed(b"list\n");
    assert_eq!(s.take(), mcxa_direct("list"));
}

#[test]
fn overlong_line_on_the_core_basic() {
    let mut s = CoreBasic::new();
    let mut long = vec![b' '; MAX_LINE];
    long.extend_from_slice(b"list\r\nlist\r\n");
    s.feed(&long);
    let out = s.take();
    assert!(out.starts_with(TOO_LONG), "{out}");
    assert_eq!(lines(&out).len(), 2 + 4, "{out}");
    assert_eq!(ends(&out), 2);
}

// ---- errors ----

#[test]
fn unknown_commands_and_bad_parameters_give_err_and_end() {
    for (cmd, reason) in [
        ("bogus", "unknown command"),
        ("List", "unknown command"),
        ("run kind=line n=0", "n out of range"),
        ("run kind=pie radius=99", "radius out of range"),
        ("run kind=sun", "unknown kind"),
        ("run n=4", "missing kind"),
        ("run kind=line n=4x", "bad number"),
        ("run kind=bar width=3", "unknown parameter"),
        ("std 3", "bad parameter"),
        ("list all", "unexpected argument"),
    ] {
        let mut s = Mcxa::new();
        s.feed(format!(" {cmd} \r\n").as_bytes());
        assert_eq!(s.take(), format!("ERR {reason}\nEND\n"), "{cmd:?}");
        assert_eq!(s.probe.started, 0, "{cmd:?} must not draw");
        // The session goes on.
        s.feed(b"list\n");
        assert_eq!(s.take(), mcxa_direct("list"), "after {cmd:?}");
    }
}

#[test]
fn errors_in_a_stream_do_not_disturb_the_commands_around_them() {
    let mut s = Mcxa::new();
    s.feed(b"list\nbogus\nrun kind=pie n=99\nhelp\n");
    assert_eq!(
        s.take(),
        mcxa_direct("list")
            + "ERR unknown command\nEND\n"
            + "ERR n out of range\nEND\n"
            + &mcxa_direct("help")
    );
}

// ---- exactly one END per command ----

#[test]
fn a_stream_has_exactly_one_end_per_non_empty_command() {
    let mut too_long = String::from("x").repeat(MAX_LINE + 5);
    too_long.push('\n');
    // (input line, counts as a command)
    let script: Vec<(String, bool)> = [
        ("list\n", true),
        ("\n", false),
        ("help\r\n", true),
        ("   \n", false),
        ("std\n", true),
        ("run kind=bar n=2 reps=3\n", true),
        ("nope\n", true),
        ("run kind=pie radius=0\n", true),
        ("\r\n", false),
        (too_long.as_str(), true),
        ("std reps=2\r\n", true),
    ]
    .iter()
    .map(|(l, c)| (l.to_string(), *c))
    .collect();

    let mut mcxa = Mcxa::new();
    let mut core = CoreBasic::new();
    for (line, is_command) in &script {
        mcxa.feed(line.as_bytes());
        core.feed(line.as_bytes());
        for out in [mcxa.take(), core.take()] {
            if *is_command {
                let l = lines(&out);
                assert_eq!(ends(&out), 1, "{line:?}: {out}");
                assert_eq!(l.last(), Some(&"END"), "{line:?}: {out}");
            } else {
                assert_eq!(out, "", "{line:?}");
            }
        }
    }
}

// ---- list ----

#[test]
fn list_names_every_standard_scenario() {
    fn expected<C>(profile: &Profile<C>) -> Vec<String> {
        profile
            .standard
            .iter()
            .map(|s| {
                let mut name = StringSink::default();
                s.write_name(&mut name);
                format!(
                    "SCENARIO name={} kind={} n={} radius={}",
                    name.0,
                    s.kind.as_str(),
                    s.n,
                    s.radius
                )
            })
            .chain(["END".to_string()])
            .collect()
    }

    let mut s = Mcxa::new();
    s.feed(b"list\n");
    let out = s.take();
    assert_eq!(lines(&out), expected(&FRDM_MCXA153));
    for name in ["line32", "bar6", "pie5r28"] {
        assert!(out.contains(&format!("name={name} ")), "{name}: {out}");
    }

    let mut s = CoreBasic::new();
    s.feed(b"list\r\n");
    let out = s.take();
    assert_eq!(lines(&out), expected(&M5STACK_CORE_BASIC));
    for name in ["line48", "bar6", "pie5r50"] {
        assert!(out.contains(&format!("name={name} ")), "{name}: {out}");
    }

    // Every kind is in the standard set of both boards.
    for kind in [Kind::Line, Kind::Bar, Kind::Pie] {
        assert!(FRDM_MCXA153.standard.iter().any(|s| s.kind == kind));
        assert!(M5STACK_CORE_BASIC.standard.iter().any(|s| s.kind == kind));
    }
}

// ---- std twice ----

#[test]
fn std_twice_gives_identical_output_with_a_deterministic_probe() {
    let mut s = Mcxa::new();
    s.feed(b"std reps=3\n");
    let first = s.take();
    // Something else in between leaves the frame buffer dirty.
    s.feed(b"run kind=pie n=16 radius=32\n");
    s.take();
    s.feed(b"std reps=3\r\n");
    let second = s.take();
    assert_eq!(first, second);
    assert_eq!(s.probe.started, 3 * 3 + 1 + 3 * 3);
    assert_eq!(s.probe.started, s.probe.stopped);

    let l = lines(&first);
    assert_eq!(l.len(), 4, "{first}");
    for (line, name) in l.iter().zip(["line32", "bar6", "pie5r28"]) {
        assert!(
            line.starts_with(&format!("RUN board=frdm-mcxa153 name={name} ")),
            "{line}"
        );
        assert!(
            line.contains(" reps=3 ok=1 cycles=1234 us=- stack=512 draw="),
            "{line}"
        );
    }
    assert_eq!(l[3], "END");

    // A fresh session gives the same lines too.
    let mut fresh = Mcxa::new();
    fresh.feed(b"std reps=3\n");
    assert_eq!(fresh.take(), first);

    // And the Core Basic, with its microsecond probe.
    let mut c = CoreBasic::new();
    c.feed(b"std\n");
    let a = c.take();
    c.feed(b"std\n");
    let b = c.take();
    assert_eq!(a, b);
    assert_eq!(lines(&a).len(), 4, "{a}");
    for line in &lines(&a)[..3] {
        assert!(
            line.contains(" reps=1 ok=1 cycles=- us=45000 stack=2048 draw="),
            "{line}"
        );
    }
}
