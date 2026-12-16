//! Host tests of the firmware's input loop: bytes arriving one at a time
//! through `handle_byte`, in whatever pieces the link delivers them.
//!
//! `tests/protocol.rs` covers parsing, the `RUN` line and the checksums by
//! calling `parse` and `run_command` on whole lines; these tests cover what
//! happens between the wire and `run_command`: line endings, split input,
//! blank and padded lines, overlong lines and the `END` framing.

use chart_bench::*;

/// Collects the output as text.
struct Text(String);

impl Sink for Text {
    fn write(&mut self, bytes: &[u8]) {
        self.0
            .push_str(core::str::from_utf8(bytes).expect("output is ASCII"));
    }
}

/// A probe that measures nothing but answers the same every time: 1234
/// cycles per draw and 256 bytes of stack. It also counts its calls.
#[derive(Default)]
struct FixedProbe {
    draws: u32,
}

impl Probe for FixedProbe {
    const TIME: TimeUnit = TimeUnit::Cycles;
    fn start(&mut self) {}
    fn stop(&mut self) -> u64 {
        self.draws += 1;
        1234
    }
    fn stack_begin(&mut self) {}
    fn stack_end(&mut self) -> Option<u32> {
        Some(256)
    }
}

/// A board as the firmware sets it up: one line buffer, one frame buffer and
/// one probe that live across commands. The FRDM-MCXA153 profile.
struct Board {
    buf: LineBuffer,
    fb: FrameBuffer,
    probe: FixedProbe,
}

impl Board {
    fn new() -> Self {
        Self {
            buf: LineBuffer::new(),
            fb: FrameBuffer::new(),
            probe: FixedProbe::default(),
        }
    }

    /// One read from the link: feeds every byte and returns what the
    /// firmware wrote meanwhile.
    fn feed(&mut self, bytes: &[u8]) -> String {
        let mut out = Text(String::new());
        for &b in bytes {
            handle_byte(
                &mut self.buf,
                b,
                &FRDM_MCXA153,
                &mut self.fb,
                &mut self.probe,
                &mut out,
            );
        }
        out.0
    }
}

/// The output of a fresh board fed `input` in one piece.
fn session(input: &[u8]) -> String {
    Board::new().feed(input)
}

/// What `run_command` writes for one whole line, on a fresh board.
fn direct(line: &[u8]) -> String {
    let mut out = Text(String::new());
    run_command(
        line,
        &FRDM_MCXA153,
        &mut FrameBuffer::new(),
        &mut FixedProbe::default(),
        &mut out,
    );
    out.0
}

fn count_end(out: &str) -> usize {
    out.lines().filter(|l| *l == "END").count()
}

const LIST: &str = "SCENARIO name=line32 kind=line n=32 radius=0\n\
                    SCENARIO name=bar6 kind=bar n=6 radius=0\n\
                    SCENARIO name=pie5r28 kind=pie n=5 radius=28\n\
                    END\n";

// ---- split input ----

#[test]
fn nothing_is_written_before_the_line_feed() {
    let mut board = Board::new();
    for &b in b"list" {
        assert_eq!(board.feed(&[b]), "", "after {:?}", b as char);
    }
    assert_eq!(board.feed(b"\n"), LIST);
    // The buffer is empty again: a second LF is an empty line.
    assert_eq!(board.feed(b"\n"), "");
}

#[test]
fn a_command_split_at_any_point_gives_the_same_output() {
    let input = b"run kind=pie n=3 radius=10 reps=2\r\n";
    let whole = session(input);
    assert_eq!(whole, direct(b"run kind=pie n=3 radius=10 reps=2"));
    assert!(whole.starts_with("RUN board=frdm-mcxa153 name=pie3r10 "));
    for cut in 0..=input.len() {
        let mut board = Board::new();
        let first = board.feed(&input[..cut]);
        let second = board.feed(&input[cut..]);
        if cut < input.len() {
            assert_eq!(first, "", "cut at {cut}");
        }
        assert_eq!(first + &second, whole, "cut at {cut}");
    }
}

#[test]
fn several_commands_in_uneven_pieces() {
    let input: &[u8] = b"list\nrun kind=bar n=4\r\nbogus\n\nstd reps=2\n";
    let whole = session(input);
    let expected = [
        &b"list"[..],
        b"run kind=bar n=4",
        b"bogus",
        b"",
        b"std reps=2",
    ]
    .map(direct)
    .concat();
    assert_eq!(whole, expected);
    for size in [1, 2, 3, 5, 7, 16, 64] {
        let mut board = Board::new();
        let pieces: String = input.chunks(size).map(|c| board.feed(c)).collect();
        assert_eq!(pieces, whole, "pieces of {size}");
    }
}

#[test]
fn a_piece_holding_the_end_of_one_command_and_the_start_of_the_next() {
    let mut board = Board::new();
    assert_eq!(board.feed(b"li"), "");
    assert_eq!(board.feed(b"st\nrun kind"), LIST);
    assert_eq!(board.feed(b"=line n=8\n"), direct(b"run kind=line n=8"));
}

// ---- line endings ----

#[test]
fn lf_and_crlf_end_a_line() {
    assert_eq!(session(b"list\n"), LIST);
    assert_eq!(session(b"list\r\n"), LIST);
    // CRLF does not count as two line ends.
    assert_eq!(count_end(&session(b"list\r\nlist\r\n")), 2);
    assert_eq!(session(b"list\r\nlist\r\n"), LIST.repeat(2));
}

#[test]
fn cr_alone_does_not_end_a_line() {
    // The protocol says LF ends a line and CR is ignored, so a host that
    // sends only CR gets no answer until an LF arrives.
    let mut board = Board::new();
    assert_eq!(board.feed(b"list\r"), "");
    assert_eq!(board.feed(b"\r\r"), "");
    assert_eq!(board.feed(b"\n"), LIST);
    // CR is dropped wherever it is, so two CR-ended commands run together.
    assert_eq!(session(b"list\rlist\n"), "ERR unknown command\nEND\n");
    assert_eq!(session(b"l\ri\rst\n"), LIST);
    assert_eq!(session(b"\rlist\n"), LIST);
}

#[test]
fn lf_cr_order_leaves_nothing_behind() {
    // LF CR endings: the CR after each LF is dropped at the start of the
    // next line.
    assert_eq!(session(b"list\n\rlist\n\r"), LIST.repeat(2));
}

// ---- blank and padded lines ----

#[test]
fn blank_lines_write_nothing() {
    for input in [
        &b"\n"[..],
        b"\r\n",
        b"\n\n\n",
        b"\r\n\r\n",
        b" \n",
        b"     \r\n",
        b"\r\r\r\n",
        b" \r \n",
    ] {
        assert_eq!(session(input), "", "{input:?}");
    }
    // A whole buffer of spaces is still a blank line.
    let mut spaces = vec![b' '; MAX_LINE];
    spaces.push(b'\n');
    assert_eq!(session(&spaces), "");
}

#[test]
fn blank_lines_between_commands_add_no_end() {
    let out = session(b"\n\nlist\n\n \n\r\nlist\n\n");
    assert_eq!(out, LIST.repeat(2));
}

#[test]
fn leading_and_trailing_spaces_are_ignored() {
    assert_eq!(session(b"  list\n"), LIST);
    assert_eq!(session(b"list   \n"), LIST);
    assert_eq!(session(b"   list  \r\n"), LIST);
    let plain = session(b"run kind=bar n=3\n");
    assert!(plain.starts_with("RUN "), "{plain}");
    assert_eq!(session(b"   run   kind=bar   n=3   \r\n"), plain);
    // Padded to exactly the buffer size.
    let mut padded = b"list".to_vec();
    padded.resize(MAX_LINE, b' ');
    padded.push(b'\n');
    assert_eq!(session(&padded), LIST);
}

#[test]
fn spaces_do_not_join_or_split_tokens() {
    assert_eq!(session(b"l ist\n"), "ERR unknown command\nEND\n");
    assert_eq!(
        session(b"run kind= line\n"),
        "ERR unknown kind\nEND\n",
        "a space after = ends the value"
    );
    // Only the space separates: a tab is part of the token.
    assert_eq!(session(b"list\t\n"), "ERR unknown command\nEND\n");
    assert_eq!(session(b"\tlist\n"), "ERR unknown command\nEND\n");
}

// ---- overlong lines ----

const TOO_LONG: &str = "ERR line too long\nEND\n";

#[test]
fn the_longest_line_is_max_line_bytes() {
    // MAX_LINE bytes fit: the line reaches the parser.
    let mut input = vec![b'x'; MAX_LINE];
    input.push(b'\n');
    assert_eq!(session(&input), "ERR unknown command\nEND\n");
    // CR does not count towards the length.
    let mut input = vec![b'x'; MAX_LINE];
    input.extend_from_slice(b"\r\n");
    assert_eq!(session(&input), "ERR unknown command\nEND\n");
    // One more byte does not fit.
    let mut input = vec![b'x'; MAX_LINE + 1];
    input.push(b'\n');
    assert_eq!(session(&input), TOO_LONG);
}

#[test]
fn an_overlong_line_is_answered_once_at_its_line_feed() {
    let mut board = Board::new();
    // Nothing while the bytes keep coming, however many.
    for _ in 0..10 {
        assert_eq!(board.feed(&[b'a'; 100]), "");
    }
    assert_eq!(board.feed(b"\r"), "");
    assert_eq!(board.feed(b"\n"), TOO_LONG);
    // The line is gone: the next LF is an empty line.
    assert_eq!(board.feed(b"\n"), "");
}

#[test]
fn the_command_after_an_overlong_line_works() {
    for ending in [&b"\n"[..], b"\r\n"] {
        let mut board = Board::new();
        let mut long = vec![b'x'; 3 * MAX_LINE];
        long.extend_from_slice(ending);
        assert_eq!(board.feed(&long), TOO_LONG);
        assert_eq!(board.feed(b"run kind=line n=8"), "");
        assert_eq!(board.feed(ending), direct(b"run kind=line n=8"));
        // And an overlong line again, then a command in the same piece.
        long.extend_from_slice(b"list\n");
        assert_eq!(board.feed(&long), TOO_LONG.to_string() + LIST);
    }
}

#[test]
fn an_overlong_line_is_rejected_whole() {
    // A valid command followed by padding past the limit: not run, neither
    // its start nor its tail.
    let mut input = b"list".to_vec();
    input.resize(MAX_LINE + 1, b' ');
    input.push(b'\n');
    assert_eq!(session(&input), TOO_LONG);
    // A command at the tail of an overlong line is not run either.
    let mut input = vec![b' '; MAX_LINE];
    input.extend_from_slice(b"list\n");
    assert_eq!(session(&input), TOO_LONG);
    // Overlong by spaces alone is an error too, not a blank line.
    let mut input = vec![b' '; MAX_LINE + 1];
    input.push(b'\n');
    assert_eq!(session(&input), TOO_LONG);
}

#[test]
fn an_overlong_line_runs_nothing() {
    let mut board = Board::new();
    let mut input = b"std reps=1000 ".to_vec();
    input.resize(MAX_LINE + 20, b'x');
    input.push(b'\n');
    assert_eq!(board.feed(&input), TOO_LONG);
    assert_eq!(board.probe.draws, 0);
}

// ---- errors through the loop ----

#[test]
fn unknown_commands_and_bad_parameters_give_one_error_line_and_end() {
    for (input, reason) in [
        (&b"frobnicate\n"[..], "unknown command"),
        (b"List\r\n", "unknown command"),
        (b"?\n", "unknown command"),
        (b"=\n", "unknown command"),
        (b"list list\n", "unexpected argument"),
        (b"run\n", "missing kind"),
        (b"run kind=donut\r\n", "unknown kind"),
        (b"run kind=line n=abc\n", "bad number"),
        (b"run kind=line n=+3\n", "bad number"),
        (b"run kind=line n=1000000000\n", "bad number"),
        (b"run kind=line n=0\n", "n out of range"),
        (b"run kind=pie radius=99\n", "radius out of range"),
        (b"run kind=bar radius=3\n", "radius only for pie"),
        (b"run kind=line reps=0\n", "reps out of range"),
        (b"run kind=line reps=1 reps=1\n", "duplicate parameter"),
        (b"run kind=line colour=1\n", "unknown parameter"),
        (b"run kind=line fast\n", "bad parameter"),
        (b"std reps=1001\n", "reps out of range"),
        (b"std reps\n", "bad parameter"),
    ] {
        let mut board = Board::new();
        assert_eq!(
            board.feed(input),
            format!("ERR {reason}\nEND\n"),
            "{:?}",
            String::from_utf8_lossy(input)
        );
        assert_eq!(board.probe.draws, 0, "an error draws nothing");
        // The board is not left in a bad state.
        assert_eq!(board.feed(b"list\n"), LIST);
    }
}

#[test]
fn bytes_that_are_not_text_are_an_unknown_command() {
    // Line noise on the link: NUL, control and non-ASCII bytes. The answer
    // is still two ASCII lines (the sink above rejects anything else).
    for input in [
        &b"\0\n"[..],
        b"\x1b[A\n",
        b"\xff\xfe\x80\n",
        b"list\0\n",
        b"\x7f\n",
    ] {
        assert_eq!(session(input), "ERR unknown command\nEND\n", "{input:?}");
    }
}

// ---- exactly one END per command ----

/// A small deterministic generator (an LCG), enough to mix lines.
struct Lcg(u32);

impl Lcg {
    fn next(&mut self, below: u32) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 16) % below
    }
}

#[test]
fn every_command_ends_with_exactly_one_end() {
    // (line, whether it is a command, i.e. not blank)
    let overlong = "run kind=line ".to_string() + &"n=1 ".repeat(MAX_LINE / 4 + 1);
    assert!(overlong.len() > MAX_LINE);
    let menu: [(&str, bool); 14] = [
        ("list", true),
        ("help", true),
        ("std", true),
        ("std reps=2", true),
        ("run kind=line", true),
        ("run kind=bar n=9 reps=2", true),
        ("run kind=pie n=4 radius=12", true),
        ("  list  ", true),
        ("nonsense", true),
        ("run kind=pie radius=0", true),
        (&overlong, true),
        ("", false),
        ("   ", false),
        ("\r", false),
    ];

    // Each command on its own: its last line is END and no other line is.
    for (line, is_command) in menu {
        let out = session(format!("{line}\n").as_bytes());
        if is_command {
            assert!(out.ends_with("\nEND\n"), "{line:?}: {out:?}");
            assert_eq!(count_end(&out), 1, "{line:?}");
            assert!(!out.contains("\n\n"), "{line:?}: no empty output lines");
        } else {
            assert_eq!(out, "", "{line:?}");
        }
    }

    // A long mixed stream with mixed endings, in pieces of mixed sizes: one
    // END per command, and the stream answers as its lines do one by one.
    let mut rng = Lcg(710);
    let mut input = Vec::new();
    let mut expected = String::new();
    let mut commands = 0;
    for _ in 0..300 {
        let (line, is_command) = menu[rng.next(menu.len() as u32) as usize];
        input.extend_from_slice(line.as_bytes());
        input.extend_from_slice(if rng.next(2) == 0 { b"\n" } else { b"\r\n" });
        commands += usize::from(is_command);
        expected += &if line.len() > MAX_LINE {
            TOO_LONG.to_string()
        } else {
            // The loop drops CR before the line reaches run_command.
            direct(line.replace('\r', "").as_bytes())
        };
    }
    let mut board = Board::new();
    let mut out = String::new();
    let mut rest = &input[..];
    while !rest.is_empty() {
        let (piece, tail) = rest.split_at((1 + rng.next(40) as usize).min(rest.len()));
        let wrote = board.feed(piece);
        // Output appears only when a piece completes a line.
        assert!(wrote.is_empty() || piece.contains(&b'\n'));
        out += &wrote;
        rest = tail;
    }
    assert_eq!(count_end(&out), commands);
    assert_eq!(out, expected);
    assert!(out.is_ascii());
}

// ---- list and the standard set ----

/// The value of `key=` in a result line.
fn field<'a>(line: &'a str, key: &str) -> &'a str {
    line.split(' ')
        .find_map(|t| t.strip_prefix(key).and_then(|t| t.strip_prefix('=')))
        .unwrap_or_else(|| panic!("no {key} in {line}"))
}

#[test]
fn list_names_every_standard_scenario() {
    let mut board = Board::new();
    let list = board.feed(b"list\r\n");
    let std = board.feed(b"std\r\n");
    assert_eq!(board.probe.draws, 3, "list draws nothing, std three charts");

    let listed: Vec<&str> = list.lines().collect();
    let run: Vec<&str> = std.lines().collect();
    assert_eq!(listed.len(), FRDM_MCXA153.standard.len() + 1);
    assert_eq!(run.len(), listed.len());
    assert_eq!(listed.last(), Some(&"END"));
    assert_eq!(run.last(), Some(&"END"));

    // One SCENARIO line per standard scenario, in the order std runs them,
    // with the name and parameters of the matching RUN line.
    for ((scenario, listed), run) in FRDM_MCXA153.standard.iter().zip(&listed).zip(&run) {
        let mut name = Text(String::new());
        scenario.write_name(&mut name);
        assert!(listed.starts_with("SCENARIO name="), "{listed}");
        assert!(run.starts_with("RUN board=frdm-mcxa153 name="), "{run}");
        assert_eq!(field(listed, "name"), name.0);
        assert_eq!(field(listed, "kind"), scenario.kind.as_str());
        assert_eq!(field(listed, "n"), scenario.n.to_string());
        assert_eq!(field(listed, "radius"), scenario.radius.to_string());
        for key in ["name", "kind", "n", "radius"] {
            assert_eq!(field(run, key), field(listed, key), "{key}");
        }
    }

    // A listed scenario's parameters, sent back as a run command, give the
    // RUN line of the standard set.
    for (listed, run) in listed.iter().zip(&run).take(3) {
        let cmd = format!(
            "run kind={} n={} radius={}\n",
            field(listed, "kind"),
            field(listed, "n"),
            field(listed, "radius")
        );
        assert_eq!(board.feed(cmd.as_bytes()), format!("{run}\nEND\n"));
    }
}

#[test]
fn list_on_the_core_basic_names_its_standard_scenarios() {
    let mut buf = LineBuffer::new();
    let mut out = Text(String::new());
    for &b in b"list\r\n" {
        handle_byte(
            &mut buf,
            b,
            &M5STACK_CORE_BASIC,
            &mut NullTarget,
            &mut FixedProbe::default(),
            &mut out,
        );
    }
    let names: Vec<&str> = out
        .0
        .lines()
        .filter(|l| l.starts_with("SCENARIO "))
        .map(|l| field(l, "name"))
        .collect();
    let expected: Vec<String> = M5STACK_CORE_BASIC
        .standard
        .iter()
        .map(|s| {
            let mut name = Text(String::new());
            s.write_name(&mut name);
            name.0
        })
        .collect();
    assert_eq!(names, expected);
    assert_eq!(count_end(&out.0), 1);
}

#[test]
fn the_standard_set_twice_gives_identical_output() {
    // On one board, one command after the other: nothing of the first run
    // (frame buffer, line buffer, probe) leaks into the second.
    let mut board = Board::new();
    let first = board.feed(b"std\n");
    let second = board.feed(b"std\r\n");
    assert_eq!(first, second);
    assert_eq!(board.probe.draws, 6);

    // The probe's fixed answers are what the lines report.
    let lines: Vec<&str> = first.lines().collect();
    assert_eq!(lines.len(), 4);
    assert_eq!(lines[3], "END");
    for line in &lines[..3] {
        assert_eq!(field(line, "ok"), "1", "{line}");
        assert_eq!(field(line, "cycles"), "1234");
        assert_eq!(field(line, "us"), "-");
        assert_eq!(field(line, "stack"), "256");
    }

    // The same on a fresh board, and with other commands in between.
    assert_eq!(session(b"std\n"), first);
    let mut board = Board::new();
    let _ = board.feed(b"run kind=pie n=16 radius=32 reps=3\nbogus\nlist\n");
    let mut long = vec![b'x'; MAX_LINE + 1];
    long.push(b'\n');
    let _ = board.feed(&long);
    assert_eq!(board.feed(b"std\n"), first);

    // Both in one piece.
    assert_eq!(session(b"std\nstd\n"), first.repeat(2));
}

#[test]
fn the_standard_set_twice_with_repetitions_is_identical() {
    let mut board = Board::new();
    let first = board.feed(b"std reps=5\n");
    let second = board.feed(b"std reps=5\n");
    assert_eq!(first, second);
    assert_eq!(board.probe.draws, 30);
    // The mean of equal times is that time, and the frame does not depend
    // on the repetitions.
    assert_eq!(first.replace("reps=5", "reps=1"), session(b"std\n"));
}
