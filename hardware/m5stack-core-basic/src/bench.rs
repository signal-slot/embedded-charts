//! chart-bench's `run_command`, drawing through the one [`Panel`] type.
//!
//! `chart_bench::run_command` draws every repetition on `HashTarget<target>`
//! (timed ones unhashed), so its charts are built for that type, not for the
//! [`Panel`] that the switches draw on. This copy writes the same lines byte
//! for byte (`ERR`, `SCENARIO`, `INFO`, `RUN`, `END`; see chart-bench's
//! `run.rs`) but draws on the `Panel` itself and takes the checksum with
//! [`Panel::start_hash`], so each chart is built once. Only the parser, the
//! scenarios and the profile come from chart-bench. Nothing here depends on
//! esp-hal, so it can be compared with `chart_bench::run_command` on the host.

use crate::panel::Panel;
use chart_bench::{
    draw_scenario, parse, BenchTarget, Command, Probe, Profile, Scenario, Sink, TimeUnit, MAX_REPS,
    MAX_SERIES, MAX_SLICES,
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

/// Runs one command line (without LF) and writes its output, ending with
/// `END`. An empty line writes nothing.
pub fn run_command<D, P, S>(
    line: &[u8],
    profile: &Profile<Rgb565>,
    panel: &mut Panel<D>,
    probe: &mut P,
    sink: &mut S,
) where
    D: DrawTarget<Color = Rgb565>,
    P: Probe,
    S: Sink + ?Sized,
{
    match parse(line, profile) {
        Ok(None) => return,
        Err(reason) => {
            sink.write(b"ERR ");
            sink.write(reason.as_bytes());
            sink.write(b"\nEND\n");
            return;
        }
        Ok(Some(Command::List)) => {
            for s in &profile.standard {
                sink.write(b"SCENARIO name=");
                s.write_name(sink);
                params(sink, s);
                sink.write(b"\n");
            }
        }
        Ok(Some(Command::Help)) => help(profile, sink),
        Ok(Some(Command::Std { reps })) => {
            for s in &profile.standard {
                run_scenario(profile, s, reps, panel, probe, sink);
            }
        }
        Ok(Some(Command::Run { scenario, reps })) => {
            run_scenario(profile, &scenario, reps, panel, probe, sink)
        }
    }
    sink.write(b"END\n");
}

/// Writes `v` in decimal.
fn dec<S: Sink + ?Sized>(sink: &mut S, mut v: u64) {
    let mut buf = [0u8; 20];
    let mut i = buf.len();
    loop {
        i -= 1;
        buf[i] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    sink.write(&buf[i..]);
}

/// Writes `v` in decimal, or `-` for `None`.
fn dec_or_dash<S: Sink + ?Sized>(sink: &mut S, v: Option<u64>) {
    match v {
        Some(v) => dec(sink, v),
        None => sink.write(b"-"),
    }
}

/// Writes `v` as 8 lowercase hex digits.
fn hex8<S: Sink + ?Sized>(sink: &mut S, v: u32) {
    let mut buf = [0u8; 8];
    for (i, b) in buf.iter_mut().enumerate() {
        *b = b"0123456789abcdef"[((v >> (28 - 4 * i)) & 0xF) as usize];
    }
    sink.write(&buf);
}

/// ` kind=<k> n=<n> radius=<r>`
fn params<S: Sink + ?Sized>(sink: &mut S, s: &Scenario) {
    sink.write(b" kind=");
    sink.write(s.kind.as_str().as_bytes());
    sink.write(b" n=");
    dec(sink, u64::from(s.n));
    sink.write(b" radius=");
    dec(sink, u64::from(s.radius));
}

fn help<S: Sink + ?Sized>(profile: &Profile<Rgb565>, sink: &mut S) {
    sink.write(b"INFO commands: list | std [reps=<n>] | help\n");
    sink.write(b"INFO run kind=<line|bar|pie> [n=<count>] [radius=<r>] [reps=<n>]\n");
    sink.write(b"INFO limits: line/bar n=1..");
    dec(sink, u64::from(MAX_SERIES));
    sink.write(b" pie n=1..");
    dec(sink, u64::from(MAX_SLICES));
    sink.write(b" radius=1..");
    dec(sink, u64::from(profile.max_radius()));
    sink.write(b" reps=1..");
    dec(sink, u64::from(MAX_REPS));
    sink.write(b"\nINFO omitted parameters default to the kind's standard scenario\n");
}

fn run_scenario<D, P, S>(
    profile: &Profile<Rgb565>,
    s: &Scenario,
    reps: u32,
    panel: &mut Panel<D>,
    probe: &mut P,
    sink: &mut S,
) where
    D: DrawTarget<Color = Rgb565>,
    P: Probe,
    S: Sink + ?Sized,
{
    let viewport = profile.viewport(s.kind);
    let mut ok = true;
    let mut total: u64 = 0;
    let mut stack: Option<u32> = Some(0);
    for _ in 0..reps {
        panel.prepare(viewport);
        probe.stack_begin();
        probe.start();
        ok &= draw_scenario(profile, s, panel);
        total = total.wrapping_add(probe.stop());
        let used = probe.stack_end();
        stack = match (stack, used) {
            (Some(a), Some(b)) => Some(a.max(b)),
            _ => None,
        };
    }
    let mean = total / u64::from(reps.max(1));

    // One extra, untimed draw through the checksum.
    panel.prepare(viewport);
    panel.start_hash();
    ok &= draw_scenario(profile, s, panel);
    let draw = panel.take_hash();

    sink.write(b"RUN board=");
    sink.write(profile.board.as_bytes());
    sink.write(b" name=");
    s.write_name(sink);
    params(sink, s);
    sink.write(b" reps=");
    dec(sink, u64::from(reps));
    sink.write(if ok { b" ok=1" } else { b" ok=0" });
    sink.write(b" cycles=");
    dec_or_dash(sink, (P::TIME == TimeUnit::Cycles).then_some(mean));
    sink.write(b" us=");
    dec_or_dash(sink, (P::TIME == TimeUnit::Micros).then_some(mean));
    sink.write(b" stack=");
    dec_or_dash(sink, stack.map(u64::from));
    sink.write(b" draw=");
    hex8(sink, draw);
    sink.write(b" fnv=");
    match panel.fnv() {
        Some(f) => hex8(sink, f),
        None => sink.write(b"-"),
    }
    sink.write(b" lit=");
    dec_or_dash(sink, panel.lit().map(u64::from));
    sink.write(b"\n");
}
