//! Sign of zero in `RingBuffer::bounds()` (finding A5, see ../zero-sign.md).
//!
//! One source for the host and for a thumbv6m-none-eabi image on QEMU's
//! mps2-an385. It is not a Cargo target of the repository. To run it, from the
//! repository root (needs qemu-system-arm and the thumbv6m-none-eabi target):
//!
//! ```sh
//! export ZS_REPO="$PWD" ZS_DIR="${TMPDIR:?}/zero-sign-ring"
//! mkdir -p "$ZS_DIR/src"
//! cp tests/no-std-run/findings/zero-sign/ring_buffer_bounds_zero.rs "$ZS_DIR/src/main.rs"
//! cat > "$ZS_DIR/Cargo.toml" <<TOML
//! [package]
//! name = "zero-sign"
//! version = "0.0.0"
//! edition = "2021"
//! [dependencies]
//! embedded-charts = { path = "$ZS_REPO", default-features = false }
//! [features]
//! floating-point = ["embedded-charts/floating-point"]
//! libm-math = ["embedded-charts/libm-math"]
//! [target.'cfg(target_os = "none")'.dependencies]
//! cortex-m = { version = "0.7", features = ["critical-section-single-core"] }
//! cortex-m-rt = "0.7"
//! cortex-m-semihosting = "0.5"
//! [workspace]
//! [profile.dev]
//! panic = "abort"
//! [profile.release]
//! panic = "abort"
//! opt-level = "s"
//! lto = true
//! codegen-units = 1
//! TOML
//! printf 'MEMORY { FLASH : ORIGIN = 0x00000000, LENGTH = 4M\n RAM : ORIGIN = 0x20000000, LENGTH = 4M }\n' > "$ZS_DIR/memory.x"
//! cd "$ZS_DIR"
//! for backend in floating-point libm-math; do
//!   echo "== host $backend"
//!   timeout 60 cargo run -q --release --features "$backend" </dev/null
//!   echo "== thumbv6m $backend"
//!   CARGO_TARGET_THUMBV6M_NONE_EABI_RUSTFLAGS="-C link-arg=-L$ZS_DIR -C link-arg=-Tlink.x" \
//!     cargo build -q --release --target thumbv6m-none-eabi --features "$backend"
//!   timeout 60 qemu-system-arm -machine mps2-an385 -display none -monitor none -serial none \
//!     -semihosting-config enable=on,target=native \
//!     -kernel target/thumbv6m-none-eabi/release/zero-sign </dev/null
//! done
//! ```
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

use core::fmt::Write;
use core::hint::black_box;

use embedded_charts::data::point::Point2D;
use embedded_charts::data::ring_buffer::PointRingBuffer;

fn run(out: &mut impl Write) -> core::fmt::Result {
    for (first, second) in [(0.0f32, -0.0f32), (-0.0, 0.0)] {
        let mut buffer: PointRingBuffer<2> = PointRingBuffer::new();
        for v in [first, second] {
            // `black_box` keeps the compiler from computing the bounds itself.
            let v = black_box(v);
            if buffer.push_point(Point2D::new(v, v)).is_err() {
                return Err(core::fmt::Error);
            }
        }
        let Some(b) = buffer.bounds() else {
            return Err(core::fmt::Error);
        };
        writeln!(
            out,
            "push {first:?} then {second:?}: min_x={:?} max_x={:?} min_y={:?} max_y={:?}",
            b.min_x, b.max_x, b.min_y, b.max_y
        )?;
        // What examples/basic/ring_buffer_demo.rs does with the bounds.
        writeln!(out, "  label: X: {:.1} - {:.1}", b.min_x, b.max_x)?;
    }
    Ok(())
}

#[cfg(not(target_os = "none"))]
fn main() {
    let mut text = String::new();
    run(&mut text).expect("run failed");
    print!("{text}");
}

#[cfg(target_os = "none")]
mod image {
    use cortex_m_semihosting::{debug, hio};

    struct Out(hio::HostStream);

    impl core::fmt::Write for Out {
        fn write_str(&mut self, s: &str) -> core::fmt::Result {
            self.0.write_all(s.as_bytes()).map_err(|_| core::fmt::Error)
        }
    }

    #[cortex_m_rt::entry]
    fn main() -> ! {
        let ok = hio::hstdout().is_ok_and(|out| super::run(&mut Out(out)).is_ok());
        exit(ok)
    }

    fn exit(ok: bool) -> ! {
        debug::exit(if ok {
            debug::EXIT_SUCCESS
        } else {
            debug::EXIT_FAILURE
        });
        loop {
            core::hint::spin_loop();
        }
    }

    #[panic_handler]
    fn panic(_: &core::panic::PanicInfo) -> ! {
        exit(false)
    }
}
