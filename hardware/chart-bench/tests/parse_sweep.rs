//! Seeded random-input sweep of the firmware input loop (`handle_byte` with a
//! `LineBuffer`): whatever bytes arrive on a serial line, the loop must not
//! panic, every non-empty terminated line must answer with exactly one `END`
//! at the end of its output, only the documented line kinds may appear, and a
//! valid command after any garbage must still work.

use chart_bench::*;
use embedded_graphics::pixelcolor::Rgb565;

/// xorshift64* with a fixed seed: no dependencies, reproducible.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed | 1)
    }
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    /// Uniform-enough value in `0..n` (`n > 0`).
    fn below(&mut self, n: usize) -> usize {
        (self.next() >> 11) as usize % n
    }
    fn range(&mut self, lo: u32, hi: u32) -> u32 {
        lo + self.below((hi - lo + 1) as usize) as u32
    }
    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

struct Out(Vec<u8>);

impl Sink for Out {
    fn write(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
}

/// A probe with fixed answers.
struct FakeProbe;

impl Probe for FakeProbe {
    const TIME: TimeUnit = TimeUnit::Micros;
    fn start(&mut self) {}
    fn stop(&mut self) -> u64 {
        7
    }
    fn stack_begin(&mut self) {}
    fn stack_end(&mut self) -> Option<u32> {
        Some(64)
    }
}

const WORDS: [&str; 6] = ["list", "help", "std", "run", "run", "run"];
const KINDS: [&str; 3] = ["line", "bar", "pie"];

/// A parameter token, valid or corrupted.
fn corrupt_param(rng: &mut Rng) -> String {
    const POOL: [&str; 34] = [
        "kind=line",
        "kind=bar",
        "kind=pie",
        "kind=",
        "kind=LINE",
        "kind=pie2",
        "kind=line=bar",
        "n=",
        "n=0",
        "n=1",
        "n=-1",
        "n=1x",
        "n=+3",
        "n=2.5",
        "n=257",
        "n=99999999999",
        "n=4294967296",
        "n=4294967295",
        "reps=",
        "reps=0",
        "reps=2",
        "reps=1001",
        "reps=-5",
        "reps=99999999999999999999",
        "radius=",
        "radius=0",
        "radius=1e3",
        "radius=999999999",
        "radius=3",
        "=",
        "=5",
        "n",
        "kind",
        "n=n=n",
    ];
    match rng.below(5) {
        0 => {
            let len = rng.below(12);
            (0..len)
                .map(|_| (b' ' + 1 + rng.below(94) as u8) as char)
                .collect()
        }
        _ => (*rng.pick(&POOL)).to_string(),
    }
}

/// Kind 2: a command word with random or corrupted parameters.
fn corrupted_command(rng: &mut Rng) -> Vec<u8> {
    let word = *rng.pick(&WORDS);
    let mut line = String::from(word);
    // `std` with a valid reps runs three scenarios: keep such lines rare
    // by drawing parameters mostly from the corrupted pool.
    for _ in 0..rng.below(6) {
        line.push_str(if rng.below(4) == 0 { "  " } else { " " });
        line.push_str(&corrupt_param(rng));
    }
    let mut bytes = line.into_bytes();
    // Sometimes truncate or splice a random byte in.
    match rng.below(6) {
        0 if !bytes.is_empty() => {
            let at = rng.below(bytes.len());
            bytes.truncate(at);
        }
        1 => {
            let at = rng.below(bytes.len() + 1);
            let b = rng.below(256) as u8;
            if b != b'\n' {
                bytes.insert(at, b);
            }
        }
        _ => {}
    }
    bytes
}

/// Kind 3: a valid command with small repetition counts.
fn valid_command<C>(rng: &mut Rng, profile: &Profile<C>) -> String {
    match rng.below(40) {
        0 => "list".into(),
        1 => "help".into(),
        2 => format!("std reps={}", rng.range(1, 2)),
        _ => {
            let kind = *rng.pick(&KINDS);
            let mut line = format!("run kind={kind}");
            let pie = kind == "pie";
            let max_n = if pie { MAX_SLICES } else { MAX_SERIES };
            let mut extra = Vec::new();
            if rng.below(2) == 0 {
                extra.push(format!("n={}", rng.range(1, max_n)));
            }
            if pie && rng.below(2) == 0 {
                extra.push(format!("radius={}", rng.range(1, profile.max_radius())));
            }
            if rng.below(2) == 0 {
                extra.push(format!("reps={}", rng.range(1, 3)));
            }
            // Parameters may come in any order.
            while !extra.is_empty() {
                let p = extra.remove(rng.below(extra.len()));
                line.push(' ');
                line.push_str(&p);
            }
            line
        }
    }
}

/// Every output line must be of a kind the crate defines; returns the
/// number of `END` lines.
fn check_output(out: &[u8], board: &str, ctx: &str) -> usize {
    let text = std::str::from_utf8(out).unwrap_or_else(|_| panic!("non-UTF-8 output for {ctx}"));
    if text.is_empty() {
        return 0;
    }
    assert!(
        text.ends_with("END\n"),
        "{ctx}: output must end with END: {text:?}"
    );
    let run_prefix = format!("RUN board={board} name=");
    let mut ends = 0;
    for l in text.lines() {
        if l == "END" {
            ends += 1;
        } else if l.starts_with(&run_prefix) {
            for key in [
                " kind=", " n=", " radius=", " reps=", " ok=", " cycles=", " us=", " stack=",
                " draw=", " fnv=", " lit=",
            ] {
                assert!(l.contains(key), "{ctx}: RUN line lacks {key}: {l}");
            }
        } else {
            assert!(
                l.starts_with("SCENARIO name=") || l.starts_with("INFO ") || l.starts_with("ERR "),
                "{ctx}: unknown line kind {l:?}"
            );
        }
    }
    ends
}

fn feed<C, D>(
    buf: &mut LineBuffer,
    bytes: &[u8],
    profile: &Profile<C>,
    target: &mut D,
    out: &mut Out,
) where
    C: ColorCode + From<Rgb565> + 'static,
    D: BenchTarget<Color = C>,
{
    for &b in bytes {
        handle_byte(buf, b, profile, target, &mut FakeProbe, out);
    }
}

/// Feeds `input` (any bytes, any number of LFs) and checks each LF-ended
/// segment: what it must answer follows from its length and content alone.
fn check_input<C, D>(
    buf: &mut LineBuffer,
    input: &[u8],
    profile: &Profile<C>,
    target: &mut D,
    ctx: &str,
) where
    C: ColorCode + From<Rgb565> + 'static,
    D: BenchTarget<Color = C>,
{
    let mut rest = input;
    while let Some(lf) = rest.iter().position(|&b| b == b'\n') {
        let (seg, tail) = (&rest[..lf + 1], &rest[lf + 1..]);
        rest = tail;
        let body: Vec<u8> = seg[..lf].iter().copied().filter(|&b| b != b'\r').collect();
        let mut out = Out(Vec::new());
        feed(buf, seg, profile, target, &mut out);
        let ends = check_output(&out.0, profile.board, ctx);
        if body.len() > MAX_LINE {
            assert_eq!(
                out.0, b"ERR line too long\nEND\n",
                "{ctx}: overlong {seg:?}"
            );
        } else if body.iter().all(|&b| b == b' ') {
            assert!(out.0.is_empty(), "{ctx}: blank line answered: {seg:?}");
        } else {
            assert_eq!(ends, 1, "{ctx}: exactly one END for {seg:?}");
        }
    }
    // Callers pass whole lines only.
    assert!(rest.is_empty(), "{ctx}: input must end with LF");
}

fn sweep<C, D>(profile: &Profile<C>, mut target: D, seed: u64, lines: usize)
where
    C: ColorCode + From<Rgb565> + 'static,
    D: BenchTarget<Color = C>,
{
    let mut rng = Rng::new(seed);
    let mut buf = LineBuffer::new();

    // The reference answer of `list`, for the recovery check.
    let mut expect = Out(Vec::new());
    run_command(b"list", profile, &mut target, &mut FakeProbe, &mut expect);
    assert_eq!(check_output(&expect.0, profile.board, "list"), 1);

    let mut valid_runs = 0;
    for i in 0..lines {
        let ctx = format!("{} seed={seed:#x} line {i}", profile.board);
        let mut line: Vec<u8> = match i % 5 {
            // Kind 1: random bytes, length up to 2*MAX_LINE (LFs inside split it).
            0 | 1 => {
                let len = rng.below(2 * MAX_LINE + 1);
                (0..len).map(|_| rng.below(256) as u8).collect()
            }
            // Kind 2: corrupted commands.
            2 | 3 => corrupted_command(&mut rng),
            // Kind 3: valid commands.
            _ => valid_command(&mut rng, profile).into_bytes(),
        };
        line.extend_from_slice(if rng.below(2) == 0 { b"\n" } else { b"\r\n" });
        if i % 5 == 4 {
            let mut out = Out(Vec::new());
            feed(&mut buf, &line, profile, &mut target, &mut out);
            let text = String::from_utf8(out.0.clone()).unwrap();
            assert_eq!(
                check_output(&out.0, profile.board, &ctx),
                1,
                "{ctx}: {text}"
            );
            assert!(
                !text.contains("ERR "),
                "{ctx}: valid command refused: {text}"
            );
            if line.starts_with(b"run") {
                assert!(text.starts_with("RUN board="), "{ctx}: {text}");
                assert!(text.contains(" ok=1 "), "{ctx}: {text}");
                valid_runs += 1;
            }
        } else {
            check_input(&mut buf, &line, profile, &mut target, &ctx);
        }

        // Recovery: a valid command after the garbage still works.
        let mut out = Out(Vec::new());
        feed(&mut buf, b"list\n", profile, &mut target, &mut out);
        assert_eq!(out.0, expect.0, "{ctx}: no recovery after {line:?}");
    }
    assert!(valid_runs > 0);
}

const LINES_PER_PROFILE: usize = 10_000;

#[test]
fn sweep_frdm_mcxa153() {
    for seed in [0x9E37_79B9_7F4A_7C15, 0x0123_4567_89AB_CDEF] {
        sweep(
            &FRDM_MCXA153,
            FrameBuffer::new(),
            seed,
            LINES_PER_PROFILE / 2,
        );
    }
}

#[test]
fn sweep_m5stack_core_basic() {
    for seed in [0xD1B5_4A32_D192_ED03, 0xFEED_FACE_CAFE_BEEF] {
        sweep(&M5STACK_CORE_BASIC, NullTarget, seed, LINES_PER_PROFILE / 2);
    }
}

#[test]
fn overlong_lines_and_unterminated_garbage_recover() {
    // Unterminated bytes carry over to the next line: `list` after them is
    // part of the same line, and the next LF-ended line works again.
    let mut buf = LineBuffer::new();
    let mut fb = FrameBuffer::new();
    let mut out = Out(Vec::new());
    feed(
        &mut buf,
        &[0xFF; 3 * MAX_LINE],
        &FRDM_MCXA153,
        &mut fb,
        &mut out,
    );
    assert!(out.0.is_empty());
    feed(&mut buf, b"\n", &FRDM_MCXA153, &mut fb, &mut out);
    assert_eq!(out.0, b"ERR line too long\nEND\n");
    out.0.clear();
    feed(&mut buf, b"list\n", &FRDM_MCXA153, &mut fb, &mut out);
    assert!(out.0.ends_with(b"END\n") && out.0.starts_with(b"SCENARIO"));
}
