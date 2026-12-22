//! The M5Stack Core Basic kernel scenarios: the firmware's switches.rs
//! (switches.rs in `OUT_DIR`), with stand-ins for the timer and the panel.

use chart_bench::{BenchTarget, NullTarget, Sink};
use core::convert::Infallible;
use core::marker::PhantomData;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

pub struct Out(Vec<u8>);

impl Sink for Out {
    fn write(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
}

/// A panel that shows nothing. Kernel scenarios only call `label`.
pub struct Panel<D>(PhantomData<D>);

impl<D> Panel<D> {
    fn start_hash(&mut self) {}

    fn take_hash(&mut self) -> u32 {
        0
    }

    fn label(&mut self, _parts: &[&[u8]]) {}
}

impl<D> OriginDimensions for Panel<D> {
    fn size(&self) -> Size {
        Size::new(320, 240)
    }
}

impl<D> DrawTarget for Panel<D> {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Infallible>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        pixels.into_iter().for_each(drop);
        Ok(())
    }
}

impl<D> BenchTarget for Panel<D> {
    fn prepare(&mut self, _viewport: Rectangle) {}

    fn fnv(&self) -> Option<u32> {
        None
    }

    fn lit(&self) -> Option<u32> {
        None
    }
}

#[allow(dead_code, unused_imports, clippy::all)]
mod switches {
    mod esp_hal {
        pub mod time {
            pub struct Instant;

            pub struct Elapsed;

            impl Elapsed {
                pub fn as_micros(&self) -> u64 {
                    0
                }
            }

            impl Instant {
                pub fn now() -> Self {
                    Instant
                }

                pub fn elapsed(&self) -> Elapsed {
                    Elapsed
                }
            }
        }
    }

    include!(concat!(env!("OUT_DIR"), "/switches.rs"));

    /// Every command that prints a kernel line: each platform with
    /// `renderer=none`, and for `k_line`/`k_rect` also `renderer=tft`, where
    /// the platform switch does not apply.
    pub fn kernel_commands() -> Vec<String> {
        let mut commands = Vec::new();
        for (scn, s) in SCENARIOS.iter().filter(|(_, s)| s.chart().is_none()) {
            commands.push(format!("scn {scn}"));
            for (rend, r) in RENDERERS {
                if r == Rend::None {
                    commands.push(format!("opt renderer {rend}"));
                    for (plat, _) in PLATFORMS {
                        commands.push(format!("opt platform {plat}"));
                        commands.push("run 1".into());
                    }
                } else if s.is_shape() {
                    commands.push(format!("opt renderer {rend}"));
                    commands.push("run 1".into());
                }
            }
        }
        commands
    }
}

/// The `RUN` lines of every kernel scenario and switch value, printed by the
/// firmware's own command handler.
pub fn lines() -> String {
    let mut session = switches::Switches::new();
    let mut panel: Panel<NullTarget> = Panel(PhantomData);
    let mut out = Out(Vec::new());
    for command in switches::kernel_commands() {
        session.handle(command.as_bytes(), &mut panel, &mut out);
    }
    let text = String::from_utf8(out.0).expect("the firmware writes ASCII");
    assert!(!text.contains("ERR"), "m5stack-core-basic: {text}");
    text.lines()
        .filter(|line| line.starts_with("RUN "))
        .map(|line| format!("{line}\n"))
        .collect()
}
