//! Measures the peak stack of the operations in `ops.rs` on an emulated
//! processor. The same program built for the host prints the same lines without
//! peaks; `check.sh` compares the checksums of the two and the peaks with
//! `budgets.txt`. See README.md.
//!
//! ```text
//! BEGIN backend=<type name>
//! PROBE name=<name> peak=<bytes or overflow>          (target only)
//! OP name=<name> ok=<0|1> peak=<bytes or -> sum=<8 hex> lit=<n or ->
//! END count=<operations>
//! ```
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(target_arch = "arm")]
#[path = "an385.rs"]
mod machine;
#[cfg(target_arch = "riscv32")]
#[path = "virt.rs"]
mod machine;

mod frame;
#[cfg(target_os = "none")]
mod measure;
mod ops;

use core::fmt::Write;
use ops::{Op, World, OPS};

/// The type name of the active maths backend, so that `check.sh` notices when
/// the library selected another one than the enabled feature names.
fn backend() -> &'static str {
    fn returned<T>(_: fn() -> T) -> &'static str {
        core::any::type_name::<T>()
    }
    let path = returned(embedded_charts::math::Math::backend);
    path.rsplit("::").next().unwrap_or(path)
}

/// Runs every operation through `run`, which returns its result and its peak.
fn run_all(out: &mut impl Write, mut run: impl FnMut(&Op, &mut World) -> (bool, Option<u32>)) {
    let mut world = World::new();
    let ops = if cfg!(feature = "fault-missing") && cfg!(target_os = "none") {
        &OPS[1..]
    } else {
        OPS
    };
    for (i, op) in ops.iter().enumerate() {
        world.frame.clear();
        let ready = (op.prepare)(&mut world);
        let (ok, peak) = run(op, &mut world);
        if cfg!(feature = "fault-checksum") && cfg!(target_os = "none") && i == 0 {
            world.frame.flip_first();
        }
        let (sum, lit) = (op.result)(&world);
        let _ = write!(
            out,
            "OP name={} ok={} peak=",
            op.name,
            u8::from(ready && ok)
        );
        let _ = match peak {
            Some(bytes) => write!(out, "{bytes}"),
            None => write!(out, "-"),
        };
        let _ = write!(out, " sum={sum:08x} lit=");
        let _ = match lit {
            Some(n) => writeln!(out, "{n}"),
            None => writeln!(out, "-"),
        };
    }
    #[cfg(all(feature = "fault-panic", target_os = "none"))]
    panic!("deliberate fault");
    #[cfg(all(
        feature = "fault-hang",
        not(feature = "fault-panic"),
        target_os = "none"
    ))]
    #[allow(clippy::empty_loop)]
    loop {}
    #[cfg(not(all(
        any(feature = "fault-panic", feature = "fault-hang"),
        target_os = "none"
    )))]
    let _ = writeln!(out, "END count={}", ops.len());
}

/// Called by the entry point of `machine`.
#[cfg(target_os = "none")]
fn target_main(out: &mut impl Write) {
    let _ = writeln!(out, "BEGIN backend={}", backend());
    measure::probes(out);
    run_all(out, |op, world| {
        let (ok, peak) = measure::operation(op, world);
        match peak {
            Some(_) => (ok, peak),
            None => panic!("{}: the painted stack region is used up", op.name),
        }
    });
}

#[cfg(not(target_os = "none"))]
fn main() {
    let mut out = String::new();
    let _ = writeln!(out, "BEGIN backend={}", backend());
    run_all(&mut out, |op, world| ((op.run)(world), None));
    print!("{out}");
}
