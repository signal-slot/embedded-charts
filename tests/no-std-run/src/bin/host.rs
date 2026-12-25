//! Prints the lines of this build's scenarios to stdout: the expected values
//! for an emulated run of the same commit and backend.
//!
//! The exit status says only that the output is complete; judging it (`ok=0`
//! included) is compare.sh's job.

use no_std_run::{run_all, FrameBuffer, Sink};
use std::io::{self, Write};

struct Out {
    stdout: io::StdoutLock<'static>,
    result: io::Result<()>,
}

impl Sink for Out {
    fn write(&mut self, bytes: &[u8]) {
        if self.result.is_ok() {
            self.result = self.stdout.write_all(bytes);
        }
    }
}

fn main() -> io::Result<()> {
    let mut out = Out {
        stdout: io::stdout().lock(),
        result: Ok(()),
    };
    run_all(&mut FrameBuffer::new(), &mut out);
    out.result?;
    out.stdout.flush()
}
