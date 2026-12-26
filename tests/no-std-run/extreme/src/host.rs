//! The host: standard output. A panic ends the program with a message on
//! standard error.

use std::{fmt, io::Write};

/// Standard output, flushed after every write so that the name of a case is
/// visible before the case runs.
pub struct Out;

impl Out {
    pub fn new() -> Self {
        Self
    }
}

impl fmt::Write for Out {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let mut out = std::io::stdout().lock();
        out.write_all(s.as_bytes())
            .and_then(|()| out.flush())
            .map_err(|_| fmt::Error)
    }
}

pub fn exit(ok: bool) -> ! {
    std::process::exit(i32::from(!ok))
}
