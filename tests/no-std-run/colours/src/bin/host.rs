//! Prints the host's lines: the expected values of the same run.

struct Stdout;

impl core::fmt::Write for Stdout {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        print!("{s}");
        Ok(())
    }
}

fn main() {
    if no_std_run_colours::run(&mut Stdout, no_std_run_colours::Fault::None).is_err() {
        std::process::exit(1);
    }
}
