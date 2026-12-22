//! Compares the kernel `RUN` lines of a saved log with the expected lines.

use crate::Board;
use std::collections::BTreeMap;

/// Start of a record. A terminal may put a prompt or timestamp before it.
const RECORD: &str = "RUN scn=";
/// Scenarios that are not kernels (chart-bench's reference covers them).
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

    /// The scenario and the switches that select its code. On the FRDM that is
    /// the switch named after the scenario; the other four have no effect on
    /// it and may have been left on.
    fn key(&self, board: Board) -> Option<String> {
        let scn = self.get("scn")?;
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

/// The records of a log with their line numbers. Lines end with LF, CRLF or
/// CR; a CRLF counts once.
fn records(log: &str) -> impl Iterator<Item = (usize, &str)> {
    let lines = log.split('\n').enumerate().flat_map(|(i, line)| {
        let line = line.trim_end_matches('\r');
        line.split('\r').map(move |part| (i + 1, part))
    });
    lines.flat_map(|(number, line)| {
        let mut starts = line.match_indices(RECORD).map(|(at, _)| at).peekable();
        std::iter::from_fn(move || {
            let start = starts.next()?;
            let end = starts.peek().copied().unwrap_or(line.len());
            Some((number, &line[start..end]))
        })
    })
}

/// Prints one verdict for each kernel record of `log` and a summary. `true`
/// if there is at least one and all match.
pub fn check(board: Board, expected: &str, log: &str) -> bool {
    let expected: BTreeMap<String, String> = records(expected)
        .map(|(_, text)| {
            let record = Record::parse(text);
            let (key, value) = record
                .key(board)
                .zip(record.value(board))
                .expect("own line");
            (key, value)
        })
        .collect();

    let (mut matched, mut differed, mut unknown) = (0u32, 0u32, 0u32);
    for (number, text) in records(log) {
        let record = Record::parse(text);
        if record.get("scn").is_some_and(|s| CHARTS.contains(&s)) {
            continue;
        }
        let found = record.key(board).zip(record.value(board));
        match found
            .as_ref()
            .and_then(|(key, value)| expected.get(key).map(|want| (key, want, value)))
        {
            Some((key, want, got)) if want == got => {
                matched += 1;
                println!("MATCH line {number}: {key} {got}");
            }
            Some((key, want, got)) => {
                differed += 1;
                println!("DIFF line {number}: {key} expected {want}, log {got}");
            }
            None => {
                unknown += 1;
                println!("NOREF line {number}: {}", text.trim_end());
            }
        }
    }

    let total = matched + differed + unknown;
    println!("kernel lines: {total}, MATCH {matched}, DIFF {differed}, NOREF {unknown}");
    if total == 0 {
        println!("the log has no kernel RUN line");
    }
    total > 0 && differed == 0 && unknown == 0
}
