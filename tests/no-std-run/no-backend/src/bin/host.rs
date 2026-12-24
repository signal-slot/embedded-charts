//! Prints the lines the emulated image must print.

use no_backend_check::{begin, draw, end, report, Frame, SCENARIOS};

fn main() -> Result<(), core::fmt::Error> {
    let mut out = String::new();
    let mut frame = Frame::new();
    begin(&mut out)?;
    for scenario in SCENARIOS {
        let ok = draw(scenario, &mut frame);
        report(&mut out, scenario.name, ok, &frame)?;
    }
    end(&mut out, SCENARIOS.len())?;
    print!("{out}");
    Ok(())
}
