//! The FRDM-MCXA153 kernel scenarios: the firmware's own code (frdm.rs in
//! `OUT_DIR`), with stand-ins for what needs the board.

use chart_bench::{
    draw_scenario, write_dec, write_hex8 as hex8, FrameBuffer, HashTarget, Sink, FRDM_MCXA153,
};
use core::hint::black_box;
use embedded_charts::math::Math;
use embedded_charts::platform::PlatformOptimized;
use embedded_charts::prelude::*;
use embedded_graphics::prelude::Primitive;
use embedded_graphics::primitives::{Line, PrimitiveStyle};
use embedded_graphics::{
    draw_target::DrawTarget, geometry::Size, pixelcolor::BinaryColor, primitives::Rectangle, Pixel,
};

mod cortex_m {
    pub mod register {
        pub mod msp {
            pub fn read() -> u32 {
                0
            }
        }
    }
}

// No stack measurement and no cycle counter on the host.
fn paint_stack() {}

fn stack_used(_top: u32) -> u32 {
    0
}

fn now() -> u32 {
    0
}

fn since(_t0: u32) -> u32 {
    0
}

struct Out(Vec<u8>);

impl Sink for Out {
    fn write(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }
}

fn dec<S: Sink + ?Sized>(s: &mut S, v: u32) {
    write_dec(s, u64::from(v));
}

/// The type the library selects on thumbv8m.main.
fn get_platform() -> crate::platform::arm::CortexM4Platform {
    crate::platform::arm::CortexM4Platform
}

include!(concat!(env!("OUT_DIR"), "/frdm.rs"));

/// The `RUN` lines of every kernel scenario, each with its own switch off and
/// on (`k_sqrt` has the switch `sqrt`, and so on).
pub fn lines() -> String {
    let mut out = Out(Vec::new());
    let mut fb = FrameBuffer::new();
    for (scn, name) in SCNS.iter().enumerate() {
        let Some(switch) = name.strip_prefix("k_") else {
            continue;
        };
        let opt = OPTS
            .iter()
            .position(|o| *o == switch)
            .unwrap_or_else(|| panic!("frdm-mcxa153: no switch for scenario {name}"));
        for on in [false, true] {
            let mut st = State {
                scn,
                on: [false; OPTS.len()],
            };
            st.on[opt] = on;
            assert!(run_once(&st, &mut fb, 0, &mut out), "{name}: draw failed");
        }
    }
    String::from_utf8(out.0).expect("the firmware writes ASCII")
}
