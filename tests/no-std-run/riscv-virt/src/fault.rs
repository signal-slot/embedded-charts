//! Deliberate faults, for `selftest.sh` only. They wrap the library's own list
//! of scenarios, so they name none and change none.

use no_std_run::{all_scenarios, run_scenarios, FrameBuffer, Sink};

/// Runs all scenarios, then one that panics, traps or never returns.
#[cfg(any(
    feature = "fault-panic",
    feature = "fault-trap",
    feature = "fault-hang"
))]
pub fn run(fb: &mut FrameBuffer, sink: &mut impl Sink) {
    static LAST: no_std_run::Scenario = no_std_run::Scenario::data("fault", |_| {
        #[cfg(feature = "fault-panic")]
        panic!("deliberate fault");
        #[cfg(feature = "fault-trap")]
        // SAFETY: an illegal instruction only raises an exception.
        unsafe {
            core::arch::asm!("unimp", options(noreturn))
        }
        #[cfg(feature = "fault-hang")]
        loop {
            core::hint::spin_loop();
        }
    });
    run_scenarios(all_scenarios().chain([&LAST]), fb, sink);
}

/// Runs all scenarios; the first one leaves another result than it should.
#[cfg(feature = "fault-sum")]
pub fn run(fb: &mut FrameBuffer, sink: &mut impl Sink) {
    use embedded_graphics::{
        geometry::Point,
        pixelcolor::{Rgb565, RgbColor},
        Drawable, Pixel,
    };
    use no_std_run::{Body, Scenario};

    let Some(&first) = all_scenarios().next() else {
        return;
    };
    let body = match first.body {
        Body::Draw(_) => Body::Draw(|fb| {
            let Some(Body::Draw(f)) = all_scenarios().next().map(|s| s.body) else {
                return false;
            };
            let ok = f(fb);
            let color = if fb.pixels()[0] == 0 {
                Rgb565::WHITE
            } else {
                Rgb565::BLACK
            };
            ok && Pixel(Point::zero(), color).draw(fb).is_ok()
        }),
        Body::Data(_) => Body::Data(|sum| {
            let Some(Body::Data(f)) = all_scenarios().next().map(|s| s.body) else {
                return false;
            };
            let ok = f(sum);
            sum.bool(true);
            ok
        }),
    };
    let changed = Scenario { body, ..first };
    // The closure shortens the 'static of the list to the lifetime of `changed`.
    let rest = all_scenarios().skip(1).map(|s| -> &Scenario { s });
    run_scenarios([&changed].into_iter().chain(rest), fb, sink);
}

/// Leaves the first scenario out.
#[cfg(feature = "fault-missing")]
pub fn run(fb: &mut FrameBuffer, sink: &mut impl Sink) {
    run_scenarios(all_scenarios().skip(1), fb, sink);
}
