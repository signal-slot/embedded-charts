//! Running commands and writing the result lines.

use crate::frame::BenchTarget;
use crate::hash::{ColorCode, HashTarget};
use crate::out::{dec, dec_or_dash, hex8, Sink};
use crate::profile::Profile;
use crate::protocol::{parse, Command, LineBuffer, Push};
use crate::scenario::{draw_scenario, Scenario, MAX_REPS, MAX_SERIES, MAX_SLICES};
use embedded_graphics::pixelcolor::{PixelColor, Rgb565};

/// What [`Probe::stop`] returns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeUnit {
    /// Core clock cycles: printed as `cycles=`, `us=-`.
    Cycles,
    /// Microseconds: printed as `us=`, `cycles=-`.
    Micros,
    /// Not measured: `cycles=- us=-`.
    None,
}

/// A board's time and stack measurement around each timed draw. Called in
/// the order `stack_begin`, `start`, (draw), `stop`, `stack_end`.
pub trait Probe {
    /// Unit of [`Probe::stop`].
    const TIME: TimeUnit;
    /// Starts the clock.
    fn start(&mut self);
    /// Stops the clock; the time since [`Probe::start`] in [`Probe::TIME`].
    fn stop(&mut self) -> u64;
    /// Prepares the stack measurement (for example paints the free stack).
    fn stack_begin(&mut self);
    /// Stack bytes used since [`Probe::stack_begin`], if measured.
    fn stack_end(&mut self) -> Option<u32>;
}

/// Measures nothing: for the host reference.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoProbe;

impl Probe for NoProbe {
    const TIME: TimeUnit = TimeUnit::None;
    fn start(&mut self) {}
    fn stop(&mut self) -> u64 {
        0
    }
    fn stack_begin(&mut self) {}
    fn stack_end(&mut self) -> Option<u32> {
        None
    }
}

/// Writes the boot banner `READY board=<board> backend=<BACKEND>`.
pub fn write_banner<S: Sink + ?Sized>(board: &str, sink: &mut S) {
    sink.write(b"READY board=");
    sink.write(board.as_bytes());
    sink.write(b" backend=");
    sink.write(crate::BACKEND.as_bytes());
    sink.write(b"\n");
}

/// Answers a line longer than [`MAX_LINE`](crate::MAX_LINE):
/// `ERR line too long`, `END`.
pub fn write_line_too_long<S: Sink + ?Sized>(sink: &mut S) {
    err(sink, "line too long");
}

fn err<S: Sink + ?Sized>(sink: &mut S, reason: &str) {
    sink.write(b"ERR ");
    sink.write(reason.as_bytes());
    sink.write(b"\nEND\n");
}

/// Feeds one input byte; runs the command when a line is complete. The
/// firmware's whole input loop.
pub fn handle_byte<C, D, P, S>(
    buf: &mut LineBuffer,
    byte: u8,
    profile: &Profile<C>,
    target: &mut D,
    probe: &mut P,
    sink: &mut S,
) where
    C: ColorCode + From<Rgb565> + 'static,
    D: BenchTarget<Color = C>,
    P: Probe,
    S: Sink + ?Sized,
{
    match buf.push(byte) {
        Push::Pending => {}
        Push::Line(line) => run_command(line, profile, target, probe, sink),
        Push::TooLong => write_line_too_long(sink),
    }
}

/// Runs one command line (without LF) and writes its output, ending with
/// `END`. An empty line writes nothing.
pub fn run_command<C, D, P, S>(
    line: &[u8],
    profile: &Profile<C>,
    target: &mut D,
    probe: &mut P,
    sink: &mut S,
) where
    C: ColorCode + From<Rgb565> + 'static,
    D: BenchTarget<Color = C>,
    P: Probe,
    S: Sink + ?Sized,
{
    match parse(line, profile) {
        Ok(None) => return,
        Err(reason) => return err(sink, reason),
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
                run_scenario(profile, s, reps, target, probe, sink);
            }
        }
        Ok(Some(Command::Run { scenario, reps })) => {
            run_scenario(profile, &scenario, reps, target, probe, sink);
        }
    }
    sink.write(b"END\n");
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

fn help<C, S: Sink + ?Sized>(profile: &Profile<C>, sink: &mut S) {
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

fn run_scenario<C, D, P, S>(
    profile: &Profile<C>,
    s: &Scenario,
    reps: u32,
    target: &mut D,
    probe: &mut P,
    sink: &mut S,
) where
    C: PixelColor + ColorCode + From<Rgb565> + 'static,
    D: BenchTarget<Color = C>,
    P: Probe,
    S: Sink + ?Sized,
{
    let viewport = profile.viewport(s.kind);
    let mut ok = true;
    let mut total: u64 = 0;
    let mut stack: Option<u32> = Some(0);
    // Every draw goes through `HashTarget<D>`, the timed ones without
    // hashing, so the chart code is compiled for that one target type.
    for _ in 0..reps {
        target.prepare(viewport);
        let mut plain = HashTarget::passthrough(&mut *target);
        probe.stack_begin();
        probe.start();
        ok &= draw_scenario(profile, s, &mut plain);
        total = total.wrapping_add(probe.stop());
        let used = probe.stack_end();
        stack = match (stack, used) {
            (Some(a), Some(b)) => Some(a.max(b)),
            _ => None,
        };
    }
    let mean = total / u64::from(reps.max(1));

    // One extra, untimed draw through the checksum.
    target.prepare(viewport);
    let mut hashed = HashTarget::new(target);
    ok &= draw_scenario(profile, s, &mut hashed);
    let draw = hashed.hash();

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
    match target.fnv() {
        Some(f) => hex8(sink, f),
        None => sink.write(b"-"),
    }
    sink.write(b" lit=");
    dec_or_dash(sink, target.lit().map(u64::from));
    sink.write(b"\n");
}
