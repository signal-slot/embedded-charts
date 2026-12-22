//! Compares the `RUN scn=...` lines of a saved log with the expected lines,
//! and looks for what shows that the log must not pass.

use crate::{charts, Board};
use std::collections::{BTreeMap, BTreeSet};

/// Scenarios that are not kernels.
const CHARTS: [&str; 3] = ["line", "bar", "pie"];

/// One `RUN scn=...` record as `key=value` fields. A key that occurs twice
/// has no value, so a damaged line cannot match.
struct Record<'a>(BTreeMap<&'a str, Option<&'a str>>);

impl<'a> Record<'a> {
    fn parse(text: &'a str) -> Self {
        let mut fields = BTreeMap::new();
        for (key, value) in text
            .split_ascii_whitespace()
            .filter_map(|t| t.split_once('='))
        {
            fields
                .entry(key)
                .and_modify(|v| *v = None)
                .or_insert(Some(value));
        }
        Self(fields)
    }

    fn get(&self, key: &str) -> Option<&'a str> {
        self.0.get(key).copied().flatten()
    }

    fn is_chart(&self) -> bool {
        self.get("scn").is_some_and(|s| CHARTS.contains(&s))
    }

    /// The scenario and the switches that select its code. On the FRDM that is
    /// the switch named after the scenario; the other four have no effect on
    /// it and may have been left on. No switch selects the code of a chart,
    /// but its line must have the fields of the board.
    fn key(&self, board: Board) -> Option<String> {
        let scn = self.get("scn")?;
        if self.is_chart() {
            let of_board = match board {
                Board::Frdm => self.get("sqrt").is_some(),
                Board::M5 => self.get("platform").is_some(),
            };
            return of_board.then(|| format!("scn={scn}"));
        }
        match board {
            Board::Frdm => {
                let switch = scn.strip_prefix("k_")?;
                Some(format!("scn={scn} {switch}={}", self.get(switch)?))
            }
            Board::M5 => Some(format!(
                "scn={scn} platform={} renderer={}",
                self.get("platform")?,
                self.get("renderer")?
            )),
        }
    }

    /// The fields that must be equal.
    fn value(&self, board: Board) -> Option<String> {
        let fnv = self.get("fnv")?;
        match board {
            Board::Frdm => Some(format!("fnv={fnv} lit={}", self.get("lit")?)),
            Board::M5 => Some(format!("fnv={fnv}")),
        }
    }
}

/// What a marker in a line of the log starts.
#[derive(Clone, Copy)]
enum Kind {
    /// `RUN`, a result or something damaged.
    Run,
    /// `END` or `END n=<n>`.
    End,
    /// `ERR`, `PANIC` or `HARDFAULT`.
    Fault,
    /// `OK` or `READY`: no block goes on past it.
    Other,
}

/// Each marker and whether it must be a word of its own. A lost line end must
/// not hide the others.
const MARKERS: [(&str, Kind, bool); 7] = [
    ("RUN", Kind::Run, false),
    ("END", Kind::End, true),
    ("ERR", Kind::Fault, true),
    ("PANIC", Kind::Fault, false),
    ("HARDFAULT", Kind::Fault, false),
    ("OK", Kind::Other, true),
    ("READY", Kind::Other, true),
];

/// The markers of a log with their line numbers: the text up to the next
/// marker, and the rest of the line. Lines end with LF, CRLF or CR; a CRLF
/// counts once. Lines starting with `#` are comments.
fn markers(log: &str) -> impl Iterator<Item = (usize, Kind, &str, &str)> {
    let lines = log.split('\n').enumerate().flat_map(|(i, line)| {
        let line = line.trim_end_matches('\r');
        line.split('\r').map(move |part| (i + 1, part))
    });
    lines
        .filter(|(_, line)| !line.starts_with('#'))
        .flat_map(|(number, line)| {
            let mut found: Vec<(usize, Kind)> = MARKERS
                .iter()
                .flat_map(|&(marker, kind, word)| {
                    line.match_indices(marker)
                        .filter(move |&(at, _)| {
                            let before = line[..at].chars().next_back();
                            let after = line[at + marker.len()..].chars().next();
                            // A number may be glued to it: `lit=0END`.
                            !word
                                || (!before.is_some_and(|c| c.is_ascii_alphabetic())
                                    && !after.is_some_and(|c| c.is_ascii_alphanumeric()))
                        })
                        .map(move |(at, _)| (at, kind))
                })
                .collect();
            found.sort_by_key(|&(at, _)| at);
            let ends: Vec<usize> = found
                .iter()
                .skip(1)
                .map(|&(at, _)| at)
                .chain([line.len()])
                .collect();
            found.into_iter().zip(ends).map(move |((at, kind), end)| {
                (
                    number,
                    kind,
                    line[at..end].trim_end(),
                    line[at..].trim_end(),
                )
            })
        })
}

/// The `RUN` lines of one `run <n>`, which `END n=<n>` ends.
struct Block {
    first_line: usize,
    lines: u32,
    key: Option<String>,
    i: Option<u32>,
}

/// The open block and the number of bad blocks.
#[derive(Default)]
struct Blocks {
    open: Option<Block>,
    bad: u32,
}

impl Blocks {
    fn report(&mut self, line: usize, problem: &str) {
        self.bad += 1;
        println!("BLOCK line {line}: {problem}");
    }

    /// Ends the open block where `END n=` should have been.
    fn abandon(&mut self) {
        if let Some(block) = self.open.take() {
            let problem = format!("no END n= after {} RUN lines", block.lines);
            self.report(block.first_line, &problem);
        }
    }

    /// Adds a `RUN` line. Other switches, or a run number that does not rise,
    /// mean that the `END` of the block before is lost.
    fn run(&mut self, line: usize, key: Option<String>, i: Option<u32>) {
        if self.open.as_ref().is_some_and(|b| {
            matches!((&b.key, &key), (Some(a), Some(b)) if a != b)
                || matches!((b.i, i), (Some(a), Some(b)) if b <= a)
        }) {
            self.abandon();
        }
        let block = self.open.get_or_insert(Block {
            first_line: line,
            lines: 0,
            key: None,
            i: None,
        });
        block.lines += 1;
        block.key = key.or_else(|| block.key.take());
        block.i = i.or(block.i);
    }

    fn end(&mut self, line: usize, text: &str) {
        let count = text
            .split_ascii_whitespace()
            .nth(1)
            .and_then(|t| t.strip_prefix("n="))
            .and_then(|n| n.parse::<u32>().ok());
        let Some(count) = count else {
            return self.abandon();
        };
        let block = self.open.take();
        let lines = block.as_ref().map_or(0, |b| b.lines);
        if count != lines {
            let at = block.map_or(line, |b| b.first_line);
            self.report(at, &format!("END n={count} but {lines} RUN lines"));
        }
    }
}

/// How many lines got each verdict.
#[derive(Default)]
struct Tally {
    matched: u32,
    differed: u32,
    unknown: u32,
}

impl Tally {
    fn print(&self, what: &str) {
        let Tally {
            matched,
            differed,
            unknown,
        } = self;
        let total = matched + differed + unknown;
        println!("{what} lines: {total}, MATCH {matched}, DIFF {differed}, NOREF {unknown}");
    }
}

/// Prints one verdict for each `RUN scn=` record of `log`, what else is wrong
/// with the log, the scenarios it does not contain, and two summaries. `true`
/// if nothing is wrong and at least one record matches. With `partial`,
/// missing scenarios are not wrong.
pub fn check(board: Board, expected: &str, log: &str, partial: bool) -> bool {
    // In the order in which missing ones are listed.
    let mut wanted: Vec<(String, String)> = markers(expected)
        .map(|(_, _, text, _)| {
            let record = Record::parse(text);
            record
                .key(board)
                .zip(record.value(board))
                .expect("own line")
        })
        .collect();
    wanted.extend(
        charts::expected(board)
            .into_iter()
            .map(|(name, value)| (format!("scn={name}"), value)),
    );
    let expected: BTreeMap<&str, &str> = wanted
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();

    let (mut kernels, mut charts) = (Tally::default(), Tally::default());
    let (mut faults, mut bad_runs) = (0u32, 0u32);
    let mut blocks = Blocks::default();
    let mut seen = BTreeSet::new();
    for (number, kind, text, rest) in markers(log) {
        match kind {
            Kind::End => blocks.end(number, text),
            Kind::Other => blocks.abandon(),
            Kind::Fault => {
                faults += 1;
                println!("FAULT line {number}: {rest}");
            }
            Kind::Run => {
                let record = Record::parse(text);
                if !record.0.contains_key("scn") {
                    if record.0.contains_key("board") {
                        // A line of chart-bench's own protocol.
                        blocks.abandon();
                    } else {
                        bad_runs += 1;
                        println!("BADRUN line {number}: {text}");
                        blocks.run(number, None, None);
                    }
                    continue;
                }
                let key = record.key(board);
                blocks.run(
                    number,
                    key.clone(),
                    record.get("i").and_then(|i| i.parse().ok()),
                );
                let tally = if record.is_chart() {
                    &mut charts
                } else {
                    &mut kernels
                };
                let found = key.zip(record.value(board));
                match found.as_ref().and_then(|(key, value)| {
                    expected.get(key.as_str()).map(|want| (key, *want, value))
                }) {
                    Some((key, want, got)) => {
                        seen.insert(key.clone());
                        if want == got {
                            tally.matched += 1;
                            println!("MATCH line {number}: {key} {got}");
                        } else {
                            tally.differed += 1;
                            println!("DIFF line {number}: {key} expected {want}, log {got}");
                        }
                    }
                    None => {
                        tally.unknown += 1;
                        println!("NOREF line {number}: {text}");
                    }
                }
            }
        }
    }
    blocks.abandon();

    let mut missing = 0u32;
    for (key, _) in wanted.iter().filter(|(key, _)| !seen.contains(key)) {
        missing += 1;
        println!("MISSING {key}");
    }

    kernels.print("kernel");
    charts.print("chart");
    if kernels.matched + kernels.differed + kernels.unknown == 0 {
        println!("the log has no kernel RUN line");
    }
    kernels.matched + charts.matched > 0
        && kernels.differed + charts.differed == 0
        && kernels.unknown + charts.unknown == 0
        && faults + bad_runs + blocks.bad == 0
        && (partial || missing == 0)
}
