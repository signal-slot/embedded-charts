//! Command lines: collecting bytes into lines and parsing them.

use crate::profile::Profile;
use crate::scenario::{Kind, Scenario, MAX_REPS, MAX_SERIES, MAX_SLICES};

/// Longest accepted line, without the LF (and any CR).
pub const MAX_LINE: usize = 80;

/// Collects input bytes into lines: LF ends a line, CR is dropped, lines
/// longer than [`MAX_LINE`] bytes are rejected whole.
pub struct LineBuffer {
    buf: [u8; MAX_LINE],
    len: usize,
    overflow: bool,
}

/// What [`LineBuffer::push`] made of a byte.
#[derive(Debug, PartialEq, Eq)]
pub enum Push<'a> {
    /// No complete line yet.
    Pending,
    /// A complete line, without CR and LF (may be empty).
    Line(&'a [u8]),
    /// A line longer than [`MAX_LINE`] ended; its bytes were dropped. The
    /// firmware answers with [`write_line_too_long`](crate::write_line_too_long).
    TooLong,
}

impl LineBuffer {
    /// An empty buffer.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            buf: [0; MAX_LINE],
            len: 0,
            overflow: false,
        }
    }

    /// Adds one input byte.
    pub fn push(&mut self, b: u8) -> Push<'_> {
        match b {
            b'\r' => Push::Pending,
            b'\n' => {
                let len = self.len;
                self.len = 0;
                if core::mem::take(&mut self.overflow) {
                    Push::TooLong
                } else {
                    Push::Line(&self.buf[..len])
                }
            }
            _ => {
                if self.len < MAX_LINE {
                    self.buf[self.len] = b;
                    self.len += 1;
                } else {
                    self.overflow = true;
                }
                Push::Pending
            }
        }
    }
}

impl Default for LineBuffer {
    fn default() -> Self {
        Self::new()
    }
}

/// A parsed command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// `list`.
    List,
    /// `std [reps=<n>]`.
    Std {
        /// Repetitions per scenario.
        reps: u32,
    },
    /// `run kind=<k> [n=<count>] [radius=<r>] [reps=<n>]`.
    Run {
        /// The scenario, defaults filled in.
        scenario: Scenario,
        /// Repetitions.
        reps: u32,
    },
    /// `help`.
    Help,
}

fn tokens(line: &[u8]) -> impl Iterator<Item = &[u8]> {
    line.split(|&b| b == b' ').filter(|t| !t.is_empty())
}

fn number(v: &[u8]) -> Result<u32, &'static str> {
    if v.is_empty() || v.len() > 9 || !v.iter().all(u8::is_ascii_digit) {
        return Err("bad number");
    }
    Ok(v.iter().fold(0, |a, &d| a * 10 + u32::from(d - b'0')))
}

fn set(slot: &mut Option<u32>, v: &[u8]) -> Result<(), &'static str> {
    if slot.is_some() {
        return Err("duplicate parameter");
    }
    *slot = Some(number(v)?);
    Ok(())
}

fn reps(r: Option<u32>) -> Result<u32, &'static str> {
    match r {
        None => Ok(1),
        Some(r) if (1..=MAX_REPS).contains(&r) => Ok(r),
        Some(_) => Err("reps out of range"),
    }
}

/// Parses one line. `Ok(None)` for an empty line (no output, no `END`);
/// `Err(reason)` is printed as `ERR <reason>`.
///
/// # Errors
///
/// A static reason string when the line is not a valid command.
pub fn parse<C>(line: &[u8], profile: &Profile<C>) -> Result<Option<Command>, &'static str> {
    let mut t = tokens(line);
    let Some(cmd) = t.next() else {
        return Ok(None);
    };
    match cmd {
        b"list" | b"help" => {
            if t.next().is_some() {
                return Err("unexpected argument");
            }
            Ok(Some(if cmd == b"list" {
                Command::List
            } else {
                Command::Help
            }))
        }
        b"std" | b"run" => {
            let is_run = cmd == b"run";
            let mut kind = None;
            let (mut n, mut radius, mut r) = (None, None, None);
            for tok in t {
                let Some(eq) = tok.iter().position(|&b| b == b'=') else {
                    return Err("bad parameter");
                };
                let (key, value) = (&tok[..eq], &tok[eq + 1..]);
                match key {
                    b"reps" => set(&mut r, value)?,
                    b"kind" if is_run => {
                        if kind.is_some() {
                            return Err("duplicate parameter");
                        }
                        kind = Some(Kind::from_bytes(value).ok_or("unknown kind")?);
                    }
                    b"n" if is_run => set(&mut n, value)?,
                    b"radius" if is_run => set(&mut radius, value)?,
                    _ => return Err("unknown parameter"),
                }
            }
            let reps = reps(r)?;
            if !is_run {
                return Ok(Some(Command::Std { reps }));
            }
            let kind = kind.ok_or("missing kind")?;
            let def = profile.standard_for(kind);
            let n = n.unwrap_or(def.n);
            let max_n = if kind == Kind::Pie {
                MAX_SLICES
            } else {
                MAX_SERIES
            };
            if !(1..=max_n).contains(&n) {
                return Err("n out of range");
            }
            let radius = match (kind, radius) {
                (Kind::Pie, None) => def.radius,
                (Kind::Pie, Some(r)) if (1..=profile.max_radius()).contains(&r) => r,
                (Kind::Pie, Some(_)) => return Err("radius out of range"),
                // Accepted so that a RUN line's parameters can be sent back.
                (_, None | Some(0)) => 0,
                (_, Some(_)) => return Err("radius only for pie"),
            };
            Ok(Some(Command::Run {
                scenario: Scenario { kind, n, radius },
                reps,
            }))
        }
        _ => Err("unknown command"),
    }
}
