//! Seeded random-input sweep of the firmware input loop ([`handle_byte`]).
//!
//! Bytes from a serial line or an RTT channel can be anything. This test
//! generates reproducible lines of three kinds with a small xorshift
//! generator and fixed seeds, feeds them byte by byte into `handle_byte` for
//! every board profile, and checks after every LF:
//!
//! - nothing panics;
//! - a terminated line yields nothing (blank line) or output that ends with
//!   exactly one `END`, the last line;
//! - the output holds only the line kinds the crate defines (`RUN`,
//!   `SCENARIO`, `INFO`, `ERR`, `END`), and agrees with [`parse`] of the same
//!   line;
//! - no byte other than LF produces output;
//! - a valid command after any garbage still works (the buffer recovers).
//!
//! The kinds of line:
//!
//! 1. random bytes `0..=255` of random length up to `2 * MAX_LINE`, ended by
//!    LF or CR LF (an LF among the random bytes ends a line early: the model
//!    below splits the input the same way);
//! 2. command words with random or corrupted parameters (out of range, empty,
//!    repeated keys, non-digit characters, huge numbers);
//! 3. valid commands, so real scenarios run (repetitions kept at 1..=2).

use chart_bench::*;
use embedded_graphics::pixelcolor::Rgb565;

// ---- generator ----

/// xorshift64* (Marsaglia / Vigna): deterministic, no dependencies.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        // The state must not be zero.
        Self(seed ^ 0x9e37_79b9_7f4a_7c15)
    }

    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    /// Uniform in `0..n` (`n > 0`); the modulo bias does not matter here.
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    /// Uniform in `lo..=hi`.
    fn range(&mut self, lo: u64, hi: u64) -> u64 {
        lo + self.below(hi - lo + 1)
    }

    fn chance(&mut self, num: u64, den: u64) -> bool {
        self.below(den) < num
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len() as u64) as usize]
    }

    fn byte(&mut self) -> u8 {
        self.next() as u8
    }
}

// ---- line generators ----

const COMMANDS: [&str; 4] = ["list", "help", "std", "run"];
const KINDS: [&str; 3] = ["line", "bar", "pie"];

/// Kind 1: random bytes, then LF or CR LF.
fn random_line(rng: &mut Rng) -> Vec<u8> {
    let len = rng.range(0, 2 * MAX_LINE as u64) as usize;
    let mut line: Vec<u8> = (0..len).map(|_| rng.byte()).collect();
    if rng.chance(1, 2) {
        line.push(b'\r');
    }
    line.push(b'\n');
    line
}

/// A number as text: small, at the limits, zero, huge, negative, padded.
fn number(rng: &mut Rng, out: &mut Vec<u8>) {
    let v: String = match rng.below(9) {
        0 => "0".into(),
        1 => rng.range(1, 300).to_string(),
        2 => rng
            .pick(&[
                "1", "15", "16", "17", "31", "32", "33", "54", "55", "255", "256", "257",
            ])
            .to_string(),
        // Up to 20 digits: beyond u32 and u64.
        3 => (0..rng.range(10, 20))
            .map(|_| char::from(b'0' + rng.below(10) as u8))
            .collect(),
        4 => "999999999".into(),
        5 => "4294967296".into(),
        6 => format!("-{}", rng.range(0, 9)),
        7 => format!("+{}", rng.range(0, 9)),
        _ => format!("000{}", rng.range(0, 9)),
    };
    out.extend_from_slice(v.as_bytes());
}

/// A `reps` value that is either invalid or small: a valid large `reps`
/// would make the sweep slow without testing anything new.
fn reps_value(rng: &mut Rng, out: &mut Vec<u8>) {
    let v = rng
        .pick(&[
            "0",
            "1",
            "2",
            "1001",
            "999999999",
            "4294967297",
            "99999999999999999999",
            "-1",
            "",
            "x",
            "1x",
            "0x10",
        ])
        .to_string();
    out.extend_from_slice(v.as_bytes());
}

/// A corrupted or random value for any key.
fn junk_value(rng: &mut Rng, out: &mut Vec<u8>) {
    match rng.below(6) {
        0 => {}
        1 => out.extend_from_slice(rng.pick(&KINDS).as_bytes()),
        2 => out.extend_from_slice(
            rng.pick(&["LINE", "Pie", "donut", "ba", "pies", "="])
                .as_bytes(),
        ),
        3 => {
            for _ in 0..rng.range(1, 6) {
                out.push(rng.byte());
            }
        }
        4 => {
            number(rng, out);
            out.push(*rng.pick(b"x.,-=e"));
        }
        _ => number(rng, out),
    }
}

/// Kind 2: a command word (sometimes mangled) with random or corrupted
/// parameters. May happen to be valid; never runs more than 2 repetitions.
fn corrupted_line(rng: &mut Rng) -> Vec<u8> {
    // Leading spaces, allowed by the protocol.
    let mut line = vec![b' '; rng.below(3) as usize];
    let word = *rng.pick(&COMMANDS);
    match rng.below(6) {
        0 => line.extend_from_slice(word.to_uppercase().as_bytes()),
        1 => line.extend_from_slice(&word.as_bytes()[..word.len() - 1]),
        2 => {
            line.extend_from_slice(word.as_bytes());
            line.push(*rng.pick(b"xs=\t\0"));
        }
        _ => line.extend_from_slice(word.as_bytes()),
    }
    let keys = ["kind", "n", "radius", "reps", "", "k", "foo", "N", "kind "];
    for _ in 0..rng.below(6) {
        line.extend_from_slice(rng.pick::<&[u8]>(&[b" ", b"  ", b" \t ", b"\t"]));
        let key = if rng.chance(1, 8) {
            // A repeated key: sometimes with the same value.
            "reps"
        } else {
            *rng.pick(&keys)
        };
        line.extend_from_slice(key.as_bytes());
        match rng.below(10) {
            0 => {} // no '='
            1 => line.extend_from_slice(b"=="),
            _ => line.push(b'='),
        }
        match key {
            "reps" => reps_value(rng, &mut line),
            "kind" if rng.chance(1, 2) => line.extend_from_slice(rng.pick(&KINDS).as_bytes()),
            "n" | "radius" if rng.chance(1, 2) => number(rng, &mut line),
            _ => junk_value(rng, &mut line),
        }
    }
    if rng.chance(1, 4) {
        line.push(b'\r');
    }
    line.push(b'\n');
    line
}

/// Kind 3: a valid command for `profile`, parameters in range, 1..=2
/// repetitions.
fn valid_line<C>(rng: &mut Rng, profile: &Profile<C>) -> Vec<u8> {
    let mut s = match rng.below(8) {
        0 => "list".to_string(),
        1 => "help".to_string(),
        2 => format!("std reps={}", rng.range(1, 2)),
        3 => "std".to_string(),
        _ => {
            let kind = *rng.pick(&KINDS);
            let mut params = vec![format!("kind={kind}")];
            if rng.chance(2, 3) {
                let max = if kind == "pie" {
                    MAX_SLICES
                } else {
                    MAX_SERIES
                };
                params.push(format!("n={}", rng.range(1, u64::from(max))));
            }
            if kind == "pie" && rng.chance(2, 3) {
                params.push(format!(
                    "radius={}",
                    rng.range(1, u64::from(profile.max_radius()))
                ));
            } else if kind != "pie" && rng.chance(1, 8) {
                params.push("radius=0".to_string());
            }
            if rng.chance(1, 2) {
                params.push(format!("reps={}", rng.range(1, 2)));
            }
            // Parameter order is free.
            for i in (1..params.len()).rev() {
                params.swap(i, rng.below(i as u64 + 1) as usize);
            }
            format!("run {}", params.join(" "))
        }
    };
    s.push_str(if rng.chance(1, 2) { "\r\n" } else { "\n" });
    s.into_bytes()
}

// ---- harness ----

struct Out(Vec<u8>);

impl Sink for Out {
    fn write(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
}

/// Returns fixed time and stack values and checks the call order
/// `stack_begin`, `start`, `stop`, `stack_end`.
struct FakeProbe<const MICROS: bool> {
    state: u8,
    timed: u64,
}

const FAKE_TIME: u64 = 7;
const FAKE_STACK: u32 = 64;

impl<const MICROS: bool> Probe for FakeProbe<MICROS> {
    const TIME: TimeUnit = if MICROS {
        TimeUnit::Micros
    } else {
        TimeUnit::Cycles
    };
    fn stack_begin(&mut self) {
        assert_eq!(self.state, 0, "stack_begin out of order");
        self.state = 1;
    }
    fn start(&mut self) {
        assert_eq!(self.state, 1, "start out of order");
        self.state = 2;
    }
    fn stop(&mut self) -> u64 {
        assert_eq!(self.state, 2, "stop out of order");
        self.state = 3;
        self.timed += 1;
        FAKE_TIME
    }
    fn stack_end(&mut self) -> Option<u32> {
        assert_eq!(self.state, 3, "stack_end out of order");
        self.state = 0;
        Some(FAKE_STACK)
    }
}

/// Bytes of the line as `LineBuffer` keeps them: CR dropped.
fn stored(raw: &[u8]) -> Vec<u8> {
    raw.iter().copied().filter(|&b| b != b'\r').collect()
}

fn field<'a>(line: &'a str, key: &str) -> &'a str {
    line.split(' ')
        .find_map(|t| t.strip_prefix(key).and_then(|t| t.strip_prefix('=')))
        .unwrap_or_else(|| panic!("no {key} in {line}"))
}

const RUN_KEYS: [&str; 13] = [
    "board", "name", "kind", "n", "radius", "reps", "ok", "cycles", "us", "stack", "draw", "fnv",
    "lit",
];

/// Checks one `RUN` line's shape and the fake probe's values in it.
fn check_run_line<C>(line: &str, profile: &Profile<C>, micros: bool, s: &Scenario, reps: u32) {
    let keys: Vec<&str> = line
        .split(' ')
        .skip(1)
        .map(|t| t.split('=').next().unwrap())
        .collect();
    assert_eq!(keys, RUN_KEYS, "{line}");
    assert_eq!(field(line, "board"), profile.board, "{line}");
    assert_eq!(field(line, "kind"), s.kind.as_str(), "{line}");
    assert_eq!(field(line, "n"), s.n.to_string(), "{line}");
    assert_eq!(field(line, "radius"), s.radius.to_string(), "{line}");
    assert_eq!(field(line, "reps"), reps.to_string(), "{line}");
    assert!(matches!(field(line, "ok"), "0" | "1"), "{line}");
    let (cycles, us) = if micros {
        ("-".to_string(), FAKE_TIME.to_string())
    } else {
        (FAKE_TIME.to_string(), "-".to_string())
    };
    assert_eq!(field(line, "cycles"), cycles, "{line}");
    assert_eq!(field(line, "us"), us, "{line}");
    assert_eq!(field(line, "stack"), FAKE_STACK.to_string(), "{line}");
    let hex = |v: &str| v.len() == 8 && v.bytes().all(|b| b"0123456789abcdef".contains(&b));
    assert!(hex(field(line, "draw")), "{line}");
    let fnv = field(line, "fnv");
    let lit = field(line, "lit");
    assert!(fnv == "-" || hex(fnv), "{line}");
    assert!(lit == "-" || lit.parse::<u32>().is_ok(), "{line}");
}

/// Checks the output of one terminated line against the model.
fn check_output<C>(
    raw_line: &[u8],
    out: &[u8],
    profile: &Profile<C>,
    micros: bool,
    list: &str,
    help: &str,
) {
    let line = stored(raw_line);
    let out = std::str::from_utf8(out)
        .unwrap_or_else(|_| panic!("output not UTF-8 for {raw_line:?}: {out:?}"));
    assert!(out.is_ascii(), "output not ASCII for {raw_line:?}: {out:?}");

    if line.len() > MAX_LINE {
        assert_eq!(out, "ERR line too long\nEND\n", "line {raw_line:?}");
        return;
    }
    let parsed = parse(&line, profile);
    if parsed == Ok(None) {
        assert_eq!(out, "", "blank line {raw_line:?} must print nothing");
        return;
    }

    // One END, as the last line; every line of a kind the crate defines.
    assert!(out.ends_with("END\n"), "no END for {raw_line:?}: {out:?}");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines.iter().filter(|l| **l == "END").count(),
        1,
        "END count for {raw_line:?}: {out:?}"
    );
    for l in &lines[..lines.len() - 1] {
        assert!(
            ["RUN ", "SCENARIO ", "INFO ", "ERR "]
                .iter()
                .any(|p| l.starts_with(p) && l.len() > p.len()),
            "unknown line kind {l:?} for {raw_line:?}"
        );
    }

    let body = &lines[..lines.len() - 1];
    match parsed {
        Ok(None) => unreachable!(),
        Err(reason) => assert_eq!(out, format!("ERR {reason}\nEND\n"), "{raw_line:?}"),
        Ok(Some(Command::List)) => assert_eq!(out, list, "{raw_line:?}"),
        Ok(Some(Command::Help)) => assert_eq!(out, help, "{raw_line:?}"),
        Ok(Some(Command::Std { reps })) => {
            assert_eq!(body.len(), profile.standard.len(), "{out}");
            for (l, s) in body.iter().zip(&profile.standard) {
                assert!(l.starts_with("RUN "), "{l}");
                check_run_line(l, profile, micros, s, reps);
            }
        }
        Ok(Some(Command::Run { scenario, reps })) => {
            assert_eq!(body.len(), 1, "{out}");
            assert!(body[0].starts_with("RUN "), "{}", body[0]);
            check_run_line(body[0], profile, micros, &scenario, reps);
        }
    }
}

/// Output of `cmd` through `run_command` on a fresh target.
fn reference<C, D>(cmd: &str, profile: &Profile<C>, target: &mut D) -> String
where
    C: ColorCode + From<Rgb565> + 'static,
    D: BenchTarget<Color = C>,
{
    let mut out = Out(Vec::new());
    run_command(cmd.as_bytes(), profile, target, &mut NoProbe, &mut out);
    String::from_utf8(out.0).unwrap()
}

/// Counts of what a sweep fed, to show that every kind was exercised.
#[derive(Debug, Default)]
struct Stats {
    lines: usize,
    too_long: usize,
    blank: usize,
    errors: usize,
    runs: usize,
    recoveries: usize,
}

/// Lines per seed and profile. Three seeds: 21000 lines in all.
const LINES_PER_SEED: usize = 7000;
const SEEDS: [u64; 3] = [1, 0x00c0_ffee, 0x5eed_2026_1213];

/// Feeds `LINES_PER_SEED` generated lines byte by byte into `handle_byte`.
fn sweep<C, D, const MICROS: bool>(
    seed: u64,
    profile: &Profile<C>,
    mut target: D,
    fresh: impl Fn() -> D,
) -> Stats
where
    C: ColorCode + From<Rgb565> + 'static,
    D: BenchTarget<Color = C>,
{
    let list = reference("list", profile, &mut fresh());
    let help = reference("help", profile, &mut fresh());
    let recovery_cmd = "run kind=pie n=3 radius=5";
    let recovery_ref = reference(recovery_cmd, profile, &mut fresh());

    let mut rng = Rng::new(seed);
    let mut buf = LineBuffer::new();
    let mut probe = FakeProbe::<MICROS> { state: 0, timed: 0 };
    let mut out = Out(Vec::new());
    let mut stats = Stats::default();

    // Feeds `input`; checks each LF-terminated piece as one line.
    let feed = |input: &[u8],
                buf: &mut LineBuffer,
                target: &mut D,
                probe: &mut FakeProbe<MICROS>,
                out: &mut Out,
                stats: &mut Stats| {
        let mut start = 0;
        for (i, &b) in input.iter().enumerate() {
            let before = out.0.len();
            handle_byte(buf, b, profile, target, probe, out);
            if b != b'\n' {
                assert_eq!(
                    out.0.len(),
                    before,
                    "output before LF at byte {i} of {input:?}"
                );
                continue;
            }
            assert_eq!(probe.state, 0, "probe left mid-measurement");
            let raw = &input[start..i];
            start = i + 1;
            let got = std::mem::take(&mut out.0);
            check_output(raw, &got, profile, MICROS, &list, &help);
            stats.lines += 1;
            let n = stored(raw).len();
            if n > MAX_LINE {
                stats.too_long += 1;
            } else if got.is_empty() {
                stats.blank += 1;
            } else if got.starts_with(b"ERR ") {
                stats.errors += 1;
            } else if got.starts_with(b"RUN ") {
                stats.runs += 1;
            }
        }
        // Every generated input ends with LF.
        assert_eq!(start, input.len());
    };

    for _ in 0..LINES_PER_SEED {
        let (line, garbage) = match rng.below(10) {
            0..=3 => (random_line(&mut rng), true),
            4..=7 => (corrupted_line(&mut rng), true),
            _ => (valid_line(&mut rng, profile), false),
        };
        feed(
            &line,
            &mut buf,
            &mut target,
            &mut probe,
            &mut out,
            &mut stats,
        );
        // A valid command right after garbage works; the frame it draws
        // matches a fresh target's (the previous draws leave nothing behind).
        if garbage && rng.chance(1, 8) {
            let mut cmd = recovery_cmd.as_bytes().to_vec();
            cmd.push(b'\n');
            for &b in &cmd {
                handle_byte(&mut buf, b, profile, &mut target, &mut probe, &mut out);
            }
            let got = String::from_utf8(std::mem::take(&mut out.0)).unwrap();
            let expected = recovery_ref.replace("cycles=- us=- stack=-", &fake_fields(MICROS));
            assert_eq!(got, expected, "recovery after {line:?}");
            stats.recoveries += 1;
        }
    }
    assert!(probe.timed > 0);
    stats
}

/// `cycles=… us=… stack=…` as the fake probe makes them.
fn fake_fields(micros: bool) -> String {
    if micros {
        format!("cycles=- us={FAKE_TIME} stack={FAKE_STACK}")
    } else {
        format!("cycles={FAKE_TIME} us=- stack={FAKE_STACK}")
    }
}

fn assert_covered(stats: &Stats) {
    // Each kind of outcome occurs many times per seed.
    assert!(stats.lines >= LINES_PER_SEED, "{stats:?}");
    assert!(stats.too_long > 100, "{stats:?}");
    assert!(stats.blank > 0, "{stats:?}");
    assert!(stats.errors > 1000, "{stats:?}");
    assert!(stats.runs > 200, "{stats:?}");
    assert!(stats.recoveries > 100, "{stats:?}");
}

#[test]
fn sweep_frdm_mcxa153() {
    for seed in SEEDS {
        let stats = sweep::<_, _, false>(seed, &FRDM_MCXA153, FrameBuffer::new(), FrameBuffer::new);
        eprintln!("seed {seed:#x}: {stats:?}");
        assert_covered(&stats);
    }
}

#[test]
fn sweep_m5stack_core_basic() {
    for seed in SEEDS {
        let stats = sweep::<_, _, true>(seed, &M5STACK_CORE_BASIC, NullTarget, || NullTarget);
        eprintln!("seed {seed:#x}: {stats:?}");
        assert_covered(&stats);
    }
}

/// The generator is reproducible: the same seed gives the same lines.
#[test]
fn generator_is_deterministic() {
    let gen = |seed| {
        let mut rng = Rng::new(seed);
        (0..200)
            .flat_map(|_| {
                let mut l = random_line(&mut rng);
                l.extend(corrupted_line(&mut rng));
                l.extend(valid_line(&mut rng, &FRDM_MCXA153));
                l
            })
            .collect::<Vec<u8>>()
    };
    assert_eq!(gen(1), gen(1));
    assert_ne!(gen(1), gen(2));
    // Random lines reach the full byte range and the maximum length.
    let mut rng = Rng::new(3);
    let lines: Vec<Vec<u8>> = (0..2000).map(|_| random_line(&mut rng)).collect();
    let mut seen = [false; 256];
    for l in &lines {
        for &b in l {
            seen[usize::from(b)] = true;
        }
    }
    assert!(seen.iter().all(|&s| s));
    assert!(lines.iter().any(|l| stored(l).len() > 2 * MAX_LINE - 2));
}
