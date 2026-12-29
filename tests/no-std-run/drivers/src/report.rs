//! What a controller received that its datasheet does not describe.

use core::fmt;

/// The first problem and their number, and the undocumented values.
#[derive(Default)]
pub struct Report {
    problems: u32,
    first: Option<(&'static str, u8)>,
    undocumented: [Option<(u8, u8)>; 4],
}

impl Report {
    /// Something that makes the decoded picture doubtful.
    pub fn problem(&mut self, what: &'static str, byte: u8) {
        self.problems += 1;
        self.first.get_or_insert((what, byte));
    }

    /// A documented command with a value that its table does not list, but
    /// that does not change which pixels are lit.
    pub fn undocumented(&mut self, command: u8, value: u8) {
        let new = Some((command, value));
        if self.undocumented.contains(&new) {
            return;
        }
        match self.undocumented.iter_mut().find(|entry| entry.is_none()) {
            Some(entry) => *entry = new,
            None => self.problem("too many undocumented values", command),
        }
    }

    /// Number of problems so far.
    pub fn problems(&self) -> u32 {
        self.problems
    }

    /// The undocumented values as `command:value` in hex, or `none`.
    pub fn undocumented_values(&self) -> impl fmt::Display + '_ {
        Undocumented(&self.undocumented)
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.first {
            Some((what, byte)) => write!(f, "{}, first: {what} {byte:02x}", self.problems),
            None => f.write_str("none"),
        }
    }
}

struct Undocumented<'a>(&'a [Option<(u8, u8)>]);

impl fmt::Display for Undocumented<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.iter().all(Option::is_none) {
            return f.write_str("none");
        }
        let mut separator = "";
        for (command, value) in self.0.iter().flatten() {
            write!(f, "{separator}{command:02x}:{value:02x}")?;
            separator = ",";
        }
        Ok(())
    }
}
